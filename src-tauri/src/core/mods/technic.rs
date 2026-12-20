use std::collections::HashMap;
use std::io::Read;
use std::path::Path;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use futures_util::future::join_all;
use serde::{Deserialize, Serialize};

use super::atlauncher::{extract_zip_safely, validate_remote_url};
use super::{ModAuthor, ModGalleryImage, ModProjectDetails, ModSearchResult, ModVersion};
use crate::error::{AppError, AppResult};

const TECHNIC_API: &str = "https://api.technicpack.net";
const TECHNIC_BUILD: &str = "luxmc";
const DETAIL_CACHE_TTL: Duration = Duration::from_secs(15 * 60);

static DETAIL_CACHE: OnceLock<tokio::sync::RwLock<HashMap<String, (Instant, TechnicPackDetail)>>> =
    OnceLock::new();

fn detail_cache() -> &'static tokio::sync::RwLock<HashMap<String, (Instant, TechnicPackDetail)>> {
    DETAIL_CACHE.get_or_init(|| tokio::sync::RwLock::new(HashMap::new()))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TechnicListResponse {
    #[serde(default)]
    pub modpacks: Vec<TechnicListEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TechnicListEntry {
    #[serde(default)]
    pub id: serde_json::Value,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub slug: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub icon_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TechnicMedia {
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub md5: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TechnicPackDetail {
    #[serde(default)]
    pub id: serde_json::Value,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub user: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub platform_url: Option<String>,
    #[serde(default)]
    pub solder: Option<String>,
    #[serde(default)]
    pub minecraft: Option<String>,
    #[serde(default)]
    pub installs: Option<u64>,
    #[serde(default)]
    pub runs: Option<u64>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub tags: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub icon: Option<TechnicMedia>,
    #[serde(default)]
    pub logo: Option<TechnicMedia>,
    #[serde(default)]
    pub background: Option<TechnicMedia>,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolderPackInfo {
    #[serde(default)]
    pub recommended: Option<String>,
    #[serde(default)]
    pub latest: Option<String>,
    #[serde(default)]
    pub builds: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolderBuildInfo {
    #[serde(default)]
    pub minecraft: Option<String>,
    #[serde(default)]
    pub forge: Option<String>,
    #[serde(default)]
    pub java: Option<String>,
    #[serde(default)]
    pub mods: Vec<SolderModEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolderModEntry {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub md5: Option<String>,
    #[serde(default)]
    pub filesize: Option<u64>,
    #[serde(default)]
    pub url: Option<String>,
}

pub fn valid_slug(slug: &str) -> bool {
    let trimmed = slug.trim();
    !trimmed.is_empty()
        && trimmed.len() <= 128
        && trimmed != "."
        && trimmed != ".."
        && !trimmed.contains("..")
        && trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
}

pub fn valid_version(version: &str) -> bool {
    let trimmed = version.trim();
    !trimmed.is_empty()
        && trimmed.len() <= 128
        && !trimmed.contains('/')
        && !trimmed.contains('\\')
        && !trimmed.contains("..")
        && !trimmed.contains('?')
        && !trimmed.contains('#')
        && !trimmed.chars().any(char::is_control)
}

pub fn normalize_solder_base(raw: &str) -> AppResult<String> {
    let trimmed = raw.trim();
    let validated = validate_remote_url(trimmed)?;
    let mut base = validated.to_string();
    if !base.ends_with('/') {
        base.push('/');
    }
    Ok(base)
}

pub fn to_search_result(entry: &TechnicListEntry) -> ModSearchResult {
    ModSearchResult {
        slug: entry.slug.clone(),
        title: if entry.name.trim().is_empty() {
            entry.slug.clone()
        } else {
            entry.name.clone()
        },
        description: String::new(),
        downloads: 0,
        icon_url: entry
            .icon_url
            .as_deref()
            .map(str::trim)
            .filter(|u| !u.is_empty())
            .map(str::to_owned),
        banner_url: None,
        author: None,
        categories: vec!["modpack".into()],
        versions: Vec::new(),
        source: "technic".into(),
        source_id: entry.slug.clone(),
        followers: None,
        updated_at: None,
        client_side: Some("optional".into()),
        server_side: Some("optional".into()),
    }
}

pub fn apply_detail_to_search_result(item: &mut ModSearchResult, detail: &TechnicPackDetail) {
    item.downloads = detail.installs.or(detail.runs).unwrap_or(0);

    if let Some(desc) = detail
        .description
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        item.description = desc.chars().take(400).collect();
    }

    if let Some(author) = detail
        .user
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        item.author = Some(author.to_owned());
    }

    if let Some(mc) = detail
        .minecraft
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        item.versions = vec![mc.to_owned()];
    }

    if let Some(bg) = detail
        .background
        .as_ref()
        .and_then(|m| m.url.as_deref())
        .map(str::trim)
        .filter(|u| !u.is_empty())
    {
        item.banner_url = Some(bg.to_owned());
    }

    if item.icon_url.is_none() {
        item.icon_url = detail
            .icon
            .as_ref()
            .and_then(|m| m.url.as_deref())
            .map(str::trim)
            .filter(|u| !u.is_empty())
            .or_else(|| {
                detail
                    .logo
                    .as_ref()
                    .and_then(|m| m.url.as_deref())
                    .map(str::trim)
                    .filter(|u| !u.is_empty())
            })
            .map(str::to_owned);
    }
}

pub async fn search(
    http: &reqwest::Client,
    query: &str,
    limit: u32,
    offset: u32,
) -> AppResult<Vec<ModSearchResult>> {
    let trimmed = query.trim();
    let url = if trimmed.is_empty() {
        format!("{TECHNIC_API}/trending?build={TECHNIC_BUILD}")
    } else {
        format!(
            "{TECHNIC_API}/search?q={}&build={TECHNIC_BUILD}",
            urlencoding::encode(trimmed)
        )
    };

    let resp: TechnicListResponse = http
        .get(&url)
        .timeout(Duration::from_secs(15))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let base_results: Vec<ModSearchResult> = resp
        .modpacks
        .into_iter()
        .filter(|entry| !entry.slug.trim().is_empty())
        .skip(offset as usize)
        .take(limit as usize)
        .map(|entry| to_search_result(&entry))
        .collect();

    let hydrated = join_all(base_results.into_iter().map(|mut item| async move {
        if let Ok(detail) = fetch_pack_detail(http, &item.slug).await {
            apply_detail_to_search_result(&mut item, &detail);
        }
        item
    }))
    .await;

    Ok(hydrated)
}

pub async fn fetch_pack_detail(
    http: &reqwest::Client,
    slug: &str,
) -> AppResult<TechnicPackDetail> {
    if !valid_slug(slug) {
        return Err(AppError::InvalidInput(format!("Slug Technic inválido: {slug}")));
    }
    let cache_key = slug.trim().to_ascii_lowercase();
    {
        let cache = detail_cache().read().await;
        if let Some((cached_at, cached)) = cache.get(&cache_key) {
            if cached_at.elapsed() < DETAIL_CACHE_TTL {
                return Ok(cached.clone());
            }
        }
    }

    let url = format!(
        "{TECHNIC_API}/modpack/{}?build={TECHNIC_BUILD}",
        urlencoding::encode(slug.trim())
    );
    let detail: TechnicPackDetail = http
        .get(&url)
        .timeout(Duration::from_secs(20))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    if let Some(err) = detail.error.as_deref().filter(|s| !s.trim().is_empty()) {
        return Err(AppError::NotFound(format!("Modpack Technic não encontrado: {err}")));
    }
    if detail.name.trim().is_empty() {
        return Err(AppError::NotFound(format!(
            "Modpack Technic não encontrado: {slug}"
        )));
    }

    {
        let mut cache = detail_cache().write().await;
        if cache.len() > 256 {
            cache.retain(|_, (cached_at, _)| cached_at.elapsed() < DETAIL_CACHE_TTL);
        }
        cache.insert(cache_key, (Instant::now(), detail.clone()));
    }

    Ok(detail)
}

pub async fn fetch_solder_pack(
    http: &reqwest::Client,
    solder_url: &str,
    slug: &str,
) -> AppResult<SolderPackInfo> {
    if !valid_slug(slug) {
        return Err(AppError::InvalidInput("Slug Technic inválido".into()));
    }
    let base = normalize_solder_base(solder_url)?;
    let url = format!("{base}modpack/{}", urlencoding::encode(slug.trim()));
    let info: SolderPackInfo = http
        .get(&url)
        .timeout(Duration::from_secs(15))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    Ok(info)
}

pub async fn fetch_solder_build(
    http: &reqwest::Client,
    solder_url: &str,
    slug: &str,
    version_id: &str,
) -> AppResult<SolderBuildInfo> {
    if !valid_slug(slug) || !valid_version(version_id) {
        return Err(AppError::InvalidInput("Versão Solder Technic inválida".into()));
    }
    let base = normalize_solder_base(solder_url)?;
    let url = format!(
        "{base}modpack/{}/{}",
        urlencoding::encode(slug.trim()),
        urlencoding::encode(version_id.trim())
    );
    let build: SolderBuildInfo = http
        .get(&url)
        .timeout(Duration::from_secs(20))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    Ok(build)
}

pub fn detail_to_project_details(detail: &TechnicPackDetail) -> ModProjectDetails {
    let slug = detail.name.clone();
    let title = detail
        .display_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&detail.name)
        .to_owned();
    let full_desc = detail.description.as_deref().unwrap_or_default().trim().to_owned();
    let short_desc: String = full_desc.chars().take(400).collect();

    let icon_url = detail
        .icon
        .as_ref()
        .and_then(|m| m.url.as_deref())
        .filter(|u| !u.trim().is_empty())
        .or_else(|| {
            detail
                .logo
                .as_ref()
                .and_then(|m| m.url.as_deref())
                .filter(|u| !u.trim().is_empty())
        })
        .map(str::to_owned);

    let mut gallery = Vec::new();
    if let Some(bg) = detail
        .background
        .as_ref()
        .and_then(|m| m.url.as_deref())
        .filter(|u| !u.trim().is_empty())
    {
        gallery.push(ModGalleryImage {
            url: bg.to_owned(),
            thumbnail_url: None,
            title: Some("Background".into()),
            description: None,
        });
    }
    if let Some(logo) = detail
        .logo
        .as_ref()
        .and_then(|m| m.url.as_deref())
        .filter(|u| !u.trim().is_empty())
    {
        gallery.push(ModGalleryImage {
            url: logo.to_owned(),
            thumbnail_url: None,
            title: Some("Logo".into()),
            description: None,
        });
    }

    let mut categories: Vec<String> = detail
        .tags
        .as_deref()
        .unwrap_or_default()
        .split(',')
        .map(|tag| tag.trim().to_lowercase().replace(' ', "-"))
        .filter(|tag| !tag.is_empty())
        .collect();
    if categories.is_empty() {
        categories.push("modpack".into());
    }

    let game_versions: Vec<String> = detail
        .minecraft
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| vec![s.to_owned()])
        .unwrap_or_default();

    ModProjectDetails {
        id: slug.clone(),
        slug: slug.clone(),
        title,
        description: short_desc,
        body: full_desc,
        body_type: "text".into(),
        icon_url,
        downloads: detail.installs.or(detail.runs).unwrap_or(0),
        followers: None,
        categories,
        loaders: Vec::new(),
        game_versions,
        latest_version: detail
            .version
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned),
        updated_at: None,
        created_at: None,
        source: "technic".into(),
        source_url: detail
            .platform_url
            .clone()
            .or_else(|| Some(format!("https://www.technicpack.net/modpack/{slug}"))),
        issues_url: None,
        wiki_url: None,
        discord_url: None,
        donation_url: None,
        author: detail
            .user
            .as_deref()
            .map(str::trim)
            .filter(|u| !u.is_empty())
            .map(|name| ModAuthor {
                name: name.to_owned(),
                avatar_url: None,
                role: Some("creator".into()),
            }),
        gallery,
    }
}

