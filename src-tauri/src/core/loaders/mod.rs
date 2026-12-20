use serde::{Deserialize, Serialize};

use crate::error::AppResult;

pub mod fabric;
pub mod forge;
pub mod neoforge;
pub mod quilt;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoaderVersion {
    pub id: String,
    pub stable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoaderInstallResult {
    pub loader_version: String,
    pub main_class: String,
    pub libraries: Vec<String>,
}

pub enum LoaderKind {
    Fabric,
    LegacyFabric,
    Babric,
    Forge,
    NeoForge,
    Quilt,
    Paper,
    Vanilla,
    Unknown,
}

#[cfg(test)]
mod additional_loader_tests {
    use super::*;

    #[tokio::test]
    async fn loader_families_keep_separate_cached_profiles_and_pinned_versions() {
        let temporary = tempfile::tempdir().unwrap();
        let root = temporary.path();
        let library = root.join("fixture/library/1/library-1.jar");
        std::fs::create_dir_all(library.parent().unwrap()).unwrap();
        zip::ZipWriter::new(std::fs::File::create(library).unwrap()).finish().unwrap();
        let cache = root.join(".luxmc-fabric");
        std::fs::create_dir_all(&cache).unwrap();
        let http = reqwest::Client::builder().timeout(std::time::Duration::from_millis(50)).build().unwrap();
        for (loader, meta, minecraft) in [("legacyfabric", "https://meta.legacyfabric.net/v2", "1.8.9"), ("babric", "https://meta.babric.glass-launcher.net/v2", "b1.7.3")] {
            let url = format!("{meta}/versions/loader/{minecraft}/0.20.1/profile/json");
            let key = format!("{:016x}.json", xxhash_rust::xxh3::xxh3_64(url.as_bytes()));
            let main = format!("fixture.{loader}.Client");
            std::fs::write(cache.join(key), serde_json::to_vec(&serde_json::json!({"id":"fixture","mainClass":main,"libraries":[{"name":"fixture:library:1"}]})).unwrap()).unwrap();
            let result = prepare_loader(&http, root, loader, minecraft, Some("0.20.1")).await.unwrap();
            assert_eq!(result.main_class, main);
            assert_eq!(result.classpath_entries.len(), 1);
        }
        assert!(fetch_loader_versions(&http, "unknown-loader", "1.21.1").await.is_err());
    }

    #[tokio::test]
    #[ignore = "requires the official Legacy Fabric and Babric endpoints"]
    async fn official_legacy_loader_profiles_prepare_valid_archives() {
        let http = reqwest::Client::builder().user_agent("Luxmc/4.0.0 (+https://github.com/predabr/luxmc)").timeout(std::time::Duration::from_secs(20)).build().unwrap();
        let root = tempfile::tempdir().unwrap();
        for (loader, minecraft) in [("legacyfabric", "1.8.9"), ("babric", "b1.7.3")] {
            let versions = fetch_loader_versions(&http, loader, minecraft).await.unwrap();
            let version = versions.first().unwrap();
            let result = prepare_loader(&http, root.path(), loader, minecraft, Some(&version.id)).await.unwrap();
            assert!(result.main_class.contains("KnotClient"));
            assert!(!result.classpath_entries.is_empty());
            assert!(result.classpath_entries.iter().all(|path| is_valid_jar(path)));
            assert!(result.native_archives.iter().all(|path| is_valid_jar(path)));
            if loader == "legacyfabric" { assert!(!result.native_archives.is_empty()); }
        }
    }
}

impl LoaderKind {
    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "fabric" => LoaderKind::Fabric,
            "legacyfabric" => LoaderKind::LegacyFabric,
            "babric" => LoaderKind::Babric,
            "forge" => LoaderKind::Forge,
            "neoforge" => LoaderKind::NeoForge,
            "quilt" => LoaderKind::Quilt,
            "paper" => LoaderKind::Paper,
            "vanilla" => LoaderKind::Vanilla,
            _ => LoaderKind::Unknown,
        }
    }
}

pub async fn fetch_loader_versions(
    http: &reqwest::Client,
    loader: &str,
    mc_version: &str,
) -> AppResult<Vec<LoaderVersion>> {
    match LoaderKind::from_str(loader) {
        LoaderKind::Fabric => fabric::fetch_versions(http, mc_version).await,
        LoaderKind::LegacyFabric => fabric::fetch_versions_from(http, mc_version, "https://meta.legacyfabric.net/v2").await,
        LoaderKind::Babric => fabric::fetch_versions_from(http, mc_version, "https://meta.babric.glass-launcher.net/v2").await,
        LoaderKind::Forge => forge::fetch_versions(http, mc_version).await,
        LoaderKind::NeoForge => neoforge::fetch_versions(http, mc_version).await,
        LoaderKind::Quilt => quilt::fetch_versions(http, mc_version).await,
        LoaderKind::Paper => paper_versions(http, mc_version).await,
        LoaderKind::Vanilla => Ok(Vec::new()),
        LoaderKind::Unknown => Err(crate::error::AppError::InvalidInput(format!("Loader não suportado: {loader}"))),
    }
}

