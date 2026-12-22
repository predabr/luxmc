use std::sync::OnceLock;
use std::time::{Duration, Instant};

use super::{ModAuthor, ModFile, ModGalleryImage, ModProjectDetails, ModSearchResult, ModVersion};
use crate::error::AppResult;

const CURSEFORGE_API: &str = "https://api.curseforge.com/v1";
const KEYRING_SERVICE: &str = "io.github.Luxmc";
const KEYRING_USER: &str = "curseforge_api_key";
const MIN_KEY_LENGTH: usize = 20;
const MAX_KEY_LENGTH: usize = 128;

fn is_catalog_artwork(image: &serde_json::Value) -> bool {
    let metadata = format!("{} {}", image.get("title").and_then(|v| v.as_str()).unwrap_or_default(), image.get("description").and_then(|v| v.as_str()).unwrap_or_default()).to_lowercase();
    let url = image.get("url").or_else(|| image.get("thumbnailUrl")).and_then(|v| v.as_str()).unwrap_or_default().to_lowercase();
    !["nodecraft", "partner", "sponsor", "advertisement", "discount", "coupon", "donation", "hosting", "patrocin", "desconto", "cupom"].iter().any(|word| metadata.contains(word))
        && !["nodecraft", "promocard", "/partners/", "shields.io"].iter().any(|word| url.contains(word))
}

#[cfg(test)]
mod artwork_tests {
    use super::is_catalog_artwork;
    #[test]
    fn rejects_provider_ads_without_rejecting_project_headers() {
        assert!(!is_catalog_artwork(&serde_json::json!({"title":"Nodecraft Partner", "url":"https://media.forgecdn.net/attachments/1/banner.png"})));
        assert!(is_catalog_artwork(&serde_json::json!({"title":"SkyFactory island", "url":"https://media.forgecdn.net/attachments/1/scene.png"})));
        assert!(is_catalog_artwork(&serde_json::json!({"title":"RLCraft header", "url":"https://www.bisecthosting.com/images/CF/RLCraft/BH_RL_Header.webp"})));
    }
}

pub async fn get_file_changelog(http: &reqwest::Client, project: &str, file: &str) -> AppResult<String> {
    let key = api_key().ok_or_else(|| crate::error::AppError::InvalidState("Chave CurseForge indisponível".into()))?;
    let value: serde_json::Value = http.get(format!("{CURSEFORGE_API}/mods/{project}/files/{file}/changelog"))
        .header("x-api-key", key).timeout(Duration::from_secs(15)).send().await?.error_for_status()?.json().await?;
    Ok(value["data"].as_str().unwrap_or_default().to_owned())
}

static API_KEY_CACHE: OnceLock<std::sync::Mutex<Option<(String, Instant)>>> = OnceLock::new();

fn keyring_entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER)
        .or_else(|_| {
            keyring::Entry::new_with_target(
                &format!("{}-{}", KEYRING_SERVICE, KEYRING_USER),
                KEYRING_SERVICE,
                KEYRING_USER,
            )
        })
        .map_err(|e| format!("Keyring error: {e}"))
}

fn is_valid_curseforge_key(key: &str) -> bool {
    let trimmed = key.trim();
    if trimmed.is_empty() || trimmed.len() < MIN_KEY_LENGTH || trimmed.len() > MAX_KEY_LENGTH {
        return false;
    }
    if trimmed.chars().any(|c| c.is_ascii_whitespace()) {
        return false;
    }
    true
}

fn get_cached_key() -> Option<String> {
    let cache = API_KEY_CACHE.get_or_init(|| std::sync::Mutex::new(None));
    let guard = cache.lock().unwrap();
    if let Some((ref key, ts)) = *guard {
        if ts.elapsed() < Duration::from_secs(300) {
            return Some(key.clone());
        }
    }
    None
}

pub fn set_cached_key(key: String) {
    let cache = API_KEY_CACHE.get_or_init(|| std::sync::Mutex::new(None));
    let mut guard = cache.lock().unwrap();
    *guard = Some((key, Instant::now()));
}


pub const DEFAULT_CURSEFORGE_KEY: &str = "$2a$10$ZAl3a4/dJg9zsqJ2FJ.S/O0eEnOCDlPfAH81irnXt9GwXIsELgPuq";

fn clear_cached_key() {
    let cache = API_KEY_CACHE.get_or_init(|| std::sync::Mutex::new(None));
    let mut guard = cache.lock().unwrap();
    *guard = None;
}

pub fn api_key() -> Option<String> {
    if let Some(key) = get_cached_key() {
        return Some(key);
    }

    if let Ok(entry) = keyring_entry() {
        if let Ok(key) = entry.get_password() {
            let trimmed = key.trim().to_string();
            if is_valid_curseforge_key(&trimmed) {
                set_cached_key(trimmed.clone());
                return Some(trimmed);
            }
        }
    }

    if let Ok(k) = std::env::var("CURSEFORGE_API_KEY") {
        let trimmed = k.trim().to_string();
        if is_valid_curseforge_key(&trimmed) {
            set_cached_key(trimmed.clone());
            return Some(trimmed);
        }
    }

    let mut search_paths: Vec<std::path::PathBuf> = Vec::new();

    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            search_paths.push(exe_dir.join(".env"));
            search_paths.push(exe_dir.parent().unwrap_or(exe_dir).join(".env"));
            search_paths.push(exe_dir.parent().unwrap_or(exe_dir).parent().unwrap_or(exe_dir).join(".env"));
        }
    }

    if let Ok(cwd) = std::env::current_dir() {
        search_paths.push(cwd.join(".env"));
        search_paths.push(cwd.parent().unwrap_or(&cwd).join(".env"));
    }

    if let Some(config_dir) = directories::ProjectDirs::from("io", "github", "Luxmc") {
        search_paths.push(config_dir.config_dir().join(".env"));
        search_paths.push(config_dir.data_dir().join(".env"));
    }

    search_paths.dedup();

    for env_path in &search_paths {
        if let Ok(content) = std::fs::read_to_string(env_path) {
            for line in content.lines() {
                let trimmed = line.trim();
                if trimmed.starts_with('#') || trimmed.is_empty() {
                    continue;
                }
                if let Some(val) = trimmed.strip_prefix("CURSEFORGE_API_KEY=") {
                    let cleaned = val.trim().trim_matches('"').trim_matches('\'').to_string();
                    if is_valid_curseforge_key(&cleaned) {
                        tracing::info!(path = %env_path.display(), "CurseForge API key loaded");
                        set_cached_key(cleaned.clone());
                        return Some(cleaned);
                    }
                }
            }
        }
    }


    if let Some(env_val) = option_env!("CURSEFORGE_API_KEY") {
        let trimmed = env_val.trim().to_string();
        if is_valid_curseforge_key(&trimmed) {
            set_cached_key(trimmed.clone());
            return Some(trimmed);
        }
    }

    if is_valid_curseforge_key(DEFAULT_CURSEFORGE_KEY) {
        let key = DEFAULT_CURSEFORGE_KEY.to_string();
        set_cached_key(key.clone());
        return Some(key);
    }

    None
}