pub async fn details(http: &reqwest::Client, slug: &str) -> AppResult<ModProjectDetails> {
    let detail = fetch_pack_detail(http, slug).await?;
    Ok(detail_to_project_details(&detail))
}

pub fn versions_from_solder_or_detail(
    detail: &TechnicPackDetail,
    solder_info: Option<&SolderPackInfo>,
) -> Vec<ModVersion> {
    let game_versions: Vec<String> = detail
        .minecraft
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| vec![s.to_owned()])
        .unwrap_or_default();

    if let Some(solder) = solder_info {
        if !solder.builds.is_empty() {
            let recommended = solder.recommended.as_deref();
            return solder
                .builds
                .iter()
                .rev()
                .map(|build| {
                    let release_type = if recommended == Some(build.as_str()) {
                        "release"
                    } else {
                        "beta"
                    };
                    ModVersion {
                        id: build.clone(),
                        name: build.clone(),
                        version_number: build.clone(),
                        files: Vec::new(),
                        loaders: Vec::new(),
                        game_versions: game_versions.clone(),
                        release_type: Some(release_type.into()),
                        published_at: None,
                    }
                })
                .collect();
        }
    }

    let fallback_version = detail
        .version
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("latest")
        .to_owned();

    vec![ModVersion {
        id: fallback_version.clone(),
        name: fallback_version.clone(),
        version_number: fallback_version,
        files: Vec::new(),
        loaders: Vec::new(),
        game_versions,
        release_type: Some("release".into()),
        published_at: None,
    }]
}

