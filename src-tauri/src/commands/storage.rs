use crate::core::download_root::{self, DownloadRootInfo, DriveInfo};
use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, path::{Path, PathBuf}};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageBreakdown { pub category: String, pub bytes: i64, pub path: String }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceStorageInfo {
    pub id: String, pub name: String, pub mc_version: String, pub loader: String,
    pub icon: String, pub bytes: u64, pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageFullReport {
    pub total_bytes: u64, pub categories: Vec<StorageBreakdown>, pub instances: Vec<InstanceStorageInfo>,
    pub logs_bytes: u64, pub cache_bytes: u64, pub warnings: Vec<String>,
    #[serde(default)]
    pub disk_free_bytes: u64,
    #[serde(default)]
    pub disk_total_bytes: u64,
    #[serde(default)]
    pub reclaimable_bytes: u64,
    #[serde(default)]
    pub download_root: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageOptimizeResult {
    pub freed_bytes: u64,
    pub deduplicated_files: u64,
    pub removed_orphans: u64,
    pub trimmed_backups: u64,
    pub cleared_worker_bytes: u64,
    pub database_compacted: bool,
}

#[derive(Default)]
struct DiskScan { seen: HashSet<PathBuf>, files: HashSet<(u64, u64)>, logical: std::collections::HashMap<PathBuf,u64>, entries: std::collections::HashMap<PathBuf,(u64,Option<(u64,u64)>)>, warnings: Vec<String> }

#[cfg(unix)]
fn file_identity(_path: &Path, metadata: &std::fs::Metadata) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    Some((metadata.dev(), metadata.ino()))
}

#[cfg(windows)]
fn file_identity(path: &Path, _metadata: &std::fs::Metadata) -> Option<(u64, u64)> {
    windows_handle_identity(&std::fs::File::open(path).ok()?)
}

#[cfg(windows)]
fn windows_handle_identity(file: &std::fs::File) -> Option<(u64, u64)> {
    use std::os::windows::io::AsRawHandle;
    #[repr(C)]
    #[derive(Default)]
    struct FileInfo {
        attributes: u32, creation: [u32; 2], access: [u32; 2], write: [u32; 2],
        volume: u32, size_high: u32, size_low: u32, links: u32, index_high: u32, index_low: u32,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" { fn GetFileInformationByHandle(handle: *mut std::ffi::c_void, info: *mut FileInfo) -> i32; }
    let mut info = FileInfo::default();
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 { return None; }
    let index = (u64::from(info.index_high) << 32) | u64::from(info.index_low);
    (index != 0).then_some((u64::from(info.volume), index))
}

#[cfg(windows)]
fn directory_file_ids(path: &Path) -> Option<std::collections::HashMap<std::ffi::OsString, (u64, u64)>> {
    use std::os::windows::{fs::OpenOptionsExt, ffi::OsStringExt, io::AsRawHandle};
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetFileInformationByHandleEx(handle: *mut std::ffi::c_void, class: i32, buffer: *mut std::ffi::c_void, size: u32) -> i32;
    }
    let directory = std::fs::OpenOptions::new().read(true).share_mode(7).custom_flags(0x02000000).open(path).ok()?;
    let (volume, _) = windows_handle_identity(&directory)?;
    let mut buffer = vec![0u64; 8192];
    let mut ids = std::collections::HashMap::new();
    loop {
        if unsafe { GetFileInformationByHandleEx(directory.as_raw_handle(), 10, buffer.as_mut_ptr().cast(), (buffer.len() * 8) as u32) } == 0 {
            return (std::io::Error::last_os_error().raw_os_error() == Some(18)).then_some(ids);
        }
        let bytes = unsafe { std::slice::from_raw_parts(buffer.as_ptr().cast::<u8>(), buffer.len() * 8) };
        let mut offset = 0;
        loop {
            if offset + 104 > bytes.len() { return None; }
            let next = u32::from_le_bytes(bytes[offset..offset + 4].try_into().ok()?) as usize;
            let length = u32::from_le_bytes(bytes[offset + 60..offset + 64].try_into().ok()?) as usize;
            let id = u64::from_le_bytes(bytes[offset + 96..offset + 104].try_into().ok()?);
            if length % 2 != 0 || offset + 104 + length > bytes.len() { return None; }
            let name: Vec<_> = bytes[offset + 104..offset + 104 + length].chunks_exact(2).map(|value| u16::from_le_bytes([value[0], value[1]])).collect();
            if id != 0 { ids.insert(std::ffi::OsString::from_wide(&name), (volume, id)); }
            if next == 0 { break; }
            if next < 104 || next % 8 != 0 { return None; }
            offset += next;
        }
    }
}

#[cfg(not(windows))]
fn directory_file_ids(_path: &Path) -> Option<std::collections::HashMap<std::ffi::OsString, (u64, u64)>> { None }

#[cfg(not(any(unix, windows)))]
fn file_identity(_path: &Path, _metadata: &std::fs::Metadata) -> Option<(u64, u64)> { None }

fn is_link(metadata: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    { metadata.file_type().is_symlink() }
}
impl DiskScan {
    fn size(&mut self, root: &Path) -> u64 {
        self.visit(root,0).1
    }
    fn logical_size(&self, path: &Path) -> u64 {
        path.canonicalize().ok().and_then(|path| self.logical.get(&path).copied()).unwrap_or(0)
    }
    fn instance_size(&self, path: &Path) -> u64 {
        let Ok(root) = path.canonicalize() else { return 0; };
        let mut seen = HashSet::new();
        self.entries.iter().filter(|(path,_)| path.starts_with(&root)).filter_map(|(_, (size, identity))| {
            if identity.is_none_or(|identity| seen.insert(identity)) { Some(*size) } else { None }
        }).sum()
    }
    fn warn(&mut self, path: &Path) {
        if self.warnings.len() < 64 { self.warnings.push(format!("Leitura parcial de {}",path.display())); }
    }
    fn visit(&mut self, path: &Path, depth: usize) -> (u64,u64) {
        self.visit_entry(path, depth, None, None)
    }
    fn visit_entry(&mut self, path: &Path, depth: usize, known: Option<std::fs::Metadata>, identity: Option<(u64,u64)>) -> (u64,u64) {
        if depth > 256 { self.warn(path); return (0,0); }
        let metadata = match known.map(Ok).unwrap_or_else(|| std::fs::symlink_metadata(path)) {
            Ok(value) => value,
            Err(error) if error.kind()==std::io::ErrorKind::NotFound => return (0,0),
            Err(_) => { self.warn(path); return (0,0); }
        };
        if is_link(&metadata) { return (0,0); }
        if metadata.is_file() {
            let identity = identity.or_else(|| file_identity(path,&metadata));
            self.entries.insert(path.to_path_buf(),(metadata.len(),identity));
            let fresh = identity.map(|identity| self.files.insert(identity))
                .unwrap_or_else(|| self.seen.insert(path.to_path_buf()));
            return (metadata.len(),if fresh {metadata.len()} else {0});
        }
        let canonical = path.canonicalize().unwrap_or_else(|_|path.to_path_buf());
        if !self.seen.insert(canonical.clone()) { return (self.logical.get(&canonical).copied().unwrap_or(0),0); }
        let mut logical=0u64;
        let mut physical=0u64;
        let identities = directory_file_ids(path);
        match std::fs::read_dir(path) {
            Ok(entries) => for entry in entries {
                match entry {
                    Ok(entry) => { let identity = identities.as_ref().and_then(|ids| ids.get(&entry.file_name()).copied()); let (size,unique)=self.visit_entry(&canonical.join(entry.file_name()),depth+1,entry.metadata().ok(),identity); logical=logical.saturating_add(size); physical=physical.saturating_add(unique); },
                    Err(_) => self.warn(path)
                }
            },
            Err(_) => self.warn(path)
        }
        self.logical.insert(canonical,logical);
        (logical,physical)
    }
}

pub(crate) fn instance_directory_bytes(path: &Path) -> AppResult<u64> {
    let mut scan = DiskScan::default();
    let bytes = scan.size(path);
    if !scan.warnings.is_empty() {
        return Err(AppError::InvalidState(scan.warnings.join("; ")));
    }
    Ok(bytes)
}

fn storage_dirs() -> AppResult<directories::ProjectDirs> {
    directories::ProjectDirs::from("io", "github", "Luxmc").ok_or_else(|| AppError::InvalidState("Diretório de dados indisponível".into()))
}

fn webview_cache_roots() -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        let Ok(local_app) = std::env::var("LOCALAPPDATA") else { return Vec::new(); };
        let eb = PathBuf::from(local_app).join("io.github.luxmc.Luxmc").join("EBWebView");
        if !eb.is_dir() { return Vec::new(); }
        let default_dir = eb.join("Default");
        [
            default_dir.join("Cache"),
            default_dir.join("Code Cache"),
            default_dir.join("GPUCache"),
            default_dir.join("DawnGraphiteCache"),
            default_dir.join("DawnWebGPUCache"),
            default_dir.join("Service Worker").join("CacheStorage"),
            eb.join("GrShaderCache"),
            eb.join("GraphiteDawnCache"),
            eb.join("ShaderCache"),
        ]
        .into_iter()
        .filter(|p| p.is_dir())
        .collect()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

static REPORT: std::sync::LazyLock<tokio::sync::Mutex<Option<(std::time::Instant,StorageFullReport)>>> = std::sync::LazyLock::new(||tokio::sync::Mutex::new(None));
static CLEANUP: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
pub(crate) async fn invalidate_report() { *REPORT.lock().await = None; }

fn collect_report(base: &Path, root: &Path, config: &Path, cache: &Path, local: Option<&Path>, executable: Option<&Path>, profiles: Vec<crate::db::models::ProfileRow>, bedrock: Vec<InstanceStorageInfo>) -> StorageFullReport {
    let mut scan = DiskScan::default();
    let mut categories = Vec::new();
    let mut add = |scan: &mut DiskScan, category: &str, path: &Path| {
        let bytes = scan.size(path);
        categories.push(StorageBreakdown { category: category.into(), bytes: bytes.min(i64::MAX as u64) as i64, path: path.to_string_lossy().into_owned() });
    };
    let known = ["libraries", "assets", "versions", "instances", "mods", "logs", "cache", "downloads", "java", "local-servers"];
    for category in known {
        if category != "downloads" { add(&mut scan, category, &base.join(category)); }
    }
    add(&mut scan, "downloads", &root.join("downloads"));
    if let Ok(entries) = std::fs::read_dir(base) {
        for entry in entries.flatten() {
            if !known.contains(&entry.file_name().to_string_lossy().as_ref()) { add(&mut scan,"launcher_data", &entry.path()); }
        }
    }
    add(&mut scan,"configuration", config);
    add(&mut scan,"launcher_cache", cache);
    let wv_roots = webview_cache_roots();
    for wv in &wv_roots {
        add(&mut scan, "webview_cache", wv);
    }
    if let Some(local) = local { add(&mut scan,"launcher_data", local); }
    if let Some(path) = executable {
        add(&mut scan,"application", path);
        if let Some(parent) = path.parent() {
            add(&mut scan,"application", &parent.join("uninstall.exe"));
        }
    }
    let mut instance_items = Vec::new();
    let mut log_roots = HashSet::from([base.join("logs")]);
    for profile in profiles {
        let configured = PathBuf::from(&profile.game_dir);
        let path = if !profile.game_dir.is_empty() && configured.is_dir() { configured } else { base.join("instances").join(&profile.id).join(".minecraft") };
        add(&mut scan,"external_instances", &path);
        log_roots.extend([path.join("logs"),path.join("crash-reports")]);
        let mut inst_bytes = scan.instance_size(&path);
        if !profile.mc_version.is_empty() {
            let ver_base = base.join("versions").join(&profile.mc_version);
            let ver_root = root.join("versions").join(&profile.mc_version);
            if ver_base.is_dir() {
                inst_bytes = inst_bytes.saturating_add(scan.logical_size(&ver_base));
            } else if ver_root.is_dir() {
                inst_bytes = inst_bytes.saturating_add(scan.logical_size(&ver_root));
            }
        }
        instance_items.push(InstanceStorageInfo { id: profile.id, name: profile.name, mc_version: profile.mc_version, loader: profile.loader, icon: profile.icon, bytes: inst_bytes, path: path.to_string_lossy().into_owned() });
    }
    for mut instance in bedrock {
        let path = PathBuf::from(&instance.path);
        add(&mut scan,"external_instances", &path);
        instance.bytes = scan.instance_size(&path);
        instance_items.push(instance);
    }
    instance_items.sort_by(|a,b| b.bytes.cmp(&a.bytes));
    let mut grouped: std::collections::BTreeMap<String, StorageBreakdown> = std::collections::BTreeMap::new();
    for category in categories.into_iter().filter(|category| category.bytes > 0) {
        grouped.entry(category.category.clone()).and_modify(|existing| { existing.bytes = existing.bytes.saturating_add(category.bytes); existing.path.push_str("; "); existing.path.push_str(&category.path); }).or_insert(category);
    }
    let categories: Vec<_> = grouped.into_values().collect();
    let cache_bytes: u64 = ["cache", "downloads", "migration-staging"].iter().map(|sub| scan.logical_size(&root.join(sub))).sum();
    let cache_bytes = if cache != root && !cache.starts_with(root) { cache_bytes.saturating_add(scan.logical_size(cache)) } else { cache_bytes };
    let wv_bytes: u64 = wv_roots.iter().map(|wv| scan.logical_size(wv)).sum();
    let cache_bytes = cache_bytes.saturating_add(wv_bytes);
    let mut logs_bytes: u64 = log_roots.into_iter().filter_map(|path|path.canonicalize().ok()).collect::<HashSet<_>>().iter().map(|path|scan.logical_size(path)).sum();
    if let Ok(entries) = std::fs::read_dir(base) {
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().ends_with(".log") {
                if let Ok(meta) = entry.metadata() {
                    if meta.is_file() {
                        logs_bytes = logs_bytes.saturating_add(meta.len());
                    }
                }
            }
        }
    }
    let worker_bytes = scan.logical_size(&base.join("server-worker"));
    let reclaimable_bytes = cache_bytes.saturating_add(logs_bytes).saturating_add(worker_bytes);
    let (disk_free_bytes, disk_total_bytes) = disk_space_for(root);
    StorageFullReport {
        total_bytes: categories.iter().map(|category| category.bytes as u64).sum(),
        categories,
        instances: instance_items,
        logs_bytes,
        cache_bytes,
        warnings: scan.warnings,
        disk_free_bytes,
        disk_total_bytes,
        reclaimable_bytes,
        download_root: root.to_string_lossy().into_owned(),
    }
}