pub fn store_key(key: &str) -> Result<(), String> {
    let trimmed = key.trim();
    if !is_valid_curseforge_key(trimmed) {
        return Err(format!(
            "Invalid key: must be {}-{} alphanumeric characters, no whitespace",
            MIN_KEY_LENGTH, MAX_KEY_LENGTH
        ));
    }
    keyring_entry()?.set_password(trimmed).map_err(|error| format!("Não foi possível salvar a chave no keyring: {error}"))?;
    set_cached_key(trimmed.to_string());
    Ok(())
}

pub fn remove_key() -> Result<(), String> {
    let entry = keyring_entry()?;
    entry.delete_credential().map_err(|e| format!("Keyring delete error: {e}"))?;
    clear_cached_key();
    Ok(())
}

pub fn has_key() -> bool {
    api_key().is_some()
}

pub async fn validate_key(client: &reqwest::Client) -> Result<bool, String> {
    let key = api_key().ok_or("No CurseForge API key configured")?;
    let resp = client
        .get(format!("{}/mods/search?gameId=432&pageSize=1&index=0", CURSEFORGE_API))
        .header("x-api-key", &key)
        .send()
        .await
        .map_err(|e| format!("Network error: {e}"))?;

    match resp.status().as_u16() {
        200 => Ok(true),
        403 => Err("Invalid API key (403 Forbidden)".into()),
        429 => Err("Rate limited (429) — try again later".into()),
        code => Err(format!("Unexpected status: {code}")),
    }
}

fn thumbs_up_count(m: &serde_json::Value) -> Option<u64> {
    m.get("thumbsUpCount").and_then(|v| v.as_u64())
}

pub async fn search_mods(
    http: &reqwest::Client,
    query: &str,
    mc_version: &str,
    content_type: &str,
    loader: Option<&str>,
    limit: u32,
    offset: u32,
    sort_by: Option<&str>,
) -> AppResult<Vec<ModSearchResult>> {
    let key = match api_key() {
        Some(k) => k,
        None => return Ok(Vec::new()),
    };

    let game_id = 432;
    let class_id = match content_type.to_lowercase().replace(' ', "").as_str() {
        "modpack" | "modpacks" => 4471,
        "resourcepack" | "resourcepacks" => 12,
        "shader" | "shaders" => 6552,
        "datapack" | "datapacks" => 6945,
        "world" | "worlds" => 17,
        _ => 6,
    };

    let version_filter = if mc_version.is_empty() || mc_version == "Qualquer Versão" {
        "".to_string()
    } else {
        format!("&gameVersion={}", urlencoding::encode(mc_version))
    };

    let loader_param = if matches!(class_id, 6 | 4471) {
        match loader.map(|s| s.to_lowercase()).as_deref() {
            Some("forge") => "&modLoaderType=1",
            Some("fabric" | "legacyfabric" | "babric") => "&modLoaderType=4",
            Some("quilt") => "&modLoaderType=5",
            Some("neoforge") => "&modLoaderType=6",
            _ => "",
        }
    } else {
        ""
    };

    let sort_field = match sort_by.unwrap_or("downloads") {
        "relevance" => 1,
        "updated" => 3,
        "newest" => 4,
        _ => 2,
    };
    let sort_param = format!("&sortField={}&sortOrder=desc", sort_field);

    let url = format!(
        "{}/mods/search?gameId={}&classId={}&searchFilter={}{}{}&index={}&pageSize={}{}",
        CURSEFORGE_API,
        game_id,
        class_id,
        urlencoding::encode(query.trim()),
        version_filter,
        loader_param,
        offset,
        limit,
        sort_param,
    );

    let resp = http
        .get(&url)
        .header("x-api-key", &key)
        .timeout(Duration::from_secs(15))
        .send()
        .await?;

    if !resp.status().is_success() {
        let status = resp.status();
        if status.as_u16() == 403 {
            clear_cached_key();
            tracing::warn!("CurseForge API key rejected (403) — key cleared from cache");
        } else if status.as_u16() == 429 {
            tracing::warn!("CurseForge rate limited (429) — retrying later");
        } else {
            tracing::warn!(status = %status, "CurseForge search failed");
        }
        return Ok(Vec::new());
    }

    let body: serde_json::Value = resp.json().await?;

    let data = body
        .get("data")
        .and_then(|d| d.as_array())
        .cloned()
        .unwrap_or_default();


    let results = data
        .iter()
        .map(|m| {
            let cf_id = m.get("id").and_then(|i| i.as_u64()).unwrap_or(0);
            let slug = m
                .get("slug")
                .and_then(|s| s.as_str())
                .unwrap_or("")
                .to_string();
            let name = m
                .get("name")
                .and_then(|n| n.as_str())
                .unwrap_or("")
                .to_string();
            let summary = m
                .get("summary")
                .and_then(|s| s.as_str())
                .unwrap_or("")
                .to_string();
            let downloads = m.get("downloadCount").and_then(|d| d.as_u64()).unwrap_or(0);

            let logo = m.get("logo").and_then(|l| l.as_object());
            let logo_url = logo
                .and_then(|l| l.get("url"))
                .and_then(|u| u.as_str())
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string());
            let icon_url = logo
                .and_then(|l| l.get("thumbnailUrl"))
                .and_then(|u| u.as_str())
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string())
                .or_else(|| logo_url.clone());

            let banner_url = m
                .get("screenshots")
                .and_then(|s| s.as_array())
                .and_then(|arr| arr.iter().find(|image| is_catalog_artwork(image)))
                .and_then(|sc| sc.get("url").or_else(|| sc.get("thumbnailUrl")))
                .and_then(|u| u.as_str())
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string());

            let author = m
                .get("authors")
                .and_then(|a| a.as_array())
                .and_then(|arr| arr.first())
                .and_then(|au| au.get("name"))
                .and_then(|n| n.as_str())
                .map(|s| s.to_string());

            let mut categories: Vec<String> = m
                .get("categories")
                .and_then(|c| c.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|c| {
                            c.get("name")
                                .and_then(|n| n.as_str())
                                .map(|s| s.to_string())
                        })
                        .collect()
                })
                .unwrap_or_default();
            if let Some(files) = m.get("latestFiles").and_then(|f| f.as_array()) {
                for file in files {
                    if let Some(tags) = file.get("gameVersions").and_then(|gv| gv.as_array()) {
                        categories.extend(tags.iter().filter_map(|v| v.as_str()).map(str::to_lowercase).filter(|v| matches!(v.as_str(), "forge" | "fabric" | "quilt" | "neoforge")));
                    }
                }
            }
            if let Some(indexes) = m.get("latestFilesIndexes").and_then(|i| i.as_array()) {
                for idx in indexes {
                    let loader_name = match idx.get("modLoader").and_then(|l| l.as_u64()) {
                        Some(1) => "forge",
                        Some(4) => "fabric",
                        Some(5) => "quilt",
                        Some(6) => "neoforge",
                        _ => "",
                    };
                    if !loader_name.is_empty() {
                        categories.push(loader_name.to_string());
                    }
                }
            }
            categories.sort();
            categories.dedup();

            let mut versions: Vec<String> = m
                .get("latestFiles")
                .and_then(|f| f.as_array())
                .map(|arr| arr.iter().flat_map(file_game_versions).collect())
                .unwrap_or_default();
            versions.sort();
            versions.dedup();

            ModSearchResult {
                slug,
                title: name,
                description: summary,
                downloads,
                icon_url,
                banner_url,
                author,
                categories,
                versions,
                source: "curseforge".into(),
                source_id: cf_id.to_string(),
                followers: thumbs_up_count(m),
                updated_at: m
                    .get("dateModified")
                    .and_then(|d| d.as_str())
                    .map(|s| s.to_string()),
                client_side: match class_id { 4471 | 12 | 6552 | 6945 | 17 => Some("optional".into()), _ => None },
                server_side: match class_id { 4471 | 6945 | 17 => Some("optional".into()), 12 | 6552 => Some("unsupported".into()), _ => None },
            }
        })
        .collect();

    Ok(results)
}

