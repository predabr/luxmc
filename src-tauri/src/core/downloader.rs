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

        let client = async {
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
        Ok::<_, AppError>(())
        };

        let assets = async {
            if let Some(ref asset_index) = detail.asset_index {
                self.download_assets(asset_index).await?;
            }
            Ok::<_, AppError>(())
        };
        tokio::try_join!(client, assets, self.download_libraries(&detail.libraries))?;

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
        let cached_index = match tokio::fs::read(&index_path).await {
            Ok(bytes) if asset_index.size == 0 || bytes.len() as u64 == asset_index.size => {
                parse_asset_index(&bytes).ok()
            }
            _ => None,
        };
        if cached_index.is_none() {
            let _ = tokio::fs::remove_file(&index_path).await;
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
        let objects_dir = assets_dir.join("objects");
        tokio::fs::create_dir_all(&objects_dir).await?;

        let index_data = match cached_index {
            Some(index_data) => index_data,
            None => {
                let index_content = tokio::fs::read(&index_path).await?;
                parse_asset_index(&index_content)
                    .map_err(|_| AppError::InvalidInput("Invalid asset index".into()))?
            }
        };
        let candidates = unique_asset_candidates(&index_data);

        let previously_verified = marker_path.exists();
        if previously_verified && Self::assets_present(&objects_dir, &candidates) {
            if index_data.virtual_assets {
                let assets_root = assets_dir.clone();
                let index_id = asset_index.id.clone();
                let virtual_index = index_data.clone();
                tokio::task::spawn_blocking(move || {
                    reconstruct_virtual_assets(&assets_root, &index_id, &virtual_index)
                })
                .await
                .map_err(|error| AppError::Internal(error.to_string()))??;
            }
            Self::emit_log(
                self,
                &format!("Asset index {} already verified and complete", asset_index.id),
            );
            return Ok(());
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
                    let valid = if previously_verified {
                        Ok(tokio::fs::metadata(&object_path).await.is_ok_and(|metadata| {
                            metadata.is_file() && (size == 0 || metadata.len() == size)
                        }))
                    } else {
                        valid_cached_file(&object_path, size, &hash).await
                    };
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
        if index_data.virtual_assets {
            let assets_root = assets_dir.clone();
            let index_id = asset_index.id.clone();
            let virtual_index = index_data.clone();
            tokio::task::spawn_blocking(move || {
                reconstruct_virtual_assets(&assets_root, &index_id, &virtual_index)
            })
            .await
            .map_err(|error| AppError::Internal(error.to_string()))??;
        }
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
        let mut checks: Vec<(PathBuf, u64)> = Vec::with_capacity(detail.libraries.len() + 1);
        if let Some(ref downloads) = detail.downloads {
            checks.push((
                self.versions_dir().join(&detail.id).join(format!("{}.jar", detail.id)),
                downloads.client.size,
            ));
        }
        let lib_dir = self.libraries_dir();
        let os_name = crate::core::launcher::platform_mojang_name(crate::core::launcher::current_platform());
        for lib in &detail.libraries {
            if !crate::core::launcher::is_library_allowed(lib) {
                continue;
            }
            if let Some(ref downloads) = lib.downloads {
                if let Some(ref artifact) = downloads.artifact {
                    checks.push((lib_path_from_name(&lib_dir, &lib.name), artifact.size));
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
                            checks.push((lib_path_from_name(&lib_dir, &native_lib_name), entry.size));
                        }
                    }
                }
            } else if let Some(ref natives_map) = lib.natives {
                if let Some(native_key) = natives_map.get(os_name) {
                    let arch = if cfg!(target_arch = "x86") { "32" } else { "64" };
                    let native_key = native_key.replace("${arch}", arch);
                    let native_lib_name = format!("{}:{}", lib.name, native_key);
                    checks.push((lib_path_from_name(&lib_dir, &native_lib_name), 0));
                }
            } else {
                checks.push((lib_path_from_name(&lib_dir, &lib.name), 0));
            }
        }
        let present = |(path, size): &(PathBuf, u64)| {
            std::fs::metadata(path).is_ok_and(|metadata| metadata.is_file() && (*size == 0 || metadata.len() == *size))
        };
        if checks.len() < 32 {
            return checks.iter().all(present);
        }
        let missing = std::sync::atomic::AtomicBool::new(false);
        let workers = std::thread::available_parallelism().map_or(1, |count| count.get()).min(8);
        let chunk = checks.len().div_ceil(workers).max(1);
        std::thread::scope(|scope| {
            for part in checks.chunks(chunk) {
                let missing = &missing;
                scope.spawn(move || {
                    for check in part {
                        if missing.load(std::sync::atomic::Ordering::Relaxed) { return; }
                        if !present(check) {
                            missing.store(true, std::sync::atomic::Ordering::Relaxed);
                            return;
                        }
                    }
                });
            }
        });
        !missing.load(std::sync::atomic::Ordering::Relaxed)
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
        let Ok(metadata) = std::fs::metadata(&index_path) else {
            return false;
        };
        if !metadata.is_file() || (asset_index.size > 0 && metadata.len() != asset_index.size) {
            return false;
        }
        let stamp = crate::core::launcher::launch_state::metadata_stamp(&metadata);
        let cached = stamp.as_ref().and_then(|stamp| {
            ASSET_CANDIDATES.lock().ok().and_then(|cache| {
                cache.get(&index_path).filter(|(saved, _)| saved == stamp).map(|(_, candidates)| candidates.clone())
            })
        });
        let candidates = match cached {
            Some(candidates) => candidates,
            None => {
                let Ok(bytes) = std::fs::read(&index_path) else {
                    return false;
                };
                let Ok(parsed) = parse_asset_index(&bytes) else {
                    return false;
                };
                let candidates = std::sync::Arc::new(parsed);
                if let Some(stamp) = stamp {
                    if let Ok(mut cache) = ASSET_CANDIDATES.lock() {
                        if cache.len() >= 16 { cache.clear(); }
                        cache.insert(index_path, (stamp, candidates.clone()));
                    }
                }
                candidates
            }
        };
        let started = std::time::Instant::now();
        let unique = unique_asset_candidates(&candidates);
        let present = Self::assets_present(&assets_dir.join("objects"), &unique)
            && (!candidates.virtual_assets
                || virtual_assets_present(assets_dir, &asset_index.id, &candidates));
        tracing::info!(target: "launch_timing", "[launch-timing] assets unique={} present={} ms={}", unique.len(), present, started.elapsed().as_millis());
        present
    }

    fn assets_present(objects_dir: &std::path::Path, candidates: &[(u64, String)]) -> bool {
        let missing = std::sync::atomic::AtomicBool::new(false);
        let workers = std::thread::available_parallelism().map_or(1, |count| count.get()).min(8).min(candidates.len().max(1));
        let chunk = candidates.len().div_ceil(workers).max(1);
        std::thread::scope(|scope| {
            for part in candidates.chunks(chunk) {
                let missing = &missing;
                scope.spawn(move || {
                    for (size, hash) in part {
                        if missing.load(std::sync::atomic::Ordering::Relaxed) { return; }
                        let path = objects_dir.join(&hash[..2]).join(hash);
                        let present = std::fs::metadata(&path).is_ok_and(|metadata| metadata.is_file() && (*size == 0 || metadata.len() == *size));
                        if !present {
                            missing.store(true, std::sync::atomic::Ordering::Relaxed);
                            return;
                        }
                    }
                });
            }
        });
        !missing.load(std::sync::atomic::Ordering::Relaxed)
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

static ASSET_CANDIDATES: std::sync::LazyLock<Mutex<std::collections::HashMap<PathBuf, (String, Arc<AssetIndexData>)>>> =
    std::sync::LazyLock::new(Default::default);

#[derive(Debug, Clone)]
struct AssetObject {
    name: String,
    size: u64,
    hash: String,
}

#[derive(Debug, Clone)]
struct AssetIndexData {
    virtual_assets: bool,
    objects: Vec<AssetObject>,
}

fn parse_asset_index(bytes: &[u8]) -> Result<AssetIndexData, ()> {
    #[derive(serde::Deserialize)]
    struct IndexFile {
        #[serde(default, rename = "virtual")]
        virtual_assets: bool,
        objects: std::collections::HashMap<String, IndexObject>,
    }
    #[derive(serde::Deserialize)]
    struct IndexObject {
        hash: String,
        #[serde(default)]
        size: u64,
    }
    let index: IndexFile = serde_json::from_slice(bytes).map_err(|_| ())?;
    let mut objects = Vec::with_capacity(index.objects.len());
    for (name, object) in index.objects {
        if object.hash.len() != 40 || !object.hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(());
        }
        objects.push(AssetObject { name, size: object.size, hash: object.hash });
    }
    objects.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(AssetIndexData { virtual_assets: index.virtual_assets, objects })
}