async fn paper_versions(http: &reqwest::Client, mc_version: &str) -> AppResult<Vec<LoaderVersion>> {
    if mc_version.is_empty() || mc_version.len() > 32 || !mc_version.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte)) {
        return Err(crate::error::AppError::InvalidInput("Versão do Minecraft inválida para Paper.".into()));
    }
    let builds: Vec<serde_json::Value> = http
        .get(format!("https://fill.papermc.io/v3/projects/paper/versions/{mc_version}/builds"))
        .timeout(std::time::Duration::from_secs(20))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    Ok(builds
        .iter()
        .filter(|build| build.get("channel").and_then(|value| value.as_str()) == Some("STABLE"))
        .filter_map(|build| build.get("id").and_then(|value| value.as_u64()))
        .map(|id| LoaderVersion { id: id.to_string(), stable: true })
        .collect())
}

pub async fn supported_game_versions(http: &reqwest::Client, loader: &str) -> AppResult<Option<Vec<String>>> {
    match LoaderKind::from_str(loader) {
        LoaderKind::Fabric => Ok(Some(fabric::supported_game_versions(http, "https://meta.fabricmc.net/v2").await?)),
        LoaderKind::LegacyFabric => Ok(Some(fabric::supported_game_versions(http, "https://meta.legacyfabric.net/v2").await?)),
        LoaderKind::Babric => Ok(Some(fabric::supported_game_versions(http, "https://meta.babric.glass-launcher.net/v2").await?)),
        LoaderKind::Forge => Ok(Some(forge::supported_game_versions(http).await?)),
        LoaderKind::NeoForge => Ok(Some(neoforge::supported_game_versions(http).await?)),
        LoaderKind::Quilt => Ok(Some(quilt::supported_game_versions(http).await?)),
        _ => Ok(None),
    }
}

#[derive(Debug, Clone)]
pub struct PreparedLoader {
    pub main_class: String,
    pub classpath_entries: Vec<std::path::PathBuf>,
    pub native_archives: Vec<std::path::PathBuf>,
    pub jvm_args: Vec<String>,
    pub game_args: Vec<String>,
}

pub fn prepare_loader<'a>(
    http: &'a reqwest::Client,
    libraries_dir: &'a std::path::Path,
    loader: &'a str,
    mc_version: &'a str,
    loader_version: Option<&'a str>,
) -> futures_util::future::BoxFuture<'a, AppResult<PreparedLoader>> {
    match LoaderKind::from_str(loader) {
        LoaderKind::Fabric => Box::pin(fabric::prepare_fabric(http, libraries_dir, mc_version, loader_version)),
        LoaderKind::LegacyFabric => Box::pin(fabric::prepare_from_meta(http, libraries_dir, mc_version, loader_version, "https://meta.legacyfabric.net/v2")),
        LoaderKind::Babric => Box::pin(fabric::prepare_from_meta(http, libraries_dir, mc_version, loader_version, "https://meta.babric.glass-launcher.net/v2")),
        LoaderKind::Forge => Box::pin(forge::prepare_forge(http, libraries_dir, mc_version, loader_version)),
        LoaderKind::Quilt => Box::pin(quilt::prepare_quilt(http, libraries_dir, mc_version, loader_version)),
        LoaderKind::NeoForge => Box::pin(neoforge::prepare_neoforge(http, libraries_dir, mc_version, loader_version)),
        _ => Box::pin(async move { Err(crate::error::AppError::NotFound(format!("Loader '{}' not supported for auto-injection", loader))) }),
    }
}

mod installer;

#[cfg(target_os = "linux")]
mod installer_java;

fn is_valid_jar(path: &std::path::Path) -> bool {
    static VALIDATED: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<std::path::PathBuf, String>>> =
        std::sync::LazyLock::new(Default::default);
    let Ok(meta) = std::fs::metadata(path) else { return false };
    if meta.len() < 22 {
        return false;
    }
    let stamp = crate::core::launcher::launch_state::metadata_stamp(&meta);
    if let Some(stamp) = &stamp {
        if VALIDATED.lock().is_ok_and(|cache| cache.get(path) == Some(stamp)) {
            return true;
        }
    }
    let Ok(file) = std::fs::File::open(path) else { return false };
    let valid = zip::ZipArchive::new(file).is_ok();
    if valid {
        if let Some(stamp) = stamp {
            if let Ok(mut cache) = VALIDATED.lock() {
                if cache.len() > 1024 { cache.clear(); }
                cache.insert(path.to_owned(), stamp);
            }
        }
    }
    valid
}

