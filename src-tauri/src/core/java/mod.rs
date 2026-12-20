use serde::Deserialize;
use std::path::PathBuf;
use tauri::Emitter;
use futures_util::{stream, StreamExt, TryStreamExt};
use sha1::Digest;

use crate::core::downloader::DownloadProgress;
use crate::error::{AppError, AppResult};

const JAVA_RUNTIME_MANIFEST_URL: &str =
	"https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";

const MAX_RETRIES: u32 = 3;
const RETRY_BASE_DELAY_MS: u64 = 1000;

#[derive(Debug, Deserialize)]
struct RuntimeEntry {
    manifest: Option<RuntimeManifestRef>,
    version: Option<RuntimeVersion>,
}

#[derive(Debug, Deserialize)]
struct RuntimeManifestRef {
    url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RuntimeVersion {
    component: Option<String>,
    name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ComponentManifest {
    files: Option<std::collections::HashMap<String, ComponentFile>>,
}

#[derive(Debug, Deserialize)]
struct ComponentFile {
    #[serde(rename = "type")]
    file_type: Option<String>,
    downloads: Option<ComponentFileDownloads>,
    executable: Option<bool>,
    #[cfg_attr(not(unix), allow(dead_code))]
    target: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ComponentFileDownloads {
    raw: Option<ComponentDownload>,
}

#[derive(Debug, Deserialize)]
struct ComponentDownload {
    url: Option<String>,
    sha1: Option<String>,
    size: Option<u64>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct ResolvedRuntime {
    path: String,
    fingerprint: String,
    #[serde(default)]
    major: u32,
}

static VERIFICATION_CACHE_LOCK: std::sync::LazyLock<std::sync::Mutex<()>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(()));
static VERIFICATION_CACHE_MEMORY: std::sync::LazyLock<
    std::sync::Mutex<Option<(PathBuf, u64, u128, std::collections::HashMap<String, ResolvedRuntime>)>>,
> = std::sync::LazyLock::new(|| std::sync::Mutex::new(None));

#[derive(Clone)]
pub struct JavaRuntimeManager {
    http: reqwest::Client,
    data_dir: PathBuf,
    app: Option<tauri::AppHandle>,
}

fn current_mojang_platform_key() -> &'static str {
    if cfg!(target_os = "windows") {
        if cfg!(target_arch = "aarch64") {
            "windows-arm64"
        } else if cfg!(target_arch = "x86") {
            "windows-x86"
        } else {
            "windows-x64"
        }
    } else if cfg!(target_os = "macos") {
        if cfg!(target_arch = "aarch64") {
            "mac-os-arm64"
        } else {
            "mac-os"
        }
    } else if cfg!(target_arch = "x86") {
        "linux-i386"
    } else {
        "linux"
    }
}

impl JavaRuntimeManager {
    pub fn new(http: reqwest::Client, data_dir: PathBuf) -> Self {
        Self {
            http,
            data_dir,
            app: None,
        }
    }

    pub fn with_app(mut self, app: tauri::AppHandle) -> Self {
        self.app = Some(app);
        self
    }

    fn java_dir(&self, major: u32) -> PathBuf {
        self.data_dir.join("java").join(major.to_string())
    }

    fn java_bin(&self, major: u32) -> PathBuf {
        let bin_name = if cfg!(windows) { "java.exe" } else { "java" };
        self.java_dir(major).join("bin").join(bin_name)
    }

    fn emit_progress(&self, progress: &DownloadProgress) {
        static LAST_JAVA_EMIT_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        if let Some(ref app) = self.app {
            let is_done = progress.total > 0 && progress.completed >= progress.total;
            let now_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64;
            let prev = LAST_JAVA_EMIT_MS.load(std::sync::atomic::Ordering::Relaxed);
            if is_done || now_ms.saturating_sub(prev) >= 120 {
                LAST_JAVA_EMIT_MS.store(now_ms, std::sync::atomic::Ordering::Relaxed);
                let _ = app.emit("download-progress", progress);
            }
        }
    }

    fn emit_log(&self, message: &str) {
        if let Some(ref app) = self.app {
            let _ = app.emit("launcher-log", message);
        }
        tracing::info!(target: "java", "{}", message);
    }

    pub(crate) fn verify_binary(&self, path: &std::path::Path, expected_major: u32) -> bool {
        verified_java(path, expected_major)
    }

    async fn verify_runtime(&self, path: &std::path::Path, expected_major: u32) -> bool {
        let path = path.to_owned();
        tokio::task::spawn_blocking(move || verified_java(&path, expected_major)).await.unwrap_or(false)
    }

    fn verification_cache_path(&self) -> PathBuf {
        self.data_dir.join("java").join("verification-cache.json")
    }

    fn read_verification_cache(&self) -> std::collections::HashMap<String, ResolvedRuntime> {
        let destination = self.verification_cache_path();
        let stamp = std::fs::metadata(&destination).ok().and_then(|metadata| {
            let modified = metadata.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
            Some((metadata.len(), modified))
        });
        if let Some((len, modified)) = stamp {
            if let Ok(memory) = VERIFICATION_CACHE_MEMORY.lock() {
                if let Some((known_path, known_len, known_modified, cache)) = memory.as_ref() {
                    if *known_path == destination && *known_len == len && *known_modified == modified {
                        return cache.clone();
                    }
                }
            }
        }
        let cache: std::collections::HashMap<String, ResolvedRuntime> = std::fs::read(&destination)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        if let Some((len, modified)) = stamp {
            if let Ok(mut memory) = VERIFICATION_CACHE_MEMORY.lock() {
                *memory = Some((destination, len, modified, cache.clone()));
            }
        }
        cache
    }

    fn write_verification_cache(&self, cache: &std::collections::HashMap<String, ResolvedRuntime>) {
        let destination = self.verification_cache_path();
        if let Some(parent) = destination.parent() { let _ = std::fs::create_dir_all(parent); }
        let temporary = destination.with_extension("json.tmp");
        if let Ok(bytes) = serde_json::to_vec_pretty(cache) {
            if std::fs::write(&temporary, bytes).is_ok() && std::fs::rename(&temporary, &destination).is_ok() {
                if let Ok(mut memory) = VERIFICATION_CACHE_MEMORY.lock() { *memory = None; }
            }
        }
    }

    fn cache_entry(&self, major: u32) -> Option<ResolvedRuntime> {
        let cache = self.read_verification_cache();
        if let Some(entry) = cache.get(&major.to_string()) {
            return Some(entry.clone());
        }
        cache.values().filter(|entry| entry.major == major).min_by(|a, b| a.path.cmp(&b.path)).cloned()
    }

    fn cached_path_matches(&self, path: &std::path::Path, fingerprint: &str, major: u32) -> bool {
        let wanted = path.to_string_lossy();
        self.read_verification_cache().iter().any(|(key, entry)| {
            entry.path == wanted && entry.fingerprint == fingerprint
                && (entry.major == major || (entry.major == 0 && key == &major.to_string()))
        })
    }

    pub fn cached_fingerprint_matches(&self, path: &std::path::Path, major: u32) -> bool {
        let Some(fingerprint) = runtime_fingerprint(path) else { return false };
        self.cached_path_matches(path, &fingerprint, major)
    }

    pub fn record_verification(&self, major: u32, path: &std::path::Path) {
        let Some(fingerprint) = runtime_fingerprint(path) else { return };
        let _guard = VERIFICATION_CACHE_LOCK.lock();
        let mut cache = self.read_verification_cache();
        let entry = ResolvedRuntime { path: path.to_string_lossy().to_string(), fingerprint, major };
        let key = format!("{major}|{}", entry.path);
        if cache.get(&key).map(|known| known.fingerprint == entry.fingerprint).unwrap_or(false) { return; }
        if cache.len() > 64 { cache.clear(); }
        cache.insert(key, entry);
        self.write_verification_cache(&cache);
    }

    pub fn forget_verification(&self, major: u32) {
        let _guard = VERIFICATION_CACHE_LOCK.lock();
        let mut cache = self.read_verification_cache();
        let before = cache.len();
        cache.retain(|key, entry| key != &major.to_string() && entry.major != major);
        if cache.len() == before { return; }
        self.write_verification_cache(&cache);
    }

    async fn verified_or_cached(&self, candidate: &std::path::Path, major: u32) -> bool {
        let fingerprint = runtime_fingerprint(candidate);
        if let Some(fp) = &fingerprint {
            if self.cached_path_matches(candidate, fp, major) { return true; }
        }
        if self.verify_runtime(candidate, major).await {
            if fingerprint.is_some() { self.record_verification(major, candidate); }
            true
        } else {
            false
        }
    }

    pub fn release_version_string(&self, path: &std::path::Path) -> Option<String> {
        let canonical = canonical_java_path(path);
        let root = canonical.parent().and_then(std::path::Path::parent)?;
        let release = std::fs::read_to_string(root.join("release")).ok()?;
        let line = release.lines().find(|line| line.starts_with("JAVA_VERSION="))?;
        let value = line.trim_start_matches("JAVA_VERSION=").trim().trim_matches('"').to_string();
        (!value.is_empty()).then_some(value)
    }

    pub async fn resolve_installed(&self, major: u32) -> Option<PathBuf> {
        let bin = self.java_bin(major);
        if bin.exists() && self.verified_or_cached(&bin, major).await {
            self.emit_log(&format!("Java {major} já verificado: {}", bin.display()));
            return Some(bin);
        }
        if let Some(entry) = self.cache_entry(major) {
            if entry.path != bin.to_string_lossy() {
                let candidate = PathBuf::from(&entry.path);
                if candidate.is_file() {
                    let matches = runtime_fingerprint(&candidate).is_some_and(|fp| fp == entry.fingerprint);
                    if matches {
                        self.emit_log(&format!("Usando Java {major} já resolvido: {}", candidate.display()));
                        return Some(candidate);
                    }
                }
            }
        }
        let system = self.clone();
        let found = tokio::task::spawn_blocking(move || system.find_system_java(major)).await.ok()?;
        match found {
            Ok(path) => {
                self.record_verification(major, &path);
                self.emit_log(&format!("Using system Java: {}", path.display()));
                Some(path)
            }
            Err(_) => None,
        }
    }

    pub async fn resolve_java(&self, major: u32, custom: Option<&str>) -> AppResult<PathBuf> {
        let started = std::time::Instant::now();
        let result = self.resolve_java_inner(major, custom).await;
        tracing::info!(target: "launch_timing", "[launch-timing] java_resolve_ms={:.1} major={} custom={} ok={}", started.elapsed().as_secs_f64() * 1000.0, major, custom.is_some_and(|path| !path.trim().is_empty()), result.is_ok());
        result
    }

    async fn resolve_java_inner(&self, major: u32, custom: Option<&str>) -> AppResult<PathBuf> {
        if let Some(custom) = custom.filter(|path| !path.trim().is_empty()) {
            let path = PathBuf::from(custom.trim());
            let probe = if cfg!(windows) && path.file_name().is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case("javaw.exe")) {
                path.with_file_name("java.exe")
            } else { path.clone() };
            if self.verified_or_cached(&probe, major).await {
                self.emit_log(&format!("Usando Java {major} personalizado: {}", path.display()));
                return Ok(path);
            }
            self.emit_log(&format!("O Java personalizado não executa como Java {major}; preparando o runtime compatível automaticamente."));
        }
        self.ensure_java(major).await
    }

    pub async fn ensure_java(&self, major_version: u32) -> AppResult<PathBuf> {
        static LOCKS: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<u32, std::sync::Arc<tokio::sync::Mutex<()>>>>> = std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));
        let lock = LOCKS.lock().map_err(|_| AppError::Internal("Runtime Java ocupado".into()))?.entry(major_version).or_default().clone();
        let _guard = lock.lock().await;
        if let Some(path) = self.resolve_installed(major_version).await {
            return Ok(path);
        }