pub async fn get_mod_versions(
    http: &reqwest::Client,
    project_id: &str,
    mc_version: &str,
) -> AppResult<Vec<ModVersion>> {
    let (versions, _) = get_mod_versions_page(http, project_id, mc_version, 0).await?;
    Ok(versions.into_iter().filter(|version| !version.files.is_empty() && !version.files[0].url.is_empty()).collect())
}

pub async fn get_mod_versions_for_loader(
    http: &reqwest::Client,
    project_id: &str,
    mc_version: &str,
    loader: &str,
) -> AppResult<Vec<ModVersion>> {
    let (versions, _) = get_mod_versions_page_with_loader(http, project_id, mc_version, Some(loader), 0).await?;
    Ok(versions.into_iter().filter(|version| !version.files.is_empty() && !version.files[0].url.is_empty()).collect())
}

fn file_game_versions(file: &serde_json::Value) -> Vec<String> {
    file.get("gameVersions").and_then(|value| value.as_array()).map(|values| values.iter().filter_map(|value| value.as_str()).filter(|value| value.starts_with(|character: char| character.is_ascii_digit()) || value.starts_with("Beta ") || value.starts_with("Alpha ")).map(str::to_owned).collect()).unwrap_or_default()
}

pub async fn get_version_metadata(http: &reqwest::Client, project: &str, version: &str) -> AppResult<ModVersion> {
    let key = api_key().ok_or_else(|| crate::error::AppError::InvalidState("Chave CurseForge indisponível".into()))?;
    let response: serde_json::Value = http.get(format!("{CURSEFORGE_API}/mods/{project}/files/{version}"))
        .header("x-api-key", key).timeout(Duration::from_secs(20)).send().await?.error_for_status()?.json().await?;
    let file = &response["data"];
    if file["modId"].as_u64().map(|id| id.to_string()).as_deref() != Some(project)
        || file["id"].as_u64().map(|id| id.to_string()).as_deref() != Some(version)
        || file["isServerPack"] == true || file["isAvailable"] == false {
        return Err(crate::error::AppError::InvalidInput("Arquivo de modpack incompatível ou indisponível".into()));
    }
    Ok(ModVersion {
        id: version.into(),
        name: file["displayName"].as_str().unwrap_or(version).into(),
        version_number: String::new(),
        files: Vec::new(),
        loaders: file.get("gameVersions").and_then(|value| value.as_array()).map(|values| values.iter().filter_map(|value| value.as_str()).map(str::to_lowercase).filter(|value| matches!(value.as_str(), "forge" | "fabric" | "quilt" | "neoforge")).collect()).unwrap_or_default(),
        game_versions: file_game_versions(file),
        release_type: match file["releaseType"].as_u64() { Some(1) => Some("release".into()), Some(2) => Some("beta".into()), Some(3) => Some("alpha".into()), _ => None },
        published_at: file["fileDate"].as_str().map(str::to_owned),
    })
}

fn ordered_client_files(mut files: Vec<serde_json::Value>) -> Vec<serde_json::Value> {
    files.retain(|file| file["isServerPack"] != true && file["isAvailable"] != false);
    files.sort_by(|a,b| {
        let published=|file:&serde_json::Value| file["fileDate"].as_str().and_then(|date|chrono::DateTime::parse_from_rfc3339(date).ok()).map(|date|date.timestamp_millis()).unwrap_or(0);
        published(b).cmp(&published(a)).then_with(||b["id"].as_u64().cmp(&a["id"].as_u64()))
    });
    files
}

pub async fn get_mod_versions_page(
    http: &reqwest::Client,
    project_id: &str,
    mc_version: &str,
    offset: u32,
) -> AppResult<(Vec<ModVersion>, Option<u32>)> {
    get_mod_versions_page_with_loader(http, project_id, mc_version, None, offset).await
}

