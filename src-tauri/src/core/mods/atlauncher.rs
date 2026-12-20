use std::io::Read;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use tokio::io::AsyncWriteExt;

use super::pack_download as pack;
use super::{ModAuthor, ModProjectDetails, ModSearchResult, ModVersion};
use crate::error::{AppError, AppResult};

pub const ATL_CDN_BASE: &str = "https://download.nodecdn.net/containers/atl";
const ATL_CATALOG_URL: &str = "https://download.nodecdn.net/containers/atl/launcher/json/packsnew.json";
const CATALOG_TTL: Duration = Duration::from_secs(15 * 60);
const MAX_DOWNLOAD_BYTES: u64 = 1024 * 1024 * 1024;
const MAX_EXTRACT_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const MAX_EXTRACT_FILES: usize = 20_000;

static CATALOG: OnceLock<tokio::sync::RwLock<Option<(Instant, Arc<Vec<AtlPack>>)>>> = OnceLock::new();

fn catalog_lock() -> &'static tokio::sync::RwLock<Option<(Instant, Arc<Vec<AtlPack>>)>> {
    CATALOG.get_or_init(|| tokio::sync::RwLock::new(None))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AtlPackVersion {
    pub version: String,
    pub minecraft: String,
    #[serde(default)]
    pub is_recommended: Option<bool>,
    #[serde(default)]
    pub published: Option<u64>,
    #[serde(default)]
    pub can_update: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AtlPack {
    pub id: u64,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(rename = "type", default)]
    pub pack_type: String,
    #[serde(default)]
    pub versions: Vec<AtlPackVersion>,
    #[serde(default)]
    pub position: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AtlVersionManifest {
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub minecraft: String,
    #[serde(default)]
    pub no_configs: Option<bool>,
    #[serde(default)]
    pub loader: Option<AtlLoaderConfig>,
    #[serde(default)]
    pub mods: Vec<AtlModEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AtlLoaderConfig {
    #[serde(rename = "type", default)]
    pub loader_type: String,
    #[serde(default)]
    pub metadata: Option<AtlLoaderMetadata>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AtlLoaderMetadata {
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub raw_version: Option<String>,
    #[serde(default)]
    pub loader: Option<String>,
    #[serde(default)]
    pub minecraft: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AtlModEntry {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub file: Option<String>,
    #[serde(default)]
    pub download: Option<String>,
    #[serde(default)]
    pub md5: Option<String>,
    #[serde(default)]
    pub filesize: Option<u64>,
    #[serde(rename = "type", default)]
    pub mod_type: Option<String>,
    #[serde(default)]
    pub client: Option<bool>,
    #[serde(default)]
    pub optional: Option<bool>,
    #[serde(default)]
    pub selected: Option<bool>,
}

#[derive(Debug, Clone)]
pub struct ResolvedAtlFile {
    pub relative_path: String,
    pub filename: String,
    pub url: String,
    pub md5: Option<String>,
    pub size: Option<u64>,
}

/// Exact ATLauncher safe name formula: strip all non-alphanumeric characters from `name`.
/// E.g. `"All The Mods 9"` -> `"AllTheMods9"`.
pub fn safe_name(name: &str) -> String {
    name.chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

pub fn icon_url(pack_name: &str) -> String {
    let safe = safe_name(pack_name).to_ascii_lowercase();
    format!("{ATL_CDN_BASE}/launcher/images/{safe}.png")
}

pub fn configs_json_url(pack_safe_name: &str, version: &str) -> String {
    format!(
        "{ATL_CDN_BASE}/packs/{}/versions/{}/Configs.json",
        urlencoding::encode(pack_safe_name),
        urlencoding::encode(version)
    )
}

pub fn configs_zip_url(pack_safe_name: &str, version: &str) -> String {
    format!(
        "{ATL_CDN_BASE}/packs/{}/versions/{}/Configs.zip",
        urlencoding::encode(pack_safe_name),
        urlencoding::encode(version)
    )
}

pub fn parse_catalog_json(raw: &str) -> AppResult<Vec<AtlPack>> {
    let items: Vec<serde_json::Value> = serde_json::from_str(raw)?;
    let packs = items
        .into_iter()
        .filter_map(|item| serde_json::from_value::<AtlPack>(item).ok())
        .filter(|pack| pack.pack_type.eq_ignore_ascii_case("public") && !pack.versions.is_empty())
        .collect();
    Ok(packs)
}

pub async fn catalog(http: &reqwest::Client) -> AppResult<Arc<Vec<AtlPack>>> {
    let lock = catalog_lock();
    {
        let reader = lock.read().await;
        if let Some((when, packs)) = reader.as_ref() {
            if when.elapsed() < CATALOG_TTL {
                return Ok(packs.clone());
            }
        }
    }

    let mut writer = lock.write().await;
    if let Some((when, packs)) = writer.as_ref() {
        if when.elapsed() < CATALOG_TTL {
            return Ok(packs.clone());
        }
    }

    let text = http
        .get(ATL_CATALOG_URL)
        .timeout(Duration::from_secs(20))
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;

    let packs = parse_catalog_json(&text)?;
    if packs.is_empty() {
        return Err(AppError::InvalidState(
            "O catálogo do ATLauncher respondeu sem pacotes públicos.".into(),
        ));
    }

    let packs = Arc::new(packs);
    *writer = Some((Instant::now(), packs.clone()));
    Ok(packs)
}

fn game_versions(pack: &AtlPack) -> Vec<String> {
    let mut values = Vec::new();
    for version in &pack.versions {
        let mc = version.minecraft.trim();
        if !mc.is_empty() && !values.iter().any(|existing: &String| existing == mc) {
            values.push(mc.to_owned());
        }
    }
    values
}

fn synopsis(pack: &AtlPack) -> String {
    pack.description
        .as_deref()
        .map(str::trim)
        .unwrap_or_default()
        .chars()
        .take(400)
        .collect()
}

fn newest_published(pack: &AtlPack) -> u64 {
    pack.versions.iter().filter_map(|v| v.published).max().unwrap_or(0)
}

pub fn to_search_result(pack: &AtlPack) -> ModSearchResult {
    ModSearchResult {
        slug: safe_name(&pack.name),
        title: pack.name.clone(),
        description: synopsis(pack),
        downloads: 0,
        icon_url: Some(icon_url(&pack.name)),
        banner_url: None,
        author: Some("ATLauncher".into()),
        categories: vec!["modpack".into()],
        versions: game_versions(pack),
        source: "atlauncher".into(),
        source_id: pack.id.to_string(),
        followers: None,
        updated_at: { let ts = newest_published(pack); (ts > 0).then(|| chrono::DateTime::from_timestamp(ts as i64, 0)).flatten().map(|dt| dt.to_rfc3339()) },
        client_side: Some("optional".into()),
        server_side: Some("optional".into()),
    }
}

pub fn matches_pack(pack: &AtlPack, query: &str, mc_version: &str) -> bool {
    if !pack.pack_type.eq_ignore_ascii_case("public") || pack.versions.is_empty() {
        return false;
    }
    let trimmed_query = query.trim();
    if !trimmed_query.is_empty() {
        let needle = trimmed_query.to_lowercase();
        let in_name = pack.name.to_lowercase().contains(&needle);
        let in_safe = safe_name(&pack.name).to_lowercase().contains(&needle);
        let in_desc = pack
            .description
            .as_deref()
            .map(|d| d.to_lowercase().contains(&needle))
            .unwrap_or(false);
        if !in_name && !in_safe && !in_desc {
            return false;
        }
    }
    let trimmed_mc = mc_version.trim();
    if !trimmed_mc.is_empty()
        && !trimmed_mc.eq_ignore_ascii_case("all")
        && trimmed_mc != "Qualquer Versão"
    {
        if !pack.versions.iter().any(|v| v.minecraft.trim() == trimmed_mc) {
            return false;
        }
    }
    true
}

pub fn filter_and_sort<'a>(
    packs: &'a [AtlPack],
    query: &str,
    mc_version: &str,
    limit: u32,
    offset: u32,
    sort_by: Option<&str>,
) -> Vec<ModSearchResult> {
    let mut matched: Vec<&AtlPack> = packs
        .iter()
        .filter(|pack| matches_pack(pack, query, mc_version))
        .collect();

    let trimmed_query = query.trim().to_lowercase();
    match sort_by.unwrap_or("downloads") {
        "newest" | "updated" => {
            matched.sort_by(|left, right| {
                newest_published(right)
                    .cmp(&newest_published(left))
                    .then_with(|| left.position.unwrap_or(u64::MAX).cmp(&right.position.unwrap_or(u64::MAX)))
            });
        }
        "relevance" if !trimmed_query.is_empty() => {
            matched.sort_by(|left, right| {
                let score = |pack: &AtlPack| -> u8 {
                    let lower = pack.name.to_lowercase();
                    if lower == trimmed_query {
                        0
                    } else if lower.starts_with(&trimmed_query) {
                        1
                    } else if lower.contains(&trimmed_query) {
                        2
                    } else {
                        3
                    }
                };
                score(left)
                    .cmp(&score(right))
                    .then_with(|| left.position.unwrap_or(u64::MAX).cmp(&right.position.unwrap_or(u64::MAX)))
            });
        }
        _ => {
            matched.sort_by(|left, right| {
                if !trimmed_query.is_empty() {
                    let left_title = left.name.to_lowercase().contains(&trimmed_query);
                    let right_title = right.name.to_lowercase().contains(&trimmed_query);
                    right_title
                        .cmp(&left_title)
                        .then_with(|| left.position.unwrap_or(u64::MAX).cmp(&right.position.unwrap_or(u64::MAX)))
                } else {
                    left.position
                        .unwrap_or(u64::MAX)
                        .cmp(&right.position.unwrap_or(u64::MAX))
                }
            });
        }
    }

    matched
        .into_iter()
        .skip(offset as usize)
        .take(limit as usize)
        .map(to_search_result)
        .collect()
}

pub async fn search(
    http: &reqwest::Client,
    query: &str,
    mc_version: &str,
    limit: u32,
    offset: u32,
    sort_by: Option<&str>,
) -> AppResult<Vec<ModSearchResult>> {
    let packs = catalog(http).await?;
    Ok(filter_and_sort(&packs, query, mc_version, limit, offset, sort_by))
}

pub fn find_pack<'a>(packs: &'a [AtlPack], project_id: &str) -> Option<&'a AtlPack> {
    let needle = project_id.trim();
    if needle.is_empty() {
        return None;
    }
    if let Ok(id_num) = needle.parse::<u64>() {
        if let Some(pack) = packs.iter().find(|p| p.id == id_num) {
            return Some(pack);
        }
    }
    let safe_needle = safe_name(needle);
    packs.iter().find(|p| {
        safe_name(&p.name).eq_ignore_ascii_case(needle)
            || (!safe_needle.is_empty() && safe_name(&p.name).eq_ignore_ascii_case(&safe_needle))
            || p.name.eq_ignore_ascii_case(needle)
    })
}

pub async fn get_pack(http: &reqwest::Client, project_id: &str) -> AppResult<AtlPack> {
    let packs = catalog(http).await?;
    find_pack(&packs, project_id)
        .cloned()
        .ok_or_else(|| AppError::NotFound(format!("Modpack ATLauncher não encontrado: {project_id}")))
}

pub async fn details(http: &reqwest::Client, project_id: &str) -> AppResult<ModProjectDetails> {
    let pack = get_pack(http, project_id).await?;
    let slug = safe_name(&pack.name);
    let latest_version = pack.versions.first().map(|v| v.version.clone());
    let updated_at = newest_published(&pack)
        .gt(&0)
        .then(|| newest_published(&pack))
        .and_then(|ts| chrono::DateTime::from_timestamp(ts as i64, 0))
        .map(|dt| dt.to_rfc3339());

    Ok(ModProjectDetails {
        id: pack.id.to_string(),
        slug: slug.clone(),
        title: pack.name.clone(),
        description: synopsis(&pack),
        body: pack.description.clone().unwrap_or_default(),
        body_type: "text".into(),
        icon_url: Some(icon_url(&pack.name)),
        downloads: 0,
        followers: None,
        categories: vec!["modpack".into()],
        loaders: Vec::new(),
        game_versions: game_versions(&pack),
        latest_version,
        updated_at,
        created_at: None,
        source: "atlauncher".into(),
        source_url: Some(format!("https://atlauncher.com/pack/{slug}")),
        issues_url: None,
        wiki_url: None,
        discord_url: None,
        donation_url: None,
        author: Some(ModAuthor {
            name: "ATLauncher".into(),
            avatar_url: None,
            role: Some("provider".into()),
        }),
        gallery: Vec::new(),
    })
}

pub fn ordered_versions(pack: &AtlPack) -> Vec<&AtlPackVersion> {
    let mut indexed: Vec<(usize, &AtlPackVersion)> = pack.versions.iter().enumerate().collect();
    if indexed.iter().any(|(_, v)| v.published.is_some()) {
        indexed.sort_by(|(idx_a, a), (idx_b, b)| {
            b.published
                .unwrap_or(0)
                .cmp(&a.published.unwrap_or(0))
                .then_with(|| idx_a.cmp(idx_b))
        });
    }
    indexed.into_iter().map(|(_, v)| v).collect()
}

pub async fn versions(
    http: &reqwest::Client,
    project_id: &str,
    mc_version: &str,
) -> AppResult<Vec<ModVersion>> {
    let pack = get_pack(http, project_id).await?;
    let filter = mc_version.trim();
    let has_filter =
        !filter.is_empty() && !filter.eq_ignore_ascii_case("all") && filter != "Qualquer Versão";

    let items = ordered_versions(&pack)
        .into_iter()
        .filter(|v| !has_filter || v.minecraft.trim() == filter)
        .map(|v| ModVersion {
            id: v.version.clone(),
            name: v.version.clone(),
            version_number: v.version.clone(),
            files: Vec::new(),
            loaders: Vec::new(),
            game_versions: vec![v.minecraft.clone()],
            release_type: Some(
                if v.is_recommended == Some(true) {
                    "release"
                } else {
                    "beta"
                }
                .into(),
            ),
            published_at: v
                .published
                .and_then(|ts| chrono::DateTime::from_timestamp(ts as i64, 0))
                .map(|dt| dt.to_rfc3339()),
        })
        .collect();
    Ok(items)
}

pub async fn fetch_version_manifest(
    http: &reqwest::Client,
    pack_safe_name: &str,
    version: &str,
) -> AppResult<AtlVersionManifest> {
    if pack_safe_name.is_empty()
        || version.is_empty()
        || version.contains('/')
        || version.contains('\\')
        || version.contains("..")
    {
        return Err(AppError::InvalidInput("Versão do ATLauncher inválida".into()));
    }
    let url = configs_json_url(pack_safe_name, version);
    let manifest: AtlVersionManifest = http
        .get(&url)
        .timeout(Duration::from_secs(25))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    Ok(manifest)
}

/// Resolves `(loader, loader_version)` from an ATLauncher version manifest.
pub fn resolve_loader(manifest: &AtlVersionManifest) -> (String, Option<String>) {
    if let Some(loader) = &manifest.loader {
        let kind = match loader.loader_type.trim().to_ascii_lowercase().as_str() {
            "forge" => "forge",
            "neoforge" => "neoforge",
            "fabric" | "legacyfabric" => "fabric",
            "quilt" => "quilt",
            _ => "",
        };
        if !kind.is_empty() {
            let ver = loader.metadata.as_ref().and_then(|m| {
                m.version
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .or_else(|| m.loader.as_deref().filter(|s| !s.trim().is_empty()))
                    .or_else(|| m.raw_version.as_deref().filter(|s| !s.trim().is_empty()))
                    .map(|s| s.trim().to_owned())
            });
            return (kind.to_owned(), ver);
        }
    }

    // Legacy ATLauncher packs declare Forge inside `mods` with `type: "forge"`.
    for entry in &manifest.mods {
        let mod_type = entry.mod_type.as_deref().unwrap_or("").trim().to_ascii_lowercase();
        if matches!(mod_type.as_str(), "forge" | "neoforge" | "fabric" | "quilt") {
            let ver = entry
                .version
                .as_deref()
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(|v| {
                    let prefix = format!("{}-", manifest.minecraft.trim());
                    v.strip_prefix(&prefix).unwrap_or(v).to_owned()
                });
            return (mod_type, ver);
        }
    }

    ("vanilla".into(), None)
}

pub fn resolve_mod_download_url(raw_url: &str, download_mode: Option<&str>) -> Option<String> {
    let trimmed = raw_url.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mode = download_mode.unwrap_or("direct").trim().to_ascii_lowercase();
    match mode.as_str() {
        "browser" => None,
        "server" => {
            if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
                Some(trimmed.to_owned())
            } else {
                Some(format!("{ATL_CDN_BASE}/{}", trimmed.trim_start_matches('/')))
            }
        }
        _ => {
            // "direct" or unspecified
            if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
                Some(trimmed.to_owned())
            } else {
                Some(format!("{ATL_CDN_BASE}/{}", trimmed.trim_start_matches('/')))
            }
        }
    }
}