        self.emit_log(&format!(
            "System Java {} not found, will download runtime for platform {}",
            major_version,
            current_mojang_platform_key()
        ));
        let primary = self.download_runtime(major_version).await;
        if let Err(error) = primary {
            self.emit_log(&format!("Runtime Mojang indisponível: {error}. Tentando Temurin verificado."));
            self.download_temurin(major_version).await.map_err(|fallback| AppError::Internal(format!("Não foi possível preparar Java {major_version}. Mojang: {error}. Temurin: {fallback}. Confira a conexão, o espaço em disco e os componentes do Windows; em Configurações → Java você também pode escolher um Java instalado.")))?;
        }

        let bin = self.java_bin(major_version);
        if bin.exists() && self.verify_runtime(&bin, major_version).await {
            self.record_verification(major_version, &bin);
            return Ok(bin);
        }
        let hint = if cfg!(windows) {
            format!("Install Java {} manually from https://adoptium.net/", major_version)
        } else {
            format!("Install Java {} manually with: sudo pacman -S jre-openjdk", major_version)
        };
        Err(AppError::Internal(format!(
            "Failed to install Java {} runtime. {}",
            major_version, hint
        )))
    }

    pub fn find_system_java_pub(&self, major: u32) -> AppResult<PathBuf> {
        self.find_system_java(major)
    }

    pub fn locate_existing(&self, major: u32) -> Option<PathBuf> {
        let bin = self.java_bin(major);
        if bin.exists() {
            return Some(bin);
        }
        if let Some(entry) = self.cache_entry(major) {
            let candidate = PathBuf::from(&entry.path);
            if candidate != bin && candidate.is_file() && runtime_fingerprint(&candidate).as_deref() == Some(entry.fingerprint.as_str()) {
                return Some(candidate);
            }
        }
        self.find_system_java(major).ok()
    }

    fn find_system_java(&self, major: u32) -> AppResult<PathBuf> {
        let mut seen_candidates = std::collections::HashSet::new();
        let mut check_binary = |path: &PathBuf, expected: u32| {
            seen_candidates.insert(path.clone()) && verified_java(path, expected)
        };

        if cfg!(windows) {
            if major == 8 {
                let win_8_paths = [
                    r"C:\Program Files\Eclipse Adoptium\jre-8.0\bin\java.exe",
                    r"C:\Program Files\Eclipse Adoptium\jdk-8.0\bin\java.exe",
                    r"C:\Program Files\Java\jre1.8.0\bin\java.exe",
                    r"C:\Program Files\Java\jdk1.8.0\bin\java.exe",
                    r"C:\Program Files (x86)\Java\jre1.8.0\bin\java.exe",
                ];
                for p in win_8_paths {
                    let pb = PathBuf::from(p);
                    if pb.exists() && check_binary(&pb, 8) {
                        return Ok(pb);
                    }
                }
            }

            if let Ok(path_out) = crate::core::process::std_command("where.exe")
                .arg("java")
                .output()
            {
                for line in String::from_utf8_lossy(&path_out.stdout).lines() {
                    let trimmed = line.trim();
                    if !trimmed.is_empty() {
                        let pb = PathBuf::from(trimmed);
                        if pb.exists() && check_binary(&pb, major) {
                            return Ok(pb);
                        }
                    }
                }
            }

            if let Ok(java_home) = std::env::var("JAVA_HOME") {
                let p = PathBuf::from(java_home).join("bin").join("java.exe");
                if p.exists() && check_binary(&p, major) {
                    return Ok(p);
                }
            }
            for variable in ["ProgramW6432", "ProgramFiles", "ProgramFiles(x86)"] {
                let Some(base) = std::env::var_os(variable) else { continue };
                for vendor in ["Eclipse Adoptium", "Java", "Microsoft", "Amazon Corretto", "Zulu"] {
                    let Ok(entries) = std::fs::read_dir(PathBuf::from(&base).join(vendor)) else { continue };
                    for entry in entries.flatten() {
                        let binary = entry.path().join("bin").join("java.exe");
                        if binary.is_file() && check_binary(&binary, major) {
                            return Ok(binary);
                        }
                    }
                }
            }
        } else {
            if let Ok(java_home) = std::env::var("JAVA_HOME") {
                let pb = PathBuf::from(java_home).join("bin").join("java");
                if pb.is_file() && check_binary(&pb, major) {
                    return Ok(pb);
                }
            }

            if cfg!(target_os = "macos") {
                for jvm_root in ["/Library/Java/JavaVirtualMachines", "/System/Library/Java/JavaVirtualMachines"] {
                    if let Ok(entries) = std::fs::read_dir(jvm_root) {
                        for entry in entries.flatten() {
                            let pb = entry.path().join("Contents/Home/bin/java");
                            if pb.is_file() && check_binary(&pb, major) {
                                return Ok(pb);
                            }
                        }
                    }
                }
            }

            let specific_linux_paths: Vec<String> = vec![
                format!("/usr/lib/jvm/java-{major}-openjdk/bin/java"),
                format!("/usr/lib/jvm/java-{major}-openjdk-amd64/bin/java"),
                format!("/usr/lib/jvm/java-1.{major}.0-openjdk/bin/java"),
                format!("/usr/lib/jvm/temurin-{major}-jdk/bin/java"),
                format!("/usr/lib/jvm/temurin-{major}-jre/bin/java"),
                format!("/usr/lib/jvm/zulu-{major}/bin/java"),
            ];

            for p in &specific_linux_paths {
                let pb = PathBuf::from(p);
                if pb.is_file() && check_binary(&pb, major) {
                    return Ok(pb);
                }
            }

            if let Ok(entries) = std::fs::read_dir("/usr/lib/jvm") {
                for entry in entries.flatten() {
                    let pb = entry.path().join("bin").join("java");
                    if pb.is_file() && check_binary(&pb, major) {
                        return Ok(pb);
                    }
                }
            }

            if let Some(user_dirs) = directories::UserDirs::new() {
                let sdkman = user_dirs.home_dir().join(".sdkman/candidates/java");
                if let Ok(entries) = std::fs::read_dir(sdkman) {
                    for entry in entries.flatten() {
                        let pb = entry.path().join("bin").join("java");
                        if pb.is_file() && check_binary(&pb, major) {
                            return Ok(pb);
                        }
                    }
                }
            }

            if let Ok(path_out) = crate::core::process::std_command("which").arg("java").output() {
                let path_str = String::from_utf8_lossy(&path_out.stdout).trim().to_string();
                if !path_str.is_empty() {
                    let pb = PathBuf::from(path_str);
                    if pb.exists() && check_binary(&pb, major) {
                        return Ok(pb);
                    }
                }
            }
        }

        Err(AppError::Internal(format!(
            "Compatible system Java {} not found",
            major
        )))
    }

    async fn download_runtime(&self, major_version: u32) -> AppResult<()> {
        self.emit_progress(&DownloadProgress {
            phase: "java".into(),
            total: 1,
            completed: 0,
            current_file: format!("java-{}", major_version),
            bytes_downloaded: 0,
            total_bytes: 0,
            speed: None,
        });

        let manifest: std::collections::HashMap<String, std::collections::HashMap<String, Vec<RuntimeEntry>>> =
            retry_get_json(&self.http, JAVA_RUNTIME_MANIFEST_URL).await?;

        let platform_key = current_mojang_platform_key();
        let platform_entries = manifest
            .get(platform_key)
            .ok_or_else(|| AppError::Internal(format!("no java runtimes available for platform {}", platform_key)))?;

        let component_url = self.find_component_url(platform_entries, major_version)?;

        let component_manifest: ComponentManifest =
            retry_get_json(&self.http, &component_url).await?;

        let java_dir = self.java_dir(major_version);
        tokio::fs::create_dir_all(&java_dir).await?;

        let files = component_manifest
            .files
            .ok_or_else(|| AppError::Internal("java runtime manifest has no files".into()))?;

        let total = files.len() as u64;
        let completed = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));

        self.emit_log(&format!(
            "Downloading Java {} runtime ({} files)",
            major_version, total
        ));

        stream::iter(files.into_iter().map(|(path, file): (String, ComponentFile)| {
            let java_dir = java_dir.clone();
            let completed = completed.clone();
            async move {
            if !safe_runtime_path(&path) { return Err(AppError::InvalidInput("Caminho inválido no runtime Java".into())); }
            if file.file_type.as_deref() == Some("link") {
                #[cfg(unix)]
                if let Some(target) = file.target.as_deref() {
                    let file_path = java_dir.join(&path);
                    if let Some(parent) = file_path.parent() {
                        tokio::fs::create_dir_all(parent).await?;
                    }
                    let _ = tokio::fs::remove_file(&file_path).await;
                    let _ = std::os::unix::fs::symlink(target, &file_path);
                }
                return Ok(());
            }

            if file.file_type.as_deref() != Some("file") {
                return Ok(());
            }

            let downloads = match file.downloads {
                Some(ref d) => d,
                None => return Ok(()),
            };

            let download = downloads.raw.as_ref();

            let url = match download {
                Some(ref d) => d.url.as_ref(),
                None => return Err(AppError::Internal("Runtime Java sem arquivo raw verificável".into())),
            };

            let url = match url {
                Some(u) => u,
                None => return Err(AppError::Internal("Runtime Java sem URL de download".into())),
            };

            let file_path = java_dir.join(&path);
            if let Some(parent) = file_path.parent() {
                tokio::fs::create_dir_all(parent).await?;
            }

            let valid = |bytes: &[u8]| download.as_ref().is_some_and(|entry| entry.sha1.as_ref().is_some_and(|expected| format!("{:x}", sha1::Sha1::digest(bytes)) == expected.to_ascii_lowercase()) && entry.size.is_none_or(|size| size == bytes.len() as u64));
            if tokio::fs::read(&file_path).await.is_ok_and(|bytes| valid(&bytes)) {
                let done = completed.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                self.emit_progress(&DownloadProgress {
                    phase: "java".into(),
                    total,
                    completed: done,
                    current_file: path.clone(),
                    bytes_downloaded: 0,
                    total_bytes: 0,
                    speed: None,
                });
                return Ok(());
            }

            self.emit_progress(&DownloadProgress {
                phase: "java".into(),
                total,
                completed: completed.load(std::sync::atomic::Ordering::Relaxed),
                current_file: path.clone(),
                bytes_downloaded: 0,
                total_bytes: 0,
                speed: None,
            });
            match retry_download_bytes(&self.http, url).await {
                Ok(bytes) => {
                    if !valid(&bytes) { return Err(AppError::Internal(format!("Integridade do Java inválida: {path}"))); }
                    let temporary = file_path.with_file_name(format!("{}.{}.part", file_path.file_name().unwrap().to_string_lossy(), uuid::Uuid::new_v4()));
                    tokio::fs::write(&temporary, &bytes).await?;
                    if file_path.exists() { tokio::fs::remove_file(&file_path).await?; }
                    tokio::fs::rename(temporary, &file_path).await?;
                    if file.executable == Some(true) {
                        #[cfg(unix)]
                        {
                            use std::os::unix::fs::PermissionsExt;
                            let perms = std::fs::Permissions::from_mode(0o755);
                            tokio::fs::set_permissions(&file_path, perms).await?;
                        }
                    }
                }
                Err(e) => {
                    self.emit_log(&format!("Failed to download Java file {}: {}", path, e));
                    return Err(e);
                }
            }

            completed.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            Ok::<(), AppError>(())
        }})).buffer_unordered(crate::core::downloader::max_concurrent_downloads().min(12)).try_collect::<Vec<_>>().await?;

        if !self.verify_runtime(&self.java_bin(major_version), major_version).await { return Err(AppError::Internal("Java baixado não executa corretamente neste sistema".into())); }

        let _ = tokio::fs::write(java_dir.join(".installed"), b"ok").await;
        self.emit_log(&format!("Java {} runtime download complete", major_version));
        self.emit_progress(&DownloadProgress {
            phase: "java".into(),
            total,
            completed: total,
            current_file: String::new(),
            bytes_downloaded: 0,
            total_bytes: 0,
            speed: None,
        });

        Ok(())
    }

    async fn download_temurin(&self, major: u32) -> AppResult<()> {
        if !cfg!(windows) { return Err(AppError::Internal("Escolha um Java do sistema nas configurações".into())); }
        let arch = if cfg!(target_arch = "aarch64") { "aarch64" } else if cfg!(target_arch = "x86") { "x32" } else { "x64" };
        let assets: serde_json::Value = retry_get_json(&self.http, &format!("https://api.adoptium.net/v3/assets/latest/{major}/hotspot?architecture={arch}&image_type=jre&os=windows&vendor=eclipse")).await?;
        let package = assets.as_array().and_then(|items| items.first()).and_then(|asset| asset.get("binary")).and_then(|binary| binary.get("package")).ok_or_else(|| AppError::NotFound("Temurin não oferece esse runtime para a arquitetura deste PC".into()))?;
        let url = package.get("link").and_then(|value| value.as_str()).filter(|url| url.starts_with("https://github.com/adoptium/")).ok_or_else(|| AppError::InvalidInput("Origem do Java não reconhecida".into()))?;
        let expected = package.get("checksum").and_then(|value| value.as_str()).ok_or_else(|| AppError::InvalidInput("Checksum Java ausente".into()))?;
        let bytes = retry_download_bytes(&self.http, url).await?;
        if format!("{:x}", sha2::Sha256::digest(&bytes)) != expected.to_ascii_lowercase() { return Err(AppError::InvalidInput("Integridade do Temurin inválida".into())); }
        let destination = self.java_dir(major);
        tokio::task::spawn_blocking(move || -> AppResult<()> {
            let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|error| AppError::Internal(error.to_string()))?;
            for index in 0..zip.len() {
                let mut entry = zip.by_index(index).map_err(|error| AppError::Internal(error.to_string()))?;
                let path = entry.enclosed_name().ok_or_else(|| AppError::InvalidInput("Caminho inválido no Temurin".into()))?.to_owned();
                let relative: PathBuf = path.components().skip(1).collect();
                if relative.as_os_str().is_empty() { continue; }
                let target = destination.join(relative);
                if entry.is_dir() { std::fs::create_dir_all(&target)?; }
                else { if let Some(parent) = target.parent() { std::fs::create_dir_all(parent)?; } std::io::copy(&mut entry, &mut std::fs::File::create(target)?)?; }
            }
            Ok(())
        }).await.map_err(|error| AppError::Internal(error.to_string()))??;
        if !self.verify_runtime(&self.java_bin(major), major).await { return Err(AppError::Internal("O runtime foi verificado, mas o Windows não conseguiu executá-lo. Confira componentes removidos do Windows e a quarentena do antivírus.".into())); }
        tokio::fs::write(self.java_dir(major).join(".installed"), b"verified").await?;
        self.emit_progress(&DownloadProgress { phase: "java".into(), total: 1, completed: 1, current_file: String::new(), bytes_downloaded: 0, total_bytes: 0, speed: None });
        Ok(())
    }

    fn find_component_url(
        &self,
        platform_entries: &std::collections::HashMap<String, Vec<RuntimeEntry>>,
        major_version: u32,
    ) -> AppResult<String> {
        let target_component_keys: &[&str] = match major_version {
            8 => &["jre-legacy"],
            16 => &["java-runtime-alpha"],
            17 => &["java-runtime-gamma", "java-runtime-beta"],
            21 => &["java-runtime-delta"],
            25 => &["java-runtime-epsilon"],
            _ => &[],
        };

        for target_key in target_component_keys {
            if let Some(entries) = platform_entries.get(*target_key) {
                for entry in entries {
                    if let Some(ref manifest_ref) = entry.manifest {
                        if let Some(ref url) = manifest_ref.url {
                            self.emit_log(&format!(
                                "Found Java {} runtime component: {}",
                                major_version, target_key
                            ));
                            return Ok(url.clone());
                        }
                    }
                }
            }
        }

        for (name, entries) in platform_entries {
            for entry in entries {
                if let Some(ref version) = entry.version {
                    let entry_major = version
                        .name
                        .as_ref()
                        .and_then(|n| parse_major_from_version_name(n));

                    if entry_major == Some(major_version) || (major_version == 8 && name == "jre-legacy") {
                        if let Some(ref manifest_ref) = entry.manifest {
                            if let Some(ref url) = manifest_ref.url {
                                self.emit_log(&format!(
                                    "Found Java {} runtime component: {}",
                                    major_version,
                                    version.component.as_deref().unwrap_or(name.as_str())
                                ));
                                return Ok(url.clone());
                            }
                        }
                    }
                }
            }
        }

        let hint = if cfg!(windows) {
            format!("Install Java {} manually from https://adoptium.net/", major_version)
        } else {
            format!("Install Java {} manually with: sudo pacman -S jre-openjdk", major_version)
        };
        Err(AppError::Internal(format!(
            "No Java runtime found for major version {}. {}",
            major_version, hint
        )))
    }
}