fn disk_space_for(target: &Path) -> (u64, u64) {
    let canonical = target.canonicalize().unwrap_or_else(|_| target.to_path_buf());
    let target_str = canonical.to_string_lossy().trim_start_matches(r"\\?\").to_lowercase();
    let disks = sysinfo::Disks::new_with_refreshed_list();
    let mut best: Option<(usize, u64, u64)> = None;
    for disk in disks.list() {
        let mount = disk.mount_point().to_string_lossy().to_lowercase();
        if !mount.is_empty() && target_str.starts_with(&mount) {
            let len = mount.len();
            if best.is_none_or(|(best_len, _, _)| len > best_len) {
                best = Some((len, disk.available_space(), disk.total_space()));
            }
        }
    }
    best.map(|(_, free, total)| (free, total)).unwrap_or((0, 0))
}

#[tauri::command]
pub fn storage_list_drives() -> Vec<DriveInfo> {
    download_root::list_drives()
}

#[tauri::command]
pub fn storage_download_root() -> DownloadRootInfo {
    download_root::root_info()
}

#[tauri::command]
pub async fn storage_set_download_root(path: String) -> AppResult<DownloadRootInfo> {
    download_root::set_root(path.trim())?;
    invalidate_report().await;
    Ok(download_root::root_info())
}

#[tauri::command]
pub async fn storage_reset_download_root() -> AppResult<DownloadRootInfo> {
    download_root::reset_root()?;
    invalidate_report().await;
    Ok(download_root::root_info())
}

#[tauri::command]
pub async fn storage_breakdown() -> AppResult<Vec<StorageBreakdown>> { Ok(storage_full_report(None).await?.categories) }

#[tauri::command]
pub async fn storage_full_report(refresh: Option<bool>) -> AppResult<StorageFullReport> {
    let mut saved = REPORT.lock().await;
    if refresh!=Some(true) { if let Some((at,report))=saved.as_ref() { if at.elapsed().as_secs()<120 { return Ok(report.clone()); } } }
    let report = compute_report().await?;
    *saved=Some((std::time::Instant::now(),report.clone()));
    Ok(report)
}

async fn compute_report() -> AppResult<StorageFullReport> {
    let dirs = storage_dirs()?;
    let base = dirs.data_dir().to_path_buf();
    let root = download_root::data_root();
    let config = dirs.config_dir().to_path_buf();
    let cache = dirs.cache_dir().to_path_buf();
    let local = dirs.data_local_dir().to_path_buf();
    let executable = std::env::current_exe().ok();
    let db = crate::db::shared_db().await?;
    let profiles = crate::db::schema::profiles::list(&db).await?;
    let (bedrock, bedrock_warning) = match crate::commands::bedrock::bedrock_state().await {
        Ok(state) => (Some(state), None), Err(error) => (None, Some(format!("Não foi possível medir as instâncias Bedrock: {error}"))),
    };
    let bedrock = bedrock.iter().flat_map(|state| state.instances.iter().filter_map(move |instance| {
        state.installations.iter().find(|installation| installation.id == instance.installation_id && installation.profile_id == instance.profile_id).map(|installation| InstanceStorageInfo {
            id: instance.id.clone(), name: instance.name.clone(), mc_version: installation.version.clone(), loader: "bedrock".into(), icon: "grass_block".into(), bytes: 0, path: installation.directory.clone(),
        })
    })).collect();
    tokio::task::spawn_blocking(move || {
        let mut report = collect_report(&base, &root, &config, &cache, Some(&local), executable.as_deref(), profiles, bedrock);
        if let Some(warning) = bedrock_warning { report.warnings.push(warning); }
        report
    }).await.map_err(|error| AppError::Internal(error.to_string()))
}

fn clear_log_files(roots: Vec<PathBuf>) -> u64 {
    let mut seen = HashSet::new();
    let mut freed = 0u64;
    for root in roots {
        let Ok(root_meta) = std::fs::symlink_metadata(&root) else { continue; };
        if !root_meta.is_dir() || is_link(&root_meta) { continue; }
        let Ok(boundary) = root.canonicalize() else { continue; };
        let mut pending = vec![root];
        while let Some(path) = pending.pop() {
            let Ok(metadata) = std::fs::symlink_metadata(&path) else { continue; };
            if is_link(&metadata) { continue; }
            let Ok(canonical) = path.canonicalize() else { continue; };
            if !canonical.starts_with(&boundary) || !seen.insert(canonical) { continue; }
            if metadata.is_file() {
                if std::fs::remove_file(&path).is_ok() { freed = freed.saturating_add(metadata.len()); }
            } else if metadata.is_dir() {
                if let Ok(entries) = std::fs::read_dir(&path) { pending.extend(entries.flatten().map(|entry| entry.path())); }
            }
        }
    }
    freed
}

#[tauri::command]
pub async fn storage_clear_logs() -> AppResult<u64> {
    let _cleanup = CLEANUP.try_lock().map_err(|_|AppError::InvalidState("Uma limpeza já está em andamento.".into()))?;
    *REPORT.lock().await=None;
    let base = storage_dirs()?.data_dir().to_path_buf();
    let db = crate::db::shared_db().await?;
    let profiles = crate::db::schema::profiles::list(&db).await?;
    let mut roots = vec![base.join("logs")];
    for profile in profiles {
        let configured = PathBuf::from(&profile.game_dir);
        let game_dir = if !profile.game_dir.is_empty() && configured.is_dir() { configured } else { base.join("instances").join(&profile.id).join(".minecraft") };
        roots.extend([game_dir.join("logs"), game_dir.join("crash-reports")]);
    }
    tokio::task::spawn_blocking(move || {
        let mut freed = clear_log_files(roots);
        if let Ok(entries) = std::fs::read_dir(&base) {
            for entry in entries.flatten() {
                if entry.file_name().to_string_lossy().ends_with(".log") {
                    if let Ok(meta) = entry.metadata() {
                        if meta.is_file() && std::fs::remove_file(entry.path()).is_ok() {
                            freed = freed.saturating_add(meta.len());
                        }
                    }
                }
            }
        }
        freed
    }).await.map_err(|error| AppError::Internal(error.to_string()))
}

#[tauri::command]
pub async fn storage_clear_cache(state: tauri::State<'_,crate::state::AppState>) -> AppResult<u64> { storage_clear_cache_core(&state).await }

pub async fn storage_clear_cache_core(state: &crate::state::AppState) -> AppResult<u64> {
    if crate::commands::local_servers::has_active() { return Err(AppError::InvalidState("Pare o servidor local antes de limpar o cache para preservar a preparação do Java.".into())); }
    let _cleanup=CLEANUP.try_lock().map_err(|_|AppError::InvalidState("Uma limpeza já está em andamento.".into()))?;
    let _launch=state.launch_lock.try_lock().map_err(|_|AppError::InvalidState("Aguarde a abertura do Minecraft antes de limpar o cache.".into()))?;
    let _import=state.import_lock.try_lock().map_err(|_|AppError::InvalidState("Aguarde a instalação antes de limpar o cache.".into()))?;
    if state.import_job.load(std::sync::atomic::Ordering::SeqCst) || crate::core::launcher::get_active_game_pid()!=0 { return Err(AppError::InvalidState("Pause os downloads e feche o Minecraft antes de limpar o cache.".into())); }
    *REPORT.lock().await=None;
    let dirs = storage_dirs()?;
    let base_dir = dirs.data_dir().to_path_buf();
    let cache_dir = dirs.cache_dir().to_path_buf();

    let _migration_guard = crate::core::instance_paths::migration_guard().await;

    let freed = tokio::task::spawn_blocking(move || {
        let mut roots: Vec<_> = ["cache", "downloads", "migration-staging"].iter().map(|sub| base_dir.join(sub)).collect();
        if cache_dir != base_dir { roots.push(cache_dir); }
        roots.extend(webview_cache_roots());
        clear_log_files(roots)
    })
    .await
    .map_err(|e| crate::error::AppError::Internal(e.to_string()))?;

    Ok(freed)
}

#[tauri::command]
pub async fn storage_delete_instance(id: String) -> AppResult<()> {
    if crate::commands::bedrock::bedrock_state().await.is_ok_and(|bedrock| bedrock.instances.iter().any(|instance| instance.id == id)) { return crate::commands::bedrock::bedrock_remove(id).await; }
    crate::commands::profiles::profiles_delete(id).await
}

fn sha256_file(path: &Path) -> Option<[u8; 32]> {
    use sha2::Digest;
    use std::io::Read;
    let mut file = std::fs::File::open(path).ok()?;
    let mut hasher = sha2::Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 { break; }
        hasher.update(&buf[..n]);
    }
    Some(hasher.finalize().into())
}

#[tauri::command]
pub async fn storage_optimize(state: tauri::State<'_, crate::state::AppState>) -> AppResult<StorageOptimizeResult> {
    let _cleanup = CLEANUP.try_lock().map_err(|_| AppError::InvalidState("Uma limpeza já está em andamento.".into()))?;
    let _launch = state.launch_lock.try_lock().map_err(|_| AppError::InvalidState("Aguarde a abertura do Minecraft antes de otimizar.".into()))?;
    let _import = state.import_lock.try_lock().map_err(|_| AppError::InvalidState("Aguarde a instalação antes de otimizar.".into()))?;
    if state.import_job.load(std::sync::atomic::Ordering::SeqCst) || crate::core::launcher::get_active_game_pid() != 0 {
        return Err(AppError::InvalidState("Feche o Minecraft e aguarde downloads antes de otimizar o armazenamento.".into()));
    }
    *REPORT.lock().await = None;

    let dirs = storage_dirs()?;
    let base_dir = dirs.data_dir().to_path_buf();
    let cache_dir = dirs.cache_dir().to_path_buf();
    let db = crate::db::shared_db().await?;
    let profiles = crate::db::schema::profiles::list(&db).await?;
    let local_server_active = crate::commands::local_servers::has_active();
    let _migration_guard = crate::core::instance_paths::migration_guard().await;

    let mut result = tokio::task::spawn_blocking(move || {
        let mut freed_bytes = 0u64;
        let mut deduplicated_files = 0u64;
        let mut removed_orphans = 0u64;
        let mut trimmed_backups = 0u64;
        let mut cleared_worker_bytes = 0u64;

        let mut cache_roots: Vec<PathBuf> = ["cache", "downloads", "migration-staging"].iter().map(|s| base_dir.join(s)).collect();
        if cache_dir != base_dir { cache_roots.push(cache_dir); }
        cache_roots.extend(webview_cache_roots());
        freed_bytes = freed_bytes.saturating_add(clear_log_files(cache_roots));

        let mut log_roots = vec![base_dir.join("logs")];
        let mut active_ids = HashSet::new();
        for profile in &profiles {
            active_ids.insert(profile.id.clone());
            let configured = PathBuf::from(&profile.game_dir);
            let game_dir = if !profile.game_dir.is_empty() && configured.is_dir() {
                configured
            } else {
                base_dir.join("instances").join(&profile.id).join(".minecraft")
            };
            log_roots.extend([game_dir.join("logs"), game_dir.join("crash-reports")]);

            let storage_mods = base_dir.join("mods").join(&profile.id);
            let instance_mods = game_dir.join("mods");
            if storage_mods.is_dir() && instance_mods.is_dir() {
                if let Ok(entries) = std::fs::read_dir(&storage_mods) {
                    for entry in entries.flatten() {
                        let stored_path = entry.path();
                        let Ok(s_meta) = std::fs::symlink_metadata(&stored_path) else { continue; };
                        if !s_meta.is_file() || is_link(&s_meta) { continue; }
                        let inst_path = instance_mods.join(entry.file_name());
                        let Ok(i_meta) = std::fs::symlink_metadata(&inst_path) else { continue; };
                        if !i_meta.is_file() || is_link(&i_meta) || s_meta.len() != i_meta.len() { continue; }
                        let s_id = file_identity(&stored_path, &s_meta);
                        let i_id = file_identity(&inst_path, &i_meta);
                        if s_id.is_some() && s_id == i_id { continue; }
                        if sha256_file(&stored_path).is_some_and(|h| sha256_file(&inst_path) == Some(h)) {
                            let tmp = stored_path.with_extension("luxmc-dedup");
                            if std::fs::hard_link(&inst_path, &tmp).is_ok() {
                                if std::fs::remove_file(&stored_path).is_ok() && std::fs::rename(&tmp, &stored_path).is_ok() {
                                    freed_bytes = freed_bytes.saturating_add(s_meta.len());
                                    deduplicated_files += 1;
                                } else {
                                    let _ = std::fs::remove_file(&tmp);
                                }
                            }
                        }
                    }
                }
            }
        }
        freed_bytes = freed_bytes.saturating_add(clear_log_files(log_roots));

        if let Ok(entries) = std::fs::read_dir(&base_dir) {
            for entry in entries.flatten() {
                if entry.file_name().to_string_lossy().ends_with(".log") {
                    if let Ok(meta) = entry.metadata() {
                        if meta.is_file() && std::fs::remove_file(entry.path()).is_ok() {
                            freed_bytes = freed_bytes.saturating_add(meta.len());
                        }
                    }
                }
            }
        }

        let mods_root = base_dir.join("mods");
        if let Ok(entries) = std::fs::read_dir(&mods_root) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    let id = entry.file_name().to_string_lossy().into_owned();
                    if !active_ids.contains(&id) {
                        let size = DiskScan::default().size(&path);
                        if std::fs::remove_dir_all(&path).is_ok() {
                            freed_bytes = freed_bytes.saturating_add(size);
                            removed_orphans += 1;
                        }
                    }
                }
            }
        }

        if !local_server_active {
            let worker_dir = base_dir.join("server-worker");
            if let Ok(entries) = std::fs::read_dir(&worker_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_dir() {
                        let size = DiskScan::default().size(&path);
                        if std::fs::remove_dir_all(&path).is_ok() {
                            cleared_worker_bytes = cleared_worker_bytes.saturating_add(size);
                            freed_bytes = freed_bytes.saturating_add(size);
                        }
                    }
                }
            }
        }

        let backups_dir = base_dir.join("database-backups");
        if let Ok(entries) = std::fs::read_dir(&backups_dir) {
            let mut snapshots: Vec<(PathBuf, u64, std::time::SystemTime)> = Vec::new();
            for entry in entries.flatten() {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().into_owned();
                let Ok(meta) = entry.metadata() else { continue; };
                if !meta.is_file() { continue; }
                if name.ends_with(".tmp") {
                    if std::fs::remove_file(&path).is_ok() {
                        freed_bytes = freed_bytes.saturating_add(meta.len());
                        trimmed_backups += 1;
                    }
                } else if name.starts_with("luxmc-") && name.ends_with(".db") {
                    snapshots.push((path, meta.len(), meta.modified().unwrap_or(std::time::SystemTime::UNIX_EPOCH)));
                }
            }
            if snapshots.len() > 5 {
                snapshots.sort_by_key(|(_, _, m)| *m);
                let excess = snapshots.len() - 5;
                for (path, len, _) in snapshots.into_iter().take(excess) {
                    if std::fs::remove_file(&path).is_ok() {
                        freed_bytes = freed_bytes.saturating_add(len);
                        trimmed_backups += 1;
                    }
                }
            }
        }

        StorageOptimizeResult {
            freed_bytes,
            deduplicated_files,
            removed_orphans,
            trimmed_backups,
            cleared_worker_bytes,
            database_compacted: false,
        }
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?;

    let wal_ok = sqlx::query("PRAGMA wal_checkpoint(TRUNCATE)").execute(db.pool()).await.is_ok();
    let vac_ok = sqlx::query("VACUUM").execute(db.pool()).await.is_ok();
    result.database_compacted = wal_ok && vac_ok;
    Ok(result)
}

