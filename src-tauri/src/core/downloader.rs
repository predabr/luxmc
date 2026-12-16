use serde::Serialize;
use sha1::{Digest, Sha1};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::Emitter;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use tokio::time::Instant;

use crate::core::launcher::lib_path_from_name;
use crate::core::minecraft::{lib_url_from_name, DownloadEntry, Library, VersionDetail};
use crate::error::{AppError, AppResult};

const MAX_RETRIES: u32 = 5;
const RETRY_BASE_DELAY_MS: u64 = 1000;
const DEFAULT_CONCURRENT_DOWNLOADS: usize = 36;
static MAX_CONCURRENT_DOWNLOADS: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(DEFAULT_CONCURRENT_DOWNLOADS);

pub fn set_max_concurrent_downloads(limit: usize) {
    MAX_CONCURRENT_DOWNLOADS.store(limit.clamp(1, 64), std::sync::atomic::Ordering::SeqCst);
}

pub fn max_concurrent_downloads() -> usize {
    MAX_CONCURRENT_DOWNLOADS.load(std::sync::atomic::Ordering::SeqCst)
}
const SPEED_UPDATE_INTERVAL_MS: u64 = 250;

pub struct DownloadManager {
    http: reqwest::Client,
    base_dir: PathBuf,
    app: Option<tauri::AppHandle>,
    semaphore: Arc<Semaphore>,
    progress_clock: Arc<Mutex<Option<Instant>>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadSpeed {
    pub bytes_per_second: u64,
    pub total_downloaded: u64,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgress {
    pub phase: String,
    pub total: u64,
    pub completed: u64,
    pub current_file: String,
    pub bytes_downloaded: u64,
    pub total_bytes: u64,
    pub speed: Option<DownloadSpeed>,
}

impl DownloadManager {
    pub fn new(http: reqwest::Client, base_dir: PathBuf) -> Self {
        Self {
            http,
            base_dir,
            app: None,
            semaphore: Arc::new(Semaphore::new(max_concurrent_downloads())),
            progress_clock: Arc::new(Mutex::new(None)),
        }
    }

    pub fn with_app(mut self, app: tauri::AppHandle) -> Self {
        self.app = Some(app);
        self
    }

    pub fn http(&self) -> &reqwest::Client {
        &self.http
    }

    pub fn libraries_dir(&self) -> PathBuf {
        self.base_dir.join("libraries")
    }

    pub fn assets_dir(&self) -> PathBuf {
        self.base_dir.join("assets")
    }

    pub fn versions_dir(&self) -> PathBuf {
        self.base_dir.join("versions")
    }

    fn emit_progress(mgr: &DownloadManager, progress: &DownloadProgress) {
        if let Ok(mut clock) = mgr.progress_clock.lock() {
            if progress.completed < progress.total && clock.is_some_and(|last| last.elapsed().as_millis() < SPEED_UPDATE_INTERVAL_MS as u128) {
                return;
            }
            *clock = Some(Instant::now());
        }
        if let Some(ref app) = mgr.app {
            let _ = app.emit("download-progress", progress);
        }
    }

    fn emit_log(mgr: &DownloadManager, message: &str) {
        if let Some(ref app) = mgr.app {
            let _ = app.emit("launcher-log", message);
        }
        tracing::info!(target: "download", "{}", message);
    }

    pub fn download_version<'a>(&'a self, detail: &'a VersionDetail) -> futures_util::future::BoxFuture<'a, AppResult<()>> {
        Box::pin(async move {
        Self::emit_log(
            self,
            &format!("Starting download for version {}", detail.id),
        );

        if let Some(ref downloads) = detail.downloads {
            let version_dir = self.versions_dir().join(&detail.id);
            tokio::fs::create_dir_all(&version_dir).await?;

            let client_jar = version_dir.join(format!("{}.jar", detail.id));
            let already = valid_cached_file(&client_jar, downloads.client.size, &downloads.client.sha1).await?;
            Self::emit_progress(
                self,
                &DownloadProgress {
                    phase: "client".into(),
                    total: 1,
                    completed: if already { 1 } else { 0 },
                    current_file: format!("{}.jar", detail.id),
                    bytes_downloaded: 0,
                    total_bytes: downloads.client.size,
                    speed: None,
                },
            );
            if !already {
                Self::emit_log(self, &format!("Downloading client jar: {}", detail.id));
                self.download_client_with_retry(downloads, &detail.id, &version_dir)
                    .await?;
            } else {
                Self::emit_log(self, &format!("Client jar already exists: {}", detail.id));
            }
            Self::emit_progress(
                self,
                &DownloadProgress {
                    phase: "client".into(),
                    total: 1,
                    completed: 1,
                    current_file: format!("{}.jar", detail.id),
                    bytes_downloaded: downloads.client.size,
                    total_bytes: downloads.client.size,
                    speed: None,
                },
            );
        }

        let assets = async {
            if let Some(ref asset_index) = detail.asset_index {
                self.download_assets(asset_index).await?;
            }
            Ok::<_, AppError>(())
        };
        tokio::try_join!(assets, self.download_libraries(&detail.libraries))?;

        let manifest_path = self.versions_dir().join(&detail.id).join(format!("{}.json", detail.id));
        let manifest = serde_json::to_vec(detail)?;
        if tokio::fs::read(&manifest_path).await.ok().as_deref() != Some(manifest.as_slice()) {
            crate::core::mods::pack_download::atomic_write(&manifest_path, &manifest).await?;
        }

        Self::emit_log(self, "Download complete");
        Self::emit_progress(
            self,
            &DownloadProgress {
                phase: "done".into(),
                total: 1,
                completed: 1,
                current_file: String::new(),
                bytes_downloaded: 0,
                total_bytes: 0,
                speed: None,
            },
        );

        Ok(())
        })
    }

    async fn download_client_with_retry(
        &self,
        downloads: &crate::core::minecraft::VersionDownloads,
        version_id: &str,
        version_dir: &PathBuf,
    ) -> AppResult<()> {
        let client_path = version_dir.join(format!("{}.jar", version_id));
        let client_filename = format!("{}.jar", version_id);
        let entry = DownloadEntry {
            url: downloads.client.url.clone(),
            size: downloads.client.size,
            sha1: downloads.client.sha1.clone(),
        };
        download_file_retry(self, &entry, &client_path, &client_filename).await
    }

    async fn download_assets(
        &self,
        asset_index: &crate::core::minecraft::AssetIndex,
    ) -> AppResult<()> {
        let assets_dir = self.assets_dir();
        let indexes_dir = assets_dir.join("indexes");
        tokio::fs::create_dir_all(&indexes_dir).await?;

        let index_path = indexes_dir.join(format!("{}.json", asset_index.id));
        if !index_path.exists() {
            Self::emit_log(
                self,
                &format!("Downloading asset index: {}", asset_index.id),
            );
            Self::emit_progress(
                self,
                &DownloadProgress {
                    phase: "asset_index".into(),
                    total: 1,
                    completed: 0,
                    current_file: format!("{}.json", asset_index.id),
                    bytes_downloaded: 0,
                    total_bytes: asset_index.size,
                    speed: None,
                },
            );

            let entry = DownloadEntry {
                url: asset_index.url.clone(),
                size: asset_index.size,
                sha1: String::new(),
            };
            download_file_retry(self, &entry, &index_path, &format!("{}.json", asset_index.id)).await?;

            Self::emit_progress(
                self,
                &DownloadProgress {
                    phase: "asset_index".into(),
                    total: 1,
                    completed: 1,
                    current_file: format!("{}.json", asset_index.id),
                    bytes_downloaded: asset_index.size,
                    total_bytes: asset_index.size,
                    speed: None,
                },
            );
        } else {
            Self::emit_log(
                self,
                &format!("Asset index already exists: {}", asset_index.id),
            );
        }

        let marker_path = assets_dir.join(format!(".complete_{}", asset_index.id));
        if marker_path.exists() && index_path.exists() {
            Self::emit_log(
                self,
                &format!("Asset index {} already verified and complete", asset_index.id),
            );
            return Ok(());
        }

        let objects_dir = assets_dir.join("objects");
        tokio::fs::create_dir_all(&objects_dir).await?;

        let index_content = tokio::fs::read_to_string(&index_path).await?;
        let index: serde_json::Value = serde_json::from_str(&index_content)?;

        let mut candidates: Vec<(u64, String)> = Vec::new();
        if let Some(objects) = index.get("objects") {
            if let Some(map) = objects.as_object() {
                for (_name, obj) in map {
                    if let Some(hash) = obj.get("hash").and_then(|h| h.as_str()) {
                        let size = obj.get("size").and_then(|s| s.as_u64()).unwrap_or(0);
                        if hash.len() != 40 || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                            return Err(AppError::InvalidInput("Invalid asset SHA1".into()));
                        }
                        candidates.push((size, hash.to_string()));
                    }
                }
            }
        }

        use futures_util::StreamExt;
        const ASSET_CHECK_CONCURRENCY: usize = 64;
        let checks = futures_util::stream::iter(candidates)
            .map(|(size, hash)| {
                let objects_dir = objects_dir.clone();
                async move {
                    let prefix = &hash[..2];
                    let object_dir = objects_dir.join(prefix);
                    let object_path = object_dir.join(&hash);
                    let valid = valid_cached_file(&object_path, size, &hash).await;
                    if valid.as_ref().map_or(true, |valid| !valid) {
                        let _ = tokio::fs::create_dir_all(&object_dir).await;
                    }
                    (size, hash, valid)
                }
            })
            .buffer_unordered(ASSET_CHECK_CONCURRENCY)
            .collect::<Vec<_>>()
            .await;

        let mut to_download: Vec<(String, u64, String)> = Vec::new();
        for (size, hash, valid) in checks {
            match valid {
                Ok(true) => {}
                Ok(false) => {
                    let prefix = &hash[..2];
                    let url =
                        format!("https://resources.download.minecraft.net/{prefix}/{hash}");
                    to_download.push((url, size, hash));
                }
                Err(error) => return Err(error),
            }
        }

        let total = to_download.len() as u64;
        let total_bytes: u64 = to_download.iter().map(|(_, s, _)| s).sum();
        Self::emit_log(
            self,
            &format!("Downloading {} assets ({} bytes)", total, total_bytes),
        );

        let mgr = Arc::new(self.clone_for_parallel());
        let mut completed = 0u64;
        let mut bytes_so_far = 0u64;
        let start_time = Instant::now();
        let mut join_set: JoinSet<(u64, Result<(), String>)> = JoinSet::new();

        if total > 0 {
            Self::emit_progress(
                &mgr,
                &DownloadProgress {
                    phase: "assets".into(),
                    total,
                    completed: 0,
                    current_file: "Iniciando download dos assets...".into(),
                    bytes_downloaded: 0,
                    total_bytes,
                    speed: None,
                },
            );
        }

        for (url, size, hash) in to_download {
            let permit = mgr.semaphore.clone().acquire_owned().await
                .map_err(|e| AppError::Internal(format!("semaphore closed: {e}")))?;
            let entry = DownloadEntry {
                url: url.clone(),
                size,
                sha1: hash.clone(),
            };
            let path = objects_dir.join(&hash[..2]).join(&hash);
            let mgr_clone = mgr.clone();
            let label = hash.clone();

            join_set.spawn(async move {
                let result = download_file_retry(&mgr_clone, &entry, &path, &label).await;
                drop(permit);
                match result {
                    Ok(()) => (size, Ok(())),
                    Err(e) => (0, Err(e.to_string())),
                }
            });

            while join_set.len() >= max_concurrent_downloads() {
                if let Some(result) = join_set.join_next().await {
                    match result {
                        Ok((dl_bytes, Ok(()))) => {
                            completed += 1;
                            bytes_so_far += dl_bytes;
                            let elapsed = start_time.elapsed().as_millis() as u64;
                            let bps = if elapsed > 0 {
                                bytes_so_far * 1000 / elapsed
                            } else {
                                0
                            };
                            Self::emit_progress(
                                &mgr,
                                &DownloadProgress {
                                    phase: "assets".into(),
                                    total,
                                    completed,
                                    current_file: format!("asset {:04}/{}", completed, total),
                                    bytes_downloaded: bytes_so_far,
                                    total_bytes,
                                    speed: Some(DownloadSpeed {
                                        bytes_per_second: bps,
                                        total_downloaded: bytes_so_far,
                                        elapsed_ms: elapsed,
                                    }),
                                },
                            );
                        }
                        Ok((_, Err(e))) => {
                            join_set.abort_all();
                            return Err(AppError::Internal(format!("asset download failed: {}", e)));
                        }
                        Err(e) => {
                            join_set.abort_all();
                            return Err(AppError::Internal(format!("asset task failed: {}", e)));
                        }
                    }
                }
            }
        }

        while let Some(result) = join_set.join_next().await {
            match result {
                Ok((dl_bytes, Ok(()))) => {
                    completed += 1;
                    bytes_so_far += dl_bytes;
                    let elapsed = start_time.elapsed().as_millis() as u64;
                    let bps = if elapsed > 0 {
                        bytes_so_far * 1000 / elapsed
                    } else {
                        0
                    };
                    Self::emit_progress(
                        &mgr,
                        &DownloadProgress {
                            phase: "assets".into(),
                            total,
                            completed,
                            current_file: format!("asset {:04}/{}", completed, total),
                            bytes_downloaded: bytes_so_far,
                            total_bytes,
                            speed: Some(DownloadSpeed {
                                bytes_per_second: bps,
                                total_downloaded: bytes_so_far,
                                elapsed_ms: elapsed,
                            }),
                        },
                    );
                }
                Ok((_, Err(e))) => {
                    join_set.abort_all();
                    return Err(AppError::Internal(format!("asset download failed: {}", e)));
                }
                Err(e) => {
                    join_set.abort_all();
                    return Err(AppError::Internal(format!("asset task failed: {}", e)));
                }
            }
        }

        Self::emit_progress(
            &mgr,
            &DownloadProgress {
                phase: "assets".into(),
                total,
                completed: total,
                current_file: String::new(),
                bytes_downloaded: total_bytes,
                total_bytes,
                speed: None,
            },
        );
        let _ = tokio::fs::write(&marker_path, b"1").await;
        Ok(())
    }

    async fn download_libraries(&self, libraries: &[Library]) -> AppResult<()> {
        let lib_dir = self.libraries_dir();
        tokio::fs::create_dir_all(&lib_dir).await?;

        let os_name = crate::core::launcher::platform_mojang_name(crate::core::launcher::current_platform());
        use futures_util::StreamExt;
        const LIBRARY_CHECK_CONCURRENCY: usize = 24;
        let allowed: Vec<Library> = libraries.iter().filter(|lib| crate::core::launcher::is_library_allowed(lib)).cloned().collect();
        let per_library = futures_util::stream::iter(allowed.into_iter().map(|lib| {
            let lib_dir = lib_dir.clone();
            async move {
                let mut queue: Vec<(String, PathBuf, String, String, u64)> = Vec::new();
                let path = lib_path_from_name(&lib_dir, &lib.name);

                if let Some(ref downloads) = lib.downloads {
                    if let Some(ref artifact) = downloads.artifact {
                        if !valid_cached_file(&path, artifact.size, &artifact.sha1).await? {
                            if let Some(parent) = path.parent() {
                                tokio::fs::create_dir_all(parent).await?;
                            }
                            queue.push((
                                artifact.url.clone(),
                                path.clone(),
                                artifact.sha1.clone(),
                                lib.name.clone(),
                                artifact.size,
                            ));
                        }
                    }

                    if let Some(ref classifiers) = downloads.classifiers {
                        for (classifier_key, entry) in classifiers {
                            let matches_os = match os_name {
                                "windows" => classifier_key.starts_with("natives-windows"),
                                "linux" => classifier_key.starts_with("natives-linux"),
                                "osx" => classifier_key.starts_with("natives-osx") || classifier_key.starts_with("natives-macos"),
                                _ => false,
                            };
                            if matches_os && crate::core::launcher::is_native_classifier_allowed(classifier_key) {
                                let native_lib_name = format!("{}:{}", lib.name, classifier_key);
                                let native_path = lib_path_from_name(&lib_dir, &native_lib_name);
                                if !valid_cached_file(&native_path, entry.size, &entry.sha1).await? {
                                    if let Some(parent) = native_path.parent() {
                                        tokio::fs::create_dir_all(parent).await?;
                                    }
                                    queue.push((
                                        entry.url.clone(),
                                        native_path,
                                        entry.sha1.clone(),
                                        native_lib_name,
                                        entry.size,
                                    ));
                                }
                            }
                        }
                    }
                } else {
                    let mut handled_natives = false;
                    if let Some(ref natives_map) = lib.natives {
                        if let Some(native_key) = natives_map.get(os_name) {
                            let arch = if cfg!(target_arch = "x86") { "32" } else { "64" };
                            let native_key = native_key.replace("${arch}", arch);
                            let native_lib_name = format!("{}:{}", lib.name, native_key);
                            let native_path = lib_path_from_name(&lib_dir, &native_lib_name);
                            if !native_path.exists() {
                                let url = lib_url_from_name(&native_lib_name, lib.url.as_deref());
                                if !url.is_empty() {
                                    if let Some(parent) = native_path.parent() {
                                        tokio::fs::create_dir_all(parent).await?;
                                    }
                                    queue.push((url, native_path, String::new(), native_lib_name, 0));
                                }
                            }
                            handled_natives = true;
                        }
                    }

                    if !handled_natives && !path.exists() {
                        let url = lib_url_from_name(&lib.name, lib.url.as_deref());
                        if !url.is_empty() {
                            if let Some(parent) = path.parent() {
                                tokio::fs::create_dir_all(parent).await?;
                            }
                            queue.push((url, path, String::new(), lib.name.clone(), 0));
                        }
                    }
                }
                Ok::<_, AppError>(queue)
            }
        }))
        .buffer_unordered(LIBRARY_CHECK_CONCURRENCY)
        .collect::<Vec<_>>()
        .await;

        let mut to_download: Vec<(String, PathBuf, String, String, u64)> = Vec::new();
        for result in per_library {
            to_download.extend(result?);
        }

        let total = to_download.len() as u64;
        let total_bytes: u64 = to_download.iter().map(|(_, _, _, _, s)| *s).sum();
        Self::emit_log(self, &format!("Downloading {} libraries ({} bytes)", total, total_bytes));

        let mgr = Arc::new(self.clone_for_parallel());
        let mut completed = 0u64;
        let mut bytes_so_far = 0u64;
        let start_time = Instant::now();
        let mut join_set: JoinSet<(String, u64, Result<(), String>)> = JoinSet::new();

        if total > 0 {
            Self::emit_progress(
                &mgr,
                &DownloadProgress {
                    phase: "libraries".into(),
                    total,
                    completed: 0,
                    current_file: "Verificando bibliotecas...".into(),
                    bytes_downloaded: 0,
                    total_bytes,
                    speed: None,
                },
            );
        }

        for (url, path, sha1, name, size) in to_download {
            let permit = mgr.semaphore.clone().acquire_owned().await
                .map_err(|e| AppError::Internal(format!("semaphore closed: {e}")))?;
            let entry = DownloadEntry {
                url: url.clone(),
                size,
                sha1: sha1.clone(),
            };
            let path = path.clone();
            let mgr_clone = mgr.clone();
            let label = name.clone();

            join_set.spawn(async move {
                let result = download_file_retry(&mgr_clone, &entry, &path, &label).await;
                drop(permit);
                match result {
                    Ok(()) => (label, size, Ok(())),
                    Err(e) => (label, 0, Err(e.to_string())),
                }
            });

            while join_set.len() >= max_concurrent_downloads() {
                if let Some(result) = join_set.join_next().await {
                    match result {
                        Ok((lib_name, dl_bytes, Ok(()))) => {
                            completed += 1;
                            bytes_so_far += dl_bytes;
                            let elapsed = start_time.elapsed().as_millis() as u64;
                            let bps = if elapsed > 0 {
                                bytes_so_far * 1000 / elapsed
                            } else {
                                0
                            };
                            Self::emit_progress(
                                &mgr,
                                &DownloadProgress {
                                    phase: "libraries".into(),
                                    total,
                                    completed,
                                    current_file: lib_name,
                                    bytes_downloaded: bytes_so_far,
                                    total_bytes,
                                    speed: Some(DownloadSpeed {
                                        bytes_per_second: bps,
                                        total_downloaded: bytes_so_far,
                                        elapsed_ms: elapsed,
                                    }),
                                },
                            );
                        }
                        Ok((_, _, Err(e))) => {
                            join_set.abort_all();
                            return Err(AppError::Internal(format!(
                                "library download failed: {}",
                                e
                            )));
                        }
                        Err(e) => {
                            join_set.abort_all();
                            return Err(AppError::Internal(format!("library task failed: {}", e)));
                        }
                    }
                }
            }
        }

        while let Some(result) = join_set.join_next().await {
            match result {
                Ok((lib_name, dl_bytes, Ok(()))) => {
                    completed += 1;
                    bytes_so_far += dl_bytes;
                    let elapsed = start_time.elapsed().as_millis() as u64;
                    let bps = if elapsed > 0 {
                        bytes_so_far * 1000 / elapsed
                    } else {
                        0
                    };
                    Self::emit_progress(
                        &mgr,
                        &DownloadProgress {
                            phase: "libraries".into(),
                            total,
                            completed,
                            current_file: lib_name,
                            bytes_downloaded: bytes_so_far,
                            total_bytes,
                            speed: Some(DownloadSpeed {
                                bytes_per_second: bps,
                                total_downloaded: bytes_so_far,
                                elapsed_ms: elapsed,
                            }),
                        },
                    );
                }
                Ok((_, _, Err(e))) => {
                    join_set.abort_all();
                    return Err(AppError::Internal(format!(
                        "library download failed: {}",
                        e
                    )));
                }
                Err(e) => {
                    join_set.abort_all();
                    return Err(AppError::Internal(format!("library task failed: {}", e)));
                }
            }
        }

        Self::emit_progress(
            &mgr,
            &DownloadProgress {
                phase: "libraries".into(),
                total,
                completed: total,
                current_file: String::new(),
                bytes_downloaded: total_bytes,
                total_bytes,
                speed: None,
            },
        );

        Ok(())
    }

    fn clone_for_parallel(&self) -> Self {
        Self {
            http: self.http.clone(),
            base_dir: self.base_dir.clone(),
            app: self.app.clone(),
            semaphore: self.semaphore.clone(),
            progress_clock: self.progress_clock.clone(),
        }
    }

    pub(crate) async fn natives_ready(&self, detail: &VersionDetail) -> AppResult<bool> {
        let libraries = self.libraries_dir();
        let os = crate::core::launcher::platform_mojang_name(crate::core::launcher::current_platform());
        for library in &detail.libraries {
            if !crate::core::launcher::is_library_allowed(library) { continue; }
            if let Some(downloads) = &library.downloads {
                if let Some(artifact) = &downloads.artifact {
                    if library.name.contains(&format!("natives-{os}")) && !valid_cached_file(&lib_path_from_name(&libraries, &library.name), artifact.size, &artifact.sha1).await? { return Ok(false); }
                }
                if let Some(classifiers) = &downloads.classifiers {
                    for (classifier, artifact) in classifiers {
                        let matches_os = classifier.starts_with(&format!("natives-{os}")) || os == "osx" && classifier.starts_with("natives-macos");
                        if matches_os && crate::core::launcher::is_native_classifier_allowed(classifier) && !valid_cached_file(&lib_path_from_name(&libraries, &format!("{}:{classifier}", library.name)), artifact.size, &artifact.sha1).await? { return Ok(false); }
                    }
                }
            } else if let Some(classifier) = library.natives.as_ref().and_then(|natives| natives.get(os)) {
                let classifier = classifier.replace("${arch}", if cfg!(target_arch = "x86") { "32" } else { "64" });
                if !valid_cached_file(&lib_path_from_name(&libraries, &format!("{}:{classifier}", library.name)), 0, "").await? { return Ok(false); }
            }
        }
        Ok(true)
    }

    pub fn fast_validate_version(&self, detail: &VersionDetail) -> bool {
        if let Some(ref downloads) = detail.downloads {
            let client_path = self
                .versions_dir()
                .join(&detail.id)
                .join(format!("{}.jar", detail.id));
            let Ok(meta) = std::fs::metadata(&client_path) else {
                return false;
            };
            if meta.len() != downloads.client.size {
                return false;
            }
        }

        let lib_dir = self.libraries_dir();
        let os_name = crate::core::launcher::platform_mojang_name(crate::core::launcher::current_platform());
        for lib in &detail.libraries {
            if !crate::core::launcher::is_library_allowed(lib) {
                continue;
            }
            if let Some(ref downloads) = lib.downloads {
                if downloads.artifact.is_some() && !lib_path_from_name(&lib_dir, &lib.name).exists() {
                    return false;
                }
                if let Some(ref classifiers) = downloads.classifiers {
                    for (classifier_key, _) in classifiers {
                        let matches_os = match os_name {
                            "windows" => classifier_key.starts_with("natives-windows"),
                            "linux" => classifier_key.starts_with("natives-linux"),
                            "osx" => classifier_key.starts_with("natives-osx") || classifier_key.starts_with("natives-macos"),
                            _ => false,
                        };
                        if matches_os && crate::core::launcher::is_native_classifier_allowed(classifier_key) {
                            let native_lib_name = format!("{}:{}", lib.name, classifier_key);
                            if !lib_path_from_name(&lib_dir, &native_lib_name).exists() {
                                return false;
                            }
                        }
                    }
                }
            } else if let Some(ref natives_map) = lib.natives {
                if let Some(native_key) = natives_map.get(os_name) {
                    let arch = if cfg!(target_arch = "x86") { "32" } else { "64" };
                    let native_key = native_key.replace("${arch}", arch);
                    let native_lib_name = format!("{}:{}", lib.name, native_key);
                    if !lib_path_from_name(&lib_dir, &native_lib_name).exists() {
                        return false;
                    }
                }
            } else if !lib_path_from_name(&lib_dir, &lib.name).exists() {
                return false;
            }
        }
        true
    }

    pub async fn fast_validate_assets(&self, detail: &VersionDetail) -> bool {
        let assets_dir = self.assets_dir();
        let detail = detail.clone();
        tokio::task::spawn_blocking(move || Self::fast_validate_assets_at(&assets_dir, &detail))
            .await
            .unwrap_or(false)
    }

    fn fast_validate_assets_at(assets_dir: &std::path::Path, detail: &VersionDetail) -> bool {
        let Some(asset_index) = detail.asset_index.as_ref() else {
            return true;
        };
        let index_path = assets_dir.join("indexes").join(format!("{}.json", asset_index.id));
        let Ok(bytes) = std::fs::read(index_path) else {
            return false;
        };
        let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
            return false;
        };
        let Some(objects) = value.get("objects").and_then(serde_json::Value::as_object) else {
            return false;
        };
        objects.values().all(|object| {
            let Some(hash) = object.get("hash").and_then(serde_json::Value::as_str) else {
                return false;
            };
            if hash.len() < 2 || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                return false;
            }
            let path = assets_dir.join("objects").join(&hash[..2]).join(hash);
            let Some(size) = object.get("size").and_then(serde_json::Value::as_u64) else {
                return path.is_file();
            };
            std::fs::metadata(path).is_ok_and(|metadata| metadata.is_file() && metadata.len() == size)
        })
    }

    pub async fn validate_version(&self, detail: &VersionDetail) -> AppResult<()> {
        if let Some(ref downloads) = detail.downloads {
            let client_path = self
                .versions_dir()
                .join(&detail.id)
                .join(format!("{}.jar", detail.id));
            if !client_path.exists() {
                return Err(AppError::NotFound(format!(
                    "client jar for {} not downloaded",
                    detail.id
                )));
            }
            if !valid_cached_file(&client_path, downloads.client.size, &downloads.client.sha1).await? {
                return Err(AppError::Internal(format!("client jar integrity mismatch for {}", detail.id)));
            }
        }

        let lib_dir = self.libraries_dir();
        let os_name = crate::core::launcher::platform_mojang_name(crate::core::launcher::current_platform());
        for lib in &detail.libraries {
            if !crate::core::launcher::is_library_allowed(lib) {
                continue;
            }

            if let Some(ref downloads) = lib.downloads {
                if downloads.artifact.is_some() {
                    let path = lib_path_from_name(&lib_dir, &lib.name);
                    if !path.exists() {
                        return Err(AppError::NotFound(format!(
                            "library {} not downloaded",
                            lib.name
                        )));
                    }
                }

                if let Some(ref classifiers) = downloads.classifiers {
                    for (classifier_key, _) in classifiers {
                        let matches_os = match os_name {
                            "windows" => classifier_key.starts_with("natives-windows"),
                            "linux" => classifier_key.starts_with("natives-linux"),
                            "osx" => classifier_key.starts_with("natives-osx") || classifier_key.starts_with("natives-macos"),
                            _ => false,
                        };
                        if matches_os && crate::core::launcher::is_native_classifier_allowed(classifier_key) {
                            let native_lib_name = format!("{}:{}", lib.name, classifier_key);
                            let native_path = lib_path_from_name(&lib_dir, &native_lib_name);
                            if !native_path.exists() {
                                return Err(AppError::NotFound(format!(
                                    "native library {} not downloaded",
                                    native_lib_name
                                )));
                            }
                        }
                    }
                }
            } else if let Some(ref natives_map) = lib.natives {
                if let Some(native_key) = natives_map.get(os_name) {
                    let arch = if cfg!(target_arch = "x86") { "32" } else { "64" };
                    let native_key = native_key.replace("${arch}", arch);
                    let native_lib_name = format!("{}:{}", lib.name, native_key);
                    let native_path = lib_path_from_name(&lib_dir, &native_lib_name);
                    if !native_path.exists() {
                        return Err(AppError::NotFound(format!(
                            "native library {} not downloaded",
                            native_lib_name
                        )));
                    }
                }
            } else {
                let path = lib_path_from_name(&lib_dir, &lib.name);
                if !path.exists() {
                    return Err(AppError::NotFound(format!(
                        "library {} not downloaded",
                        lib.name
                    )));
                }
            }
        }

        if let Some(ref asset_index) = detail.asset_index {
            let index_path = self
                .assets_dir()
                .join("indexes")
                .join(format!("{}.json", asset_index.id));
            if !index_path.exists() {
                return Err(AppError::NotFound(format!(
                    "asset index {} not downloaded",
                    asset_index.id
                )));
            }
        }

        Ok(())
    }
}