fn safe_runtime_path(path: &str) -> bool {
    !path.is_empty() && !path.contains(':') && !path.contains('\\') && std::path::Path::new(path).components().all(|part| matches!(part, std::path::Component::Normal(_)))
}

fn canonical_java_path(path: &std::path::Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned())
}

fn runtime_fingerprint(path: &std::path::Path) -> Option<String> {
    let canonical = canonical_java_path(path);
    let root = canonical.parent().and_then(std::path::Path::parent)?.to_owned();
    let vm = ["bin/server/jvm.dll", "bin/client/jvm.dll", "lib/server/libjvm.so", "lib/amd64/server/libjvm.so", "lib/server/libjvm.dylib"].iter().map(|name| root.join(name)).find(|file| file.is_file())?;
    let mut files = vec![canonical, vm];
    for name in ["bin/java.dll", "bin/zip.dll", "lib/rt.jar", "lib/modules", "release"] { let file = root.join(name); if file.is_file() { files.push(file); } }
    let mut fingerprint = String::new();
    for file in files {
        let metadata = std::fs::metadata(&file).ok()?;
        let modified = metadata.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok().map_or(0, |duration| duration.as_nanos());
        fingerprint.push_str(&format!("{}:{}:{};", file.file_name().unwrap_or_default().to_string_lossy(), metadata.len(), modified));
    }
    Some(fingerprint)
}