#[tauri::command]
pub async fn storage_open_path(path: String) -> AppResult<()> {
    let first = path.split(';').next().unwrap_or("").trim();
    if first.is_empty() {
        return Err(AppError::InvalidInput("Caminho inválido".into()));
    }
    let raw = PathBuf::from(first);
    let target = if raw.is_file() {
        raw.parent().map(Path::to_path_buf).unwrap_or(raw)
    } else {
        raw
    };
    let canonical = target.canonicalize().map_err(|_| AppError::NotFound("Pasta não encontrada no disco".into()))?;
    let dirs = storage_dirs()?;
    let mut allowed: Vec<PathBuf> = [
        dirs.data_dir().to_path_buf(),
        dirs.data_local_dir().to_path_buf(),
        dirs.cache_dir().to_path_buf(),
        dirs.config_dir().to_path_buf(),
    ]
    .into_iter()
    .filter_map(|p| p.canonicalize().ok())
    .collect();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent().and_then(|p| p.canonicalize().ok()) {
            allowed.push(parent);
        }
    }
    if let Ok(db) = crate::db::shared_db().await {
        if let Ok(profiles) = crate::db::schema::profiles::list(&db).await {
            for p in profiles {
                if let Ok(dir) = PathBuf::from(&p.game_dir).canonicalize() {
                    allowed.push(dir);
                }
            }
        }
    }
    if !allowed.iter().any(|root| canonical.starts_with(root)) {
        return Err(AppError::InvalidInput("Acesso negado a pasta fora do Luxmc".into()));
    }
    open::that_detached(&canonical).map_err(|e| AppError::Internal(format!("Falha ao abrir pasta: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_server_worlds_are_game_storage_and_survive_cache_cleanup() {
        let root = tempfile::tempdir().unwrap();
        file(root.path(), "local-servers/fixture/world/region/world.mca", 512);
        file(root.path(), "local-servers/fixture/server.jar", 128);
        file(root.path(), "cache/temporary.bin", 16);
        let report = collect_report(root.path(), root.path(), &root.path().join("configuration"), &root.path().join("cache"), None, None, Vec::new(), Vec::new());
        assert_eq!(report.categories.iter().find(|category| category.category == "local-servers").unwrap().bytes, 640);
        assert_eq!(clear_log_files(vec![root.path().join("cache")]), 16);
        assert_eq!(std::fs::metadata(root.path().join("local-servers/fixture/world/region/world.mca")).unwrap().len(), 512);
    }
    fn file(root: &Path, path: &str, bytes: usize) {
        let path = root.join(path); std::fs::create_dir_all(path.parent().unwrap()).unwrap(); std::fs::write(path, vec![0; bytes]).unwrap();
    }
    fn profile(id: &str, path: &Path) -> crate::db::models::ProfileRow {
        serde_json::from_value(serde_json::json!({ "id": id, "name": id, "icon": "grass", "mcVersion": "1.21.1", "loader": "vanilla", "fullscreen": false, "gameDir": path.to_string_lossy(), "createdAt": "2026-10-03T00:00:00Z", "updatedAt": "2026-10-03T00:00:00Z" })).unwrap()
    }
    #[test]
    fn instance_size_includes_deep_world_files() {
        let root = std::env::temp_dir().join(format!("luxmc-world-size-{}", uuid::Uuid::new_v4()));
        file(&root, "saves/world/dimensions/mod/dimension/region/world.mca", 521);
        file(&root, "mods/file.jar", 43);
        assert_eq!(instance_directory_bytes(&root).unwrap(), 564);
        assert_eq!(instance_directory_bytes(&root.join("missing")).unwrap(), 0);
        assert!(root.canonicalize().unwrap().starts_with(std::env::temp_dir().canonicalize().unwrap()));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn reports_java_database_executable_caches_and_external_profiles_without_double_counting() {
        let root = std::env::temp_dir().join(format!("luxmc-storage-{}", uuid::Uuid::new_v4()));
        let base = root.join("data"); let cache = root.join("cache"); let external = root.join("external");
        for (path, bytes) in [("assets/file", 8), ("java/runtime", 17), ("luxmc.db", 31), ("instances/inside/.minecraft/worlds/world", 42), ("instances/inside/.minecraft/logs/log", 4), ("cache/file", 5), ("downloads/file", 7), ("migration-staging/file", 9), ("logs/log", 3)] { file(&base, path, bytes); }
        file(&external, "worlds/world", 49); file(&external, "logs/log", 6); file(&cache, "file", 23); file(&root, "Luxmc.exe", 47); file(&root, "uninstall.exe", 11);
        let inside = base.join("instances/inside/.minecraft");
        let local=root.join("local-data"); file(&local,"wallpapers/scene.mp4",37);
        let report = collect_report(&base, &base, &base, &cache, Some(&local), Some(&root.join("Luxmc.exe")), vec![profile("inside", &inside), profile("external", &external), profile("legacy-duplicate", &external)], vec![]);
        assert_eq!(report.total_bytes, 299);
        assert_eq!(report.categories.iter().find(|category| category.category == "java").unwrap().bytes, 17);
        assert_eq!(report.categories.iter().find(|category| category.category == "application").unwrap().bytes, 58);
        assert_eq!(report.instances.iter().find(|item| item.id == "inside").unwrap().bytes, 46);
        assert_eq!(report.instances.iter().find(|item| item.id == "external").unwrap().bytes, 55);
        assert_eq!(report.cache_bytes, 44); assert_eq!(report.logs_bytes, 13); assert!(report.warnings.is_empty());
        assert_eq!(clear_log_files(vec![base.join("logs"), inside.join("logs"), external.join("logs"), external.join("logs")]), 13);
        assert!(external.join("worlds/world").is_file());
        assert_eq!(clear_log_files(vec![external.join("logs")]), 0);
        assert!(root.canonicalize().unwrap().starts_with(std::env::temp_dir().canonicalize().unwrap()));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn hard_linked_files_are_counted_once_across_categories() {
        let root = std::env::temp_dir().join(format!("luxmc-hardlinks-{}", uuid::Uuid::new_v4()));
        file(&root, "libraries/shared.jar", 512);
        std::fs::create_dir_all(root.join("instances/one/mods")).unwrap();
        std::fs::hard_link(root.join("libraries/shared.jar"), root.join("instances/one/mods/shared.jar")).unwrap();
        let mut scan = DiskScan::default();
        assert_eq!(scan.size(&root.join("libraries")), 512);
        assert_eq!(scan.size(&root.join("instances")), 0);
        assert_eq!(instance_directory_bytes(&root.join("instances/one")).unwrap(), 512);
        std::fs::create_dir_all(root.join("instances/one/.luxmc/mods")).unwrap();
        std::fs::hard_link(root.join("libraries/shared.jar"),root.join("instances/one/.luxmc/mods/shared.jar")).unwrap();
        let report = collect_report(&root,&root,&root,&root.join("cache"),Some(&root),None,vec![profile("one",&root.join("instances/one"))],vec![]);
        assert_eq!(report.total_bytes,512);
        assert_eq!(report.instances[0].bytes,512);
        assert!(root.canonicalize().unwrap().starts_with(std::env::temp_dir().canonicalize().unwrap()));
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn cache_cleanup_preserves_roots_and_unrelated_instance_data() {
        let root = tempfile::tempdir().unwrap();
        for (path,bytes) in [("cache/nested/thumbnail",12),("downloads/pack.part",23),("instances/game/saves/world/level.dat",45),("instances/game/mods/mod.jar",67)] { file(root.path(),path,bytes); }
        assert_eq!(clear_log_files(vec![root.path().join("cache"),root.path().join("downloads")]),35);
        assert!(root.path().join("cache/nested").is_dir());
        assert!(root.path().join("downloads").is_dir());
        assert!(root.path().join("instances/game/saves/world/level.dat").is_file());
        assert!(root.path().join("instances/game/mods/mod.jar").is_file());
    }
    #[cfg(unix)]
    #[test]
    fn scan_and_cleanup_do_not_follow_links_outside_the_selected_cache() {
        let root = tempfile::tempdir().unwrap();
        file(root.path(),"cache/local",12);
        file(root.path(),"world/level.dat",45);
        std::os::unix::fs::symlink(root.path().join("world"),root.path().join("cache/link")).unwrap();
        assert_eq!(DiskScan::default().size(&root.path().join("cache")),12);
        assert_eq!(clear_log_files(vec![root.path().join("cache")]),12);
        assert!(root.path().join("world/level.dat").is_file());
    }
    #[cfg(windows)]
    #[test]
    fn cleanup_reports_only_removed_files_when_a_log_is_locked() {
        use std::os::windows::fs::OpenOptionsExt;
        let root = tempfile::tempdir().unwrap();
        file(root.path(),"logs/current.log",14);
        file(root.path(),"logs/old.log",8);
        let locked = std::fs::OpenOptions::new().read(true).share_mode(0).open(root.path().join("logs/current.log")).unwrap();
        assert_eq!(clear_log_files(vec![root.path().join("logs")]),8);
        assert!(root.path().join("logs/current.log").is_file());
        drop(locked);
        assert_eq!(clear_log_files(vec![root.path().join("logs")]),14);
    }
    #[test]
    fn bedrock_worlds_are_measured_without_merging_them_with_java_profiles() {
        let root = std::env::temp_dir().join(format!("luxmc-bedrock-storage-{}", uuid::Uuid::new_v4()));
        let data = root.join("launcher");
        let bedrock = root.join("bedrock");
        file(&bedrock, "packageData/games/com.mojang/minecraftWorlds/world/db/data", 789);
        let report = collect_report(&data, &data, &data, &root.join("cache"), None, None, vec![], vec![InstanceStorageInfo { id: "bedrock-link".into(), name: "My Bedrock".into(), mc_version: "1.20".into(), loader: "bedrock".into(), icon: "grass_block".into(), bytes: 0, path: bedrock.to_string_lossy().into_owned() }]);
        assert_eq!(report.total_bytes, 789);
        assert_eq!(report.instances.len(), 1);
        assert_eq!(report.instances[0].loader, "bedrock");
        assert_eq!(report.instances[0].bytes, 789);
        assert!(root.canonicalize().unwrap().starts_with(std::env::temp_dir().canonicalize().unwrap()));
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    #[ignore]
    fn measure_real_instance_read_only() {
        let root = PathBuf::from(std::env::var("LUXMC_STORAGE_READONLY_ROOT").expect("Set a real instance directory to measure"));
        assert!(root.is_absolute() && root.is_dir());
        let now = std::time::Instant::now();
        let mut scan = DiskScan::default();
        let bytes = scan.size(&root);
        let fast_ms = now.elapsed().as_millis();
        let expected = std::env::var("LUXMC_STORAGE_EXPECTED_BYTES").expect("Set the size verified independently from the filesystem").parse::<u64>().unwrap();
        assert_eq!(bytes,expected);
        assert_eq!(bytes,scan.instance_size(&root));
        assert!(scan.warnings.is_empty());
        println!("{}",serde_json::json!({"bytes":bytes,"files":scan.entries.len(),"scanMs":fast_ms,"readOnly":true}));
    }
}