fn mirror_candidates(url: &str) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(rest) = url.strip_prefix("https://libraries.minecraft.net/") {
        out.push(format!("https://bmclapi2.bangbang93.com/libraries/{rest}"));
    }
    if let Some(rest) = url.strip_prefix("https://resources.download.minecraft.net/") {
        out.push(format!("https://bmclapi2.bangbang93.com/assets/{rest}"));
    }
    if let Some(rest) = url.strip_prefix("https://piston-meta.mojang.com/") {
        out.push(format!("https://bmclapi2.bangbang93.com/{rest}"));
    }
    if let Some(rest) = url.strip_prefix("https://piston-data.mojang.com/") {
        out.push(format!("https://bmclapi2.bangbang93.com/{rest}"));
    }
    out
}

fn partial_path(path: &PathBuf, url: &str) -> PathBuf {
    let digest = xxhash_rust::xxh3::xxh3_64(url.as_bytes());
    let mut name = path.as_os_str().to_os_string();
    name.push(format!(".{:016x}.part", digest));
    PathBuf::from(name)
}

async fn download_file_retry(
    mgr: &DownloadManager,
    entry: &DownloadEntry,
    path: &PathBuf,
    label: &str,
) -> AppResult<()> {
    static LOCKS: std::sync::LazyLock<Mutex<std::collections::HashMap<PathBuf, std::sync::Weak<tokio::sync::Mutex<()>>>>> = std::sync::LazyLock::new(|| Mutex::new(std::collections::HashMap::new()));
    let lock = {
        let mut locks = LOCKS.lock().map_err(|_| AppError::Internal("Download lock unavailable".into()))?;
        locks.retain(|_, lock| lock.strong_count() > 0);
        let entry = locks.entry(path.clone()).or_default();
        match entry.upgrade() {
            Some(lock) => lock,
            None => {
                let lock = Arc::new(tokio::sync::Mutex::new(()));
                *entry = Arc::downgrade(&lock);
                lock
            }
        }
    };
    let _guard = lock.lock().await;
    if valid_cached_file(path, entry.size, &entry.sha1).await? { return Ok(()); }
    let mut last_err = None;

    let temporary = partial_path(path, &entry.url);
    for attempt in 1..=MAX_RETRIES {
        match download_file_once(mgr, entry, &temporary, label).await {
            Ok(()) => {
                if temporary.exists() { tokio::fs::rename(&temporary, path).await?; }
                if attempt > 1 {
                    DownloadManager::emit_log(
                        mgr,
                        &format!("Download succeeded on attempt {} for {}", attempt, label),
                    );
                }
                return Ok(());
            }
            Err(e) => {
                DownloadManager::emit_log(
                    mgr,
                    &format!(
                        "Download attempt {}/{} failed for {}: {}",
                        attempt, MAX_RETRIES, label, e
                    ),
                );
                let not_found = matches!(&e, AppError::Http(re) if re.status() == Some(reqwest::StatusCode::NOT_FOUND));
                last_err = Some(e);
                if not_found {
                    let _ = tokio::fs::remove_file(&temporary).await;
                    break;
                }

                if attempt < MAX_RETRIES {
                    let delay = RETRY_BASE_DELAY_MS * 2u64.pow(attempt - 1);
                    DownloadManager::emit_log(mgr, &format!("Retrying in {} ms...", delay));
                    tokio::time::sleep(tokio::time::Duration::from_millis(delay)).await;
                }
            }
        }
    }

    Err(last_err.unwrap_or_else(|| AppError::Internal(format!("download failed for {}", label))))
}