fn sanitize_filename(raw: &str) -> Option<String> {
    let clean = raw.replace('\\', "/");
    let base = clean.rsplit('/').next()?.trim();
    if base.is_empty() || base == "." || base == ".." || base.contains('\0') {
        return None;
    }
    Some(base.to_owned())
}

pub fn collect_required_files(manifest: &AtlVersionManifest) -> Vec<ResolvedAtlFile> {
    let mut files = Vec::new();
    for entry in &manifest.mods {
        if entry.optional == Some(true) || entry.client == Some(false) {
            continue;
        }
        let mod_type = entry
            .mod_type
            .as_deref()
            .unwrap_or("mods")
            .trim()
            .to_ascii_lowercase();
        if matches!(mod_type.as_str(), "forge" | "jar" | "library") {
            continue;
        }

        let download_mode = entry.download.as_deref().unwrap_or("direct");
        if download_mode.eq_ignore_ascii_case("browser") {
            tracing::warn!(
                mod_name = %entry.name,
                "Skipping ATLauncher browser-only mod download"
            );
            continue;
        }

        let Some(raw_url) = entry.url.as_deref() else {
            continue;
        };
        let Some(url) = resolve_mod_download_url(raw_url, entry.download.as_deref()) else {
            continue;
        };

        let filename = entry
            .file
            .as_deref()
            .and_then(sanitize_filename)
            .or_else(|| sanitize_filename(raw_url));
        let Some(filename) = filename else {
            continue;
        };

        let folder = match mod_type.as_str() {
            "resourcepack" | "texturepack" => "resourcepacks",
            "shaderpack" => "shaderpacks",
            "coremods" => "coremods",
            _ => "mods",
        };
        let relative_path = format!("{folder}/{filename}");
        if pack::relative_path(&relative_path).is_err() {
            tracing::warn!(path = %relative_path, "Skipping unsafe ATLauncher mod path");
            continue;
        }

        files.push(ResolvedAtlFile {
            relative_path,
            filename,
            url,
            md5: entry
                .md5
                .as_deref()
                .map(str::trim)
                .filter(|m| !m.is_empty())
                .map(str::to_owned),
            size: entry.filesize.filter(|&s| s > 0),
        });
    }
    files
}