fn jar_receipt_path(path: &std::path::Path) -> std::path::PathBuf {
    path.with_file_name(format!("{}.luxmc-verified", path.file_name().unwrap_or_default().to_string_lossy()))
}

fn jar_stamp(path: &std::path::Path) -> Option<String> {
    let metadata = std::fs::metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() < 22 {
        return None;
    }
    crate::core::launcher::launch_state::metadata_stamp(&metadata)
}

fn jar_receipt_valid(path: &std::path::Path) -> bool {
    let Some(stamp) = jar_stamp(path) else { return false };
    let Ok(saved) = std::fs::read_to_string(jar_receipt_path(path)) else { return false };
    saved == format!("jar:{stamp}") || saved.starts_with(&format!("{stamp}:"))
}

fn remember_valid_jar(path: &std::path::Path) {
    let Some(stamp) = jar_stamp(path) else { return };
    let receipt = jar_receipt_path(path);
    if std::fs::read_to_string(&receipt).is_ok_and(|saved| saved.starts_with(&format!("{stamp}:"))) {
        return;
    }
    let temporary = receipt.with_extension(format!("verified-{}", uuid::Uuid::new_v4()));
    if std::fs::write(&temporary, format!("jar:{stamp}")).is_ok() {
        let _ = std::fs::rename(&temporary, &receipt);
    }
    let _ = std::fs::remove_file(temporary);
}

async fn ensure_maven_jar(http: &reqwest::Client, path: &std::path::Path, url: &str) -> crate::error::AppResult<()> {
    if jar_receipt_valid(path) {
        return Ok(());
    }
    let checked_path = path.to_path_buf();
    let valid = tokio::task::spawn_blocking(move || is_valid_jar(&checked_path))
        .await
        .unwrap_or(false);
    if valid {
        let receipt_path = path.to_path_buf();
        let _ = tokio::task::spawn_blocking(move || remember_valid_jar(&receipt_path)).await;
        return Ok(());
    }
    if path.exists() {
        tokio::fs::remove_file(path).await?;
    }
    let sha = match http.get(format!("{url}.sha1")).timeout(std::time::Duration::from_secs(6)).send().await {
        Ok(resp) if resp.status().is_success() => {
            if let Ok(bytes) = resp.bytes().await {
                let text = String::from_utf8_lossy(&bytes);
                let hash = text.split_whitespace().next().unwrap_or("").to_owned();
                if hash.len() == 40 && hash.bytes().all(|b| b.is_ascii_hexdigit()) {
                    hash.to_ascii_lowercase()
                } else {
                    String::new()
                }
            } else {
                String::new()
            }
        }
        _ => String::new(),
    };
    crate::core::downloader::ensure_artifact(http, path, url, 0, &sha).await?;
    let receipt_path = path.to_path_buf();
    let _ = tokio::task::spawn_blocking(move || remember_valid_jar(&receipt_path)).await;
    Ok(())
}

#[derive(serde::Serialize, serde::Deserialize)]
struct LatestLoaderCache {
    key: String,
    version: String,
    fetched_at: u64,
}

fn latest_loader_cache_path(libraries_dir: &std::path::Path, key: &str) -> std::path::PathBuf {
    libraries_dir
        .join(".luxmc-loader-versions")
        .join(format!("{:016x}.json", xxhash_rust::xxh3::xxh3_64(key.as_bytes())))
}

fn read_latest_loader_cache(libraries_dir: &std::path::Path, key: &str) -> Option<String> {
    let bytes = std::fs::read(latest_loader_cache_path(libraries_dir, key)).ok()?;
    let cached: LatestLoaderCache = serde_json::from_slice(&bytes).ok()?;
    (cached.key == key && !cached.version.trim().is_empty()).then_some(cached.version)
}