pub async fn get_mod_versions_page_with_loader(
    http: &reqwest::Client,
    project_id: &str,
    mc_version: &str,
    loader: Option<&str>,
    offset: u32,
) -> AppResult<(Vec<ModVersion>, Option<u32>)> {
    if offset > 9950 { return Err(crate::error::AppError::InvalidInput("Página de versões inválida".into())); }
    let key = match api_key() {
        Some(k) => k,
        None => return Err(crate::error::AppError::InvalidState("CurseForge indisponível: não foi possível consultar os arquivos. Tente novamente ou use Modrinth.".into())),
    };

    let version_param = if mc_version.is_empty() || mc_version == "Qualquer Versão" {
        String::new()
    } else {
        format!("&gameVersion={}", urlencoding::encode(mc_version))
    };

    let loader_param = match loader.map(|s| s.to_lowercase()).as_deref() {
        Some("forge") => "&modLoaderType=1",
        Some("fabric" | "legacyfabric" | "babric") => "&modLoaderType=4",
        Some("quilt") => "&modLoaderType=5",
        Some("neoforge") => "&modLoaderType=6",
        _ => "",
    };

    let url = format!(
        "{}/mods/{}/files?pageSize=50&index={}{}{}",
        CURSEFORGE_API, project_id, offset, version_param, loader_param
    );

    let mut last_err = None;
    let mut resp_opt = None;
    for attempt in 0..3 {
        if attempt > 0 {
            tokio::time::sleep(Duration::from_millis(400 * attempt as u64)).await;
        }
        match http
            .get(&url)
            .header("x-api-key", &key)
            .timeout(Duration::from_secs(25))
            .send()
            .await
        {
            Ok(r) if r.status().is_success() => {
                resp_opt = Some(r);
                break;
            }
            Ok(r) => {
                let status = r.status();
                tracing::warn!(status = %status, project_id = %project_id, attempt, "CurseForge get_mod_versions attempt status not ok");
                if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
                    tokio::time::sleep(Duration::from_millis(1500 * (attempt + 1) as u64)).await;
                }
            }
            Err(e) => {
                tracing::warn!(error = %e, project_id = %project_id, attempt, "CurseForge get_mod_versions attempt error");
                last_err = Some(e);
            }
        }
    }

    let resp = match resp_opt {
        Some(r) => r,
        None => {
            if let Some(e) = last_err {
                tracing::error!(error = %e, project_id = %project_id, "CurseForge get_mod_versions failed after retries");
            }
            return Err(crate::error::AppError::InvalidState("CurseForge não respondeu à consulta de arquivos. Tente novamente em instantes; a instância foi preservada.".into()));
        }
    };

    let body: serde_json::Value = resp.json().await?;

    let data = body
        .get("data")
        .and_then(|d| d.as_array())
        .cloned()
        .unwrap_or_default();

    let files = ordered_client_files(data.clone());
    let versions: Vec<ModVersion> = files
        .iter()
        .filter(|file| mc_version.is_empty() || mc_version == "Qualquer Versão" || file.get("gameVersions").and_then(|value| value.as_array()).is_some_and(|versions| versions.iter().any(|version| version.as_str() == Some(mc_version))))
        .map(|f| {
            let id = f
                .get("id")
                .and_then(|i| i.as_u64())
                .unwrap_or(0)
                .to_string();
            let display = f
                .get("displayName")
                .and_then(|n| n.as_str())
                .unwrap_or("")
                .to_string();
            let download_url = f
                .get("downloadUrl")
                .and_then(|u| u.as_str())
                .unwrap_or("")
                .to_string();
            let file_name = f
                .get("fileName")
                .and_then(|n| n.as_str())
                .unwrap_or("")
                .to_string();
            let file_length = f.get("fileLength").and_then(|s| s.as_u64()).unwrap_or(0);

            let final_url = if !download_url.is_empty() {
                download_url
            } else if !file_name.is_empty() {
                let id_num = f.get("id").and_then(|i| i.as_u64()).unwrap_or(0);
                if id_num > 0 {
                    format!(
                        "https://edge.forgecdn.net/files/{}/{}/{}",
                        id_num / 1000,
                        id_num % 1000,
                        urlencoding::encode(&file_name)
                    )
                } else {
                    String::new()
                }
            } else {
                String::new()
            };

            ModVersion {
                game_versions: file_game_versions(f),
                release_type: match f.get("releaseType").and_then(|value| value.as_u64()) { Some(1) => Some("release".into()), Some(2) => Some("beta".into()), Some(3) => Some("alpha".into()), _ => None },
                published_at: f.get("fileDate").and_then(|value| value.as_str()).map(str::to_owned),
                loaders: f.get("gameVersions").and_then(|value| value.as_array()).map(|values| values.iter().filter_map(|value| value.as_str()).map(str::to_lowercase).filter(|value| matches!(value.as_str(), "fabric" | "forge" | "neoforge" | "quilt")).collect()).unwrap_or_default(),
                id,
                name: display,
                version_number: String::new(),
                files: vec![ModFile {
                    url: final_url,
                    filename: file_name,
                    size: file_length,
                    sha1: String::new(),
                    sha256: String::new(),
                }],
            }
        })
        .collect();

    let count = body.pointer("/pagination/resultCount").and_then(|value| value.as_u64()).unwrap_or(data.len() as u64) as u32;
    let total = body.pointer("/pagination/totalCount").and_then(|value| value.as_u64());
    let next = offset.saturating_add(count);
    let more = count > 0 && next <= 9950 && total.map_or(count == 50, |total| (next as u64) < total);
    Ok((versions, more.then_some(next)))
}

