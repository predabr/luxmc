use super::{LoaderVersion, PreparedLoader};
use crate::error::{AppError, AppResult};
use serde::Deserialize;
use std::io::{Cursor, Read};
use std::path::Path;

const FORGE_MAVEN: &str = "https://maven.minecraftforge.net";
const MAVEN_REPOS: [&str; 3] = [
    "https://maven.minecraftforge.net",
    "https://libraries.minecraft.net",
    "https://repo1.maven.org/maven2",
];
const FORGE_METADATA: &str =
    "https://maven.minecraftforge.net/net/minecraftforge/forge/maven-metadata.xml";
const FORGE_PROMOTIONS: &str =
    "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json";
static PROMOTIONS_CACHE: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<String, (std::time::Instant, std::collections::HashMap<String, String>)>>> = std::sync::LazyLock::new(Default::default);
static METADATA_CACHE: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<String, (std::time::Instant, String)>>> = std::sync::LazyLock::new(Default::default);

#[derive(Debug, Clone, Deserialize)]
pub struct ForgeArtifact {
    pub path: Option<String>,
    pub url: Option<String>,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ForgeDownloads {
    pub artifact: Option<ForgeArtifact>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ForgeLibrary {
    pub name: String,
    pub downloads: Option<ForgeDownloads>,
    pub url: Option<String>,
    #[serde(default, rename = "clientreq")]
    pub clientreq: Option<bool>,
    #[serde(default)]
    pub natives: Option<std::collections::HashMap<String, String>>,
    #[serde(default)]
    pub rules: Option<Vec<ForgeRule>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ForgeRule {
    pub action: String,
    pub os: Option<ForgeRuleOs>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ForgeRuleOs {
    pub name: Option<String>,
    pub version: Option<String>,
}

fn current_os_name() -> &'static str {
    if cfg!(target_os = "windows") { "windows" } else if cfg!(target_os = "macos") { "osx" } else { "linux" }
}

fn forge_library_applies(lib: &ForgeLibrary, os: &str) -> bool {
    if lib.clientreq == Some(false) { return false; }
    if let Some(rules) = &lib.rules {
        let mut allowed = false;
        for rule in rules {
            let matches = match &rule.os {
                None => true,
                Some(rule_os) => {
                    let name_matches = rule_os.name.as_deref().map_or(true, |name| name == os);
                    let version_matches = rule_os.version.is_none();
                    name_matches && version_matches
                }
            };
            if matches { allowed = rule.action == "allow"; }
        }
        if !allowed { return false; }
    }
    let has_artifact = lib.downloads.as_ref().and_then(|d| d.artifact.as_ref()).is_some();
    !(lib.natives.is_some() && !has_artifact)
}

#[derive(Debug, Clone, Deserialize)]
pub struct ForgeArguments {
    #[serde(default)]
    pub jvm: Vec<serde_json::Value>,
    #[serde(default)]
    pub game: Vec<serde_json::Value>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ForgeVersionJson {
    pub id: String,
    #[serde(rename = "mainClass")]
    pub main_class: String,
    #[serde(default)]
    pub arguments: Option<ForgeArguments>,
    #[serde(default, rename = "minecraftArguments")]
    pub minecraft_arguments: Option<String>,
    #[serde(default)]
    pub libraries: Vec<ForgeLibrary>,
}

#[derive(Debug, Clone, Deserialize)]
struct ForgePromotions {
    #[serde(default)]
    promos: std::collections::HashMap<String, String>,
}

fn versions_from_metadata(metadata: &str, mc_version: &str) -> Vec<String> {
    let prefix = format!("{mc_version}-");
    let mut versions: Vec<String> = metadata.split("<version>").skip(1)
        .filter_map(|entry| entry.split("</version>").next())
        .map(str::trim)
        .filter_map(|version| version.strip_prefix(&prefix).map(str::to_string))
        .collect();
    versions.sort_by_cached_key(|version| std::cmp::Reverse((version_key(version), version.clone())));
    versions
}

fn version_key(version: &str) -> Vec<u64> {
    let mut key = Vec::new();
    let bytes = version.as_bytes();
    let mut start = None;
    for (index, byte) in bytes.iter().enumerate() {
        if byte.is_ascii_digit() {
            if start.is_none() {
                start = Some(index);
            }
        } else if let Some(s) = start.take() {
            key.push(version[s..index].parse::<u64>().unwrap_or(0));
        }
    }
    if let Some(s) = start {
        key.push(version[s..].parse::<u64>().unwrap_or(0));
    }
    key
}

#[allow(dead_code)]
pub(crate) fn compare_loader_versions(a: &str, b: &str) -> std::cmp::Ordering {
    let (key_a, key_b) = (version_key(a), version_key(b));
    key_b
        .cmp(&key_a)
        .then_with(|| b.cmp(a))
}

pub async fn fetch_versions(
    http: &reqwest::Client,
    mc_version: &str,
) -> AppResult<Vec<LoaderVersion>> {
    fetch_versions_from(http, mc_version, FORGE_PROMOTIONS, FORGE_METADATA).await
}

fn game_versions_from_metadata(metadata: &str) -> Vec<String> {
    let mut versions: Vec<String> = Vec::new();
    for entry in metadata.split("<version>").skip(1) {
        let Some(raw) = entry.split("</version>").next().map(str::trim) else { continue };
        let Some((game_version, _)) = raw.split_once('-') else { continue };
        let plausible = game_version.contains('.')
            && game_version.chars().next().is_some_and(|ch| ch.is_ascii_digit())
            && game_version.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_'));
        if plausible && !versions.iter().any(|version| version == game_version) {
            versions.push(game_version.to_owned());
        }
    }
    versions
}

pub(super) async fn supported_game_versions(http: &reqwest::Client) -> AppResult<Vec<String>> {
    let ttl = std::time::Duration::from_secs(1800);
    let cached = METADATA_CACHE.lock().ok().and_then(|cache| cache.get(FORGE_METADATA).cloned())
        .filter(|(at, _)| at.elapsed() < ttl).map(|(_, text)| text);
    let text = match cached {
        Some(text) => text,
        None => {
            let text = http.get(FORGE_METADATA).timeout(std::time::Duration::from_secs(12)).send().await?.error_for_status()?.text().await?;
            if !text.contains("<metadata") || !(text.contains("</metadata>") || text.contains("<metadata/>") || text.contains("<metadata />")) {
                return Err(AppError::InvalidState("O serviço do Forge retornou metadados inválidos. Tente novamente.".into()));
            }
            if let Ok(mut cache) = METADATA_CACHE.lock() {
                cache.retain(|_, (at, _)| at.elapsed() < ttl);
                if cache.len() >= 64 { cache.clear(); }
                cache.insert(FORGE_METADATA.to_owned(), (std::time::Instant::now(), text.clone()));
            }
            text
        }
    };
    let versions = game_versions_from_metadata(&text);
    if versions.is_empty() {
        return Err(AppError::InvalidState("O provedor não informou as versões compatíveis. Tente novamente.".into()));
    }
    Ok(versions)
}

async fn fetch_versions_from(http: &reqwest::Client, mc_version: &str, promotions_url: &str, metadata_url: &str) -> AppResult<Vec<LoaderVersion>> {
    let ttl = std::time::Duration::from_secs(1800);
    let mut versions = Vec::new();
    let mut seen = std::collections::HashSet::new();

    let rec_key = format!("{}-recommended", mc_version);
    let lat_key = format!("{}-latest", mc_version);

    let promos = if let Some((at, cached)) = PROMOTIONS_CACHE.lock().ok().and_then(|cache| cache.get(promotions_url).cloned()) {
        if at.elapsed() < ttl {
            Some(cached)
        } else {
            None
        }
    } else {
        None
    };

    let promos = match promos {
        Some(cached) => Some(cached),
        None => {
            if let Ok(resp) = http.get(promotions_url).timeout(std::time::Duration::from_secs(12)).send().await.and_then(reqwest::Response::error_for_status) {
                if let Ok(data) = resp.json::<ForgePromotions>().await {
                    if let Ok(mut cache) = PROMOTIONS_CACHE.lock() {
                        cache.retain(|_, (at, _)| at.elapsed() < ttl);
                        if cache.len() >= 64 {
                            cache.clear();
                        }
                        cache.insert(promotions_url.to_owned(), (std::time::Instant::now(), data.promos.clone()));
                    }
                    Some(data.promos)
                } else {
                    None
                }
            } else {
                None
            }
        }
    };

    if let Some(promos) = promos {
        if let Some(lat) = promos.get(&lat_key) {
            if seen.insert(lat.clone()) {
                versions.push(LoaderVersion {
                    id: lat.clone(),
                    stable: promos.get(&rec_key) == Some(lat),
                });
            }
        }
        if let Some(rec) = promos.get(&rec_key) {
            if seen.insert(rec.clone()) {
                versions.push(LoaderVersion {
                    id: rec.clone(),
                    stable: true,
                });
            }
        }
    }

    let stale_metadata = METADATA_CACHE
        .lock()
        .ok()
        .and_then(|cache| cache.get(metadata_url).cloned())
        .map(|(_, text)| text);
    let cached_metadata = METADATA_CACHE
        .lock()
        .ok()
        .and_then(|cache| cache.get(metadata_url).cloned())
        .filter(|(at, _)| at.elapsed() < ttl)
        .map(|(_, text)| text);

    let from_cache = cached_metadata.is_some();
    let metadata = match cached_metadata {
        Some(text) => Ok(text),
        None => async {
            let text = http
                .get(metadata_url)
                .timeout(std::time::Duration::from_secs(12))
                .send()
                .await?
                .error_for_status()?
                .text()
                .await?;
            Ok::<_, reqwest::Error>(text)
        }.await,
    };

    match metadata {
        Ok(text) => {
            if !text.contains("<metadata") || !(text.contains("</metadata>") || text.contains("<metadata/>") || text.contains("<metadata />")) {
                if versions.is_empty() { return Err(AppError::InvalidState("O serviço do Forge retornou metadados inválidos. Tente novamente.".into())); }
                return Ok(versions);
            }
            if !from_cache {
                if let Ok(mut cache) = METADATA_CACHE.lock() {
                    cache.retain(|_, (at, _)| at.elapsed() < ttl);
                    if cache.len() >= 64 {
                        cache.clear();
                    }
                    cache.insert(metadata_url.to_owned(), (std::time::Instant::now(), text.clone()));
                }
            }
            for forge_ver in versions_from_metadata(&text, mc_version) {
                if seen.insert(forge_ver.clone()) {
                    versions.push(LoaderVersion {
                        id: forge_ver,
                        stable: true,
                    });
                }
            }
        }
        Err(error) if versions.is_empty() => match stale_metadata {
            Some(text) => {
                for forge_ver in versions_from_metadata(&text, mc_version) {
                    if seen.insert(forge_ver.clone()) {
                        versions.push(LoaderVersion { id: forge_ver, stable: true });
                    }
                }
                if versions.is_empty() { return Err(error.into()); }
            }
            None => return Err(error.into()),
        },
        Err(_) => {}
    }

    Ok(versions)
}

fn extract_installer_maven_files(installer_bytes: &[u8], libraries_dir: &Path) -> AppResult<()> {
    let mut archive = zip::ZipArchive::new(Cursor::new(installer_bytes))
        .map_err(|e| AppError::Internal(format!("Failed to open Forge installer zip: {e}")))?;

    for i in 0..archive.len() {
        if let Ok(mut file) = archive.by_index(i) {
            let name = file.name().unwrap_or_default().to_string();
            if let Some(rel) = name.strip_prefix("maven/") {
                if rel.is_empty() || file.is_dir() {
                    continue;
                }
                let relative = Path::new(rel);
                if relative.components().any(|part| !matches!(part, std::path::Component::Normal(_))) {
                    return Err(AppError::InvalidInput("Unsafe path in Forge installer".into()));
                }
                let dest = libraries_dir.join(relative);
                let mut bytes = Vec::new();
                file.read_to_end(&mut bytes)?;
                if std::fs::read(&dest).is_ok_and(|existing| existing == bytes) { continue; }
                if let Some(parent) = dest.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                let temporary = dest.with_extension(format!("{}.part", uuid::Uuid::new_v4()));
                std::fs::write(&temporary, &bytes)?;
                if let Err(error) = std::fs::rename(&temporary, &dest) {
                    let _ = std::fs::remove_file(&temporary);
                    return Err(error.into());
                }
            }
        }
    }
    Ok(())
}

fn extract_version_json_from_bytes(bytes: &[u8]) -> AppResult<String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))
        .map_err(|e| AppError::Internal(format!("Failed to open Forge installer zip: {e}")))?;

    if let Ok(mut version_file) = archive.by_name("version.json") {
        let mut s = String::new();
        version_file.read_to_string(&mut s)?;
        return Ok(s);
    }

    if let Ok(mut profile_file) = archive.by_name("install_profile.json") {
        let mut raw = String::new();
        profile_file.read_to_string(&mut raw)?;
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) {
            if let Some(info) = value.get("versionInfo") {
                return Ok(info.to_string());
            }
        }
    }