pub async fn versions(
    http: &reqwest::Client,
    slug: &str,
    _mc_version: &str,
) -> AppResult<Vec<ModVersion>> {
    let detail = fetch_pack_detail(http, slug).await?;
    let solder_info = if let Some(solder_url) = detail
        .solder
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        match fetch_solder_pack(http, solder_url, &detail.name).await {
            Ok(info) => Some(info),
            Err(err) => {
                tracing::warn!(slug = %detail.name, error = %err, "Failed to query Technic Solder builds; falling back to detail version");
                None
            }
        }
    } else {
        None
    };

    Ok(versions_from_solder_or_detail(&detail, solder_info.as_ref()))
}

/// Parses a Minecraft/loader `version.json` (from `bin/version.json` or inside `bin/modpack.jar`)
/// and returns `(detected_minecraft, detected_loader, detected_loader_version)`.
pub fn parse_version_json(raw: &str) -> (Option<String>, Option<String>, Option<String>) {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) else {
        return (None, None, None);
    };

    let mc = val
        .get("inheritsFrom")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);

    let id = val
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    let id_lower = id.to_ascii_lowercase();

    // Check libraries first for precise Maven coordinate version extraction
    if let Some(libs) = val.get("libraries").and_then(|v| v.as_array()) {
        for lib in libs {
            let Some(name) = lib.get("name").and_then(|v| v.as_str()) else {
                continue;
            };
            let parts: Vec<&str> = name.split(':').collect();
            if parts.len() < 3 {
                continue;
            }
            let (group, artifact, ver) = (parts[0], parts[1], parts[2]);
            if group == "net.neoforged" && (artifact == "neoforge" || artifact == "forge") {
                return (mc, Some("neoforge".into()), Some(ver.to_owned()));
            }
            if group == "net.minecraftforge" && (artifact == "forge" || artifact == "fmlloader") {
                let cleaned = mc
                    .as_deref()
                    .and_then(|m| ver.strip_prefix(&format!("{m}-")))
                    .unwrap_or(ver)
                    .to_owned();
                return (mc, Some("forge".into()), Some(cleaned));
            }
            if group == "net.fabricmc" && artifact == "fabric-loader" {
                return (mc, Some("fabric".into()), Some(ver.to_owned()));
            }
            if group == "org.quiltmc" && artifact == "quilt-loader" {
                return (mc, Some("quilt".into()), Some(ver.to_owned()));
            }
        }
    }

    // Fallback to `id` string heuristics (e.g. "1.12.2-forge1.12.2-14.23.5.2859")
    if id_lower.contains("neoforge") {
        let ver = id.rsplit('-').next().filter(|s| !s.is_empty()).map(str::to_owned);
        return (mc, Some("neoforge".into()), ver);
    }
    if id_lower.contains("forge") {
        let ver = id.rsplit('-').next().filter(|s| !s.is_empty()).map(str::to_owned);
        return (mc, Some("forge".into()), ver);
    }
    if id_lower.contains("fabric") {
        let ver = id.split('-').nth(2).filter(|s| !s.is_empty()).map(str::to_owned);
        return (mc, Some("fabric".into()), ver);
    }
    if id_lower.contains("quilt") {
        let ver = id.split('-').nth(2).filter(|s| !s.is_empty()).map(str::to_owned);
        return (mc, Some("quilt".into()), ver);
    }

    (mc, None, None)
}