async fn download_file_once(
    mgr: &DownloadManager,
    entry: &DownloadEntry,
    path: &PathBuf,
    label: &str,
) -> AppResult<()> {
    let existing = tokio::fs::metadata(path).await.map(|m| m.len()).unwrap_or(0);
    let resume_from = if existing > 0 && entry.size > 0 && existing < entry.size { existing } else { 0 };
    if resume_from > 0 {
        DownloadManager::emit_log(mgr, &format!("Resuming {} from {} bytes", label, resume_from));
    }

    let send = |url: &str| {
        let builder = mgr.http.get(url);
        if resume_from > 0 {
            builder.header(reqwest::header::RANGE, format!("bytes={}-", resume_from))
        } else {
            builder
        }
    };

    let mut resp = send(&entry.url).send().await;

    // Mojang CDN pode falhar por DNS/limite/5xx: tenta espelhos oficiais-espelho antes de desistir.
    let degraded = match &resp {
        Ok(r) => {
            r.status() == reqwest::StatusCode::NOT_FOUND
                || r.status() == reqwest::StatusCode::TOO_MANY_REQUESTS
                || r.status().is_server_error()
        }
        Err(_) => true,
    };
    if degraded {
        for mirror_url in mirror_candidates(&entry.url) {
            DownloadManager::emit_log(mgr, &format!("Tentando espelho para {}: {}", label, mirror_url));
            if let Ok(m_resp) = send(&mirror_url).send().await {
                if m_resp.status().is_success() || m_resp.status() == reqwest::StatusCode::PARTIAL_CONTENT {
                    resp = Ok(m_resp);
                    break;
                }
            }
        }
    }

    let resp = match resp {
        Ok(r) => {
            if r.status() == reqwest::StatusCode::RANGE_NOT_SATISFIABLE {
                let _ = tokio::fs::remove_file(path).await;
                return Err(AppError::Internal(format!("partial download of {} is unusable, restarting", label)));
            }
            match r.error_for_status() {
                Ok(val) => val,
                Err(e) => {
                    if (label.contains("twitch") || entry.url.contains("tv/twitch")) && e.status() == Some(reqwest::StatusCode::NOT_FOUND) {
                        DownloadManager::emit_log(mgr, &format!("Ignored missing legacy optional library: {}", label));
                        return Ok(());
                    }
                    return Err(e.into());
                }
            }
        }
        Err(e) => return Err(e.into()),
    };

    let resumed = resume_from > 0 && resp.status() == reqwest::StatusCode::PARTIAL_CONTENT;
    let append_offset = if resumed { resume_from } else { 0 };
    let total_size = if resumed {
        resume_from + resp.content_length().unwrap_or(entry.size.saturating_sub(resume_from))
    } else {
        resp.content_length().unwrap_or(entry.size)
    };

    let mut stream = resp.bytes_stream();
    let mut file = if resumed {
        tokio::fs::OpenOptions::new().append(true).open(path).await.map_err(|e| {
            AppError::Internal(format!("failed to append file {}: {}", path.display(), e))
        })?
    } else {
        tokio::fs::File::create(path).await.map_err(|e| {
            AppError::Internal(format!("failed to create file {}: {}", path.display(), e))
        })?
    };
    let mut bytes_downloaded = append_offset;
    let mut session_bytes = 0u64;
    let start = Instant::now();
    let mut last_report = Instant::now();

    use futures_util::StreamExt;
    use tokio::io::AsyncWriteExt;

    while let Some(chunk) = stream.next().await {
        let chunk =
            chunk.map_err(|e| AppError::Internal(format!("stream error for {}: {}", label, e)))?;
        bytes_downloaded += chunk.len() as u64;
        session_bytes += chunk.len() as u64;
        file.write_all(&chunk).await.map_err(|e| {
            AppError::Internal(format!("write error for {}: {}", label, e))
        })?;

        if last_report.elapsed().as_millis() >= SPEED_UPDATE_INTERVAL_MS as u128 {
            let elapsed = start.elapsed().as_millis() as u64;
            let bps = if elapsed > 0 {
                session_bytes * 1000 / elapsed
            } else {
                0
            };
            DownloadManager::emit_progress(
                mgr,
                &DownloadProgress {
                    phase: "downloading".into(),
                    total: 1,
                    completed: 0,
                    current_file: label.to_string(),
                    bytes_downloaded,
                    total_bytes: total_size,
                    speed: Some(DownloadSpeed {
                        bytes_per_second: bps,
                        total_downloaded: bytes_downloaded,
                        elapsed_ms: elapsed,
                    }),
                },
            );
            last_report = Instant::now();
        }
    }

    file.flush().await.map_err(|e| {
        AppError::Internal(format!("flush error for {}: {}", label, e))
    })?;
    drop(file);

    if bytes_downloaded == 0 || (entry.size > 0 && bytes_downloaded != entry.size) {
        let _ = tokio::fs::remove_file(path).await;
        return Err(AppError::Internal(format!("invalid download size for {label}: {bytes_downloaded}, expected {}", entry.size)));
    }
    if !entry.sha1.is_empty() {
        let file = tokio::fs::File::open(path).await?;
        let mut reader = tokio::io::BufReader::with_capacity(64 * 1024, file);
        let mut hasher = Sha1::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            use tokio::io::AsyncReadExt;
            let n = reader.read(&mut buf).await?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        let computed = format!("{:x}", hasher.finalize());
        if computed != entry.sha1 {
            tokio::fs::remove_file(path).await?;
            return Err(AppError::Internal(format!(
                "sha1 mismatch for {}: expected {}, got {}",
                entry.url, entry.sha1, computed
            )));
        }
    }

    let elapsed = start.elapsed().as_millis() as u64;
    let bps = if elapsed > 0 {
        session_bytes * 1000 / elapsed
    } else {
        0
    };
    DownloadManager::emit_progress(
        mgr,
        &DownloadProgress {
            phase: "downloading".into(),
            total: 1,
            completed: 1,
            current_file: label.to_string(),
            bytes_downloaded,
            total_bytes: total_size,
            speed: Some(DownloadSpeed {
                bytes_per_second: bps,
                total_downloaded: bytes_downloaded,
                elapsed_ms: elapsed,
            }),
        },
    );

    Ok(())
}