/// Validates a remote HTTP/HTTPS URL, rejecting credentials, loopback, and private/link-local IPs.
pub fn validate_remote_url(raw: &str) -> AppResult<reqwest::Url> {
    let url = reqwest::Url::parse(raw)
        .map_err(|_| AppError::InvalidInput(format!("URL inválida: {raw}")))?;
    if !matches!(url.scheme(), "https" | "http") {
        return Err(AppError::InvalidInput("Apenas URLs HTTP/HTTPS são permitidas".into()));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(AppError::InvalidInput("URL com credenciais não é permitida".into()));
    }
    let host = url
        .host_str()
        .ok_or_else(|| AppError::InvalidInput("URL sem host".into()))?
        .to_ascii_lowercase();
    if host == "localhost" || host.ends_with(".localhost") || host == "0.0.0.0" {
        return Err(AppError::InvalidInput("Host local não permitido".into()));
    }
    if let Ok(ip) = host.trim_matches(['[', ']']).parse::<std::net::IpAddr>() {
        let forbidden = match ip {
            std::net::IpAddr::V4(v4) => {
                v4.is_loopback()
                    || v4.is_private()
                    || v4.is_link_local()
                    || v4.is_unspecified()
                    || v4.is_broadcast()
            }
            std::net::IpAddr::V6(v6) => {
                v6.is_loopback()
                    || v6.is_unspecified()
                    || (v6.segments()[0] & 0xfe00) == 0xfc00
                    || (v6.segments()[0] & 0xffc0) == 0xfe80
            }
        };
        if forbidden {
            return Err(AppError::InvalidInput("Endereço IP privado não permitido".into()));
        }
    }
    Ok(url)
}