pub async fn get_mod_details(
    http: &reqwest::Client,
    mod_id: &str,
) -> AppResult<ModProjectDetails> {
    let key = match api_key() {
        Some(k) => k,
        None => return Err(crate::error::AppError::NotFound("CurseForge API key missing".into())),
    };

    let url = format!("{}/mods/{}", CURSEFORGE_API, mod_id);
    let resp = http
        .get(&url)
        .header("x-api-key", &key)
        .timeout(Duration::from_secs(15))
        .send()
        .await?
        .error_for_status()?;
    let body: serde_json::Value = resp.json().await?;
    let m = body
        .get("data")
        .ok_or_else(|| crate::error::AppError::NotFound("Mod not found on CurseForge".into()))?;

    let id = m.get("id").and_then(|i| i.as_u64()).unwrap_or(0).to_string();
    let slug = m.get("slug").and_then(|s| s.as_str()).unwrap_or("").to_string();
    let title = m.get("name").and_then(|n| n.as_str()).unwrap_or("").to_string();
    let description = m.get("summary").and_then(|s| s.as_str()).unwrap_or("").to_string();
    let downloads = m.get("downloadCount").and_then(|d| d.as_u64()).unwrap_or(0);
    let created_at = m.get("dateCreated").and_then(|d| d.as_str()).map(|s| s.to_string());
    let updated_at = m.get("dateModified").and_then(|d| d.as_str()).map(|s| s.to_string());

    let logo = m.get("logo").and_then(|l| l.as_object());
    let logo_url = logo
        .and_then(|l| l.get("url"))
        .and_then(|u| u.as_str())
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    let icon_url = logo
        .and_then(|l| l.get("thumbnailUrl"))
        .and_then(|u| u.as_str())
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .or_else(|| logo_url.clone());

    let categories: Vec<String> = m
        .get("categories")
        .and_then(|c| c.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|c| c.get("name").and_then(|n| n.as_str()).map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();

    let authors_arr = m.get("authors").and_then(|a| a.as_array());
    let author = authors_arr.and_then(|a| a.first()).map(|a| {
        let name = a.get("name").and_then(|n| n.as_str()).unwrap_or("Autor").to_string();
        let avatar_url = a.get("avatarUrl").and_then(|u| u.as_str()).map(|s| s.to_string());
        ModAuthor {
            name,
            avatar_url,
            role: Some("Autor".to_string()),
        }
    });

    let links = m.get("links").and_then(|l| l.as_object());
    let source_url = links
        .and_then(|l| l.get("sourceUrl"))
        .and_then(|u| u.as_str())
        .map(|s| s.to_string());
    let issues_url = links
        .and_then(|l| l.get("issuesUrl"))
        .and_then(|u| u.as_str())
        .map(|s| s.to_string());
    let wiki_url = links
        .and_then(|l| l.get("wikiUrl"))
        .and_then(|u| u.as_str())
        .map(|s| s.to_string());
    let donation_url = links
        .and_then(|l| l.get("websiteUrl"))
        .and_then(|u| u.as_str())
        .map(|s| s.to_string());

    let gallery: Vec<ModGalleryImage> = m
        .get("screenshots")
        .and_then(|s| s.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|s| {
                    let url = s.get("url")?.as_str()?.to_string();
                    let thumbnail_url = s.get("thumbnailUrl").and_then(|t| t.as_str()).filter(|t| !t.is_empty() && *t != url).map(str::to_string);
                    let title = s.get("title").and_then(|t| t.as_str()).map(|s| s.to_string());
                    let description = s
                        .get("description")
                        .and_then(|d| d.as_str())
                        .map(|s| s.to_string());
                    Some(ModGalleryImage {
                        url,
                        thumbnail_url,
                        title,
                        description,
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let mut game_versions = Vec::new();
    let mut loaders = Vec::new();
    if let Some(files) = m.get("latestFiles").and_then(|value| value.as_array()) {
        for file in files.iter().filter(|file| file["isServerPack"] != true && file["isAvailable"] != false) {
            game_versions.extend(file_game_versions(file));
            if let Some(tags) = file.get("gameVersions").and_then(|value| value.as_array()) {
                loaders.extend(tags.iter().filter_map(|value| value.as_str()).map(str::to_lowercase).filter(|value| matches!(value.as_str(), "forge" | "fabric" | "quilt" | "neoforge")));
            }
        }
    }
    if let Some(indexes) = m.get("latestFilesIndexes").and_then(|i| i.as_array()) {
        for idx in indexes {
            if let Some(gv) = idx.get("gameVersion").and_then(|g| g.as_str()) {
                if !game_versions.contains(&gv.to_string()) {
                    game_versions.push(gv.to_string());
                }
            }
            if let Some(mod_loader) = idx.get("modLoader").and_then(|l| l.as_u64()) {
                let loader_name = match mod_loader {
                    1 => "forge",
                    4 => "fabric",
                    5 => "quilt",
                    6 => "neoforge",
                    _ => "",
                };
                if !loader_name.is_empty() && !loaders.contains(&loader_name.to_string()) {
                    loaders.push(loader_name.to_string());
                }
            }
        }
    }

    game_versions.sort();
    game_versions.dedup();
    loaders.sort();
    loaders.dedup();
    let desc_url = format!("{}/mods/{}/description", CURSEFORGE_API, mod_id);
    let body_html = if let Ok(d_resp) = http
        .get(&desc_url)
        .header("x-api-key", &key)
        .timeout(Duration::from_secs(10))
        .send()
        .await
    {
        if let Ok(d_json) = d_resp.json::<serde_json::Value>().await {
            d_json.get("data").and_then(|d| d.as_str()).unwrap_or("").to_string()
        } else {
            description.clone()
        }
    } else {
        description.clone()
    };

    Ok(ModProjectDetails {
        id,
        slug,
        title,
        description,
        body: body_html,
        body_type: "html".to_string(),
        icon_url,
        downloads,
        followers: thumbs_up_count(m),
        categories,
        loaders,
        game_versions,
        latest_version: None,
        updated_at,
        created_at,
        source: "curseforge".to_string(),
        source_url,
        issues_url,
        discord_url: None,
        wiki_url,
        donation_url,
        author,
        gallery,
    })
}

pub async fn get_download_url(
    http: &reqwest::Client,
    project_id: &str,
    file_id: &str,
) -> AppResult<String> {
    let key = match api_key() {
        Some(k) => k,
        None => return Err(crate::error::AppError::NotFound("CurseForge API key missing".into())),
    };

    let url = format!(
        "{}/mods/{}/files/{}/download-url",
        CURSEFORGE_API, project_id, file_id
    );

    if let Ok(resp) = http
        .get(&url)
        .header("x-api-key", &key)
        .timeout(Duration::from_secs(15))
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(body) = resp.json::<serde_json::Value>().await {
                if let Some(d) = body.get("data").and_then(|d| d.as_str()) {
                    if !d.is_empty() {
                        return Ok(d.to_string());
                    }
                }
            }
        }
    }

    // Fallback: fetch file metadata directly and use Edge CDN if downloadUrl is null
    let file_info_url = format!("{}/mods/{}/files/{}", CURSEFORGE_API, project_id, file_id);
    if let Ok(resp) = http
        .get(&file_info_url)
        .header("x-api-key", &key)
        .timeout(Duration::from_secs(15))
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(body) = resp.json::<serde_json::Value>().await {
                if let Some(data) = body.get("data") {
                    if let Some(dl) = data.get("downloadUrl").and_then(|d| d.as_str()) {
                        if !dl.is_empty() {
                            return Ok(dl.to_string());
                        }
                    }
                    if let Some(file_name) = data.get("fileName").and_then(|n| n.as_str()) {
                        if let Ok(id_num) = file_id.parse::<u64>() {
                            let p1 = id_num / 1000;
                            let p2 = id_num % 1000;
                            return Ok(format!(
                                "https://edge.forgecdn.net/files/{}/{}/{}",
                                p1, p2, urlencoding::encode(file_name)
                            ));
                        }
                    }
                }
            }
        }
    }

    Err(crate::error::AppError::NotFound(format!(
        "Download URL not found on CurseForge for mod {} file {}",
        project_id, file_id
    )))
}

pub async fn get_mod_file_details(
    http: &reqwest::Client,
    project_id: &str,
    file_id: &str,
) -> AppResult<ModFile> {
    let key = match api_key() {
        Some(k) => k,
        None => return Err(crate::error::AppError::NotFound("CurseForge API key missing".into())),
    };

    let file_info_url = format!("{}/mods/{}/files/{}", CURSEFORGE_API, project_id, file_id);
    let resp = http
        .get(&file_info_url)
        .header("x-api-key", &key)
        .timeout(Duration::from_secs(15))
        .send()
        .await?;

    if resp.status().is_success() {
        let body: serde_json::Value = resp.json().await?;
        if let Some(data) = body.get("data") {
            let filename = data.get("fileName").and_then(|n| n.as_str()).unwrap_or("mod.jar").to_string();
            let size = data.get("fileLength").and_then(|l| l.as_u64()).unwrap_or(0);
            let mut sha1 = String::new();
            if let Some(hashes) = data.get("hashes").and_then(|h| h.as_array()) {
                for h in hashes {
                    if h.get("algo").and_then(|a| a.as_u64()) == Some(1) {
                        if let Some(v) = h.get("value").and_then(|v| v.as_str()) {
                            sha1 = v.to_string();
                            break;
                        }
                    }
                }
            }

            let dl_url = data.get("downloadUrl").and_then(|d| d.as_str()).unwrap_or("");
            let url = if !dl_url.is_empty() {
                dl_url.to_string()
            } else if let Ok(id_num) = file_id.parse::<u64>() {
                let p1 = id_num / 1000;
                let p2 = id_num % 1000;
                format!("https://edge.forgecdn.net/files/{}/{}/{}", p1, p2, urlencoding::encode(&filename))
            } else {
                String::new()
            };

            return Ok(ModFile {
                url,
                filename,
                size,
                sha1,
                sha256: String::new(),
            });
        }
    }

    Err(crate::error::AppError::NotFound(format!(
        "File {} for mod {} not found on CurseForge",
        file_id, project_id
    )))
}

pub async fn get_mod_names_batch(
    http: &reqwest::Client,
    mod_ids: &[u64],
) -> std::collections::HashMap<u64, String> {
    let key = match api_key() {
        Some(k) => k,
        None => return std::collections::HashMap::new(),
    };

    let mut names = std::collections::HashMap::new();
    for chunk in mod_ids.chunks(40) {
        let url = format!("{}/mods", CURSEFORGE_API);
        let payload = serde_json::json!({ "modIds": chunk });
        for attempt in 0..4 {
            let resp = http
                .post(&url)
                .header("x-api-key", &key)
                .json(&payload)
                .timeout(Duration::from_secs(20))
                .send()
                .await;
            if let Ok(resp) = resp {
                if resp.status().is_success() {
                    if let Ok(body) = resp.json::<serde_json::Value>().await {
                        if let Some(data) = body.get("data").and_then(|d| d.as_array()) {
                            for m in data {
                                if let Some(id) = m.get("id").and_then(|i| i.as_u64()) {
                                    if let Some(name) = m.get("name").and_then(|n| n.as_str()) {
                                        names.insert(id, name.to_string());
                                    }
                                }
                            }
                            break;
                        }
                    }
                }
            }
            tokio::time::sleep(Duration::from_millis(300 * (attempt + 1))).await;
        }
    }
    names
}

pub async fn get_mod_logos_batch(
    http: &reqwest::Client,
    mod_ids: &[u64],
) -> std::collections::HashMap<u64, String> {
    let key = match api_key() {
        Some(k) => k,
        None => return std::collections::HashMap::new(),
    };

    let mut logos = std::collections::HashMap::new();
    for chunk in mod_ids.chunks(40) {
        let url = format!("{}/mods", CURSEFORGE_API);
        let payload = serde_json::json!({ "modIds": chunk });
        for attempt in 0..4 {
            let resp = http
                .post(&url)
                .header("x-api-key", &key)
                .json(&payload)
                .timeout(Duration::from_secs(20))
                .send()
                .await;
            if let Ok(resp) = resp {
                if resp.status().is_success() {
                    if let Ok(body) = resp.json::<serde_json::Value>().await {
                        if let Some(data) = body.get("data").and_then(|d| d.as_array()) {
                            for m in data {
                                if let Some(id) = m.get("id").and_then(|i| i.as_u64()) {
                                    let thumb = m.pointer("/logo/thumbnailUrl")
                                        .and_then(|t| t.as_str())
                                        .map(|s| s.trim())
                                        .filter(|s| !s.is_empty())
                                        .or_else(|| {
                                            m.pointer("/logo/url")
                                                .and_then(|t| t.as_str())
                                                .map(|s| s.trim())
                                                .filter(|s| !s.is_empty())
                                        });
                                    if let Some(thumb) = thumb {
                                        logos.insert(id, thumb.to_string());
                                    }
                                }
                            }
                            break;
                        }
                    }
                }
            }
            tokio::time::sleep(Duration::from_millis(300 * (attempt + 1))).await;
        }
    }
    logos
}

pub fn curseforge_fingerprint(bytes: &[u8]) -> u32 {
    let filtered: Vec<u8> = bytes.iter().copied().filter(|b| !matches!(b, 9 | 10 | 13 | 32)).collect();
    curseforge_fingerprint_filtered(&filtered)
}

fn curseforge_fingerprint_filtered(data: &[u8]) -> u32 {
    const M: u32 = 0x5bd1_e995;
    let mut hash: u32 = 1 ^ data.len() as u32;
    let mut chunks = data.chunks_exact(4);
    for chunk in &mut chunks {
        let mut k = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        k = k.wrapping_mul(M);
        k ^= k >> 24;
        k = k.wrapping_mul(M);
        hash = hash.wrapping_mul(M);
        hash ^= k;
    }
    let tail = chunks.remainder();
    if tail.len() >= 3 {
        hash ^= (tail[2] as u32) << 16;
    }
    if tail.len() >= 2 {
        hash ^= (tail[1] as u32) << 8;
    }
    if !tail.is_empty() {
        hash ^= tail[0] as u32;
        hash = hash.wrapping_mul(M);
    }
    hash ^= hash >> 13;
    hash = hash.wrapping_mul(M);
    hash ^= hash >> 15;
    hash
}

pub fn curseforge_fingerprint_file(path: &std::path::Path) -> std::io::Result<u32> {
    use std::io::Read;
    const M: u32 = 0x5bd1_e995;
    let mut length: u64 = 0;
    {
        let mut file = std::fs::File::open(path)?;
        let mut buffer = [0u8; 65536];
        loop {
            let count = file.read(&mut buffer)?;
            if count == 0 { break; }
            length += buffer[..count].iter().filter(|b| !matches!(b, 9 | 10 | 13 | 32)).count() as u64;
        }
    }
    let mut hash: u32 = 1 ^ length as u32;
    let mut pending: Vec<u8> = Vec::with_capacity(4);
    let mut file = std::fs::File::open(path)?;
    let mut buffer = [0u8; 65536];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 { break; }
        for byte in buffer[..count].iter().copied().filter(|b| !matches!(b, 9 | 10 | 13 | 32)) {
            pending.push(byte);
            if pending.len() == 4 {
                let mut k = u32::from_le_bytes([pending[0], pending[1], pending[2], pending[3]]);
                k = k.wrapping_mul(M);
                k ^= k >> 24;
                k = k.wrapping_mul(M);
                hash = hash.wrapping_mul(M);
                hash ^= k;
                pending.clear();
            }
        }
    }
    if pending.len() >= 3 { hash ^= (pending[2] as u32) << 16; }
    if pending.len() >= 2 { hash ^= (pending[1] as u32) << 8; }
    if !pending.is_empty() {
        hash ^= pending[0] as u32;
        hash = hash.wrapping_mul(M);
    }
    hash ^= hash >> 13;
    hash = hash.wrapping_mul(M);
    hash ^= hash >> 15;
    Ok(hash)
}