async fn valid_cached_file(path: &std::path::Path, size: u64, sha1: &str) -> AppResult<bool> {
    use tokio::io::AsyncReadExt;
    let metadata = match tokio::fs::metadata(path).await {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error.into()),
    };
    let length = metadata.len();
    if length == 0 || (size > 0 && length != size) { return Ok(false); }
    if sha1.is_empty() { return Ok(true); }
    let modified = metadata.modified().ok().and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok()).map(|time| time.as_nanos()).unwrap_or(0);
    let stamp = format!("{length}:{modified}:{}", sha1.to_ascii_lowercase());
    let receipt = path.with_file_name(format!("{}.luxmc-verified", path.file_name().unwrap_or_default().to_string_lossy()));
    if modified > 0 && tokio::fs::read_to_string(&receipt).await.ok().as_deref() == Some(&stamp) { return Ok(true); }
    let mut file = tokio::fs::File::open(path).await?;
    let mut digest = Sha1::new();
    let mut buffer = [0u8; 65536];
    loop {
        let read = file.read(&mut buffer).await?;
        if read == 0 { break; }
        digest.update(&buffer[..read]);
    }
    let valid = format!("{:x}", digest.finalize()).eq_ignore_ascii_case(sha1);
    if valid && modified > 0 {
        let temporary = receipt.with_extension(format!("verified-{}", uuid::Uuid::new_v4()));
        if tokio::fs::write(&temporary, &stamp).await.is_ok() { let _ = tokio::fs::rename(&temporary, &receipt).await; }
        let _ = tokio::fs::remove_file(temporary).await;
    }
    Ok(valid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[tokio::test]
    async fn fast_launch_rejects_a_client_with_the_right_length_and_wrong_hash() {
        let root = tempfile::tempdir().unwrap();
        let manager = DownloadManager::new(reqwest::Client::new(), root.path().to_owned());
        let detail: VersionDetail = serde_json::from_value(serde_json::json!({
            "id":"fixture", "type":"release", "libraries":[],
            "downloads":{"client":{"url":"https://example.com/client.jar","size":4,"sha1":format!("{:x}", Sha1::digest(b"good"))}}
        })).unwrap();
        let directory = root.path().join("versions/fixture");
        tokio::fs::create_dir_all(&directory).await.unwrap();
        let file = directory.join("fixture.jar");
        tokio::fs::write(&file, b"evil").await.unwrap();
        assert!(manager.validate_version(&detail).await.is_err());
        tokio::fs::write(&file, b"good").await.unwrap();
        assert!(manager.validate_version(&detail).await.is_ok());
    }

    #[tokio::test]
    async fn repair_preserves_the_manifest_for_readiness_and_offline_launches() {
        let root = tempfile::tempdir().unwrap();
        let manager = DownloadManager::new(reqwest::Client::new(), root.path().to_owned());
        let detail: VersionDetail = serde_json::from_value(serde_json::json!({
            "id":"fixture", "type":"release", "libraries":[],
            "downloads":{"client":{"url":"https://example.invalid/client.jar","size":4,"sha1":format!("{:x}", Sha1::digest(b"good"))}}
        })).unwrap();
        let directory = manager.versions_dir().join("fixture");
        tokio::fs::create_dir_all(&directory).await.unwrap();
        tokio::fs::write(directory.join("fixture.jar"), b"good").await.unwrap();
        manager.download_version(&detail).await.unwrap();
        let manifest = directory.join("fixture.json");
        let saved: VersionDetail = serde_json::from_slice(&tokio::fs::read(&manifest).await.unwrap()).unwrap();
        assert_eq!(saved.id, detail.id);
        manager.validate_version(&saved).await.unwrap();
        assert!(manager.natives_ready(&saved).await.unwrap());
        let modified = tokio::fs::metadata(&manifest).await.unwrap().modified().unwrap();
        manager.download_version(&detail).await.unwrap();
        assert_eq!(tokio::fs::metadata(&manifest).await.unwrap().modified().unwrap(), modified);
    }

    #[tokio::test]
    async fn downloaded_natives_are_ready_before_extraction_and_missing_archives_are_not() {
        let root = tempfile::tempdir().unwrap();
        let manager = DownloadManager::new(reqwest::Client::new(), root.path().to_owned());
        let os = crate::core::launcher::platform_mojang_name(crate::core::launcher::current_platform());
        let classifier = format!("natives-{os}");
        let library_name = "example:natives:1.0";
        let detail: VersionDetail = serde_json::from_value(serde_json::json!({
            "id":"fixture", "type":"release", "libraries":[{"name":library_name,"downloads":{"classifiers":{(classifier.clone()):{"url":"https://example.com/natives.jar","size":4,"sha1":format!("{:x}", Sha1::digest(b"good"))}}}}]
        })).unwrap();
        assert!(!manager.natives_ready(&detail).await.unwrap());
        let file = lib_path_from_name(&manager.libraries_dir(), &format!("{library_name}:{classifier}"));
        tokio::fs::create_dir_all(file.parent().unwrap()).await.unwrap();
        tokio::fs::write(&file, b"good").await.unwrap();
        assert!(manager.natives_ready(&detail).await.unwrap());
        assert!(!manager.versions_dir().join("fixture/natives").exists());
        tokio::fs::write(&file, b"").await.unwrap();
        assert!(!manager.natives_ready(&detail).await.unwrap());
        let detail: VersionDetail = serde_json::from_value(serde_json::json!({"id":"fixture","type":"release","libraries":[]})).unwrap();
        assert!(manager.natives_ready(&detail).await.unwrap());
    }

    #[tokio::test]
    async fn concurrent_requests_for_the_same_destination_share_one_verified_download() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut connection, _) = listener.accept().await.unwrap();
            let mut request = [0; 2048];
            let _ = connection.read(&mut request).await.unwrap();
            tokio::time::sleep(std::time::Duration::from_millis(40)).await;
            connection.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\ngood").await.unwrap();
        });
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("library.jar");
        let manager = DownloadManager::new(reqwest::Client::new(), root.path().to_owned());
        let entry = DownloadEntry { url: format!("http://{address}/library.jar"), size: 4, sha1: format!("{:x}", Sha1::digest(b"good")) };
        let (first, second) = tokio::join!(download_file_retry(&manager, &entry, &path, "first"), download_file_retry(&manager, &entry, &path, "second"));
        first.unwrap();
        second.unwrap();
        server.await.unwrap();
        assert_eq!(tokio::fs::read(&path).await.unwrap(), b"good");
        assert!(!partial_path(&path, &entry.url).exists());
    }

    #[tokio::test]
    async fn verified_disk_cache_invalidates_modified_same_length_artifact() {
        let directory = std::env::temp_dir().join(format!("luxmc-verified-cache-{}", uuid::Uuid::new_v4()));
        tokio::fs::create_dir_all(&directory).await.unwrap();
        let path = directory.join("library.jar");
        tokio::fs::write(&path, b"good").await.unwrap();
        let hash = format!("{:x}", Sha1::digest(b"good"));
        assert!(valid_cached_file(&path, 4, &hash).await.unwrap());
        assert!(valid_cached_file(&path, 4, &hash).await.unwrap());
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        tokio::fs::write(&path, b"evil").await.unwrap();
        assert!(!valid_cached_file(&path, 4, &hash).await.unwrap());
        tokio::fs::remove_dir_all(directory).await.unwrap();
    }

    #[tokio::test]
    async fn failed_transfers_preserve_existing_file_and_remove_partials() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            for _ in 0..MAX_RETRIES {
                let (mut connection, _) = listener.accept().await.unwrap();
                let mut request = [0; 2048];
                let _ = connection.read(&mut request).await;
                connection.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nxx").await.unwrap();
            }
        });
        let directory = std::env::temp_dir().join(format!("luxmc-download-{}", uuid::Uuid::new_v4()));
        tokio::fs::create_dir_all(&directory).await.unwrap();
        let path = directory.join("client.jar");
        tokio::fs::write(&path, b"previous-valid-file").await.unwrap();
        let manager = DownloadManager::new(reqwest::Client::new(), directory.clone());
        let entry = DownloadEntry { url: format!("http://{address}/client.jar"), size: 10, sha1: String::new() };
        assert!(download_file_retry(&manager, &entry, &path, "test").await.is_err());
        assert_eq!(tokio::fs::read(&path).await.unwrap(), b"previous-valid-file");
        let mut files = tokio::fs::read_dir(&directory).await.unwrap();
        let mut count = 0;
        while files.next_entry().await.unwrap().is_some() { count += 1; }
        assert_eq!(count, 1);
        assert!(!valid_cached_file(&path, 18, "0000000000000000000000000000000000000000").await.unwrap());
        server.await.unwrap();
        tokio::fs::remove_dir_all(directory).await.unwrap();
    }

    #[tokio::test]
    async fn resumed_transfer_sends_range_and_completes() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let read_request = |mut connection: tokio::net::TcpStream| {
                async move {
                    let mut request = [0u8; 4096];
                    let read = connection.read(&mut request).await.unwrap();
                    let text = String::from_utf8_lossy(&request[..read]).to_string();
                    (connection, text)
                }
            };

            let (mut first, first_request) = read_request(listener.accept().await.unwrap().0).await;
            assert!(
                !first_request.to_lowercase().contains("range:"),
                "fresh download must not resume: {first_request}"
            );
            first
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\nConnection: close\r\n\r\n")
                .await
                .unwrap();
            first.write_all(&vec![b'a'; 40]).await.unwrap();
            drop(first);

            let (mut second, second_request) = read_request(listener.accept().await.unwrap().0).await;
            assert!(
                second_request.to_lowercase().contains("range: bytes=40-"),
                "second attempt must resume at 40 bytes: {second_request}"
            );
            second
                .write_all(
                    b"HTTP/1.1 206 Partial Content\r\nContent-Length: 60\r\nContent-Range: bytes 40-99/100\r\nConnection: close\r\n\r\n",
                )
                .await
                .unwrap();
            second.write_all(&vec![b'b'; 60]).await.unwrap();
            drop(second);
        });

        let directory = std::env::temp_dir().join(format!("luxmc-resume-{}", uuid::Uuid::new_v4()));
        tokio::fs::create_dir_all(&directory).await.unwrap();
        let path = directory.join("resumed.bin");
        let manager = DownloadManager::new(reqwest::Client::new(), directory.clone());

        let mut payload = vec![b'a'; 40];
        payload.extend(std::iter::repeat(b'b').take(60));
        let mut hasher = Sha1::new();
        hasher.update(&payload);
        let entry = DownloadEntry {
            url: format!("http://{address}/resumed.bin"),
            size: 100,
            sha1: format!("{:x}", hasher.finalize()),
        };

        download_file_retry(&manager, &entry, &path, "resume-test").await.unwrap();
        assert_eq!(tokio::fs::read(&path).await.unwrap(), payload);

        let mut leftovers = tokio::fs::read_dir(&directory).await.unwrap();
        let mut count = 0;
        while leftovers.next_entry().await.unwrap().is_some() { count += 1; }
        assert_eq!(count, 1, "partial file must be promoted to the final path");

        server.await.unwrap();
        tokio::fs::remove_dir_all(directory).await.unwrap();
    }
}