/// Streams a remote file to `target` with cancellation, size limit, and optional MD5 verification.
pub async fn download_file_to_path(
    http: &reqwest::Client,
    url: &str,
    target: &Path,
    expected_md5: Option<&str>,
    cancel: Option<&AtomicBool>,
) -> AppResult<()> {
    let validated = validate_remote_url(url)?;
    pack::cancelled(cancel)?;
    if let Some(parent) = target.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let temp = target.with_extension(format!("luxmc-{}.part", uuid::Uuid::new_v4()));
    let result: AppResult<()> = async {
        let resp = http
            .get(validated)
            .timeout(Duration::from_secs(180))
            .send()
            .await?
            .error_for_status()?;
        if resp.content_length().is_some_and(|len| len > MAX_DOWNLOAD_BYTES) {
            return Err(AppError::InvalidInput("Arquivo excede o limite de 1 GiB".into()));
        }
        let mut stream = resp.bytes_stream();
        let mut out = tokio::fs::File::create(&temp).await?;
        let mut total = 0u64;
        let mut md5_ctx = expected_md5.map(|_| md5::Context::new());
        while let Some(chunk) = stream.next().await {
            pack::cancelled(cancel)?;
            let bytes = chunk?;
            total = total.saturating_add(bytes.len() as u64);
            if total > MAX_DOWNLOAD_BYTES {
                return Err(AppError::InvalidInput("Arquivo excede o limite de 1 GiB".into()));
            }
            if let Some(ctx) = md5_ctx.as_mut() {
                ctx.consume(&bytes);
            }
            out.write_all(&bytes).await?;
        }
        out.flush().await?;
        drop(out);
        if total == 0 {
            return Err(AppError::InvalidState("Arquivo baixado está vazio".into()));
        }
        if let (Some(expected), Some(ctx)) = (expected_md5, md5_ctx) {
            let actual = format!("{:x}", ctx.compute());
            if !actual.eq_ignore_ascii_case(expected.trim()) {
                return Err(AppError::InvalidState(format!(
                    "MD5 inválido (esperado {expected}, obtido {actual})"
                )));
            }
        }
        tokio::fs::rename(&temp, target).await?;
        Ok(())
    }
    .await;
    if result.is_err() {
        let _ = tokio::fs::remove_file(&temp).await;
    }
    result
}