fn parse_fingerprint_matches(body: &serde_json::Value) -> std::collections::HashMap<u32, u64> {
    let mut matches = std::collections::HashMap::new();
    if let Some(exact) = body.pointer("/data/exactMatches").and_then(|v| v.as_array()) {
        for entry in exact {
            let fingerprint = entry.pointer("/file/fileFingerprint").and_then(|v| v.as_u64());
            let mod_id = entry.pointer("/file/modId").and_then(|v| v.as_u64());
            if let (Some(fingerprint), Some(mod_id)) = (fingerprint, mod_id) {
                if let Ok(fingerprint) = u32::try_from(fingerprint) {
                    matches.insert(fingerprint, mod_id);
                }
            }
        }
    }
    matches
}

pub async fn get_mod_ids_by_fingerprints(
    http: &reqwest::Client,
    fingerprints: &[u32],
) -> Option<std::collections::HashMap<u32, u64>> {
    let key = api_key()?;
    let mut matches = std::collections::HashMap::new();
    for chunk in fingerprints.chunks(40) {
        let response = http
            .post(format!("{CURSEFORGE_API}/fingerprints/432"))
            .header("x-api-key", &key)
            .json(&serde_json::json!({ "fingerprints": chunk }))
            .timeout(Duration::from_secs(10))
            .send()
            .await
            .ok()?;
        if !response.status().is_success() {
            return None;
        }
        let body = response.json::<serde_json::Value>().await.ok()?;
        matches.extend(parse_fingerprint_matches(&body));
    }
    Some(matches)
}