    Err(AppError::Internal(
        "Forge installer sem version.json nem install_profile.json".into(),
    ))
}

fn primary_maven_url(lib: &ForgeLibrary, rel_path: &str) -> String {
    let normalized = rel_path.trim_start_matches('/');
    if let Some(url) = lib
        .url
        .as_deref()
        .map(str::trim)
        .filter(|u| !u.is_empty())
    {
        return format!("{}/{}", url.trim_end_matches('/'), normalized);
    }
    format!("{FORGE_MAVEN}/{normalized}")
}

async fn find_installed_json(
    versions_dir: &Path,
    mc_version: &str,
    chosen_version: &str,
    candidate_ids: &[String],
) -> Option<std::path::PathBuf> {
    for cand in candidate_ids {
        let p = versions_dir.join(cand).join(format!("{cand}.json"));
        if p.exists() {
            return Some(p);
        }
    }

    if !versions_dir.exists() {
        return None;
    }
    let mut entries = tokio::fs::read_dir(versions_dir).await.ok()?;
    while let Ok(Some(entry)) = entries.next_entry().await {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.contains(mc_version)
            && name.contains(chosen_version)
            && name.to_lowercase().contains("forge")
        {
            let cand_file = entry.path().join(format!("{name}.json"));
            if cand_file.exists() {
                return Some(cand_file);
            }
        }
    }
    None
}