fn verified_java(path: &std::path::Path, expected_major: u32) -> bool {
    static VERIFIED: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<(PathBuf, u32), Option<String>>>> = std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));
    let canonical = canonical_java_path(path);
    if let Some(root) = canonical.parent().and_then(std::path::Path::parent) {
        if let Ok(release) = std::fs::read_to_string(root.join("release")) {
            if let Some(line) = release.lines().find(|line| line.starts_with("JAVA_VERSION=")) {
                let version = line.trim_start_matches("JAVA_VERSION=").trim().trim_matches('"');
                if !version.is_empty() && parse_java_major(version) != expected_major { return false; }
            }
        }
    }
    let fingerprint = runtime_fingerprint(path);
    let key = (path.to_owned(), expected_major);
    if let Some(current) = &fingerprint { if VERIFIED.lock().is_ok_and(|cache| cache.get(&key).and_then(|known| known.as_deref()) == Some(current.as_str())) { return true; } }
    let Ok(mut child) = crate::core::process::std_command(path).arg("-version").stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn() else { return false; };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if std::time::Instant::now() < deadline => std::thread::sleep(std::time::Duration::from_millis(2)),
            _ => { let _ = child.kill(); let _ = child.wait(); return false; }
        }
    }
    let Ok(output) = child.wait_with_output() else { return false; };
    if !output.status.success() { return false; }
    let text = format!("{} {}", String::from_utf8_lossy(&output.stderr), String::from_utf8_lossy(&output.stdout));
    let version = text.split('"').nth(1).unwrap_or("");
    let valid = !version.is_empty() && parse_java_major(version) == expected_major;
    if valid { if let Some(fingerprint) = fingerprint { if let Ok(mut cache) = VERIFIED.lock() { if cache.len() > 128 { cache.clear(); } cache.insert(key, Some(fingerprint)); } } }
    valid
}