#[cfg(test)]
mod fingerprint_tests {
    use super::{curseforge_fingerprint, parse_fingerprint_matches};

    #[test]
    fn fingerprint_ignores_whitespace_like_curseforge() {
        assert_eq!(curseforge_fingerprint(b"hello"), 2788266382);
        assert_eq!(curseforge_fingerprint(b"hello world\n"), curseforge_fingerprint(b"helloworld"));
        assert_eq!(curseforge_fingerprint(b"CodeChickenCore"), 2751568808);
    }

    #[test]
    fn fingerprint_matches_map_exact_files_to_projects() {
        let body = serde_json::json!({"data":{"exactMatches":[{"file":{"modId":223794,"fileFingerprint":2751568808u64}}],"partialMatches":[]}});
        assert_eq!(parse_fingerprint_matches(&body).get(&2751568808), Some(&223794));
        assert!(parse_fingerprint_matches(&serde_json::json!({"data":{"exactMatches":[]}})).is_empty());
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CurseForgeFileInfo {
    pub id: u64,
    pub mod_id: u64,
    pub file_name: String,
    pub download_url: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
    #[serde(default)]
    pub sha1: Option<String>,
}

pub async fn file_dependencies(http: &reqwest::Client, project: &str, file: &str) -> AppResult<Vec<super::ModDependency>> {
    let key = api_key().ok_or_else(|| crate::error::AppError::InvalidState("Não foi possível verificar as dependências do CurseForge.".into()))?;
    let value: serde_json::Value = http.get(format!("{CURSEFORGE_API}/mods/{project}/files/{file}"))
        .header("x-api-key", key).timeout(Duration::from_secs(20)).send().await?.error_for_status()?.json().await?;
    let dependencies = value.pointer("/data/dependencies").and_then(|value| value.as_array())
        .ok_or_else(|| crate::error::AppError::InvalidState("Metadados de dependências do CurseForge indisponíveis; a instância foi preservada.".into()))?;
    Ok(dependencies.iter().filter_map(|dependency| {
        let kind = match dependency.get("relationType")?.as_u64()? { 3 => "required", 5 => "incompatible", _ => return None };
        Some(super::ModDependency { project_id: dependency.get("modId")?.as_u64()?.to_string(), version_id: dependency.get("fileId").and_then(|value| value.as_u64()).filter(|value| *value > 0).map(|value| value.to_string()), dependency_type: kind.into() })
    }).collect())
}

pub async fn get_files_batch(
    http: &reqwest::Client,
    file_ids: &[u64],
) -> std::collections::HashMap<u64, CurseForgeFileInfo> {
    let key = match api_key() {
        Some(k) => k,
        None => return std::collections::HashMap::new(),
    };

    let mut map = std::collections::HashMap::new();
    for chunk in file_ids.chunks(40) {
        let url = format!("{}/mods/files", CURSEFORGE_API);
        let payload = serde_json::json!({ "fileIds": chunk });
        for attempt in 0..5 {
            let resp = http
                .post(&url)
                .header("x-api-key", &key)
                .json(&payload)
                .timeout(Duration::from_secs(25))
                .send()
                .await;
            if let Ok(resp) = resp {
                let status = resp.status();
                if status.is_success() {
                    if let Ok(json) = resp.json::<serde_json::Value>().await {
                        if let Some(arr) = json.get("data").and_then(|d| d.as_array()) {
                            for item in arr {
                                if let Some(id) = item.get("id").and_then(|i| i.as_u64()) {
                                    let mod_id = item.get("modId").and_then(|m| m.as_u64()).unwrap_or(0);
                                    let file_name = item.get("fileName").and_then(|n| n.as_str()).unwrap_or("mod.jar").to_string();
                                    let download_url = item.get("downloadUrl").and_then(|u| u.as_str()).map(|s| s.to_string());
                                    map.insert(id, CurseForgeFileInfo {
                                        id,
                                        mod_id,
                                        file_name,
                                        download_url,
                                        size: item.get("fileLength").and_then(|v| v.as_u64()),
                                        sha1: item.get("hashes").and_then(|v| v.as_array()).and_then(|hashes| hashes.iter().find(|h| h.get("algo").and_then(|v| v.as_u64()) == Some(1))).and_then(|h| h.get("value")).and_then(|v| v.as_str()).map(str::to_owned),
                                    });
                                }
                            }
                            break;
                        }
                    }
                } else if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
                    tokio::time::sleep(Duration::from_millis(1500 * (attempt + 1) as u64)).await;
                    continue;
                }
            }
            tokio::time::sleep(Duration::from_millis(350 * (attempt + 1))).await;
        }
    }

    let missing_ids: Vec<u64> = file_ids.iter().copied().filter(|id| !map.contains_key(id)).collect();
    if !missing_ids.is_empty() {
        for chunk in missing_ids.chunks(10) {
            let url = format!("{}/mods/files", CURSEFORGE_API);
            let payload = serde_json::json!({ "fileIds": chunk });
            if let Ok(resp) = http
                .post(&url)
                .header("x-api-key", &key)
                .json(&payload)
                .timeout(Duration::from_secs(20))
                .send()
                .await
            {
                if resp.status().is_success() {
                    if let Ok(json) = resp.json::<serde_json::Value>().await {
                        if let Some(arr) = json.get("data").and_then(|d| d.as_array()) {
                            for item in arr {
                                if let Some(id) = item.get("id").and_then(|i| i.as_u64()) {
                                    let mod_id = item.get("modId").and_then(|m| m.as_u64()).unwrap_or(0);
                                    let file_name = item.get("fileName").and_then(|n| n.as_str()).unwrap_or("mod.jar").to_string();
                                    let download_url = item.get("downloadUrl").and_then(|u| u.as_str()).map(|s| s.to_string());
                                    map.insert(id, CurseForgeFileInfo {
                                        id,
                                        mod_id,
                                        file_name,
                                        download_url,
                                        size: item.get("fileLength").and_then(|v| v.as_u64()),
                                        sha1: item.get("hashes").and_then(|v| v.as_array()).and_then(|hashes| hashes.iter().find(|h| h.get("algo").and_then(|v| v.as_u64()) == Some(1))).and_then(|h| h.get("value")).and_then(|v| v.as_str()).map(str::to_owned),
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    map
}

pub async fn get_file_single(
    http: &reqwest::Client,
    mod_id: u64,
    file_id: u64,
) -> Option<CurseForgeFileInfo> {
    let key = api_key()?;
    let url = format!("{}/mods/{}/files/{}", CURSEFORGE_API, mod_id, file_id);
    for attempt in 0..3 {
        let resp = http
            .get(&url)
            .header("x-api-key", &key)
            .timeout(Duration::from_secs(15))
            .send()
            .await;
        if let Ok(resp) = resp {
            if resp.status().is_success() {
                if let Ok(json) = resp.json::<serde_json::Value>().await {
                    if let Some(item) = json.get("data") {
                        let id = item.get("id").and_then(|i| i.as_u64()).unwrap_or(file_id);
                        let file_name = item.get("fileName").and_then(|n| n.as_str()).unwrap_or("mod.jar").to_string();
                        let download_url = item.get("downloadUrl").and_then(|u| u.as_str()).map(|s| s.to_string());
                        return Some(CurseForgeFileInfo {
                            id,
                            mod_id,
                            file_name,
                            download_url,
                            size: item.get("fileLength").and_then(|v| v.as_u64()),
                            sha1: item.get("hashes").and_then(|v| v.as_array()).and_then(|hashes| hashes.iter().find(|h| h.get("algo").and_then(|v| v.as_u64()) == Some(1))).and_then(|h| h.get("value")).and_then(|v| v.as_str()).map(str::to_owned),
                        });
                    }
                }
            } else if resp.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
                tokio::time::sleep(Duration::from_millis(1000 * (attempt + 1) as u64)).await;
                continue;
            }
        }
        tokio::time::sleep(Duration::from_millis(300 * (attempt + 1))).await;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumbs_up_count_reads_real_curseforge_likes() {
        assert_eq!(thumbs_up_count(&serde_json::json!({"thumbsUpCount": 5195})), Some(5195));
        assert_eq!(thumbs_up_count(&serde_json::json!({"thumbsUpCount": 0})), Some(0));
        assert_eq!(thumbs_up_count(&serde_json::json!({})), None);
    }

    #[test]
    fn newest_installable_release_excludes_server_and_unavailable_archives() {
        let files=ordered_client_files(vec![
            serde_json::json!({"id":1,"fileDate":"2026-10-10T12:00:00Z"}),
            serde_json::json!({"id":4,"fileDate":"2026-10-15T12:00:00Z","isAvailable":false}),
            serde_json::json!({"id":3,"fileDate":"2026-10-14T12:00:00Z","isServerPack":true}),
            serde_json::json!({"id":2,"fileDate":"2026-10-11T10:00:00-03:00"}),
        ]);
        assert_eq!(files.iter().map(|file|file["id"].as_u64().unwrap()).collect::<Vec<_>>(),vec![2,1]);
    }

    #[tokio::test]
    async fn test_curseforge_api_search_and_file_details() {
        let http = reqwest::Client::new();
        let search_res = search_mods(&http, "jei", "1.20.1", "mod", Some("forge"), 5, 0, Some("downloads")).await;
        assert!(search_res.is_ok(), "CurseForge search failed: {:?}", search_res.err());
        let results = search_res.unwrap();
        assert!(!results.is_empty(), "CurseForge search should return at least 1 result for JEI");

        // Test JEI project details & file resolution
        let file_res = get_mod_file_details(&http, "238222", "8792638").await;
        assert!(file_res.is_ok(), "CurseForge file details failed: {:?}", file_res.err());
        let file = file_res.unwrap();
        assert!(file.filename.ends_with(".jar"), "File name should end with .jar: {}", file.filename);
        assert!(!file.url.is_empty(), "Download URL should not be empty");

        // Verify the file URL is downloadable via HTTP
        let head = http.head(&file.url).send().await;
        assert!(head.is_ok(), "HTTP request to download URL failed: {:?}", head.err());
        let resp = head.unwrap();
        assert!(
            resp.status().is_success() || resp.status().is_redirection(),
            "CurseForge file should be downloadable (status: {})",
            resp.status()
        );
    }
}