fn clean_forge_loader_version(mc_version: &str, raw: &str) -> String {
    let mut version = raw.trim().to_string();
    loop {
        let lower = version.to_ascii_lowercase();
        if lower.starts_with("forge-") || lower.starts_with("forge_") {
            version = version[6..].trim().to_string();
        } else if lower.starts_with("forge")
            && version[5..].chars().next().is_some_and(|ch| ch.is_ascii_digit())
        {
            version = version[5..].trim().to_string();
        } else if let Some(rest) = version.strip_prefix(&format!("{mc_version}-")) {
            version = rest.trim().to_string();
        } else if let Some(rest) = version.strip_suffix(&format!("-{mc_version}")) {
            version = rest.trim().to_string();
        } else {
            break;
        }
    }
    version
}

fn forge_full_version(mc_version: &str, raw: &str) -> String {
    format!("{mc_version}-{}", clean_forge_loader_version(mc_version, raw))
}

fn legacy_java_fixer_needed(mc_version: &str, forge_version: &str) -> bool {
    let mut parts = mc_version.split('.');
    let (Some(1), Some(minor)) = (
        parts.next().and_then(|part| part.parse::<u32>().ok()),
        parts.next().and_then(|part| part.parse::<u32>().ok()),
    ) else {
        return false;
    };
    let patch = parts
        .next()
        .and_then(|part| part.parse::<u32>().ok())
        .unwrap_or(0);
    let build = forge_version
        .rsplit('.')
        .next()
        .and_then(|part| part.parse::<u32>().ok());
    match (minor, patch) {
        (0..=5, _) => true,
        (6, _) => build.is_none_or(|build| build < 1345),
        (7, 0..=2) => true,
        (7, 10) => build.is_none_or(|build| build < 1230),
        _ => false,
    }
}