fn unique_asset_candidates(index: &AssetIndexData) -> Vec<(u64, String)> {
    let mut seen = std::collections::HashSet::with_capacity(index.objects.len());
    let mut candidates = Vec::with_capacity(index.objects.len());
    for object in &index.objects {
        if seen.insert(object.hash.to_ascii_lowercase()) {
            candidates.push((object.size, object.hash.clone()));
        }
    }
    candidates
}

fn virtual_asset_path(assets_dir: &std::path::Path, index_id: &str, name: &str) -> Option<PathBuf> {
    if index_id.is_empty()
        || !index_id.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
        || index_id.contains("..")
        || name.is_empty()
        || name.contains('\\')
        || name.contains(':')
    {
        return None;
    }
    let relative = std::path::Path::new(name);
    if !relative.components().all(|part| matches!(part, std::path::Component::Normal(_))) {
        return None;
    }
    Some(assets_dir.join("virtual").join(index_id).join(relative))
}

fn virtual_assets_present(assets_dir: &std::path::Path, index_id: &str, index: &AssetIndexData) -> bool {
    index.objects.iter().all(|object| {
        let Some(destination) = virtual_asset_path(assets_dir, index_id, &object.name) else {
            return false;
        };
        std::fs::metadata(&destination)
            .is_ok_and(|metadata| metadata.is_file() && (object.size == 0 || metadata.len() == object.size))
    })
}