fn write_latest_loader_cache(libraries_dir: &std::path::Path, key: &str, version: &str) {
    if version.trim().is_empty() {
        return;
    }
    let path = latest_loader_cache_path(libraries_dir, key);
    let Some(parent) = path.parent() else { return };
    if std::fs::create_dir_all(parent).is_err() {
        return;
    }
    let fetched_at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    let cached = LatestLoaderCache { key: key.to_owned(), version: version.to_owned(), fetched_at };
    let Ok(bytes) = serde_json::to_vec(&cached) else { return };
    let temporary = path.with_extension(format!("{}.part", uuid::Uuid::new_v4()));
    if std::fs::write(&temporary, bytes).is_ok() {
        let _ = std::fs::rename(&temporary, &path);
    }
    let _ = std::fs::remove_file(temporary);
}

pub(super) async fn latest_loader_version<F>(
    libraries_dir: &std::path::Path,
    key: String,
    fetch: F,
) -> AppResult<String>
where
    F: std::future::Future<Output = AppResult<String>> + Send + 'static,
{
    if let Some(cached) = read_latest_loader_cache(libraries_dir, &key) {
        let libraries_dir = libraries_dir.to_path_buf();
        tokio::spawn(async move {
            if let Ok(version) = fetch.await {
                write_latest_loader_cache(&libraries_dir, &key, &version);
            }
        });
        return Ok(cached);
    }
    let version = fetch.await?;
    write_latest_loader_cache(libraries_dir, &key, &version);
    Ok(version)
}

#[cfg(test)]
mod latest_loader_cache_tests {
    use super::*;

    #[tokio::test]
    async fn cached_latest_version_is_used_immediately_and_refreshed_in_background() {
        let root = tempfile::tempdir().unwrap();
        let key = "fabric:https://meta.fabricmc.net/v2:1.21.1".to_string();
        let first = latest_loader_version(root.path(), key.clone(), async { Ok("0.16.0".to_string()) }).await.unwrap();
        assert_eq!(first, "0.16.0");
        let started = std::time::Instant::now();
        let second = latest_loader_version(root.path(), key.clone(), async {
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            Ok("0.16.1".to_string())
        }).await.unwrap();
        assert_eq!(second, "0.16.0");
        assert!(started.elapsed() < std::time::Duration::from_millis(100));
        for _ in 0..50 {
            if read_latest_loader_cache(root.path(), &key).as_deref() == Some("0.16.1") { break; }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        assert_eq!(read_latest_loader_cache(root.path(), &key).as_deref(), Some("0.16.1"));
        let offline = latest_loader_version(root.path(), key, async {
            Err(crate::error::AppError::Internal("offline".into()))
        }).await.unwrap();
        assert_eq!(offline, "0.16.1");
    }

    #[tokio::test]
    async fn maven_jar_receipt_invalidates_when_the_jar_changes() {
        use std::io::Write;
        let root = tempfile::tempdir().unwrap();
        let jar = root.path().join("library.jar");
        let mut writer = zip::ZipWriter::new(std::fs::File::create(&jar).unwrap());
        writer.start_file("fixture.txt", zip::write::SimpleFileOptions::default()).unwrap();
        writer.write_all(b"fixture").unwrap();
        writer.finish().unwrap();
        let http = reqwest::Client::builder().no_proxy().timeout(std::time::Duration::from_millis(50)).build().unwrap();
        ensure_maven_jar(&http, &jar, "https://example.invalid/library.jar").await.unwrap();
        for _ in 0..50 {
            if jar_receipt_valid(&jar) { break; }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        assert!(jar_receipt_valid(&jar));
        ensure_maven_jar(&http, &jar, "https://example.invalid/library.jar").await.unwrap();
        let modified = std::fs::metadata(&jar).unwrap().modified().unwrap();
        std::fs::write(&jar, vec![b'x'; std::fs::metadata(&jar).unwrap().len() as usize]).unwrap();
        std::fs::File::options().write(true).open(&jar).unwrap()
            .set_times(std::fs::FileTimes::new().set_modified(modified + std::time::Duration::from_secs(1))).unwrap();
        assert!(!jar_receipt_valid(&jar));
        assert!(ensure_maven_jar(&http, &jar, "https://example.invalid/library.jar").await.is_err());
    }
}

#[cfg(test)]
mod jar_validation_cache_tests {
    #[test]
    fn changed_jar_is_revalidated_instead_of_trusting_the_cache() {
        let temporary = tempfile::tempdir().unwrap();
        let jar = temporary.path().join("library.jar");
        zip::ZipWriter::new(std::fs::File::create(&jar).unwrap()).finish().unwrap();
        assert!(super::is_valid_jar(&jar));
        assert!(super::is_valid_jar(&jar));
        std::fs::write(&jar, b"not a zip archive, definitely longer than twenty-two bytes").unwrap();
        assert!(!super::is_valid_jar(&jar));
        assert!(!super::is_valid_jar(&temporary.path().join("missing.jar")));
    }
}