pub async fn prepare_forge(
    http: &reqwest::Client,
    libraries_dir: &Path,
    mc_version: &str,
    loader_version: Option<&str>,
) -> AppResult<PreparedLoader> {
    let chosen_version = match loader_version.map(str::trim).filter(|version| !version.is_empty()) {
        Some(version) => clean_forge_loader_version(mc_version, version),
        None => {
            let fetch_http = http.clone();
            let fetch_mc = mc_version.to_string();
            super::latest_loader_version(
                libraries_dir,
                format!("forge:{mc_version}"),
                async move { get_latest_loader_version(&fetch_http, &fetch_mc).await },
            ).await?
        }
    };

    let mut full_version = forge_full_version(mc_version, &chosen_version);

    let build_installer_paths = |ver: &str| {
        let url = format!("{}/net/minecraftforge/forge/{}/forge-{}-installer.jar", FORGE_MAVEN, ver, ver);
        let rel = format!("net/minecraftforge/forge/{}/forge-{}-installer.jar", ver, ver);
        (url, libraries_dir.join(&rel))
    };

    let (installer_url, mut installer_dest) = build_installer_paths(&full_version);
    if let Err(first_err) = super::ensure_maven_jar(http, &installer_dest, &installer_url).await {
        let mut candidates = Vec::new();
        let suffixed = format!("{}-{}", full_version, mc_version);
        if !full_version.ends_with(&format!("-{}", mc_version)) {
            candidates.push(suffixed);
        }
        let cached_xml = METADATA_CACHE
            .lock()
            .ok()
            .and_then(|c| c.get(FORGE_METADATA).map(|(_, xml)| xml.clone()));
        let metadata_xml = match cached_xml {
            Some(xml) => Some(xml),
            None => match http.get(FORGE_METADATA).timeout(std::time::Duration::from_secs(12)).send().await {
                Ok(resp) if resp.status().is_success() => resp.text().await.ok(),
                _ => None,
            },
        };
        if let Some(xml) = metadata_xml {
            let prefix = format!("{}-", full_version);
            for raw in xml.split("<version>").skip(1) {
                if let Some((ver, _)) = raw.split_once("</version>") {
                    let ver = ver.trim();
                    if ver.starts_with(&prefix) && !candidates.iter().any(|c| c == ver) {
                        candidates.push(ver.to_string());
                    }
                }
            }
        }
        let mut resolved = false;
        for cand in candidates {
            let (cand_url, cand_dest) = build_installer_paths(&cand);
            if super::ensure_maven_jar(http, &cand_dest, &cand_url).await.is_ok() {
                full_version = cand;
                installer_dest = cand_dest;
                resolved = true;
                break;
            }
        }
        if !resolved {
            if matches!(&first_err, AppError::Http(error) if error.status() == Some(reqwest::StatusCode::NOT_FOUND)) {
                return Err(AppError::InvalidState(format!(
                    "Forge {} para Minecraft {} não está disponível para download. Verifique se a versão do Minecraft e do loader são compatíveis ou escolha outra versão do Forge.",
                    clean_forge_loader_version(mc_version, &chosen_version),
                    mc_version
                )));
            }
            return Err(first_err);
        }
    }

    let data_dir = libraries_dir.parent().unwrap_or(libraries_dir);
    let client_rel = format!(
        "net/minecraftforge/forge/{}/forge-{}-client.jar",
        full_version, full_version
    );
    let client_dest = libraries_dir.join(&client_rel);
    let universal_rel = format!(
        "net/minecraftforge/forge/{}/forge-{}-universal.jar",
        full_version, full_version
    );
    let universal_dest = libraries_dir.join(&universal_rel);
    let installer_marker = installer_dest.with_extension("installed");

    let versions_dir = data_dir.join("versions");
    let candidate_ids = [
        format!("{}-forge{}", mc_version, full_version),
        format!("{}-forge-{}", mc_version, chosen_version),
        format!("{}-forge{}", mc_version, chosen_version),
        format!("forge-{}-{}", mc_version, chosen_version),
        full_version.clone(),
        format!("{}-{}", mc_version, chosen_version),
        format!("forge-{}", chosen_version),
    ];

    let mut installed_json_path =
        find_installed_json(&versions_dir, mc_version, &chosen_version, &candidate_ids).await;

    let already_installed =
        installed_json_path.is_some() && (client_dest.exists() || installer_marker.exists());

    if !already_installed {
        let profiles_file = data_dir.join("launcher_profiles.json");
        if !profiles_file.exists() {
            let _ = tokio::fs::write(&profiles_file, b"{\"profiles\":{}}").await;
        }

        super::installer::run(http, &installer_dest, data_dir, mc_version).await?;
        installed_json_path =
            find_installed_json(&versions_dir, mc_version, &chosen_version, &candidate_ids).await;
    }

    let mut installer_bytes = if already_installed {
        None
    } else {
        let bytes = tokio::fs::read(&installer_dest).await?;
        let extraction_root = libraries_dir.to_path_buf();
        let bytes = tokio::task::spawn_blocking(move || -> AppResult<Vec<u8>> {
            extract_installer_maven_files(&bytes, &extraction_root)?;
            Ok(bytes)
        })
        .await
        .map_err(|error| AppError::Internal(error.to_string()))??;
        Some(bytes)
    };

    let version_json_str = if let Some(ref path) = installed_json_path {
        match tokio::fs::read_to_string(path).await {
            Ok(contents) => contents,
            Err(_) => {
                let bytes = match installer_bytes.take() {
                    Some(bytes) => bytes,
                    None => tokio::fs::read(&installer_dest).await?,
                };
                extract_version_json_from_bytes(&bytes)?
            }
        }
    } else {
        let bytes = match installer_bytes.take() {
            Some(bytes) => bytes,
            None => tokio::fs::read(&installer_dest).await?,
        };
        extract_version_json_from_bytes(&bytes)?
    };

    let version_data: ForgeVersionJson = serde_json::from_str(&version_json_str)
        .map_err(|e| AppError::Internal(format!("Failed to parse Forge version.json: {e}")))?;

    use futures_util::{StreamExt, TryStreamExt};
    let mut classpath_entries = Vec::new();
    let mut downloads = Vec::new();

    for lib in &version_data.libraries {
        if !forge_library_applies(lib, current_os_name()) {
            continue;
        }

        let legacy_self_forge = lib.downloads.is_none()
            && (lib.name.starts_with("net.minecraftforge:forge:")
                || lib.name.starts_with("net.minecraftforge:minecraftforge:"));

        let (mut rel_path_str, primary_url) = if let Some(ref d) = lib.downloads {
            if let Some(ref art) = d.artifact {
                let path = art.path.clone().unwrap_or_else(|| {
                    crate::core::launcher::lib_path_from_name(&std::path::PathBuf::new(), &lib.name)
                        .to_string_lossy()
                        .replace('\\', "/")
                });
                let url = art
                    .url
                    .clone()
                    .filter(|u| !u.trim().is_empty())
                    .unwrap_or_else(|| primary_maven_url(lib, &path));
                (path, url)
            } else {
                let p = crate::core::launcher::lib_path_from_name(&std::path::PathBuf::new(), &lib.name)
                    .to_string_lossy()
                    .replace('\\', "/");
                let u = primary_maven_url(lib, &p);
                (p, u)
            }
        } else {
            let p = crate::core::launcher::lib_path_from_name(&std::path::PathBuf::new(), &lib.name)
                .to_string_lossy()
                .replace('\\', "/");
            let u = primary_maven_url(lib, &p);
            (p, u)
        };

        if legacy_self_forge {
            rel_path_str = universal_rel.clone();
        }

        let relative = Path::new(&rel_path_str);
        if relative.components().any(|part| !matches!(part, std::path::Component::Normal(_))) {
            return Err(AppError::InvalidInput("Unsafe loader library path".into()));
        }
        let dest = libraries_dir.join(relative);

        let mut urls = vec![primary_url.clone()];
        let normalized = rel_path_str.trim_start_matches('/').to_string();
        for repo in MAVEN_REPOS {
            let candidate = format!("{repo}/{normalized}");
            if !urls.contains(&candidate) {
                urls.push(candidate);
            }
        }

        let artifact = lib.downloads.as_ref().and_then(|downloads| downloads.artifact.as_ref());
        let size = artifact.and_then(|entry| entry.size).unwrap_or(0);
        let sha1 = artifact.and_then(|entry| entry.sha1.as_deref()).unwrap_or_default();
        if !classpath_entries.contains(&dest) { downloads.push((dest.clone(), urls, size, sha1.to_string())); classpath_entries.push(dest); }
    }

    futures_util::stream::iter(downloads).map(|(dest,urls,size,sha1)| {
        let http = http.clone();
        async move { crate::core::downloader::ensure_artifact_any(&http, &dest, &urls, size, &sha1).await }
    }).buffer_unordered(crate::core::downloader::max_concurrent_downloads().min(24)).try_collect::<Vec<_>>().await?;

    if !client_dest.exists() && !universal_dest.exists() {
        let unavailable = universal_dest.with_file_name(format!(
            "{}.luxmc-unavailable",
            universal_dest.file_name().unwrap_or_default().to_string_lossy()
        ));
        let negative_fresh = tokio::fs::read_to_string(&unavailable).await.ok()
            .and_then(|saved| saved.trim().parse::<u64>().ok())
            .is_some_and(|expires_at| {
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|now| now.as_secs() < expires_at)
                    .unwrap_or(false)
            });
        if !negative_fresh {
            let universal_url = format!("{}/{}", FORGE_MAVEN, universal_rel);
            match crate::core::downloader::ensure_artifact(http, &universal_dest, &universal_url, 0, "").await {
                Ok(()) => {
                    let _ = tokio::fs::remove_file(&unavailable).await;
                }
                Err(crate::error::AppError::Http(error)) if error.status() == Some(reqwest::StatusCode::NOT_FOUND) => {
                    let expires_at = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|now| now.as_secs() + 24 * 3600)
                        .unwrap_or(0);
                    if let Some(parent) = unavailable.parent() {
                        let _ = tokio::fs::create_dir_all(parent).await;
                    }
                    let _ = tokio::fs::write(&unavailable, expires_at.to_string()).await;
                }
                Err(error) => {
                    tracing::warn!(%error, "Forge universal jar unavailable; continuing without it");
                }
            }
        }
    }
    if client_dest.exists() && !classpath_entries.contains(&client_dest) {
        classpath_entries.push(client_dest);
    } else if universal_dest.exists() && !classpath_entries.contains(&universal_dest) {
        classpath_entries.push(universal_dest);
    }

    let cp_sep = if cfg!(windows) { ";" } else { ":" };
    let lib_dir_str = libraries_dir.to_string_lossy().replace('\\', "/");

    let mut jvm_args = Vec::new();
    if let Some(ref args) = version_data.arguments {
        for arg in &args.jvm {
            match &arg {
                serde_json::Value::String(s) => {
                    let replaced = s
                        .replace("${library_directory}", &lib_dir_str)
                        .replace("${classpath_separator}", cp_sep)
                        .replace("${version_name}", &version_data.id);
                    if crate::core::launcher::jvm_arg_allowed_on_current_os(&replaced) {
                        jvm_args.push(replaced);
                    }
                }
                serde_json::Value::Object(obj) => {
                    if let Some(serde_json::Value::Array(rules)) = obj.get("rules") {
                        if !crate::core::launcher::evaluate_rules(rules) {
                            continue;
                        }
                    }
                    if let Some(serde_json::Value::Array(values)) = obj.get("value") {
                        for v in values {
                            if let Some(s) = v.as_str() {
                                let replaced = s
                                    .replace("${library_directory}", &lib_dir_str)
                                    .replace("${classpath_separator}", cp_sep)
                                    .replace("${version_name}", &version_data.id);
                                if crate::core::launcher::jvm_arg_allowed_on_current_os(&replaced) {
                                    jvm_args.push(replaced);
                                }
                            }
                        }
                    } else if let Some(serde_json::Value::String(s)) = obj.get("value") {
                        let replaced = s
                            .replace("${library_directory}", &lib_dir_str)
                            .replace("${classpath_separator}", cp_sep)
                            .replace("${version_name}", &version_data.id);
                        if crate::core::launcher::jvm_arg_allowed_on_current_os(&replaced) {
                            jvm_args.push(replaced);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    if jvm_args.is_empty() {
        jvm_args.push("-Dforge.enabled=true".to_string());
    }

    jvm_args.retain(|a| !a.starts_with("-Dfml.earlyprogresswindow="));
    jvm_args.push("-Dfml.earlyprogresswindow=false".to_string());
    jvm_args.retain(|a| !a.starts_with("-Dneoforge.earlydisplay="));
    jvm_args.push("-Dneoforge.earlydisplay=false".to_string());
    if !jvm_args.iter().any(|a| a.starts_with("-Dorg.lwjgl.glfw.checkThread0=")) {
        jvm_args.push("-Dorg.lwjgl.glfw.checkThread0=false".to_string());
    }

    let forge_only_version = full_version
        .strip_prefix(&format!("{}-", mc_version))
        .unwrap_or(&full_version);
    if !jvm_args.iter().any(|a| a.contains("fml.forgeVersion") || a.contains("forge.version")) {
        jvm_args.push(format!("-Dfml.forgeVersion={}", forge_only_version));
    }
    if !jvm_args.iter().any(|a| a.contains("fml.mcVersion") || a.contains("minecraft.version")) {
        jvm_args.push(format!("-Dfml.mcVersion={}", mc_version));
    }
    if !jvm_args.iter().any(|a| a.contains("fml.mcpVersion")) {
        jvm_args.push(format!("-Dfml.mcpVersion={}", mc_version));
    }

    let mut found_ignore_list = false;
    for arg in &mut jvm_args {
        if arg.starts_with("-DignoreList=") {
            found_ignore_list = true;
            if !arg.contains(&format!("{}.jar", mc_version)) {
                arg.push_str(&format!(",{}.jar,{}", mc_version, mc_version));
            }
        }
    }
    if !found_ignore_list {
        jvm_args.push(format!("-DignoreList=client-extra,{}.jar,{}", mc_version, mc_version));
    }

    let java_major = crate::core::minecraft::detect_java_major_from_version_id(mc_version);
    if java_major >= 17 {
        if !jvm_args.iter().any(|a| a.contains("java.base/java.lang")) {
            jvm_args.push("--add-opens=java.base/java.lang=ALL-UNNAMED".to_string());
        }
        if !jvm_args.iter().any(|a| a.contains("java.base/java.util")) {
            jvm_args.push("--add-opens=java.base/java.util=ALL-UNNAMED".to_string());
        }
    }

    let mut game_args = Vec::new();
    if let Some(ref args) = version_data.arguments {
        for arg in &args.game {
            match arg {
                serde_json::Value::String(s) => {
                    game_args.push(s.clone());
                }
                serde_json::Value::Object(obj) => {
                    if let Some(serde_json::Value::Array(rules)) = obj.get("rules") {
                        if !crate::core::launcher::evaluate_rules(rules) {
                            continue;
                        }
                    }
                    if let Some(serde_json::Value::Array(values)) = obj.get("value") {
                        for v in values {
                            if let Some(s) = v.as_str() {
                                game_args.push(s.to_string());
                            }
                        }
                    } else if let Some(serde_json::Value::String(s)) = obj.get("value") {
                        game_args.push(s.to_string());
                    }
                }
                _ => {}
            }
        }
    }

    if let Some(ref mc_args) = version_data.minecraft_arguments {
        let parts: Vec<&str> = mc_args.split_whitespace().collect();
        let mut idx = 0;
        while idx < parts.len() {
            let p = parts[idx];
            if p == "--tweakClass" && idx + 1 < parts.len() {
                game_args.push(p.to_string());
                game_args.push(parts[idx + 1].to_string());
                idx += 2;
                continue;
            }
            idx += 1;
        }
    }

    if legacy_java_fixer_needed(mc_version, &chosen_version) {
        if !jvm_args.iter().any(|arg| arg.starts_with("-Djava.util.Arrays.useLegacyMergeSort=")) {
            jvm_args.push("-Djava.util.Arrays.useLegacyMergeSort=true".to_string());
        }
        let fixer_dest = libraries_dir.join(
            "net/minecraftforge/lex/legacyjavafixer/1.0/legacyjavafixer-1.0.jar",
        );
        let fixer_urls = vec![
            format!("{FORGE_MAVEN}/net/minecraftforge/lex/legacyjavafixer/1.0/legacyjavafixer-1.0.jar"),
            "https://files.minecraftforge.net/maven/net/minecraftforge/lex/legacyjavafixer/1.0/legacyjavafixer-1.0.jar".to_string(),
        ];
        match crate::core::downloader::ensure_artifact_any(http, &fixer_dest, &fixer_urls, 0, "").await {
            Ok(()) => {
                if !classpath_entries.contains(&fixer_dest) {
                    classpath_entries.push(fixer_dest);
                }
                let fixer_tweaker = "net.minecraftforge.lex.legacyjavafixer.LegacyJavaFixer";
                if !game_args.iter().any(|arg| arg == fixer_tweaker) {
                    game_args.push("--tweakClass".to_string());
                    game_args.push(fixer_tweaker.to_string());
                }
            }
            Err(error) => {
                tracing::warn!(%error, "LegacyJavaFixer indisponível; Forge legacy pode falhar no Java 8 atual");
            }
        }
    }

    Ok(PreparedLoader {
        native_archives: Vec::new(),
        main_class: version_data.main_class,
        classpath_entries,
        jvm_args,
        game_args,
    })
}

async fn get_latest_loader_version(http: &reqwest::Client, mc_version: &str) -> AppResult<String> {
    let versions = fetch_versions(http, mc_version).await?;
    if let Some(first) = versions.first() {
        return Ok(first.id.clone());
    }

    Err(AppError::NotFound(format!("Forge indisponível para Minecraft {mc_version}")))
}

#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn metadata_outages_are_not_reported_as_incompatibility_and_promotions_remain_a_fallback() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        for (promotions, metadata, expected) in [
            ("503 Unavailable", "503 Unavailable", None),
            ("200 OK", "503 Unavailable", Some(vec!["47.4.10"])),
            ("503 Unavailable", "200 OK", Some(vec!["47.4.11"])),
            ("503 Unavailable", "200 OK", Some(vec![])),
        ] {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let matching = expected.as_ref().is_some_and(|items| !items.is_empty());
            let server = tokio::spawn(async move {
                for (status, body) in [(promotions, r#"{"promos":{"1.20.1-recommended":"47.4.10"}}"#.to_string()), (metadata, format!("<metadata><version>{}</version></metadata>", if matching { "1.20.1-47.4.11" } else { "1.12.2-14.23.5.2860" }))] {
                    let (mut socket, _) = listener.accept().await.unwrap();
                    let mut request = [0; 2048];
                    socket.read(&mut request).await.unwrap();
                    socket.write_all(format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await.unwrap();
                }
            });
            let result = super::fetch_versions_from(&reqwest::Client::new(), "1.20.1", &format!("http://{address}/promotions"), &format!("http://{address}/metadata")).await;
            match expected {
                Some(items) => assert_eq!(result.unwrap().iter().map(|version| version.id.as_str()).collect::<Vec<_>>(), items),
                None => assert!(result.is_err()),
            }
            server.await.unwrap();
        }
    }

    #[test]
    fn installer_extraction_preserves_verified_files_and_repairs_modified_files() {
        use std::io::Write;
        let root = tempfile::tempdir().unwrap();
        let mut archive = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        archive.start_file("maven/example/library.jar", zip::write::SimpleFileOptions::default()).unwrap();
        archive.write_all(b"correct-library").unwrap();
        let bytes = archive.finish().unwrap().into_inner();
        super::extract_installer_maven_files(&bytes, root.path()).unwrap();
        let file = root.path().join("example/library.jar");
        let before = std::fs::metadata(&file).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30));
        super::extract_installer_maven_files(&bytes, root.path()).unwrap();
        assert_eq!(std::fs::metadata(&file).unwrap().modified().unwrap(), before);
        std::fs::write(&file, b"damaged-library").unwrap();
        super::extract_installer_maven_files(&bytes, root.path()).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"correct-library");
    }

    #[test]
    fn legacy_natives_only_and_osx_only_libraries_are_skipped() {
        let json = r#"{"id":"1.6.4-Forge9.11.1.965","mainClass":"net.minecraft.launchwrapper.Launch","libraries":[
            {"name":"net.java.jinput:jinput-platform:2.0.5","natives":{"windows":"natives-windows","linux":"natives-linux","osx":"natives-osx"}},
            {"name":"org.lwjgl.lwjgl:lwjgl-platform:2.9.0","natives":{"windows":"natives-windows"}},
            {"name":"org.lwjgl.lwjgl:lwjgl:2.9.1-nightly-20130708-debug3","rules":[{"action":"allow","os":{"name":"osx","version":"^10\\.5\\.\\d$"}}]},
            {"name":"net.java.jinput:jinput:2.0.5"},
            {"name":"net.minecraftforge:minecraftforge:9.11.1.965","url":"https://maven.minecraftforge.net/"}
        ]}"#;
        let data: super::ForgeVersionJson = serde_json::from_str(json).unwrap();
        for os in ["windows", "linux", "osx"] {
            let kept: Vec<&str> = data.libraries.iter().filter(|lib| super::forge_library_applies(lib, os)).map(|lib| lib.name.as_str()).collect();
            assert_eq!(kept, ["net.java.jinput:jinput:2.0.5", "net.minecraftforge:minecraftforge:9.11.1.965"], "{os}");
        }
    }

    #[test]
    fn legacy_java_fixer_only_for_pre_fix_forge_builds() {
        assert!(super::legacy_java_fixer_needed("1.6.4", "9.11.1.965"));
        assert!(!super::legacy_java_fixer_needed("1.6.4", "9.11.1.1345"));
        assert!(super::legacy_java_fixer_needed("1.7.2", "10.12.2.1121"));
        assert!(super::legacy_java_fixer_needed("1.7.10", "10.13.0.1207"));
        assert!(!super::legacy_java_fixer_needed("1.7.10", "10.13.4.1614"));
        assert!(!super::legacy_java_fixer_needed("1.12.2", "14.23.5.2860"));
        assert!(!super::legacy_java_fixer_needed("1.20.1", "47.4.10"));
    }

    #[test]
    fn normalizes_legacy_forge_version_names() {
        for raw in ["Forge9.11.1.965", "forge-9.11.1.965", "Forge-9.11.1.965", "1.6.4-Forge9.11.1.965", "1.6.4-9.11.1.965", "9.11.1.965"] {
            assert_eq!(super::forge_full_version("1.6.4", raw), "1.6.4-9.11.1.965", "{raw}");
        }
        assert_eq!(super::forge_full_version("1.20.1", "47.4.10"), "1.20.1-47.4.10");
        assert_eq!(super::forge_full_version("1.12.2", "forge-14.23.5.2860"), "1.12.2-14.23.5.2860");
    }

    #[test]
    fn supported_game_versions_come_from_metadata_prefixes() {
        let xml = "<metadata><versions><version>1.12.2-14.23.5.2860</version><version>1.20.1-47.4.20</version><version>1.21.1-52.1.0</version><version>1.21.1-52.1.1</version><version>26.1-60.0.1</version></versions></metadata>";
        assert_eq!(super::game_versions_from_metadata(xml), ["1.12.2", "1.20.1", "1.21.1", "26.1"]);
    }

    #[test]
    fn reads_compact_maven_metadata_without_other_versions() {
        let xml = "<versions><version>1.20.1-47.4.20</version><version>1.21.4-54.1.0</version></versions>";
        assert_eq!(super::versions_from_metadata(xml, "1.21.4"), ["54.1.0"]);
    }

    #[test]
    fn cached_key_sort_matches_compare_loader_versions_and_parses_digits() {
        assert_eq!(super::version_key("47.4.10-beta2"), vec![47, 4, 10, 2]);
        assert_eq!(super::version_key("14.23.5.2860"), vec![14, 23, 5, 2860]);
        let mut expected = vec![
            "47.1.0".to_string(),
            "47.4.9".to_string(),
            "47.4.10".to_string(),
            "47.4.10-rc1".to_string(),
            "47.10.2".to_string(),
            "47.4.2".to_string(),
        ];
        expected.sort_by(|a, b| super::compare_loader_versions(a, b));
        let xml = "<metadata><versions>\
            <version>1.20.1-47.1.0</version>\
            <version>1.20.1-47.4.9</version>\
            <version>1.20.1-47.4.10</version>\
            <version>1.20.1-47.4.10-rc1</version>\
            <version>1.20.1-47.10.2</version>\
            <version>1.20.1-47.4.2</version>\
            </versions></metadata>";
        assert_eq!(super::versions_from_metadata(xml, "1.20.1"), expected);
    }

    #[tokio::test]
    async fn url_keyed_caches_serve_multiple_mc_versions_from_single_fetch() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let mut hits = 0usize;
            for _ in 0..2 {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = [0; 2048];
                let n = socket.read(&mut request).await.unwrap();
                let req = String::from_utf8_lossy(&request[..n]);
                let path = req.lines().next().unwrap().split_whitespace().nth(1).unwrap();
                let body = if path == "/promotions" {
                    r#"{"promos":{"1.20.1-recommended":"47.4.10","1.21.4-latest":"54.1.0"}}"#
                } else {
                    "<metadata><versions><version>1.20.1-47.4.11</version><version>1.21.4-54.1.1</version></versions></metadata>"
                };
                socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await.unwrap();
                hits += 1;
            }
            hits
        });
        let http = reqwest::Client::new();
        let promos = format!("http://{address}/promotions");
        let meta = format!("http://{address}/metadata");
        let v1 = super::fetch_versions_from(&http, "1.20.1", &promos, &meta).await.unwrap();
        let v2 = super::fetch_versions_from(&http, "1.21.4", &promos, &meta).await.unwrap();
        assert_eq!(v1.iter().map(|v| v.id.as_str()).collect::<Vec<_>>(), vec!["47.4.10", "47.4.11"]);
        assert_eq!(v2.iter().map(|v| v.id.as_str()).collect::<Vec<_>>(), vec!["54.1.0", "54.1.1"]);
        assert_eq!(server.await.unwrap(), 2);
    }
}