fn reconstruct_virtual_assets(
    assets_dir: &std::path::Path,
    index_id: &str,
    index: &AssetIndexData,
) -> AppResult<()> {
    for object in &index.objects {
        let destination = virtual_asset_path(assets_dir, index_id, &object.name).ok_or_else(|| {
            AppError::InvalidInput(format!("Caminho de asset legacy inválido: {}", object.name))
        })?;
        if std::fs::metadata(&destination)
            .is_ok_and(|metadata| metadata.is_file() && object.size > 0 && metadata.len() == object.size)
        {
            continue;
        }
        let source = assets_dir.join("objects").join(&object.hash[..2]).join(&object.hash);
        if !source.is_file() {
            return Err(AppError::NotFound(format!(
                "Asset legacy ausente no cache: {}",
                object.name
            )));
        }
        if let Some(parent) = destination.parent() {
            std::fs::create_dir_all(parent)?;
        }
        if destination.exists() {
            std::fs::remove_file(&destination)?;
        }
        std::fs::copy(&source, &destination)?;
    }
    Ok(())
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
                let permanent = matches!(&e, AppError::Http(re) if re.status().is_some_and(|status| {
                    status.is_client_error()
                        && status != reqwest::StatusCode::REQUEST_TIMEOUT
                        && status != reqwest::StatusCode::TOO_MANY_REQUESTS
                }));
                last_err = Some(e);
                if permanent {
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

    let mut resp = match tokio::time::timeout(std::time::Duration::from_secs(20), send(&entry.url).send()).await {
        Ok(result) => result,
        Err(_) => return Err(AppError::Internal(format!("timeout aguardando resposta para {label}"))),
    };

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
            if let Ok(Ok(m_resp)) = tokio::time::timeout(std::time::Duration::from_secs(20), send(&mirror_url).send()).await {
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
    let mut streamed_hasher = (append_offset == 0 && !entry.sha1.is_empty()).then(Sha1::new);
    let start = Instant::now();
    let mut last_report = Instant::now();

    use futures_util::StreamExt;
    use tokio::io::AsyncWriteExt;

    while let Some(chunk) = stream.next().await {
        let chunk =
            chunk.map_err(|e| AppError::Internal(format!("stream error for {}: {}", label, e)))?;
        bytes_downloaded += chunk.len() as u64;
        session_bytes += chunk.len() as u64;
        if let Some(hasher) = streamed_hasher.as_mut() {
            hasher.update(&chunk);
        }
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
        if let Some(hasher) = streamed_hasher {
            let computed = format!("{:x}", hasher.finalize());
            if computed != entry.sha1 {
                tokio::fs::remove_file(path).await?;
                return Err(AppError::Internal(format!(
                    "sha1 mismatch for {}: expected {}, got {}",
                    entry.url, entry.sha1, computed
                )));
            }
        } else {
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

static VERIFIED_FILES: std::sync::LazyLock<Mutex<std::collections::HashSet<String>>> =
    std::sync::LazyLock::new(Default::default);

fn remember_verified_file(key: String) {
    if let Ok(mut cache) = VERIFIED_FILES.lock() {
        if cache.len() >= 8192 { cache.clear(); }
        cache.insert(key);
    }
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
    let stamp = crate::core::launcher::launch_state::metadata_stamp(&metadata).map(|stamp| format!("{stamp}:{}", sha1.to_ascii_lowercase()));
    let receipt = path.with_file_name(format!("{}.luxmc-verified", path.file_name().unwrap_or_default().to_string_lossy()));
    if let Some(stamp) = &stamp {
        let key = format!("{}|{stamp}", path.display());
        if VERIFIED_FILES.lock().is_ok_and(|cache| cache.contains(&key)) { return Ok(true); }
        let saved = tokio::fs::read_to_string(&receipt).await.ok();
        if saved.as_deref().is_some_and(|saved| saved == stamp || saved.starts_with(&format!("{stamp}:"))) {
            remember_verified_file(key);
            return Ok(true);
        }
    }
    let mut file = tokio::fs::File::open(path).await?;
    let mut digest = Sha1::new();
    let mut buffer = [0u8; 65536];
    loop {
        let read = file.read(&mut buffer).await?;
        if read == 0 { break; }
        digest.update(&buffer[..read]);
    }
    let valid = format!("{:x}", digest.finalize()).eq_ignore_ascii_case(sha1);
    if valid {
        if let Some(stamp) = &stamp {
            remember_verified_file(format!("{}|{stamp}", path.display()));
            let temporary = receipt.with_extension(format!("verified-{}", uuid::Uuid::new_v4()));
            if tokio::fs::write(&temporary, stamp).await.is_ok() { let _ = tokio::fs::rename(&temporary, &receipt).await; }
            let _ = tokio::fs::remove_file(temporary).await;
        }
    }
    Ok(valid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[tokio::test]
    async fn permanent_client_error_is_not_retried() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let hits = Arc::new(AtomicUsize::new(0));
        let server_hits = hits.clone();
        let server = tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else { break };
                server_hits.fetch_add(1, Ordering::SeqCst);
                let mut buffer = [0u8; 1024];
                let _ = socket.read(&mut buffer).await;
                let _ = socket.write_all(b"HTTP/1.1 403 Forbidden\r\ncontent-length: 0\r\nconnection: close\r\n\r\n").await;
            }
        });
        let root = tempfile::tempdir().unwrap();
        let manager = DownloadManager::new(reqwest::Client::builder().no_proxy().build().unwrap(), root.path().to_owned());
        let entry = DownloadEntry { url: format!("http://{address}/lib.jar"), size: 10, sha1: String::new() };
        let started = std::time::Instant::now();
        let result = download_file_retry(&manager, &entry, &root.path().join("lib.jar"), "lib.jar").await;
        server.abort();
        assert!(result.is_err());
        assert_eq!(hits.load(Ordering::SeqCst), 1, "403 permanente nao deve ser repetido");
        assert!(started.elapsed() < std::time::Duration::from_secs(5));
    }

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

    #[test]
    fn fast_validation_rejects_truncated_library_and_dedupes_assets() {
        let root = tempfile::tempdir().unwrap();
        let manager = DownloadManager::new(reqwest::Client::new(), root.path().to_owned());
        let detail: VersionDetail = serde_json::from_value(serde_json::json!({
            "id":"fixture", "type":"release",
            "libraries":[{"name":"example:lib:1.0","downloads":{"artifact":{"url":"https://example.com/lib.jar","size":4,"sha1":format!("{:x}", Sha1::digest(b"good"))}}}],
            "assetIndex":{"id":"fixture","url":"https://example.com/index.json","size":0,"totalSize":0}
        })).unwrap();
        let library = lib_path_from_name(&manager.libraries_dir(), "example:lib:1.0");
        std::fs::create_dir_all(library.parent().unwrap()).unwrap();
        std::fs::write(&library, b"goo").unwrap();
        assert!(!manager.fast_validate_version(&detail));
        std::fs::write(&library, b"good").unwrap();
        assert!(manager.fast_validate_version(&detail));
        let hash = format!("{:x}", Sha1::digest(b"asset"));
        let object = manager.assets_dir().join("objects").join(&hash[..2]).join(&hash);
        std::fs::create_dir_all(object.parent().unwrap()).unwrap();
        std::fs::write(&object, b"asset").unwrap();
        let indexes = manager.assets_dir().join("indexes");
        std::fs::create_dir_all(&indexes).unwrap();
        std::fs::write(indexes.join("fixture.json"), serde_json::json!({"objects":{"a":{"hash":hash,"size":5},"b":{"hash":hash,"size":5}}}).to_string()).unwrap();
        assert!(DownloadManager::fast_validate_assets_at(&manager.assets_dir(), &detail));
        std::fs::remove_file(&object).unwrap();
        assert!(!DownloadManager::fast_validate_assets_at(&manager.assets_dir(), &detail));
    }

    #[tokio::test]
    async fn corrupt_asset_index_is_downloaded_again_instead_of_failing_forever() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let index = serde_json::json!({"objects":{}}).to_string();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let hits = Arc::new(AtomicUsize::new(0));
        let server_hits = hits.clone();
        let body = index.clone();
        let server = tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else { break };
                server_hits.fetch_add(1, Ordering::SeqCst);
                let mut buffer = [0u8; 1024];
                let _ = socket.read(&mut buffer).await;
                let response = format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}", body.len(), body);
                let _ = socket.write_all(response.as_bytes()).await;
            }
        });
        let root = tempfile::tempdir().unwrap();
        let manager = DownloadManager::new(reqwest::Client::builder().no_proxy().build().unwrap(), root.path().to_owned());
        let detail: VersionDetail = serde_json::from_value(serde_json::json!({
            "id":"fixture", "type":"release", "libraries":[],
            "assetIndex":{"id":"fixture","url":format!("http://{address}/index.json"),"size":index.len(),"totalSize":0}
        })).unwrap();
        let indexes = manager.assets_dir().join("indexes");
        tokio::fs::create_dir_all(&indexes).await.unwrap();
        tokio::fs::write(indexes.join("fixture.json"), vec![b'x'; index.len()]).await.unwrap();
        manager.download_version(&detail).await.unwrap();
        assert_eq!(tokio::fs::read_to_string(indexes.join("fixture.json")).await.unwrap(), index);
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        manager.download_version(&detail).await.unwrap();
        assert_eq!(hits.load(Ordering::SeqCst), 1, "indice valido em cache nao deve ser baixado de novo");
        server.abort();
    }

    #[tokio::test]
    async fn marker_verified_assets_are_not_rehashed_when_repairing() {
        let root = tempfile::tempdir().unwrap();
        let manager = DownloadManager::new(reqwest::Client::builder().no_proxy().timeout(std::time::Duration::from_millis(50)).build().unwrap(), root.path().to_owned());
        let hash = format!("{:x}", Sha1::digest(b"asset"));
        let index = serde_json::json!({"objects":{"a":{"hash":hash,"size":5}}}).to_string();
        let detail: VersionDetail = serde_json::from_value(serde_json::json!({
            "id":"fixture", "type":"release", "libraries":[],
            "assetIndex":{"id":"fixture","url":"https://example.invalid/index.json","size":index.len(),"totalSize":5}
        })).unwrap();
        let indexes = manager.assets_dir().join("indexes");
        tokio::fs::create_dir_all(&indexes).await.unwrap();
        tokio::fs::write(indexes.join("fixture.json"), &index).await.unwrap();
        let object = manager.assets_dir().join("objects").join(&hash[..2]).join(&hash);
        tokio::fs::create_dir_all(object.parent().unwrap()).await.unwrap();
        tokio::fs::write(&object, b"asset").await.unwrap();
        tokio::fs::write(manager.assets_dir().join(".complete_fixture"), b"1").await.unwrap();
        manager.download_version(&detail).await.unwrap();
        assert!(!object.with_file_name(format!("{hash}.luxmc-verified")).exists());
    }

    #[test]
    #[ignore = "synthetic benchmark: 6000 asset objects"]
    fn benchmark_fast_validate_assets_synthetic() {
        let root = tempfile::tempdir().unwrap();
        let manager = DownloadManager::new(reqwest::Client::new(), root.path().to_owned());
        let mut objects = serde_json::Map::new();
        for index in 0..6000 {
            let content = format!("asset-{index}");
            let hash = format!("{:x}", Sha1::digest(content.as_bytes()));
            let object = manager.assets_dir().join("objects").join(&hash[..2]).join(&hash);
            std::fs::create_dir_all(object.parent().unwrap()).unwrap();
            std::fs::write(&object, &content).unwrap();
            objects.insert(format!("asset/{index}"), serde_json::json!({"hash":hash,"size":content.len()}));
        }
        let index = serde_json::json!({"objects":objects}).to_string();
        let indexes = manager.assets_dir().join("indexes");
        std::fs::create_dir_all(&indexes).unwrap();
        std::fs::write(indexes.join("fixture.json"), &index).unwrap();
        let detail: VersionDetail = serde_json::from_value(serde_json::json!({
            "id":"fixture", "type":"release", "libraries":[],
            "assetIndex":{"id":"fixture","url":"https://example.com/index.json","size":index.len(),"totalSize":0}
        })).unwrap();
        for round in 0..3 {
            let started = std::time::Instant::now();
            assert!(DownloadManager::fast_validate_assets_at(&manager.assets_dir(), &detail));
            println!("assets=6000 round={round} fast_validate_ms={:.2}", started.elapsed().as_secs_f64() * 1000.0);
        }
    }

    #[tokio::test]
    async fn virtual_legacy_assets_are_reconstructed_and_gate_fast_validation() {
        let root = tempfile::tempdir().unwrap();
        let manager = DownloadManager::new(reqwest::Client::new(), root.path().to_owned());
        let hash = format!("{:x}", Sha1::digest(b"lang"));
        let index = serde_json::json!({
            "virtual": true,
            "objects": {"minecraft/lang/en_US.lang": {"hash": hash, "size": 4}}
        })
        .to_string();
        let detail: VersionDetail = serde_json::from_value(serde_json::json!({
            "id":"1.6.4", "type":"release", "libraries":[],
            "assetIndex":{"id":"legacy","url":"https://example.invalid/index.json","size":index.len(),"totalSize":4}
        }))
        .unwrap();
        let indexes = manager.assets_dir().join("indexes");
        tokio::fs::create_dir_all(&indexes).await.unwrap();
        tokio::fs::write(indexes.join("legacy.json"), &index).await.unwrap();
        let object = manager.assets_dir().join("objects").join(&hash[..2]).join(&hash);
        tokio::fs::create_dir_all(object.parent().unwrap()).await.unwrap();
        tokio::fs::write(&object, b"lang").await.unwrap();
        tokio::fs::write(manager.assets_dir().join(".complete_legacy"), b"1").await.unwrap();
        assert!(!DownloadManager::fast_validate_assets_at(&manager.assets_dir(), &detail));
        manager.download_version(&detail).await.unwrap();
        let virtual_file = manager.assets_dir().join("virtual/legacy/minecraft/lang/en_US.lang");
        assert_eq!(tokio::fs::read(&virtual_file).await.unwrap(), b"lang");
        assert!(DownloadManager::fast_validate_assets_at(&manager.assets_dir(), &detail));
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