/// Inspects extracted `game_dir` (`bin/version.json`, `bin/modpack.jar`, `mods/`) to detect
/// `(mc_version, loader, loader_version)`.
pub fn detect_loader_from_game_dir(
    game_dir: &Path,
    hint_mc: Option<&str>,
) -> (String, String, Option<String>) {
    let mut detected_mc = hint_mc
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);

    // 1. Check `bin/version.json`
    let version_json_path = game_dir.join("bin").join("version.json");
    if let Ok(raw) = std::fs::read_to_string(&version_json_path) {
        let (mc, loader, loader_ver) = parse_version_json(&raw);
        if detected_mc.is_none() {
            detected_mc = mc;
        }
        if let Some(loader) = loader {
            return (
                detected_mc.unwrap_or_else(|| "1.12.2".into()),
                loader,
                loader_ver,
            );
        }
    }

    // 2. Check inside `bin/modpack.jar` for `version.json` or Forge/Fabric markers
    let modpack_jar = game_dir.join("bin").join("modpack.jar");
    if modpack_jar.is_file() {
        if let Ok(file) = std::fs::File::open(&modpack_jar) {
            if let Ok(mut archive) = zip::ZipArchive::new(file) {
                if let Ok(mut entry) = archive.by_name("version.json") {
                    let mut buf = String::new();
                    if entry.read_to_string(&mut buf).is_ok() {
                        let (mc, loader, loader_ver) = parse_version_json(&buf);
                        if detected_mc.is_none() {
                            detected_mc = mc;
                        }
                        if let Some(loader) = loader {
                            return (
                                detected_mc.unwrap_or_else(|| "1.12.2".into()),
                                loader,
                                loader_ver,
                            );
                        }
                    }
                }
                let has_forge_marker = (0..archive.len()).any(|idx| {
                    archive
                        .by_index(idx)
                        .ok()
                        .map(|e| {
                            let name = e.name().unwrap_or_default();
                            name.starts_with("net/minecraftforge/")
                                || name.starts_with("cpw/mods/fml/")
                                || name == "forgeversion.properties"
                        })
                        .unwrap_or(false)
                });
                if has_forge_marker {
                    return (
                        detected_mc.unwrap_or_else(|| "1.12.2".into()),
                        "forge".into(),
                        None,
                    );
                }
            }
        }
    }

    // 3. Fallback: vanilla (or keep hint_mc)
    (
        detected_mc.unwrap_or_else(|| "1.20.1".into()),
        "vanilla".into(),
        None,
    )
}