pub fn probe_java_major(path: &std::path::Path) -> Option<u32> {
    static PROBED: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<PathBuf, (String, u32)>>> =
        std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));
    let probe = if cfg!(windows)
        && path
            .file_name()
            .is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case("javaw.exe"))
    {
        path.with_file_name("java.exe")
    } else {
        path.to_path_buf()
    };
    if !probe.is_file() {
        return None;
    }
    let probe = canonical_java_path(&probe);
    if let Some(root) = probe.parent().and_then(std::path::Path::parent) {
        if let Ok(release) = std::fs::read_to_string(root.join("release")) {
            if let Some(line) = release.lines().find(|l| l.starts_with("JAVA_VERSION=")) {
                let ver = line.trim_start_matches("JAVA_VERSION=").trim().trim_matches('"');
                if !ver.is_empty() {
                    return Some(parse_java_major(ver));
                }
            }
        }
    }
    let fingerprint = runtime_fingerprint(&probe);
    if let Some(ref fp) = fingerprint {
        if let Ok(cache) = PROBED.lock() {
            if let Some((saved_fp, saved_major)) = cache.get(&probe) {
                if saved_fp == fp {
                    return Some(*saved_major);
                }
            }
        }
    }
    let mut child = crate::core::process::std_command(&probe)
        .arg("-version")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .ok()?;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if std::time::Instant::now() < deadline => {
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    let output = child.wait_with_output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = format!(
        "{} {}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    let version = text.split('"').nth(1)?;
    if version.is_empty() {
        return None;
    }
    let major = parse_java_major(version);
    if let Some(fp) = fingerprint {
        if let Ok(mut cache) = PROBED.lock() {
            if cache.len() > 64 {
                cache.clear();
            }
            cache.insert(probe, (fp, major));
        }
    }
    Some(major)
}

fn parse_java_major(version_str: &str) -> u32 {
    let cleaned: String = version_str
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let parts: Vec<&str> = cleaned.split('.').collect();

    match parts.as_slice() {
        [major, ..] if *major == "1" && parts.len() >= 2 => {
            parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(8)
        }
        [major, ..] => major.parse().unwrap_or(8),
        _ => 8,
    }
}

fn parse_major_from_version_name(name: &str) -> Option<u32> {
    let first_part: String = name.chars().take_while(|c| c.is_ascii_digit()).collect();
    first_part.parse().ok()
}

async fn retry_get_json<T: serde::de::DeserializeOwned>(
    http: &reqwest::Client,
    url: &str,
) -> AppResult<T> {
    let mut last_err = None;

    for attempt in 1..=MAX_RETRIES {
        match http.get(url).timeout(std::time::Duration::from_secs(30)).send().await {
            Ok(resp) => match resp.error_for_status() {
                Ok(validated) => match validated.json::<T>().await {
                    Ok(val) => return Ok(val),
                    Err(e) => {
                        last_err = Some(e.into());
                    }
                },
                Err(e) => {
                    last_err = Some(e.into());
                }
            },
            Err(e) => {
                last_err = Some(e.into());
            }
        }

        if attempt < MAX_RETRIES {
            let delay = RETRY_BASE_DELAY_MS * 2u64.pow(attempt - 1);
            tokio::time::sleep(tokio::time::Duration::from_millis(delay)).await;
        }
    }

    Err(last_err.unwrap_or_else(|| AppError::Internal("request failed after retries".into())))
}

async fn retry_download_bytes(http: &reqwest::Client, url: &str) -> AppResult<Vec<u8>> {
    let mut last_err = None;

    for attempt in 1..=MAX_RETRIES {
        match http.get(url).timeout(std::time::Duration::from_secs(120)).send().await {
            Ok(resp) => match resp.error_for_status() {
                Ok(validated) => match validated.bytes().await {
                    Ok(bytes) => return Ok(bytes.to_vec()),
                    Err(e) => {
                        last_err = Some(e.into());
                    }
                },
                Err(e) => {
                    last_err = Some(e.into());
                }
            },
            Err(e) => {
                last_err = Some(e.into());
            }
        }

        if attempt < MAX_RETRIES {
            let delay = RETRY_BASE_DELAY_MS * 2u64.pow(attempt - 1);
            tokio::time::sleep(tokio::time::Duration::from_millis(delay)).await;
        }
    }

    Err(last_err.unwrap_or_else(|| AppError::Internal("download failed after retries".into())))
}

#[cfg(test)]
mod runtime_tests {
    use super::*;
    #[test]
    fn runtime_paths_and_major_versions_are_validated() {
        for path in ["bin/java.exe", "lib/amd64/server/jvm.dll"] { assert!(safe_runtime_path(path)); }
        for path in ["../java.exe", "C:/java.exe", "/bin/java", "bin/../java", "bin\\java.exe"] { assert!(!safe_runtime_path(path)); }
        assert_eq!(parse_java_major("1.8.0_452"), 8);
        assert_eq!(parse_java_major("21.0.7"), 21);
    }
    #[tokio::test]
    #[ignore]
    async fn downloads_and_runs_verified_java_8_from_both_providers() {
        let temporary = tempfile::tempdir().unwrap();
        let client = reqwest::Client::builder().user_agent("Luxmc-runtime-verification").build().unwrap();
        let mojang = JavaRuntimeManager::new(client.clone(), temporary.path().join("mojang"));
        let started = std::time::Instant::now();
        mojang.download_runtime(8).await.unwrap();
        assert!(mojang.verify_binary(&mojang.java_bin(8), 8));
        println!("Mojang Java 8 verified in {:.2}s", started.elapsed().as_secs_f64());
        let temurin = JavaRuntimeManager::new(client, temporary.path().join("temurin"));
        let started = std::time::Instant::now();
        if let Err(error) = temurin.download_temurin(8).await {
            let diagnostic = crate::core::process::std_command(temurin.java_bin(8)).arg("-version").output();
            panic!("Temurin preparation failed: {error}; execution: {diagnostic:?}");
        }
        assert!(temurin.verify_binary(&temurin.java_bin(8), 8));
        println!("Temurin Java 8 verified in {:.2}s", started.elapsed().as_secs_f64());
    }
    #[test]
    fn runtime_fingerprint_tracks_binary_and_requires_a_jvm() {
        let temporary = tempfile::tempdir().unwrap();
        let root = temporary.path().join("jre");
        let bin = root.join("bin").join("java.exe");
        std::fs::create_dir_all(bin.parent().unwrap()).unwrap();
        std::fs::create_dir_all(root.join("bin/server")).unwrap();
        std::fs::write(&bin, b"java bytes").unwrap();
        std::fs::write(root.join("bin/server/jvm.dll"), b"jvm bytes").unwrap();
        std::fs::write(root.join("release"), "JAVA_VERSION=\"21.0.7\"\n").unwrap();
        let first = runtime_fingerprint(&bin).expect("fingerprint for a layout with jvm");
        assert_eq!(first, runtime_fingerprint(&bin).unwrap());
        std::fs::write(&bin, b"java bytes changed").unwrap();
        assert_ne!(first, runtime_fingerprint(&bin).unwrap());
        let orphan_root = temporary.path().join("orphan");
        let orphan = orphan_root.join("bin").join("java.exe");
        std::fs::create_dir_all(orphan.parent().unwrap()).unwrap();
        std::fs::write(&orphan, b"java bytes").unwrap();
        assert!(runtime_fingerprint(&orphan).is_none(), "no jvm library means no fingerprint");
    }
    #[tokio::test]
    async fn cached_verification_answers_instantly_without_probing_the_binary() {
        let temporary = tempfile::tempdir().unwrap();
        let manager = JavaRuntimeManager::new(reqwest::Client::new(), temporary.path().to_path_buf());
        let major = 99;
        let bin = manager.java_bin(major);
        std::fs::create_dir_all(bin.parent().unwrap()).unwrap();
        std::fs::create_dir_all(temporary.path().join("java/99/bin/server")).unwrap();
        std::fs::write(&bin, b"definitely not a jvm").unwrap();
        std::fs::write(temporary.path().join("java/99/bin/server/jvm.dll"), b"jvm").unwrap();
        assert!(manager.resolve_installed(major).await.is_none(), "a broken runtime must not pass verification");
        assert!(manager.cache_entry(major).is_none());
        manager.record_verification(major, &bin);
        let resolved = manager.resolve_installed(major).await.expect("cache hit must resolve without probing");
        assert_eq!(resolved, bin);
        manager.forget_verification(major);
        assert!(manager.cache_entry(major).is_none());
    }
    #[test]
    fn two_runtimes_of_the_same_major_keep_separate_verification_entries() {
        let temporary = tempfile::tempdir().unwrap();
        let manager = JavaRuntimeManager::new(reqwest::Client::new(), temporary.path().to_path_buf());
        let mut bins = Vec::new();
        for name in ["first", "second"] {
            let home = temporary.path().join(name);
            let bin = home.join("bin/java.exe");
            std::fs::create_dir_all(bin.parent().unwrap()).unwrap();
            std::fs::create_dir_all(home.join("bin/server")).unwrap();
            std::fs::write(&bin, name.as_bytes()).unwrap();
            std::fs::write(home.join("bin/server/jvm.dll"), b"jvm").unwrap();
            manager.record_verification(21, &bin);
            bins.push(bin);
        }
        for bin in &bins {
            assert!(manager.cached_fingerprint_matches(bin, 21));
            assert!(!manager.cached_fingerprint_matches(bin, 17));
        }
        manager.forget_verification(21);
        for bin in &bins { assert!(!manager.cached_fingerprint_matches(bin, 21)); }
    }
    #[test]
    fn release_file_mismatch_rejects_a_candidate_without_executing_it() {
        let temporary = tempfile::tempdir().unwrap();
        let home = temporary.path().join("jre17");
        let bin = home.join("bin/java");
        std::fs::create_dir_all(bin.parent().unwrap()).unwrap();
        std::fs::create_dir_all(home.join("lib/server")).unwrap();
        std::fs::write(&bin, b"not executable").unwrap();
        std::fs::write(home.join("lib/server/libjvm.so"), b"jvm").unwrap();
        std::fs::write(home.join("release"), "JAVA_VERSION=\"17.0.9\"\n").unwrap();
        assert!(!verified_java(&bin, 21));
        assert!(!verified_java(&bin, 17), "matching release still requires a runnable binary");
    }
    #[cfg(unix)]
    #[test]
    fn symlinked_java_shim_resolves_release_and_fingerprint_without_executing() {
        let temporary = tempfile::tempdir().unwrap();
        let home = temporary.path().join("jvm/java-21-openjdk");
        let bin = home.join("bin/java");
        std::fs::create_dir_all(bin.parent().unwrap()).unwrap();
        std::fs::create_dir_all(home.join("lib/server")).unwrap();
        std::fs::write(&bin, b"not executable").unwrap();
        std::fs::write(home.join("lib/server/libjvm.so"), b"jvm").unwrap();
        std::fs::write(home.join("release"), "JAVA_VERSION=\"21.0.7\"\n").unwrap();
        let shim_dir = temporary.path().join("usr/bin");
        std::fs::create_dir_all(&shim_dir).unwrap();
        let shim = shim_dir.join("java");
        std::os::unix::fs::symlink(&bin, &shim).unwrap();
        assert_eq!(probe_java_major(&shim), Some(21));
        assert_eq!(runtime_fingerprint(&shim), runtime_fingerprint(&bin));
        assert!(runtime_fingerprint(&shim).is_some());
        let manager = JavaRuntimeManager::new(reqwest::Client::new(), temporary.path().to_path_buf());
        assert_eq!(manager.release_version_string(&shim).as_deref(), Some("21.0.7"));
        manager.record_verification(21, &shim);
        assert!(manager.cached_fingerprint_matches(&shim, 21));
    }
    #[tokio::test]
    async fn cached_system_java_is_reused_without_rescanning_the_machine() {
        let temporary = tempfile::tempdir().unwrap();
        let manager = JavaRuntimeManager::new(reqwest::Client::new(), temporary.path().to_path_buf());
        let major = 99;
        let home = temporary.path().join("system-jre");
        let external_bin = home.join("bin").join("java.exe");
        std::fs::create_dir_all(external_bin.parent().unwrap()).unwrap();
        std::fs::create_dir_all(home.join("bin/server")).unwrap();
        std::fs::write(&external_bin, b"system java").unwrap();
        std::fs::write(home.join("bin/server/jvm.dll"), b"jvm").unwrap();
        assert_eq!(manager.release_version_string(&external_bin).as_deref(), None);
        std::fs::write(home.join("release"), "JAVA_VERSION=\"99.0.1\"\n").unwrap();
        assert_eq!(manager.release_version_string(&external_bin).as_deref(), Some("99.0.1"));
        assert!(manager.java_bin(major).parent().is_some());
        let _ = std::fs::create_dir_all(manager.java_bin(major).parent().unwrap());
        assert!(manager.resolve_installed(major).await.is_none(), "nothing installed or cached yet");
        manager.record_verification(major, &external_bin);
        let resolved = manager.resolve_installed(major).await.expect("cached system java must resolve");
        assert_eq!(resolved, external_bin);
        assert_eq!(manager.locate_existing(major), Some(external_bin));
    }
}