pub async fn ensure_artifact(http: &reqwest::Client, path: &std::path::Path, url: &str, size: u64, sha1: &str) -> AppResult<()> {
    if valid_cached_file(path, size, sha1).await? { return Ok(()); }
    if let Some(parent) = path.parent() { tokio::fs::create_dir_all(parent).await?; }
    let manager = DownloadManager::new(http.clone(), PathBuf::new());
    let entry = DownloadEntry { url: url.to_owned(), size, sha1: sha1.to_owned() };
    download_file_retry(&manager, &entry, &path.to_owned(), &path.display().to_string()).await
}

pub async fn ensure_artifact_any(
    http: &reqwest::Client,
    path: &std::path::Path,
    urls: &[String],
    size: u64,
    sha1: &str,
) -> AppResult<()> {
    if valid_cached_file(path, size, sha1).await? { return Ok(()); }
    if let Some(parent) = path.parent() { tokio::fs::create_dir_all(parent).await?; }
    let manager = DownloadManager::new(http.clone(), PathBuf::new());
    let mut last_err: Option<AppError> = None;
    for url in urls {
        if url.trim().is_empty() {
            continue;
        }
        let entry = DownloadEntry { url: url.clone(), size, sha1: sha1.to_owned() };
        match download_file_retry(&manager, &entry, &path.to_owned(), &path.display().to_string()).await {
            Ok(()) => return Ok(()),
            Err(e) => last_err = Some(e),
        }
    }
    Err(last_err.unwrap_or_else(|| {
        AppError::NotFound(format!("{} not available in any repository", path.display()))
    }))
}