/// Convenience wrapper re-exporting zip-slip safe extraction for Technic archives.
pub fn extract_pack_zip_safely(
    zip_path: &Path,
    target_dir: &Path,
    cancel: Option<&std::sync::atomic::AtomicBool>,
) -> AppResult<Vec<String>> {
    extract_zip_safely(zip_path, target_dir, cancel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn validates_slugs_and_solder_urls() {
        assert!(valid_slug("tc-redux"));
        assert!(valid_slug("tekkit_legends.1"));
        assert!(!valid_slug(""));
        assert!(!valid_slug("../etc"));
        assert!(!valid_slug("pack/evil"));
        assert!(!valid_slug("pack?x=1"));

        assert_eq!(
            normalize_solder_base("https://solder.technicpack.net/api").unwrap(),
            "https://solder.technicpack.net/api/"
        );
        assert!(normalize_solder_base("http://127.0.0.1/api").is_err());
        assert!(normalize_solder_base("file:///etc/passwd").is_err());
    }

    #[test]
    fn parses_trending_detail_and_solder_json() {
        let trending_json = r#"{
            "modpacks": [
                {
                    "id": "786294",
                    "name": "The Classic Pack",
                    "slug": "tc-redux",
                    "url": "https://www.technicpack.net/modpack/tc-redux.786294",
                    "iconUrl": "https://cdn.technicpack.net/platform2/pack-icons/786294.png"
                }
            ]
        }"#;
        let list: TechnicListResponse = serde_json::from_str(trending_json).unwrap();
        assert_eq!(list.modpacks.len(), 1);
        let item = to_search_result(&list.modpacks[0]);
        assert_eq!(item.source, "technic");
        assert_eq!(item.source_id, "tc-redux");
        assert_eq!(item.slug, "tc-redux");
        assert_eq!(item.title, "The Classic Pack");
        assert_eq!(
            item.icon_url.as_deref(),
            Some("https://cdn.technicpack.net/platform2/pack-icons/786294.png")
        );

        let detail_json = r#"{
            "id": 786294,
            "name": "tc-redux",
            "displayName": "The Classic Pack",
            "user": "Pulz",
            "url": null,
            "solder": "https://technicsolder.noble-mc.net/api/",
            "minecraft": "1.12.2",
            "installs": 365561,
            "description": "Inspired by Tekkit Classic.",
            "tags": "Tech, Magic",
            "version": "3.3.6",
            "icon": { "url": "https://cdn.technicpack.net/icon.png" },
            "logo": { "url": "https://cdn.technicpack.net/logo.png" },
            "background": { "url": "https://cdn.technicpack.net/bg.jpg" }
        }"#;
        let detail: TechnicPackDetail = serde_json::from_str(detail_json).unwrap();
        let mut hydrated_item = item.clone();
        apply_detail_to_search_result(&mut hydrated_item, &detail);
        assert_eq!(hydrated_item.downloads, 365561);
        assert_eq!(hydrated_item.description, "Inspired by Tekkit Classic.");
        assert_eq!(hydrated_item.author.as_deref(), Some("Pulz"));
        assert_eq!(hydrated_item.versions, vec!["1.12.2".to_string()]);
        assert_eq!(
            hydrated_item.banner_url.as_deref(),
            Some("https://cdn.technicpack.net/bg.jpg")
        );

        let proj = detail_to_project_details(&detail);
        assert_eq!(proj.source, "technic");
        assert_eq!(proj.id, "tc-redux");
        assert_eq!(proj.title, "The Classic Pack");
        assert_eq!(proj.downloads, 365561);
        assert_eq!(proj.game_versions, vec!["1.12.2".to_string()]);
        assert_eq!(proj.author.unwrap().name, "Pulz");

        let solder_json = r#"{
            "recommended": "3.3.6",
            "latest": "3.3.7",
            "builds": ["3.3.5", "3.3.6", "3.3.7"]
        }"#;
        let solder: SolderPackInfo = serde_json::from_str(solder_json).unwrap();
        let vers = versions_from_solder_or_detail(&detail, Some(&solder));
        assert_eq!(vers.len(), 3);
        // Reversed so newest is first
        assert_eq!(vers[0].id, "3.3.7");
        assert_eq!(vers[1].id, "3.3.6");
        assert_eq!(vers[1].release_type.as_deref(), Some("release"));

        // Fallback when Solder is absent
        let fallback = versions_from_solder_or_detail(&detail, None);
        assert_eq!(fallback.len(), 1);
        assert_eq!(fallback[0].id, "3.3.6");
    }

    #[test]
    fn detects_loader_from_version_json_and_modpack_jar() {
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("bin");
        std::fs::create_dir_all(&bin).unwrap();

        let version_json = r#"{
            "id": "1.12.2-forge1.12.2-14.23.5.2859",
            "inheritsFrom": "1.12.2",
            "libraries": [
                { "name": "net.minecraftforge:forge:1.12.2-14.23.5.2859" }
            ]
        }"#;
        std::fs::write(bin.join("version.json"), version_json).unwrap();

        let (mc, loader, ver) = detect_loader_from_game_dir(dir.path(), None);
        assert_eq!(mc, "1.12.2");
        assert_eq!(loader, "forge");
        assert_eq!(ver.as_deref(), Some("14.23.5.2859"));

        // Remove version.json and put version.json inside bin/modpack.jar (Fabric)
        std::fs::remove_file(bin.join("version.json")).unwrap();
        {
            let f = std::fs::File::create(bin.join("modpack.jar")).unwrap();
            let mut writer = zip::ZipWriter::new(f);
            writer
                .start_file("version.json", zip::write::SimpleFileOptions::default())
                .unwrap();
            writer
                .write_all(
                    br#"{"inheritsFrom":"1.20.1","libraries":[{"name":"net.fabricmc:fabric-loader:0.15.11"}]}"#,
                )
                .unwrap();
            writer.finish().unwrap();
        }
        let (mc2, loader2, ver2) = detect_loader_from_game_dir(dir.path(), Some("1.20.1"));
        assert_eq!(mc2, "1.20.1");
        assert_eq!(loader2, "fabric");
        assert_eq!(ver2.as_deref(), Some("0.15.11"));
    }

    #[test]
    fn extract_pack_zip_safely_blocks_zip_slip() {
        let dir = tempfile::tempdir().unwrap();
        let zip_path = dir.path().join("technic-evil.zip");
        {
            let f = std::fs::File::create(&zip_path).unwrap();
            let mut writer = zip::ZipWriter::new(f);
            writer
                .start_file("../outside.jar", zip::write::SimpleFileOptions::default())
                .unwrap();
            writer.write_all(b"evil").unwrap();
            writer.finish().unwrap();
        }
        let target = dir.path().join("instance");
        assert!(extract_pack_zip_safely(&zip_path, &target, None).is_err());
        assert!(!dir.path().join("outside.jar").exists());
    }
}