/// Safely extracts a zip archive into `target_dir` with zip-slip, symlink, and zip-bomb protection.
pub fn extract_zip_safely(
    zip_path: &Path,
    target_dir: &Path,
    cancel: Option<&AtomicBool>,
) -> AppResult<Vec<String>> {
    let file = std::fs::File::open(zip_path)?;
    let mut archive = zip::ZipArchive::new(file)?;
    extract_zip_archive_safely(&mut archive, target_dir, cancel)
}

pub fn extract_zip_archive_safely<R: Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<R>,
    target_dir: &Path,
    cancel: Option<&AtomicBool>,
) -> AppResult<Vec<String>> {
    std::fs::create_dir_all(target_dir)?;
    let mut extracted = Vec::new();
    let mut total_bytes: u64 = 0;

    if archive.len() > MAX_EXTRACT_FILES {
        return Err(AppError::InvalidInput(
            "Arquivo compactado excede o limite de arquivos permitidos".into(),
        ));
    }

    for i in 0..archive.len() {
        pack::cancelled(cancel)?;
        let mut entry = archive.by_index(i)?;
        let raw_name = entry.name().unwrap_or_default().replace('\\', "/");
        let trimmed = raw_name.trim_end_matches('/');
        if trimmed.is_empty()
            || trimmed == "."
            || trimmed.starts_with("__MACOSX/")
            || trimmed == "__MACOSX"
        {
            continue;
        }

        // Reject zip entries that are symlinks (POSIX S_IFLNK = 0o120000).
        if let Some(mode) = entry.unix_mode() {
            if (mode & 0o170000) == 0o120000 {
                return Err(AppError::InvalidInput(format!(
                    "Symlink não permitido no arquivo compactado: {raw_name}"
                )));
            }
        }

        // Zip-slip protection via pack_download::destination (validates relative path & symlinks).
        let dest = pack::destination(target_dir, trimmed)?;
        if entry.is_dir() || raw_name.ends_with('/') {
            std::fs::create_dir_all(&dest)?;
            continue;
        }

        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let mut out = std::fs::File::create(&dest)?;
        let written = pack::copy_cancellable(&mut entry, &mut out, cancel)?;
        total_bytes = total_bytes.saturating_add(written);
        if total_bytes > MAX_EXTRACT_BYTES {
            return Err(AppError::InvalidInput(
                "Conteúdo extraído excede o limite de 2 GiB".into(),
            ));
        }
        extracted.push(trimmed.to_owned());
    }
    Ok(extracted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn converts_pack_names_to_exact_atl_safe_name() {
        assert_eq!(safe_name("All The Mods 9"), "AllTheMods9");
        assert_eq!(safe_name("MoonQuest"), "MoonQuest");
        assert_eq!(safe_name("SkyFactory 4: Reloaded!"), "SkyFactory4Reloaded");
        assert_eq!(safe_name("  A-B_C.123  "), "ABC123");
        assert_eq!(
            icon_url("All The Mods 9"),
            "https://download.nodecdn.net/containers/atl/launcher/images/allthemods9.png"
        );
    }

    #[test]
    fn parses_catalog_and_filters_public_packs_with_versions() {
        let raw = r#"[
            {
                "id": 10,
                "name": "All The Mods 9",
                "description": "Kitchen sink pack for 1.20.1",
                "type": "public",
                "position": 2,
                "versions": [
                    { "version": "0.3.2", "minecraft": "1.20.1", "isRecommended": true, "published": 1700000200 },
                    { "version": "0.3.1", "minecraft": "1.20.1", "isRecommended": false, "published": 1700000100 }
                ]
            },
            {
                "id": 11,
                "name": "Private Testing Pack",
                "description": "Hidden",
                "type": "private",
                "position": 1,
                "versions": [
                    { "version": "1.0.0", "minecraft": "1.21.1" }
                ]
            },
            {
                "id": 12,
                "name": "Empty Pack",
                "type": "public",
                "position": 3,
                "versions": []
            },
            {
                "id": 13,
                "name": "Digital Reality",
                "description": "Modern NeoForge modpack",
                "type": "public",
                "position": 1,
                "versions": [
                    { "version": "5.0.1", "minecraft": "1.21.1", "isRecommended": true }
                ]
            }
        ]"#;

        let packs = parse_catalog_json(raw).unwrap();
        assert_eq!(packs.len(), 2);

        // Default popularity sort is ascending by `position`
        let all = filter_and_sort(&packs, "", "", 20, 0, None);
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].title, "Digital Reality");
        assert_eq!(all[0].source, "atlauncher");
        assert_eq!(all[0].source_id, "13");
        assert_eq!(all[0].slug, "DigitalReality");
        assert_eq!(all[1].title, "All The Mods 9");
        assert_eq!(all[1].slug, "AllTheMods9");

        // Query + mc_version filtering
        let filtered = filter_and_sort(&packs, "kitchen sink", "1.20.1", 10, 0, None);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].source_id, "10");

        // Lookup by id and safe_name
        assert_eq!(find_pack(&packs, "10").unwrap().name, "All The Mods 9");
        assert_eq!(find_pack(&packs, "AllTheMods9").unwrap().id, 10);
        assert_eq!(find_pack(&packs, "allthemods9").unwrap().id, 10);
    }

    #[test]
    fn parses_version_manifest_loader_and_download_modes() {
        let json = r#"{
            "version": "5.0.1",
            "minecraft": "1.21.1",
            "noConfigs": false,
            "loader": {
                "type": "NeoForge",
                "metadata": {
                    "version": "21.1.83",
                    "minecraft": "1.21.1"
                }
            },
            "mods": [
                {
                    "name": "Good Server Mod",
                    "url": "packs/DigitalReality/files/1.21.1/good.jar",
                    "file": "good.jar",
                    "download": "server",
                    "type": "mods",
                    "optional": false,
                    "client": true
                },
                {
                    "name": "Direct Full URL Mod",
                    "url": "https://cdn.modrinth.com/data/abc/versions/1/direct.jar",
                    "file": "direct.jar",
                    "download": "direct",
                    "type": "mods",
                    "optional": false
                },
                {
                    "name": "Optional Mod",
                    "url": "packs/DigitalReality/files/opt.jar",
                    "file": "opt.jar",
                    "download": "server",
                    "type": "mods",
                    "optional": true
                },
                {
                    "name": "Browser Only Mod",
                    "url": "https://example.com/browser",
                    "file": "browser.jar",
                    "download": "browser",
                    "type": "mods",
                    "optional": false
                }
            ]
        }"#;

        let manifest: AtlVersionManifest = serde_json::from_str(json).unwrap();
        let (loader, loader_ver) = resolve_loader(&manifest);
        assert_eq!(loader, "neoforge");
        assert_eq!(loader_ver.as_deref(), Some("21.1.83"));

        let files = collect_required_files(&manifest);
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].relative_path, "mods/good.jar");
        assert_eq!(
            files[0].url,
            "https://download.nodecdn.net/containers/atl/packs/DigitalReality/files/1.21.1/good.jar"
        );
        assert_eq!(files[1].relative_path, "mods/direct.jar");
        assert_eq!(
            files[1].url,
            "https://cdn.modrinth.com/data/abc/versions/1/direct.jar"
        );
    }

    #[test]
    fn extract_zip_safely_blocks_zip_slip_traversal() {
        let dir = tempfile::tempdir().unwrap();
        let zip_path = dir.path().join("evil.zip");
        {
            let f = std::fs::File::create(&zip_path).unwrap();
            let mut writer = zip::ZipWriter::new(f);
            let options = zip::write::SimpleFileOptions::default();
            writer.start_file("../../escape.txt", options).unwrap();
            writer.write_all(b"pwned").unwrap();
            writer.finish().unwrap();
        }
        let target = dir.path().join("extract");
        assert!(extract_zip_safely(&zip_path, &target, None).is_err());
        assert!(!dir.path().join("escape.txt").exists());
    }

    #[test]
    fn extract_zip_safely_extracts_valid_configs() {
        let dir = tempfile::tempdir().unwrap();
        let zip_path = dir.path().join("configs.zip");
        {
            let f = std::fs::File::create(&zip_path).unwrap();
            let mut writer = zip::ZipWriter::new(f);
            let options = zip::write::SimpleFileOptions::default();
            writer.start_file("config/test.toml", options).unwrap();
            writer.write_all(b"enabled = true\n").unwrap();
            writer.finish().unwrap();
        }
        let target = dir.path().join("game");
        let extracted = extract_zip_safely(&zip_path, &target, None).unwrap();
        assert_eq!(extracted, vec!["config/test.toml".to_string()]);
        assert_eq!(
            std::fs::read_to_string(target.join("config/test.toml")).unwrap(),
            "enabled = true\n"
        );
    }
}
