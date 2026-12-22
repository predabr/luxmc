use std::collections::HashSet;
use futures_util::StreamExt;
use tokio::io::AsyncWriteExt;

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::core::mods::public_servers::{search_public_servers, PublicServerPage};
use crate::core::mods::{
    atlauncher, curseforge, ftb, hangar, technic, ModProjectDetails, ModSearchResult, ModUpdate,
    ModVersion, ModrinthClient,
};
use crate::db::schema::mods::ModRow;
use crate::error::{AppError, AppResult};
use crate::state::AppState;

fn external_catalog_url(provider: &str) -> AppResult<&'static str> {
    match provider {
        "ftb" => Ok("https://www.feed-the-beast.com/modpacks"),
        "technic" => Ok("https://www.technicpack.net/modpacks"),
        "atlauncher" => Ok("https://atlauncher.com/packs"),
        _ => Err(AppError::InvalidInput("Catálogo externo inválido".into())),
    }
}

#[tauri::command]
pub fn mods_open_catalog(window: tauri::WebviewWindow, provider: String) -> AppResult<()> {
    if window.label() != "main" { return Err(AppError::InvalidInput("Abra o catálogo pelo launcher".into())); }
    mods_open_catalog_core(&provider)
}

pub fn mods_open_catalog_core(provider: &str) -> AppResult<()> {
    crate::commands::instances::open_url_safe(external_catalog_url(provider)?)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModInstallRequest {
    pub profile_id: String,
    pub project_id: String,
    pub version_id: String,
    #[serde(default = "default_source")]
    pub source: String,
    pub content_type: Option<String>,
    #[serde(default)]
    pub world_name: Option<String>,
    #[serde(default)]
    pub icon_url: Option<String>,
}

fn default_source() -> String {
    "modrinth".into()
}

pub(crate) fn content_icon_key(path: &std::path::Path, metadata: &std::fs::Metadata) -> String {
    let artwork_metadata = if metadata.is_dir() { std::fs::metadata(path.join("pack.png")).ok() } else { None };
    let metadata = artwork_metadata.as_ref().unwrap_or(metadata);
    let modified = metadata.modified().ok().and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok()).map(|time| time.as_nanos()).unwrap_or(0);
    format!("content:v4:{}:{}:{}", path.to_string_lossy(), metadata.len(), modified)
}

async fn cache_content_icon(pool: &sqlx::SqlitePool, path: &std::path::Path, icon: Option<&str>) {
    let Some(icon) = icon.filter(|icon| icon.len() <= 4096 && url::Url::parse(icon).ok().is_some_and(|url| url.scheme() == "https")) else { return; };
    if let Ok(metadata) = tokio::fs::metadata(path).await {
        let _ = sqlx::query("INSERT INTO mod_icons (key, icon_url) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET icon_url = excluded.icon_url")
            .bind(content_icon_key(path, &metadata)).bind(icon).execute(pool).await;
    }
}

fn normalize_slug(s: &str) -> String {
    s.to_lowercase()
        .replace(['-', '_'], "")
        .trim()
        .to_string()
}

fn safe_file_name(name: &str) -> String {
    std::path::Path::new(name)
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| !n.is_empty() && *n != "." && *n != "..")
        .map(|n| n.to_string())
        .unwrap_or_else(|| "mod.jar".to_string())
}

fn rank_results(mut results: Vec<ModSearchResult>, sort: &str, limit: u32) -> Vec<ModSearchResult> {
    if sort == "downloads" { results.sort_by(|left, right| right.downloads.cmp(&left.downloads)); }
    results.truncate(limit as usize);
    results
}

fn dedup_results(mut combined: Vec<ModSearchResult>) -> Vec<ModSearchResult> {
    let mut seen_slugs: HashSet<String> = HashSet::new();
    let mut seen_titles: HashSet<String> = HashSet::new();
    combined.retain(|r| {
        let norm_slug = normalize_slug(&r.slug);
        let norm_title = normalize_slug(&r.title);
        let is_new = seen_slugs.insert(norm_slug) && seen_titles.insert(norm_title);
        is_new
    });
    combined
}

use std::sync::OnceLock;
use std::time::{Duration, Instant};
use dashmap::DashMap;

static MODS_SEARCH_CACHE: OnceLock<DashMap<String, (Instant, Vec<ModSearchResult>)>> = OnceLock::new();

fn get_mods_search_cache() -> &'static DashMap<String, (Instant, Vec<ModSearchResult>)> {
    MODS_SEARCH_CACHE.get_or_init(DashMap::new)
}

pub async fn mods_search_core(
    state: &AppState,
    query: String,
    mc_version: String,
    limit: Option<u32>,
    offset: Option<u32>,
    content_type: Option<String>,
    sort_by: Option<String>,
    loader: Option<String>,
    category: Option<String>,
    source: Option<String>,
) -> AppResult<Vec<ModSearchResult>> {
    let limit = limit.unwrap_or(21);
    let offset = offset.unwrap_or(0);
    let content_type = content_type.unwrap_or_else(|| "mod".to_string());
    let sort = sort_by.as_deref().unwrap_or("downloads");
    let src = source.as_deref().unwrap_or("all").to_lowercase();

    let cache_key = format!(
        "{}:{}:{}:{}:{}:{}:{}:{}:{}",
        query,
        mc_version,
        limit,
        offset,
        content_type,
        sort,
        loader.as_deref().unwrap_or(""),
        category.as_deref().unwrap_or(""),
        src
    );

    let cache = get_mods_search_cache();
    if let Some(entry) = cache.get(&cache_key) {
        if entry.0.elapsed() < Duration::from_secs(300) {
            return Ok(entry.1.clone());
        }
    }

    let modrinth_client = ModrinthClient::new(state.http.clone());
    let modpack_only = matches!(content_type.to_lowercase().as_str(), "modpack" | "modpacks" | "mod pack");

    let plugin_only = matches!(content_type.to_lowercase().as_str(), "plugin" | "plugins");
    if plugin_only {
        if !matches!(src.as_str(), "all" | "hangar") {
            return Ok(Vec::new());
        }
        let results = tokio::time::timeout(Duration::from_millis(8000), hangar::search(
            &state.http, &query, &mc_version, loader.as_deref(), category.as_deref(), limit, offset, Some(sort),
        ))
        .await
        .map_err(|_| AppError::InvalidState("O Hangar demorou demais para responder. Tente novamente.".into()))??;
        if !results.is_empty() {
            cache.insert(cache_key, (Instant::now(), results.clone()));
        }
        return Ok(results);
    }
    if src == "hangar" {
        return Ok(Vec::new());
    }
    if !modpack_only && matches!(src.as_str(), "ftb" | "atlauncher" | "technic") {
        return Ok(Vec::new());
    }

    if modpack_only && src == "ftb" {
        let ftb_results = tokio::time::timeout(Duration::from_millis(6000), async {
            ftb::search(&state.http, &query, &mc_version, loader.as_deref(), category.as_deref(), limit, offset, Some(sort)).await
        })
        .await
        .unwrap_or_else(|_| {
            tracing::warn!("Feed The Beast search timed out");
            Ok(Vec::new())
        })
        .unwrap_or_else(|e| {
            tracing::warn!(error = %e, "Feed The Beast search failed");
            Vec::new()
        });
        let sorted = rank_results(ftb_results, sort, limit);
        if !sorted.is_empty() {
            cache.insert(cache_key, (Instant::now(), sorted.clone()));
        }
        return Ok(sorted);
    }

    if modpack_only && src == "atlauncher" {
        let mut atl_results = tokio::time::timeout(Duration::from_millis(6000), async {
            atlauncher::search(&state.http, &query, &mc_version, limit, offset, Some(sort)).await
        })
        .await
        .unwrap_or_else(|_| {
            tracing::warn!("ATLauncher search timed out");
            Ok(Vec::new())
        })
        .unwrap_or_else(|e| {
            tracing::warn!(error = %e, "ATLauncher search failed");
            Vec::new()
        });
        atl_results.truncate(limit as usize);
        if !atl_results.is_empty() {
            cache.insert(cache_key, (Instant::now(), atl_results.clone()));
        }
        return Ok(atl_results);
    }

    if modpack_only && src == "technic" {
        let mut technic_results = tokio::time::timeout(Duration::from_millis(6000), async {
            technic::search(&state.http, &query, limit, offset).await
        })
        .await
        .unwrap_or_else(|_| {
            tracing::warn!("Technic search timed out");
            Ok(Vec::new())
        })
        .unwrap_or_else(|e| {
            tracing::warn!(error = %e, "Technic search failed");
            Vec::new()
        });
        technic_results.truncate(limit as usize);
        if !technic_results.is_empty() {
            cache.insert(cache_key, (Instant::now(), technic_results.clone()));
        }
        return Ok(technic_results);
    }

    let (modrinth_results, curseforge_results, ftb_results, atl_results, technic_results) = match src.as_str() {
        "modrinth" => {
            let m = tokio::time::timeout(Duration::from_millis(7000), async {
                modrinth_client
                    .search_mods(&query, &mc_version, &content_type, loader.as_deref(), category.as_deref(), limit, offset, Some(sort))
                    .await
            })
            .await
            .unwrap_or_else(|_| {
                tracing::warn!("Modrinth search timed out");
                Ok(Vec::new())
            })
            .unwrap_or_else(|e| {
                tracing::warn!(error = %e, "Modrinth search failed");
                Vec::new()
            });
            (m, Vec::new(), Vec::new(), Vec::new(), Vec::new())
        }
        "curseforge" => {
            let c = tokio::time::timeout(Duration::from_millis(7000), async {
                curseforge::search_mods(&state.http, &query, &mc_version, &content_type, loader.as_deref(), limit, offset, Some(sort))
                    .await
            })
            .await
            .unwrap_or_else(|_| {
                tracing::warn!("CurseForge search timed out");
                Ok(Vec::new())
            })
            .unwrap_or_else(|e| {
                tracing::warn!(error = %e, "CurseForge search failed");
                Vec::new()
            });
            (Vec::new(), c, Vec::new(), Vec::new(), Vec::new())
        }
        _ => {
            tokio::join!(
                async {
                    tokio::time::timeout(Duration::from_millis(7000), async {
                        modrinth_client
                            .search_mods(&query, &mc_version, &content_type, loader.as_deref(), category.as_deref(), limit, offset, Some(sort))
                            .await
                    })
                    .await
                    .unwrap_or_else(|_| {
                        tracing::warn!("Modrinth search timed out");
                        Ok(Vec::new())
                    })
                    .unwrap_or_else(|e| {
                        tracing::warn!(error = %e, "Modrinth search failed");
                        Vec::new()
                    })
                },
                async {
                    tokio::time::timeout(Duration::from_millis(7000), async {
                        curseforge::search_mods(&state.http, &query, &mc_version, &content_type, loader.as_deref(), limit, offset, Some(sort))
                            .await
                    })
                    .await
                    .unwrap_or_else(|_| {
                        tracing::warn!("CurseForge search timed out");
                        Ok(Vec::new())
                    })
                    .unwrap_or_else(|e| {
                        tracing::warn!(error = %e, "CurseForge search failed");
                        Vec::new()
                    })
                },
                async {
                    if !modpack_only { return Vec::new(); }
                    tokio::time::timeout(Duration::from_millis(6000), async {
                        ftb::search(&state.http, &query, &mc_version, loader.as_deref(), category.as_deref(), limit, offset, Some(sort)).await
                    })
                    .await
                    .unwrap_or_else(|_| {
                        tracing::warn!("Feed The Beast search timed out");
                        Ok(Vec::new())
                    })
                    .unwrap_or_else(|e| {
                        tracing::warn!(error = %e, "Feed The Beast search failed");
                        Vec::new()
                    })
                },
                async {
                    if !modpack_only { return Vec::new(); }
                    tokio::time::timeout(Duration::from_millis(6000), async {
                        atlauncher::search(&state.http, &query, &mc_version, limit, offset, Some(sort)).await
                    })
                    .await
                    .unwrap_or_else(|_| {
                        tracing::warn!("ATLauncher search timed out");
                        Ok(Vec::new())
                    })
                    .unwrap_or_else(|e| {
                        tracing::warn!(error = %e, "ATLauncher search failed");
                        Vec::new()
                    })
                },
                async {
                    if !modpack_only { return Vec::new(); }
                    tokio::time::timeout(Duration::from_millis(6000), async {
                        technic::search(&state.http, &query, limit, offset).await
                    })
                    .await
                    .unwrap_or_else(|_| {
                        tracing::warn!("Technic search timed out");
                        Ok(Vec::new())
                    })
                    .unwrap_or_else(|e| {
                        tracing::warn!(error = %e, "Technic search failed");
                        Vec::new()
                    })
                }
            )
        }
    };

    tracing::info!(
        modrinth_count = modrinth_results.len(),
        curseforge_count = curseforge_results.len(),
        ftb_count = ftb_results.len(),
        atlauncher_count = atl_results.len(),
        technic_count = technic_results.len(),
        query = %query,
        offset = %offset,
        content_type = %content_type,
        sort = %sort,
        source = %src,
        "mods_search completed"
    );

    let mut combined = modrinth_results;
    combined.extend(curseforge_results);
    combined.extend(ftb_results);
    combined.extend(atl_results);
    combined.extend(technic_results);
    let combined = rank_results(dedup_results(combined), sort, limit);

    if !combined.is_empty() {
        if cache.len() > 300 {
            cache.clear();
        }
        cache.insert(cache_key, (Instant::now(), combined.clone()));
    }

    Ok(combined)
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn mods_search(
    state: State<'_, AppState>,
    query: String,
    mcVersion: String,
    limit: Option<u32>,
    offset: Option<u32>,
    contentType: Option<String>,
    sortBy: Option<String>,
    loader: Option<String>,
    category: Option<String>,
    source: Option<String>,
) -> AppResult<Vec<ModSearchResult>> {
    mods_search_core(&state, query, mcVersion, limit, offset, contentType, sortBy, loader, category, source).await
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn mods_search_typed(
    state: State<'_, AppState>,
    query: String,
    mcVersion: String,
    contentType: String,
    limit: Option<u32>,
    offset: Option<u32>,
    sortBy: Option<String>,
    loader: Option<String>,
    category: Option<String>,
    source: Option<String>,
) -> AppResult<Vec<ModSearchResult>> {
    mods_search(state, query, mcVersion, limit, offset, Some(contentType), sortBy, loader, category, source).await
}

pub async fn mods_versions_core(
    state: &AppState,
    project_id: String,
    mc_version: String,
    source: Option<String>,
) -> AppResult<Vec<ModVersion>> {
    let src = source.as_deref().unwrap_or("modrinth");
    tracing::info!(project_id = %project_id, mc_version = %mc_version, source = %src, "mods_versions called");

    let result = match src {
        "curseforge" => {
            curseforge::get_mod_versions(&state.http, &project_id, &mc_version).await
        }
        "ftb" => ftb::versions(&state.http, &project_id, &mc_version).await,
        "atlauncher" => atlauncher::versions(&state.http, &project_id, &mc_version).await,
        "technic" => technic::versions(&state.http, &project_id, &mc_version).await,
        "hangar" => hangar::versions(&state.http, &project_id, &mc_version).await,
        _ => {
            let modrinth_client = ModrinthClient::new(state.http.clone());
            modrinth_client.get_mod_versions(&project_id, &mc_version).await
        }
    };

    result
}

pub async fn catalog_servers_search_core(
    state: &AppState,
    query: String,
    game_version: Option<String>,
    server_type: Option<String>,
    categories: Vec<String>,
    limit: Option<u32>,
    offset: Option<u32>,
    sort_by: Option<String>,
) -> AppResult<PublicServerPage> {
    search_public_servers(
        &state.http,
        &query,
        game_version.as_deref().filter(|value| !value.is_empty()),
        server_type.as_deref().filter(|value| !value.is_empty()),
        &categories,
        limit.unwrap_or(20),
        offset.unwrap_or(0),
        sort_by.as_deref(),
    )
    .await
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn catalog_servers_search(
    state: State<'_, AppState>,
    query: String,
    gameVersion: Option<String>,
    serverType: Option<String>,
    categories: Option<Vec<String>>,
    limit: Option<u32>,
    offset: Option<u32>,
    sortBy: Option<String>,
) -> AppResult<PublicServerPage> {
    catalog_servers_search_core(&state, query, gameVersion, serverType, categories.unwrap_or_default(), limit, offset, sortBy).await
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn mods_versions(
    state: State<'_, AppState>,
    projectId: String,
    mcVersion: String,
    source: Option<String>,
) -> AppResult<Vec<ModVersion>> {
    mods_versions_core(&state, projectId, mcVersion, source).await
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModVersionHistoryPage {
    versions: Vec<ModVersion>,
    next_offset: Option<u32>,
}

pub async fn mods_version_history_core(state: &AppState, project_id: String, source: String, offset: u32) -> AppResult<ModVersionHistoryPage> {
    let valid_project = if source == "hangar" {
        hangar::valid_project_id(&project_id)
    } else {
        !project_id.is_empty() && !project_id.contains("..") && project_id.chars().all(|character| character.is_ascii_alphanumeric() || character == '-' || character == '_' || character == '.')
    };
    if !valid_project {
        return Err(AppError::InvalidInput("Projeto inválido".into()));
    }
    let (versions, next_offset) = match source.as_str() {
        "curseforge" => curseforge::get_mod_versions_page(&state.http, &project_id, "", offset).await?,
        "modrinth" => {
            if offset > 10000 { return Err(AppError::InvalidInput("Página inválida".into())); }
            let versions = ModrinthClient::new(state.http.clone()).get_mod_versions(&project_id, "").await?;
            let next = offset as usize + 50;
            let more = next < versions.len();
            (versions.into_iter().skip(offset as usize).take(50).collect(), more.then_some(next as u32))
        },
        "ftb" => {
            if offset > 1000 { return Err(AppError::InvalidInput("Página inválida".into())); }
            let versions = ftb::versions(&state.http, &project_id, "").await?;
            let next = offset as usize + 50;
            let more = next < versions.len();
            (versions.into_iter().skip(offset as usize).take(50).collect(), more.then_some(next as u32))
        },
        "atlauncher" => {
            if offset > 1000 { return Err(AppError::InvalidInput("Página inválida".into())); }
            let versions = atlauncher::versions(&state.http, &project_id, "").await?;
            let next = offset as usize + 50;
            let more = next < versions.len();
            (versions.into_iter().skip(offset as usize).take(50).collect(), more.then_some(next as u32))
        },
        "technic" => {
            if offset > 1000 { return Err(AppError::InvalidInput("Página inválida".into())); }
            let versions = technic::versions(&state.http, &project_id, "").await?;
            let next = offset as usize + 50;
            let more = next < versions.len();
            (versions.into_iter().skip(offset as usize).take(50).collect(), more.then_some(next as u32))
        },
        "hangar" => {
            if offset > 10000 { return Err(AppError::InvalidInput("Página inválida".into())); }
            hangar::versions_page(&state.http, &project_id, offset).await?
        },
        _ => return Err(AppError::InvalidInput("Provedor inválido".into())),
    };
    Ok(ModVersionHistoryPage { versions, next_offset })
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn mods_version_history(state: State<'_, AppState>, projectId: String, source: String, offset: u32) -> AppResult<ModVersionHistoryPage> {
    mods_version_history_core(&state, projectId, source, offset).await
}

pub async fn mods_project_details_core(
    state: &AppState,
    project_id: String,
    source: Option<String>,
) -> AppResult<ModProjectDetails> {
    let src = source.as_deref().unwrap_or("modrinth");
    match src {
        "curseforge" => curseforge::get_mod_details(&state.http, &project_id).await,
        "ftb" => ftb::details(&state.http, &project_id).await,
        "atlauncher" => atlauncher::details(&state.http, &project_id).await,
        "technic" => technic::details(&state.http, &project_id).await,
        "hangar" => hangar::details(&state.http, &project_id).await,
        _ => {
            let client = ModrinthClient::new(state.http.clone());
            client.get_project_details(&project_id).await
        }
    }
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn mods_project_details(
    state: State<'_, AppState>,
    projectId: String,
    source: Option<String>,
) -> AppResult<ModProjectDetails> {
    mods_project_details_core(&state, projectId, source).await
}

pub async fn mods_changelog_core(state: &AppState, project_id: String, version_id: String, source: String) -> AppResult<String> {
    if source == "atlauncher" || source == "technic" {
        return Ok(String::new());
    }
    if source == "hangar" {
        return hangar::changelog(&state.http, &project_id, &version_id).await;
    }
    if [&project_id, &version_id].iter().any(|value| value.is_empty() || value.len() > 80 || !value.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')) {
        return Err(crate::error::AppError::InvalidInput("Identificador de versão inválido".into()));
    }
    if source == "curseforge" {
        return curseforge::get_file_changelog(&state.http, &project_id, &version_id).await;
    }
    if source == "ftb" { return ftb::changelog(&state.http, &project_id, &version_id).await; }
    if source != "modrinth" { return Err(crate::error::AppError::InvalidInput("Fonte inválida".into())); }
    let value: serde_json::Value = state.http.get(format!("https://api.modrinth.com/v2/version/{version_id}"))
        .timeout(std::time::Duration::from_secs(15)).send().await?.error_for_status()?.json().await?;
    if value["project_id"].as_str() != Some(project_id.as_str()) { return Err(crate::error::AppError::InvalidInput("Versão de outro projeto".into())); }
    Ok(value["changelog"].as_str().unwrap_or_default().to_owned())
}

#[tauri::command]
pub async fn mods_changelog(state: State<'_, AppState>, project_id: String, version_id: String, source: String) -> AppResult<String> {
    mods_changelog_core(&state, project_id, version_id, source).await
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn mods_list(profileId: String) -> AppResult<Vec<ModRow>> {
    let db = crate::db::shared_db().await?;
    crate::db::schema::mods::list_by_profile(&db, &profileId).await
}

pub(crate) async fn datapack_directory(game_dir: &str, name: Option<&str>) -> AppResult<std::path::PathBuf> {
        let name = name.ok_or_else(|| crate::error::AppError::InvalidInput("Selecione o mundo que receberá o datapack".into()))?;
        if name.is_empty() || name.contains(['/', '\\']) || name == "." || name == ".." { return Err(crate::error::AppError::InvalidInput("Mundo inválido".into())); }
        let saves = tokio::fs::canonicalize(std::path::PathBuf::from(game_dir).join("saves")).await?;
        let world = tokio::fs::canonicalize(saves.join(name)).await?;
        if world.parent() != Some(saves.as_path()) || !world.join("level.dat").is_file() { return Err(crate::error::AppError::InvalidInput("Mundo inválido".into())); }
        let dir = world.join("datapacks");
        tokio::fs::create_dir_all(&dir).await?;
        if tokio::fs::canonicalize(&dir).await?.parent() != Some(world.as_path()) { return Err(crate::error::AppError::InvalidInput("Pasta de datapacks inválida".into())); }
        Ok(dir)
}

pub async fn mods_install_core(state: &AppState, request: ModInstallRequest) -> AppResult<()> {
    if request.content_type.as_deref().is_some_and(|kind| kind == "plugin") {
        let _guard = state.launch_lock.try_lock().map_err(|_| crate::error::AppError::InvalidState("Aguarde a preparação ou instalação em andamento.".into()))?;
        return mods_install_plugin_core(state, request).await;
    }
    if request.content_type.as_deref().is_none_or(|kind| kind == "mod") {
        mods_install_with_deps_core(state, request).await.map(|_| ())
    } else {
        let _guard = state.launch_lock.try_lock().map_err(|_| crate::error::AppError::InvalidState("Aguarde a preparação ou instalação em andamento.".into()))?;
        mods_install_single_core(state, request).await
    }
}

async fn mods_install_single_core(state: &AppState, request: ModInstallRequest) -> AppResult<()> {
    tracing::info!(profile_id = %request.profile_id, project_id = %request.project_id, version_id = %request.version_id, source = %request.source, content_type = ?request.content_type, "mods_install called");
    let target_subfolder = content_subfolder(request.content_type.as_deref());
    let is_world = target_subfolder == "world-import";

    let db = crate::db::shared_db().await?;
    let profile = sqlx::query_as::<_, crate::db::models::ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&request.profile_id)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| crate::error::AppError::NotFound(format!("profile {} not found", request.profile_id)))?;
    ensure_content_idle(&profile.game_dir)?;
    if target_subfolder == "mods" && matches!(profile.loader.as_str(), "vanilla" | "") {
        return Err(crate::error::AppError::InvalidInput("Esta instância Vanilla aceita resource packs e data packs, mas mods precisam de um loader compatível.".into()));
    }
    let target_dir = if is_world {
        let dir = std::env::temp_dir().join(format!("luxmc-world-{}", uuid::Uuid::new_v4()));
        tokio::fs::create_dir_all(&dir).await?;
        dir
    } else if target_subfolder == "datapacks" {
        datapack_directory(&profile.game_dir, request.world_name.as_deref()).await?
    } else {
        let dir = std::path::PathBuf::from(&profile.game_dir).join(target_subfolder);
        tokio::fs::create_dir_all(&dir).await?;
        dir
    };

    let (file_url, file_name, file_size, file_sha1) = match request.source.as_str() {
        "curseforge" => {
            let versions = curseforge::get_mod_versions(&state.http, &request.project_id, &profile.mc_version).await?;
            let version = versions.iter().find(|version| version.id == request.version_id)
                .ok_or_else(|| crate::error::AppError::InvalidInput(format!("Nenhum arquivo selecionado compatível com Minecraft {}. A instância foi preservada.", profile.mc_version)))?;
            if target_subfolder == "mods" && !version.loaders.is_empty() && !loader_matches(&version.loaders, &profile.loader) {
                return Err(crate::error::AppError::InvalidInput("O mod selecionado pertence a outro loader.".into()));
            }
            if let Ok(file) = curseforge::get_mod_file_details(&state.http, &request.project_id, &request.version_id).await { (file.url, file.filename, file.size, file.sha1) }
            else {
                let file = version.files.first().ok_or_else(|| crate::error::AppError::NotFound("Arquivo CurseForge indisponível".into()))?;
                (file.url.clone(), file.filename.clone(), file.size, file.sha1.clone())
            }
        }
        _ => {
            let version = ModrinthClient::new(state.http.clone()).get_version_detail(&request.project_id, &request.version_id, &profile.mc_version).await?;
            if target_subfolder == "mods" { validate_mod_version(&version, &profile.mc_version, &profile.loader)?; }
            let file = version.files.first().ok_or_else(|| crate::error::AppError::NotFound("Arquivo Modrinth indisponível".into()))?;
            (file.url.clone(), file.filename.clone(), file.size, file.sha1.clone())
        }
    };
    let file_name = safe_file_name(&file_name);

    tracing::info!(
        source = %request.source,
        project_id = %request.project_id,
        version_id = %request.version_id,
        target_subfolder = %target_subfolder,
        file = %file_name,
        url = %file_url,
        "downloading item"
    );
    let edge_fallback_url = if request.source == "curseforge" {
        if let Ok(id_num) = request.version_id.parse::<u64>() {
            let p1 = id_num / 1000;
            let p2 = id_num % 1000;
            Some(format!(
                "https://edge.forgecdn.net/files/{}/{}/{}",
                p1,
                p2,
                urlencoding::encode(&file_name)
            ))
        } else {
            None
        }
    } else {
        None
    };

    let download_target = if file_url.is_empty() {
        edge_fallback_url.clone().unwrap_or_default()
    } else {
        file_url.clone()
    };

    let resp_res = state.http.get(&download_target).send().await;
    let resp = match resp_res {
        Ok(r) if r.status().is_success() => r,
        _ => {
            if let Some(ref fallback) = edge_fallback_url {
                if fallback != &download_target {
                    tracing::info!(fallback_url = %fallback, "Primary download failed, attempting CurseForge Edge CDN fallback");
                    state.http.get(fallback).send().await?.error_for_status()?
                } else if let Ok(r) = resp_res {
                    r.error_for_status()?
                } else {
                    return Err(crate::error::AppError::NotFound(format!("Failed to download file from {}", download_target)));
                }
            } else {
                resp_res?.error_for_status()?
            }
        }
    };

    use futures_util::StreamExt;
    use tokio::io::AsyncWriteExt;
    let fallback_name = if is_world { "world.zip" } else { "mod.jar" };
    let safe_name = std::path::Path::new(&file_name)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(fallback_name);
    let mut file_path = target_dir.join(safe_name);
    let tmp_path = target_dir.join(format!("{}.{}.part", safe_name, uuid::Uuid::new_v4()));
    let write_result: AppResult<()> = async {
        let mut stream = resp.bytes_stream();
        let mut total = 0u64;
        let mut digest = sha1::Sha1::default();
        let mut file = tokio::fs::File::create(&tmp_path).await.map_err(|e| {
            tracing::error!(path = %tmp_path.display(), error = %e, "failed to create temp file");
            e
        })?;
        while let Some(chunk) = stream.next().await {
            let bytes = chunk.map_err(|e| {
                tracing::error!(url = %file_url, error = %e, "stream error");
                crate::error::AppError::Http(e)
            })?;
            total += bytes.len() as u64;
            sha1::Digest::update(&mut digest, &bytes);
            file.write_all(&bytes).await?;
        }
        file.flush().await?;
        drop(file);
        if total == 0 || (file_size > 0 && total != file_size) || (!file_sha1.is_empty() && !format!("{:x}", sha1::Digest::finalize(digest)).eq_ignore_ascii_case(&file_sha1)) {
            return Err(crate::error::AppError::InvalidInput("O download do conteúdo está incompleto ou falhou na verificação. O arquivo anterior foi preservado.".into()));
        }
        let staged = tmp_path.clone();
        let target = file_path.clone();
        file_path = tokio::task::spawn_blocking(move || publish_content_file(&staged, &target, target_subfolder != "mods"))
            .await.map_err(|error| crate::error::AppError::Internal(error.to_string()))??;
        Ok(())
    }
    .await;
    if let Err(error) = write_result {
        let _ = tokio::fs::remove_file(&tmp_path).await;
        return Err(error);
    }

    if is_world {
        let source = file_path.to_string_lossy().to_string();
        let imported =
            crate::commands::instances::instance_world_import(profile.id.clone(), source).await;
        let _ = tokio::fs::remove_dir_all(&target_dir).await;
        let world = imported?;
        let mod_row = ModRow {
            profile_id: profile.id.clone(),
            project_id: request.project_id,
            version_id: request.version_id,
            file_name: world.folder_name,
            sha1: String::new(),
            source: request.source,
            installed_at: String::new(),
            content_type: "world".to_string(),
            world_name: None,
        };
        crate::db::schema::mods::upsert(&db, &mod_row).await?;
        return Ok(());
    }

    let resolved_profile_id = profile.id.clone();
    cache_content_icon(db.pool(), &file_path, request.icon_url.as_deref()).await;

    let content_type = canonical_content_type(request.content_type.as_deref());
    let mod_row = ModRow {
        profile_id: resolved_profile_id.clone(),
        project_id: request.project_id,
        version_id: request.version_id,
        file_name: file_name.clone(),
        sha1: file_sha1,
        source: request.source,
        installed_at: String::new(),
        content_type: content_type.to_string(),
        world_name: if content_type == "datapack" { request.world_name.clone() } else { None },
    };
    crate::db::schema::mods::upsert(&db, &mod_row).await?;

    if content_type == "mod" {
        let _ = crate::db::schema::mods::refresh_mod_count(&db, &resolved_profile_id, std::path::Path::new(&profile.game_dir)).await;
    }

    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct InstalledPlugin {
    project_id: String,
    version_id: String,
    file_name: String,
    sha256: String,
    source: String,
    installed_at: String,
}

async fn plan_hangar_plugin(
    state: &AppState,
    mc_version: &str,
    project_id: &str,
    version_id: &str,
    planned: &mut std::collections::BTreeMap<String, (String, hangar::InstallFile)>,
    depth: usize,
) -> AppResult<()> {
    if depth > 8 || planned.len() > 32 {
        return Err(AppError::InvalidInput(
            "A árvore de dependências do plugin é grande demais. O servidor foi preservado.".into(),
        ));
    }
    if planned.contains_key(project_id) {
        return Ok(());
    }
    let (platform, _) = hangar::parse_version_id(version_id)?;
    if platform != "PAPER" {
        return Err(AppError::InvalidInput(
            "Este arquivo é para Velocity/Waterfall e não pode ser instalado em um servidor Paper.".into(),
        ));
    }
    let file = hangar::install_file(&state.http, project_id, version_id).await?;
    if !file.game_versions.is_empty()
        && !file.game_versions.iter().any(|version| version == mc_version)
    {
        return Err(AppError::InvalidInput(format!(
            "Esta versão do plugin não é compatível com Minecraft {mc_version}. O servidor foi preservado."
        )));
    }
    let dependencies = file.dependencies.clone();
    planned.insert(project_id.to_string(), (version_id.to_string(), file));
    for dependency in dependencies {
        let dependency_project = hangar::resolve_dependency(&state.http, &dependency).await?;
        if planned.contains_key(&dependency_project) {
            continue;
        }
        let versions = hangar::versions(&state.http, &dependency_project, mc_version).await?;
        let selected = versions
            .iter()
            .find(|version| version.loaders.iter().any(|loader| loader == "paper"))
            .ok_or_else(|| {
                AppError::InvalidInput(format!(
                    "A dependência obrigatória {} não tem versão Paper compatível com Minecraft {mc_version}. O servidor foi preservado.",
                    dependency.name
                ))
            })?;
        Box::pin(plan_hangar_plugin(
            state,
            mc_version,
            &dependency_project,
            &selected.id.clone(),
            planned,
            depth + 1,
        ))
        .await?;
    }
    Ok(())
}

async fn download_plugin_file(
    state: &AppState,
    plugins_dir: &std::path::Path,
    file: &hangar::InstallFile,
) -> AppResult<(std::path::PathBuf, String)> {
    let url = url::Url::parse(&file.url)
        .map_err(|_| AppError::InvalidInput("URL de download do plugin inválida.".into()))?;
    if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some() {
        return Err(AppError::InvalidInput(
            "O Hangar retornou um download inseguro. O servidor foi preservado.".into(),
        ));
    }
    let filename = safe_file_name(&file.filename);
    if !filename.to_ascii_lowercase().ends_with(".jar") {
        return Err(AppError::InvalidInput(
            "O arquivo do plugin não é um JAR válido.".into(),
        ));
    }
    let response = state
        .http
        .get(url)
        .timeout(std::time::Duration::from_secs(120))
        .send()
        .await?
        .error_for_status()?;
    if response
        .content_length()
        .is_some_and(|size| size > 256 * 1024 * 1024)
    {
        return Err(AppError::InvalidInput("Plugin grande demais para instalar.".into()));
    }
    let tmp_path = plugins_dir.join(format!(".{filename}.{}.part", uuid::Uuid::new_v4()));
    let result: AppResult<String> = async {
        let mut stream = response.bytes_stream();
        let mut output = tokio::fs::File::create(&tmp_path).await?;
        let mut total = 0u64;
        let mut digest = sha2::Sha256::default();
        while let Some(chunk) = stream.next().await {
            let bytes = chunk?;
            total += bytes.len() as u64;
            if total > 256 * 1024 * 1024 {
                return Err(AppError::InvalidInput("Plugin grande demais para instalar.".into()));
            }
            sha2::Digest::update(&mut digest, &bytes);
            output.write_all(&bytes).await?;
        }
        output.flush().await?;
        drop(output);
        let hash = format!("{:x}", sha2::Digest::finalize(digest));
        if total == 0
            || (file.size > 0 && total != file.size)
            || (!file.sha256.is_empty() && !hash.eq_ignore_ascii_case(&file.sha256))
        {
            return Err(AppError::InvalidInput(
                "O download do plugin está incompleto ou falhou na verificação SHA-256. O arquivo anterior foi preservado.".into(),
            ));
        }
        Ok(hash)
    }
    .await;
    match result {
        Ok(hash) => Ok((tmp_path, hash)),
        Err(error) => {
            let _ = tokio::fs::remove_file(&tmp_path).await;
            Err(error)
        }
    }
}

async fn mods_install_plugin_core(state: &AppState, request: ModInstallRequest) -> AppResult<()> {
    if request.source != "hangar" {
        return Err(AppError::InvalidInput(
            "Plugins do catálogo são instalados pelo Hangar.".into(),
        ));
    }
    let manager = crate::commands::local_servers::manager(&state.http)?;
    let config = manager.config(&request.profile_id).await.map_err(|_| {
        AppError::InvalidInput(
            "Selecione um servidor local Paper para instalar o plugin.".into(),
        )
    })?;
    let loader = manager.loader(&config.id).await?;
    if loader.kind != "paper" {
        return Err(AppError::InvalidInput(
            "Plugins Hangar precisam de um servidor Paper. Crie ou configure um servidor Paper antes de instalar.".into(),
        ));
    }
    let overview = manager.list(0).await?;
    if overview
        .states
        .iter()
        .any(|server| server.id == config.id && server.phase != "stopped" && server.phase != "failed")
    {
        return Err(AppError::InvalidState(
            "Pare e salve o servidor antes de instalar ou atualizar plugins.".into(),
        ));
    }
    let mut planned = std::collections::BTreeMap::new();
    plan_hangar_plugin(
        state,
        &config.mc_version,
        &request.project_id,
        &request.version_id,
        &mut planned,
        0,
    )
    .await?;
    let directory = manager.directory(&config.id).await?;
    let plugins_dir = directory.join("plugins");
    tokio::fs::create_dir_all(&plugins_dir).await?;
    if tokio::fs::canonicalize(&plugins_dir).await?.parent() != Some(directory.as_path()) {
        return Err(AppError::InvalidInput("Pasta de plugins inválida.".into()));
    }
    let registry_path = directory.join("luxmc-plugins.json");
    let mut registry: Vec<InstalledPlugin> = tokio::fs::read(&registry_path)
        .await
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    let mut staged = Vec::new();
    for (project_id, (version_id, file)) in &planned {
        match download_plugin_file(state, &plugins_dir, file).await {
            Ok((tmp_path, hash)) => staged.push((
                project_id.clone(),
                version_id.clone(),
                safe_file_name(&file.filename),
                tmp_path,
                hash,
            )),
            Err(error) => {
                for (_, _, _, tmp_path, _) in staged {
                    let _ = tokio::fs::remove_file(tmp_path).await;
                }
                return Err(error);
            }
        }
    }
    for (project_id, version_id, filename, tmp_path, hash) in staged {
        let target = plugins_dir.join(&filename);
        let publish = tokio::task::spawn_blocking({
            let tmp_path = tmp_path.clone();
            let target = target.clone();
            move || publish_content_file(&tmp_path, &target, false)
        })
        .await
        .map_err(|error| AppError::Internal(error.to_string()))?;
        if let Err(error) = publish {
            let _ = tokio::fs::remove_file(&tmp_path).await;
            return Err(error);
        }
        if let Some(old) = registry
            .iter()
            .find(|item| item.project_id == project_id && item.file_name != filename)
            .cloned()
        {
            let old_path = plugins_dir.join(safe_file_name(&old.file_name));
            if old_path.is_file() {
                let _ = tokio::fs::remove_file(old_path).await;
            }
        }
        registry.retain(|item| item.project_id != project_id);
        registry.push(InstalledPlugin {
            project_id,
            version_id,
            file_name: filename,
            sha256: hash,
            source: "hangar".into(),
            installed_at: chrono::Utc::now().to_rfc3339(),
        });
    }
    crate::core::mods::pack_download::atomic_write(
        &registry_path,
        &serde_json::to_vec_pretty(&registry)?,
    )
    .await?;
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginServerTarget {
    pub id: String,
    pub name: String,
    pub mc_version: String,
    pub loader: String,
    pub running: bool,
    pub installed: Vec<InstalledPlugin>,
}

pub async fn mods_plugin_servers_core(state: &AppState) -> AppResult<Vec<PluginServerTarget>> {
    let manager = crate::commands::local_servers::manager(&state.http)?;
    let overview = manager.list(0).await?;
    let mut targets = Vec::new();
    for config in overview.servers {
        let loader = manager.loader(&config.id).await.unwrap_or_default();
        if loader.kind != "paper" {
            continue;
        }
        let directory = manager.directory(&config.id).await?;
        let installed = tokio::fs::read(directory.join("luxmc-plugins.json"))
            .await
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        targets.push(PluginServerTarget {
            running: overview.states.iter().any(|server| {
                server.id == config.id && server.phase != "stopped" && server.phase != "failed"
            }),
            id: config.id,
            name: config.name,
            mc_version: config.mc_version,
            loader: loader.kind,
            installed,
        });
    }
    Ok(targets)
}

#[tauri::command]
pub async fn mods_plugin_servers(
    state: State<'_, AppState>,
) -> AppResult<Vec<PluginServerTarget>> {
    mods_plugin_servers_core(&state).await
}

#[tauri::command]
pub async fn mods_install(state: State<'_, AppState>, request: ModInstallRequest) -> AppResult<()> {
    mods_install_core(&state, request).await
}

pub async fn mods_install_with_deps_core(
    state: &AppState,
    request: ModInstallRequest,
) -> AppResult<Vec<String>> {
    let _guard = state.launch_lock.try_lock().map_err(|_| crate::error::AppError::InvalidState("Aguarde a preparação ou instalação em andamento.".into()))?;
    if request.content_type.as_deref().is_some_and(|kind| kind != "mod") {
        let project = request.project_id.clone();
        mods_install_single_core(state, request).await?;
        return Ok(vec![project]);
    }
    let db = crate::db::shared_db().await?;
    let profile = sqlx::query_as::<_, crate::db::models::ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&request.profile_id).fetch_optional(db.pool()).await?
        .ok_or_else(|| crate::error::AppError::NotFound("Instância não encontrada; selecione novamente a instância.".into()))?;
    if matches!(profile.loader.as_str(), "vanilla" | "") {
        return Err(crate::error::AppError::InvalidInput("Mods precisam de Fabric, Quilt, Forge ou NeoForge. Escolha um loader compatível nas configurações da instância.".into()));
    }
    ensure_content_idle(&profile.game_dir)?;
    let client = ModrinthClient::new(state.http.clone());
    let mut queue = vec![(request.project_id.clone(), request.version_id.clone())];
    let mut planned = std::collections::BTreeMap::<String, crate::core::mods::ModVersionDetail>::new();
    let existing = crate::db::schema::mods::list_by_profile(&db, &profile.id).await?;
    while let Some((project, version_id)) = queue.pop() {
        if planned.len() >= 256 { return Err(crate::error::AppError::InvalidInput("A árvore de dependências excedeu 256 projetos.".into())); }
        let version = if request.source == "curseforge" {
            let versions = curseforge::get_mod_versions(&state.http, &project, &profile.mc_version).await?;
            let selected = versions.into_iter().find(|version| version.id == version_id).ok_or_else(|| crate::error::AppError::InvalidInput("Arquivo CurseForge incompatível com a versão da instância.".into()))?;
            let file = curseforge::get_mod_file_details(&state.http, &project, &version_id).await?;
            crate::core::mods::ModVersionDetail { id: selected.id, project_id: project.clone(), name: selected.name, version_number: selected.version_number, loaders: selected.loaders, game_versions: vec![profile.mc_version.clone()], files: vec![file], dependencies: curseforge::file_dependencies(&state.http, &project, &version_id).await? }
        } else { client.get_version_detail(&project, &version_id, &profile.mc_version).await? };
        validate_mod_version(&version, &profile.mc_version, &profile.loader)?;
        if let Some(previous) = planned.get(&version.project_id) {
            if previous.id != version.id { return Err(crate::error::AppError::InvalidInput(format!("Dependências exigem versões diferentes de {}. A instância foi preservada.", version.project_id))); }
            continue;
        }
        for dependency in &version.dependencies {
            if dependency.dependency_type != "required" { continue; }
            let selected = if let Some(pin) = &dependency.version_id { pin.clone() } else {
                if dependency.project_id.is_empty() { return Err(crate::error::AppError::InvalidInput("Uma dependência externa precisa de instalação manual. A instância foi preservada.".into())); }
                let mut candidates = if request.source == "curseforge" { curseforge::get_mod_versions(&state.http, &dependency.project_id, &profile.mc_version).await?.into_iter().filter(|version| loader_matches(&version.loaders, &profile.loader)).collect() } else { client.get_mod_versions_filtered(&dependency.project_id, &profile.mc_version, Some(&profile.loader)).await? };
                if request.source != "curseforge" && candidates.is_empty() && profile.loader == "quilt" { candidates = client.get_mod_versions_filtered(&dependency.project_id, &profile.mc_version, Some("fabric")).await?; }
                candidates.first().map(|version| version.id.clone()).ok_or_else(|| crate::error::AppError::InvalidInput(format!("Dependência {} sem versão compatível com Minecraft {} / {}.", dependency.project_id, profile.mc_version, profile.loader)))?
            };
            queue.push((dependency.project_id.clone(), selected));
        }
        planned.insert(version.project_id.clone(), version);
    }
    for version in planned.values() {
        for dependency in version.dependencies.iter().filter(|dep| dep.dependency_type == "incompatible") {
            let conflict = planned.values().any(|item| (dependency.project_id.is_empty() || item.project_id == dependency.project_id) && dependency.version_id.as_ref().is_none_or(|pin| pin == &item.id))
                || existing.iter().any(|item| item.source == request.source && !planned.contains_key(&item.project_id) && (dependency.project_id.is_empty() || item.project_id == dependency.project_id) && dependency.version_id.as_ref().is_none_or(|pin| pin == &item.version_id));
            if conflict { return Err(crate::error::AppError::InvalidInput(format!("{} é incompatível com {}. Nenhum arquivo foi alterado.", version.name, dependency.project_id))); }
        }
    }
    let mut filenames = HashSet::new();
    for version in planned.values() {
        let file = version.files.first().ok_or_else(|| crate::error::AppError::NotFound("Arquivo instalável ausente".into()))?;
        if !filenames.insert(safe_file_name(&file.filename)) { return Err(crate::error::AppError::InvalidInput("Dois projetos usam o mesmo nome de arquivo. A instalação foi cancelada para preservar a instância.".into())); }
    }
    let mods_dir = std::path::PathBuf::from(&profile.game_dir).join("mods");
    let staging = std::path::PathBuf::from(&profile.game_dir).join(".luxmc").join(format!("install-{}", uuid::Uuid::new_v4()));
    let result: AppResult<Vec<String>> = async {
        let download_jobs: Vec<(std::path::PathBuf, String, u64, String)> = planned.values().map(|version| {
            let file = version.files.first().ok_or_else(|| crate::error::AppError::NotFound(format!("{} não possui arquivo instalável", version.name)))?;
            Ok((staging.join(safe_file_name(&file.filename)), file.url.clone(), file.size, file.sha1.clone()))
        }).collect::<AppResult<Vec<_>>>()?;
        let mut downloads = futures_util::stream::iter(download_jobs)
            .map(|(target, url, size, sha1)| {
                let http = state.http.clone();
                async move { crate::core::downloader::ensure_artifact(&http, &target, &url, size, &sha1).await }
            })
            .buffer_unordered(16);
        while let Some(downloaded) = downloads.next().await {
            downloaded?;
        }
        drop(downloads);
        tokio::fs::create_dir_all(&mods_dir).await?;
        for version in planned.values() {
            let file = &version.files[0];
            let filename = safe_file_name(&file.filename);
            if !file.sha1.is_empty() {
                if let Some(alias) = existing.iter().find(|old| old.source != request.source && old.sha1.eq_ignore_ascii_case(&file.sha1)) {
                    crate::core::downloader::ensure_artifact(&state.http, &mods_dir.join(safe_file_name(&alias.file_name)), &file.url, file.size, &file.sha1).await?;
                    continue;
                }
            }
            tokio::fs::rename(staging.join(&filename), mods_dir.join(&filename)).await?;
            if version.project_id == request.project_id { cache_content_icon(db.pool(), &mods_dir.join(&filename), request.icon_url.as_deref()).await; }
            crate::db::schema::mods::upsert(&db, &ModRow { profile_id: profile.id.clone(), project_id: version.project_id.clone(), version_id: version.id.clone(), file_name: filename.clone(), sha1: file.sha1.clone(), source: request.source.clone(), installed_at: String::new(), content_type: "mod".into(), world_name: None }).await?;
            if let Some(old) = existing.iter().find(|old| old.source == request.source && old.project_id == version.project_id && old.file_name != filename) {
                let old_path = mods_dir.join(safe_file_name(&old.file_name));
                if old_path.is_file() { tokio::fs::remove_file(old_path).await?; }
            }
        }
        crate::db::schema::mods::refresh_mod_count(&db, &profile.id, std::path::Path::new(&profile.game_dir)).await?;
        Ok(planned.keys().cloned().collect())
    }.await;
    let _ = tokio::fs::remove_dir_all(&staging).await;
    result
}

fn validate_mod_version(version: &crate::core::mods::ModVersionDetail, minecraft: &str, loader: &str) -> AppResult<()> {
    if !version.game_versions.iter().any(|value| value == minecraft) || !loader_matches(&version.loaders, loader) {
        return Err(crate::error::AppError::InvalidInput(format!("{} não é compatível com Minecraft {} / {}. A instância foi preservada.", version.name, minecraft, loader)));
    }
    Ok(())
}

fn ensure_content_idle(game_dir: &str) -> AppResult<()> {
    if crate::core::launcher::get_active_game_dir().as_deref() == Some(std::path::Path::new(game_dir)) {
        return Err(crate::error::AppError::InvalidState("Feche o Minecraft desta instância antes de instalar ou alterar mods.".into()));
    }
    Ok(())
}

fn content_subfolder(kind: Option<&str>) -> &'static str {
    match kind.unwrap_or("mod").trim().to_ascii_lowercase().as_str() {
        "world" | "worlds" | "world pack" | "world_pack" | "worldpack" => "world-import",
        "shader" | "shaders" => "shaderpacks",
        "resourcepack" | "resourcepacks" | "resource pack" | "resource_pack" => "resourcepacks",
        "datapack" | "data pack" | "data_pack" | "datapacks" => "datapacks",
        "plugin" | "plugins" => "plugins",
        _ => "mods",
    }
}

pub(crate) fn canonical_content_type(kind: Option<&str>) -> &'static str {
    match content_subfolder(kind) {
        "world-import" => "world",
        "shaderpacks" => "shader",
        "resourcepacks" => "resourcepack",
        "datapacks" => "datapack",
        "plugins" => "plugin",
        _ => "mod",
    }
}

fn publish_content_file(staged: &std::path::Path, target: &std::path::Path, preserve_existing: bool) -> AppResult<std::path::PathBuf> {
    fn digest(path: &std::path::Path) -> std::io::Result<String> {
        use std::io::Read;
        let mut input = std::fs::File::open(path)?;
        let mut hash = sha1::Sha1::default();
        let mut buffer = [0u8; 65536];
        loop {
            let size = input.read(&mut buffer)?;
            if size == 0 { break; }
            sha1::Digest::update(&mut hash, &buffer[..size]);
        }
        Ok(format!("{:x}", sha1::Digest::finalize(hash)))
    }
    let mut destination = target.to_path_buf();
    if preserve_existing && target.exists() {
        let hash = digest(staged)?;
        let stem = target.file_stem().unwrap_or_default().to_string_lossy();
        let extension = target.extension().map(|value| format!(".{}", value.to_string_lossy())).unwrap_or_default();
        let mut counter = 0;
        while destination.exists() {
            if digest(&destination).ok().as_deref() == Some(&hash) {
                std::fs::remove_file(staged)?;
                return Ok(destination);
            }
            let suffix = if counter == 0 { String::new() } else { format!("-{counter}") };
            destination = target.with_file_name(format!("{stem}-{}{suffix}{extension}", &hash[..12]));
            counter += 1;
        }
    }
    std::fs::rename(staged, &destination)?;
    Ok(destination)
}

fn loader_matches(loaders: &[String], loader: &str) -> bool {
    let loader = match loader { "legacyfabric" | "babric" => "fabric", value => value };
    loaders.iter().any(|value| value == loader || (loader == "quilt" && value == "fabric"))
}

#[cfg(test)]
mod compatibility_tests {
    use super::*;

    #[test]
    fn installing_a_pack_preserves_the_archive_that_minecraft_may_have_open() {
        let root = tempfile::tempdir().unwrap();
        let target = root.path().join("pack.zip");
        let staged = root.path().join("download.part");
        std::fs::write(&target, b"active pack").unwrap();
        std::fs::write(&staged, b"new pack").unwrap();
        let installed = publish_content_file(&staged, &target, true).unwrap();
        assert_ne!(installed, target);
        assert_eq!(std::fs::read(&target).unwrap(), b"active pack");
        assert_eq!(std::fs::read(&installed).unwrap(), b"new pack");
        std::fs::write(&staged, b"new pack").unwrap();
        assert_eq!(publish_content_file(&staged, &target, true).unwrap(), installed);
        assert!(!staged.exists());
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 2);
    }

    #[test]
    fn live_content_never_uses_the_mod_installation_directory() {
        for (aliases, folder) in [
            (vec!["world", "worlds", "world pack", "world_pack", "worldpack"], "world-import"),
            (vec!["shader", "shaders", " Shader "], "shaderpacks"),
            (vec!["resourcepack", "resourcepacks", "resource pack", "resource_pack"], "resourcepacks"),
            (vec!["datapack", "data pack", "data_pack", "datapacks"], "datapacks"),
        ] {
            for alias in aliases { assert_eq!(content_subfolder(Some(alias)), folder); }
        }
        for kind in [None, Some("mod"), Some("MOD"), Some("unknown"), Some("")] {
            assert_eq!(content_subfolder(kind), "mods");
        }
    }

    #[tokio::test]
    async fn datapacks_resolve_only_to_the_selected_world() {
        let root = tempfile::tempdir().unwrap();
        let game_dir = root.path().join("instance");
        for world in ["survival", "creative"] {
            let world_dir = game_dir.join("saves").join(world);
            tokio::fs::create_dir_all(&world_dir).await.unwrap();
            tokio::fs::write(world_dir.join("level.dat"), b"level").await.unwrap();
        }
        let directory = datapack_directory(game_dir.to_str().unwrap(), Some("survival")).await.unwrap();
        let expected = std::fs::canonicalize(game_dir.join("saves").join("survival").join("datapacks")).unwrap();
        assert_eq!(directory, expected);
        assert!(datapack_directory(game_dir.to_str().unwrap(), Some("../creative")).await.is_err());
        assert!(datapack_directory(game_dir.to_str().unwrap(), None).await.is_err());
    }

    #[test]
    fn exact_game_version_and_loader_are_required_before_installation() {
        let version = crate::core::mods::ModVersionDetail { id: "pinned".into(), project_id: "project".into(), name: "Dependency".into(), version_number: "1".into(), game_versions: vec!["1.20.1".into()], loaders: vec!["fabric".into()], files: vec![], dependencies: vec![] };
        assert!(validate_mod_version(&version, "1.20.1", "fabric").is_ok());
        assert!(validate_mod_version(&version, "1.20.1", "quilt").is_ok());
        for loader in ["legacyfabric", "babric"] { assert!(validate_mod_version(&version, "1.20.1", loader).is_ok()); }
        for loader in ["vanilla", "forge", "neoforge"] { assert!(validate_mod_version(&version, "1.20.1", loader).is_err()); }
        assert!(validate_mod_version(&version, "1.20.2", "fabric").is_err());
    }
}

#[tauri::command]
pub async fn mods_install_with_deps(
    state: State<'_, AppState>,
    request: ModInstallRequest,
) -> AppResult<Vec<String>> {
    mods_install_with_deps_core(&state, request).await
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn mods_remove(
    profileId: String,
    projectId: String,
) -> AppResult<()> {
    let db = crate::db::shared_db().await?;
    let old = sqlx::query_as::<_, crate::db::schema::mods::ModRow>(
        "SELECT * FROM mods WHERE profile_id = ? AND project_id = ?",
    )
    .bind(&profileId)
    .bind(&projectId)
    .fetch_optional(db.pool())
    .await?;

    if let Some(m) = old {
        let profile = sqlx::query_as::<_, crate::db::models::ProfileRow>("SELECT * FROM profiles WHERE id = ?")
            .bind(&profileId)
            .fetch_optional(db.pool())
            .await?;
        if let Some(prof) = &profile { ensure_content_idle(&prof.game_dir)?; }
        let file_name = safe_file_name(&m.file_name);
        let subfolder = content_subfolder(Some(&m.content_type));
        if subfolder == "world-import" {
            crate::commands::instances::instance_world_delete(profileId.clone(), file_name).await?;
            crate::db::schema::mods::delete(&db, &profileId, &projectId).await?;
            return Ok(());
        }
        let mut primary_dirs = Vec::new();
        if let Some(prof) = &profile {
            let game_dir = std::path::PathBuf::from(&prof.game_dir);
            if subfolder == "datapacks" {
                if let Some(world_name) = m.world_name.as_deref() {
                    if let Ok(directory) = datapack_directory(&prof.game_dir, Some(world_name)).await {
                        primary_dirs.push(directory);
                    }
                } else if let Ok(saves) = tokio::fs::read_dir(game_dir.join("saves")).await {
                    let mut entries = saves;
                    while let Ok(Some(entry)) = entries.next_entry().await {
                        if entry.path().is_dir() {
                            primary_dirs.push(entry.path().join("datapacks"));
                        }
                    }
                }
            } else {
                primary_dirs.push(game_dir.join(subfolder));
            }
        }
        if subfolder != "datapacks" {
            if let Some(base) = directories::ProjectDirs::from("io", "github", "Luxmc") {
                for root in [base.data_dir(), base.data_local_dir()] {
                    primary_dirs.push(root.join("mods").join(&profileId).join(subfolder));
                }
            }
        }
        for dir in primary_dirs {
            let target_name = file_name.clone();
            let _ = tokio::task::spawn_blocking(move || {
                for candidate in [
                    dir.join(&target_name),
                    dir.join(format!("{target_name}.disabled")),
                ] {
                    let Ok(canonical) = candidate.canonicalize() else { continue };
                    let Ok(root) = dir.canonicalize() else { continue };
                    if canonical.is_file() && canonical.starts_with(root) {
                        let _ = std::fs::remove_file(canonical);
                    }
                }
            })
            .await;
        }
    }

    crate::db::schema::mods::delete(&db, &profileId, &projectId).await?;
    match sqlx::query_as::<_, crate::db::models::ProfileRow>("SELECT * FROM profiles WHERE id = ?").bind(&profileId).fetch_optional(db.pool()).await? {
        Some(profile) => { let _ = crate::db::schema::mods::refresh_mod_count(&db, &profileId, std::path::Path::new(&profile.game_dir)).await; }
        None => {
            let count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM mods WHERE profile_id = ?")
                .bind(&profileId)
                .fetch_one(db.pool())
                .await
                .unwrap_or((0,));
            let _ = sqlx::query("UPDATE profiles SET mod_count = ? WHERE id = ?")
                .bind(count.0)
                .bind(&profileId)
                .execute(db.pool())
                .await;
        }
    }
    Ok(())
}

pub async fn mods_check_updates_core(
    state: &AppState,
    profile_id: String,
) -> AppResult<Vec<ModUpdate>> {
    let db = crate::db::shared_db().await?;
    let installed = crate::db::schema::mods::list_by_profile(&db, &profile_id).await?;

    let profile =
        sqlx::query_as::<_, crate::db::models::ProfileRow>("SELECT * FROM profiles WHERE id = ?")
            .bind(&profile_id)
            .fetch_optional(db.pool())
            .await?
            .ok_or_else(|| {
                crate::error::AppError::NotFound(format!("profile {profile_id} not found"))
            })?;

    let loader_owned = profile.loader.to_lowercase();
    let game_dir = std::path::PathBuf::from(&profile.game_dir);
    let mut candidates = Vec::new();
    for mut row in installed {
        let content_type = canonical_content_type(Some(&row.content_type));
        if content_type == "mod" && loader_owned == "vanilla" { continue; }
        if !matches!(row.source.as_str(), "modrinth" | "curseforge")
            || row.project_id.is_empty()
            || row.project_id.len() > 100
            || !row.project_id.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        { continue; }
        let file_name = safe_file_name(&row.file_name);
        let present = match content_type {
            "mod" => {
                let mods_dir = game_dir.join("mods");
                tokio::fs::metadata(mods_dir.join(&file_name)).await.is_ok()
                    || tokio::fs::metadata(mods_dir.join(format!("{file_name}.disabled"))).await.is_ok()
            }
            "resourcepack" | "shader" => {
                let folder = if content_type == "resourcepack" { "resourcepacks" } else { "shaderpacks" };
                tokio::fs::metadata(game_dir.join(folder).join(&file_name)).await.is_ok()
            }
            "datapack" => {
                let saves = game_dir.join("saves");
                let mut matches = Vec::new();
                if let Some(world_name) = row.world_name.as_deref().filter(|name| !name.is_empty() && !name.contains(['/', '\\']) && *name != "." && *name != "..") {
                    if tokio::fs::metadata(saves.join(world_name).join("datapacks").join(&file_name)).await.is_ok() {
                        matches.push(world_name.to_owned());
                    }
                } else if let Ok(mut entries) = tokio::fs::read_dir(&saves).await {
                    while let Ok(Some(entry)) = entries.next_entry().await {
                        let name = entry.file_name().to_string_lossy().into_owned();
                        if tokio::fs::metadata(entry.path().join("datapacks").join(&file_name)).await.is_ok() {
                            matches.push(name);
                        }
                    }
                }
                if row.world_name.is_none() && matches.len() == 1 { row.world_name = matches.first().cloned(); }
                !matches.is_empty() && (row.world_name.is_some() || matches.len() == 1)
            }
            "world" => tokio::fs::metadata(game_dir.join("saves").join(&file_name).join("level.dat")).await.is_ok(),
            _ => false,
        };
        if present { candidates.push(row); }
    }

    let loaders: Vec<String> = match loader_owned.as_str() {
        "fabric" | "legacyfabric" | "babric" => vec!["fabric".into()],
        "forge" => vec!["forge".into()],
        "neoforge" => vec!["neoforge".into()],
        "quilt" => vec!["quilt".into(), "fabric".into()],
        _ => vec!["fabric".into(), "forge".into(), "neoforge".into(), "quilt".into()],
    };

    let http = state.http.clone();
    let mc_version = profile.mc_version.clone();

    let results: Vec<Option<ModUpdate>> = futures_util::stream::iter(candidates)
        .map(|mod_row| {
            let http = http.clone();
            let mc_version = mc_version.clone();
            let loader_owned = loader_owned.clone();
            let loaders = loaders.clone();
            async move {
                let installed_name = safe_file_name(&mod_row.file_name).to_lowercase();
                let installed_sha1 = mod_row.sha1.trim().to_lowercase();

                let content_type = canonical_content_type(Some(&mod_row.content_type)).to_owned();
                if mod_row.source == "curseforge" {
                    let versions = if content_type == "mod" {
                        curseforge::get_mod_versions_for_loader(&http, &mod_row.project_id, &mc_version, &loader_owned).await
                    } else {
                        curseforge::get_mod_versions(&http, &mod_row.project_id, &mc_version).await
                    }.ok()?;
                    let latest = versions.first()?;
                    if latest.id == mod_row.version_id {
                        return None;
                    }
                    let primary = latest.files.first()?;
                    if primary.url.is_empty() {
                        return None;
                    }
                    if safe_file_name(&primary.filename).to_lowercase() == installed_name {
                        return None;
                    }
                    if !installed_sha1.is_empty()
                        && !primary.sha1.is_empty()
                        && primary.sha1.eq_ignore_ascii_case(&installed_sha1)
                    {
                        return None;
                    }
                    return Some(ModUpdate {
                        project_id: mod_row.project_id,
                        project_name: latest.name.clone(),
                        source: mod_row.source,
                        current_version_id: mod_row.version_id,
                        latest_version_id: latest.id.clone(),
                        latest_version_number: latest.version_number.clone(),
                        download_url: primary.url.clone(),
                        file_name: Some(mod_row.file_name),
                        content_type,
                        world_name: mod_row.world_name,
                    });
                }

                let loader_list: String = loaders
                    .iter()
                    .map(|l| format!("\"{}\"", l))
                    .collect::<Vec<_>>()
                    .join(",");
                let url = if content_type == "mod" {
                    format!("https://api.modrinth.com/v2/project/{}/version?game_versions=[\"{}\"]&loaders=[{}]", mod_row.project_id, urlencoding::encode(&mc_version), loader_list)
                } else {
                    format!("https://api.modrinth.com/v2/project/{}/version?game_versions=[\"{}\"]", mod_row.project_id, urlencoding::encode(&mc_version))
                };
                let versions: Vec<serde_json::Value> = http
                    .get(&url)
                    .timeout(std::time::Duration::from_secs(15))
                    .send()
                    .await
                    .ok()?
                    .error_for_status()
                    .ok()?
                    .json()
                    .await
                    .ok()?;

                let latest = versions
                    .iter()
                    .find(|v| v.get("version_type").and_then(|t| t.as_str()) == Some("release"))
                    .or_else(|| versions.first())?;

                let latest_id = latest.get("id").and_then(|v| v.as_str())?.to_string();
                if latest_id == mod_row.version_id {
                    return None;
                }
                let files = latest.get("files").and_then(|f| f.as_array())?;
                let primary = files
                    .iter()
                    .find(|f| f.get("primary").and_then(|p| p.as_bool()) == Some(true))
                    .or_else(|| files.first())?;
                let download_url = primary.get("url").and_then(|u| u.as_str())?.to_string();
                if download_url.is_empty() {
                    return None;
                }
                let latest_filename = primary
                    .get("filename")
                    .and_then(|n| n.as_str())
                    .unwrap_or("");
                if !latest_filename.is_empty()
                    && safe_file_name(latest_filename).to_lowercase() == installed_name
                {
                    return None;
                }
                let latest_sha1 = primary
                    .pointer("/hashes/sha1")
                    .and_then(|s| s.as_str())
                    .unwrap_or("");
                if !installed_sha1.is_empty()
                    && !latest_sha1.is_empty()
                    && latest_sha1.eq_ignore_ascii_case(&installed_sha1)
                {
                    return None;
                }

                let latest_num = latest
                    .get("version_number")
                    .and_then(|n| n.as_str())
                    .unwrap_or("")
                    .to_string();
                let project_name = latest
                    .get("name")
                    .and_then(|n| n.as_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&mod_row.project_id)
                    .to_string();

                Some(ModUpdate {
                    project_id: mod_row.project_id,
                    project_name,
                    source: mod_row.source,
                    current_version_id: mod_row.version_id,
                    latest_version_id: latest_id,
                    latest_version_number: latest_num,
                    download_url,
                    file_name: Some(mod_row.file_name),
                    content_type,
                    world_name: mod_row.world_name,
                })
            }
        })
        .buffer_unordered(3)
        .collect()
        .await;

    let mut updates: Vec<ModUpdate> = results.into_iter().flatten().collect();
    updates.sort_by(|a, b| a.project_name.to_lowercase().cmp(&b.project_name.to_lowercase()));

    Ok(updates)
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn mods_check_updates(
    state: State<'_, AppState>,
    profileId: String,
) -> AppResult<Vec<ModUpdate>> {
    mods_check_updates_core(&state, profileId).await
}

pub async fn mods_update_core(
    state: &AppState,
    project_id: String,
    version_id: String,
    profile_id: String,
    content_type: Option<String>,
    world_name: Option<String>,
) -> AppResult<()> {
    let _guard = state.launch_lock.try_lock().map_err(|_| crate::error::AppError::InvalidState("Aguarde a preparação ou instalação em andamento.".into()))?;
    let db = crate::db::shared_db().await?;

    let old = sqlx::query_as::<_, crate::db::schema::mods::ModRow>(
        "SELECT * FROM mods WHERE profile_id = ? AND project_id = ?",
    )
    .bind(&profile_id)
    .bind(&project_id)
    .fetch_optional(db.pool())
    .await?;

    let stored_content_type = old.as_ref().map(|item| item.content_type.as_str()).unwrap_or("mod");
    let content_type = canonical_content_type(content_type.as_deref().or(Some(stored_content_type)));
    if content_type != "mod" {
        let existing = old.as_ref().ok_or_else(|| crate::error::AppError::NotFound("Conteúdo instalado não encontrado nesta instância".into()))?;
        let previous_file = safe_file_name(&existing.file_name);
        let datapack_world = world_name.clone().or_else(|| existing.world_name.clone());
        let request = ModInstallRequest {
            profile_id,
            project_id,
            version_id,
            source: existing.source.clone(),
            content_type: Some(content_type.to_string()),
            world_name: datapack_world.clone(),
            icon_url: None,
        };
        mods_install_single_core(state, request).await?;
        if content_type != "world" {
            let profile = sqlx::query_as::<_, crate::db::models::ProfileRow>("SELECT * FROM profiles WHERE id = ?")
                .bind(&existing.profile_id)
                .fetch_optional(db.pool())
                .await?;
            let latest = sqlx::query_as::<_, crate::db::schema::mods::ModRow>("SELECT * FROM mods WHERE profile_id = ? AND project_id = ?")
                .bind(&existing.profile_id)
                .bind(&existing.project_id)
                .fetch_optional(db.pool())
                .await?;
            if let (Some(profile), Some(latest)) = (profile, latest) {
                let latest_file = safe_file_name(&latest.file_name);
                if previous_file != latest_file {
                    let previous_path = match content_type {
                        "resourcepack" => Some(std::path::PathBuf::from(&profile.game_dir).join("resourcepacks").join(previous_file)),
                        "shader" => Some(std::path::PathBuf::from(&profile.game_dir).join("shaderpacks").join(previous_file)),
                        "datapack" => match datapack_directory(&profile.game_dir, datapack_world.as_deref()).await {
                            Ok(directory) => Some(directory.join(previous_file)),
                            Err(error) => { tracing::warn!(%error, "Updated datapack installed but the previous file could not be located safely"); None }
                        },
                        _ => None,
                    };
                    if let Some(path) = previous_path {
                        if tokio::fs::try_exists(&path).await.unwrap_or(false) {
                            if let Err(error) = tokio::fs::remove_file(&path).await {
                                tracing::warn!(path = %path.display(), %error, "Updated content is active; could not remove the previous file");
                            }
                        }
                    }
                }
            }
        }
        return Ok(());
    }

    let profile = sqlx::query_as::<_, crate::db::models::ProfileRow>(
        "SELECT * FROM profiles WHERE id = ?",
    )
    .bind(&profile_id)
    .fetch_optional(db.pool())
    .await?
    .ok_or_else(|| crate::error::AppError::NotFound(format!("profile {profile_id} not found")))?;

    ensure_content_idle(&profile.game_dir)?;

    let source = old
        .as_ref()
        .map(|m| m.source.clone())
        .unwrap_or_else(|| "modrinth".into());

    let base_dir = directories::ProjectDirs::from("io", "github", "Luxmc").ok_or_else(|| {
        crate::error::AppError::InvalidState("could not determine data dir".into())
    })?;
    let mods_dir = base_dir.data_dir().join("mods").join(&profile_id);
    tokio::fs::create_dir_all(&mods_dir).await?;

    let (file_url, file_name, file_sha1) = match source.as_str() {
        "curseforge" => {
            let version = curseforge::get_version_metadata(&state.http, &project_id, &version_id).await?;
            let file = version.files.first().ok_or_else(|| {
                crate::error::AppError::NotFound("CurseForge mod file not found".into())
            })?;
            (file.url.clone(), file.filename.clone(), file.sha1.clone())
        }
        _ => {
            let url = format!("https://api.modrinth.com/v2/version/{version_id}");
            let version: serde_json::Value = state
                .http
                .get(&url)
                .timeout(std::time::Duration::from_secs(20))
                .send()
                .await?
                .error_for_status()?
                .json()
                .await?;
            let files = version
                .get("files")
                .and_then(|f| f.as_array())
                .ok_or_else(|| crate::error::AppError::NotFound("Modrinth mod files not found".into()))?;
            let file = files
                .iter()
                .find(|f| f.get("primary").and_then(|p| p.as_bool()) == Some(true))
                .or_else(|| files.first())
                .ok_or_else(|| crate::error::AppError::NotFound("Modrinth mod file not found".into()))?;
            let dl_url = file
                .get("url")
                .and_then(|u| u.as_str())
                .ok_or_else(|| crate::error::AppError::NotFound("Modrinth download url missing".into()))?
                .to_string();
            let fname = file
                .get("filename")
                .and_then(|n| n.as_str())
                .ok_or_else(|| crate::error::AppError::NotFound("Modrinth filename missing".into()))?
                .to_string();
            let sha1 = file
                .pointer("/hashes/sha1")
                .and_then(|s| s.as_str())
                .unwrap_or("")
                .to_string();
            (dl_url, fname, sha1)
        }
    };
    let file_name = safe_file_name(&file_name);

    let resp = state
        .http
        .get(&file_url)
        .timeout(std::time::Duration::from_secs(60))
        .send()
        .await?
        .error_for_status()?;
    let file_path = mods_dir.join(&file_name);
    let temp_path = mods_dir.join(format!("{file_name}.part"));
    let mut file_stream = resp.bytes_stream();
    let mut dest_file = tokio::fs::File::create(&temp_path).await?;
    let mut written: u64 = 0;
    while let Some(chunk) = file_stream.next().await {
        let chunk = chunk?;
        written += chunk.len() as u64;
        dest_file.write_all(&chunk).await?;
    }
    dest_file.flush().await?;
    drop(dest_file);

    if written == 0 {
        let _ = tokio::fs::remove_file(&temp_path).await;
        return Err(crate::error::AppError::InvalidState("Downloaded mod file is empty".into()));
    }
    tokio::fs::rename(&temp_path, &file_path).await?;

    let prof_mods_dir = std::path::PathBuf::from(&profile.game_dir).join("mods");
    tokio::fs::create_dir_all(&prof_mods_dir).await?;

    let was_disabled = old
        .as_ref()
        .map(|old_mod| {
            let old_file_name = safe_file_name(&old_mod.file_name);
            prof_mods_dir.join(format!("{old_file_name}.disabled")).exists()
                && !prof_mods_dir.join(&old_file_name).exists()
        })
        .unwrap_or(false);

    let target_name = if was_disabled {
        format!("{file_name}.disabled")
    } else {
        file_name.clone()
    };
    let target_temp = prof_mods_dir.join(format!("{target_name}.part"));
    let _ = tokio::fs::remove_file(&target_temp).await;
    if tokio::fs::hard_link(&file_path, &target_temp).await.is_err() {
        tokio::fs::copy(&file_path, &target_temp).await?;
    }
    tokio::fs::rename(&target_temp, prof_mods_dir.join(&target_name)).await?;

    if let Some(ref old_mod) = old {
        let old_file_name = safe_file_name(&old_mod.file_name);
        if old_file_name != file_name {
            let _ = tokio::fs::remove_file(mods_dir.join(&old_file_name)).await;
            let _ = tokio::fs::remove_file(prof_mods_dir.join(&old_file_name)).await;
            let _ = tokio::fs::remove_file(prof_mods_dir.join(format!("{old_file_name}.disabled"))).await;
        }
    }

    let mod_row = crate::db::schema::mods::ModRow {
        profile_id: profile_id.clone(),
        project_id: project_id.clone(),
        version_id: version_id.clone(),
        file_name,
        sha1: file_sha1,
        source,
        installed_at: String::new(),
        content_type: "mod".into(),
        world_name: None,
    };
    crate::db::schema::mods::upsert(&db, &mod_row).await
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn mods_update(
    state: State<'_, AppState>,
    projectId: String,
    versionId: String,
    profileId: String,
    contentType: Option<String>,
    worldName: Option<String>,
) -> AppResult<()> {
    mods_update_core(&state, projectId, versionId, profileId, contentType, worldName).await
}

pub async fn mods_download_to_temp_core(
    state: &AppState,
    url: String,
    file_name: String,
) -> AppResult<String> {
    mods_download_to_temp_inner(state, url, file_name, None).await
}

async fn mods_download_to_temp_inner(
    state: &AppState,
    url: String,
    file_name: String,
    app: Option<&tauri::AppHandle>,
) -> AppResult<String> {
    use crate::core::mods::pack_download as pack;
    let _import = state.import_lock.try_lock().map_err(|_| crate::error::AppError::InvalidState("Já existe uma importação em andamento.".into()))?;
    if !state.import_job.load(std::sync::atomic::Ordering::SeqCst) { state.import_cancel.store(false, std::sync::atomic::Ordering::SeqCst); }
    crate::core::mods::pack_download::cancelled(Some(&state.import_cancel))?;
    let urls = pack::mirrors(&url)?;
    if file_name.contains(['/', '\\']) {
        return Err(crate::error::AppError::InvalidInput("Invalid filename".into()));
    }
    let data_dir = crate::core::download_root::data_root();
    use sha2::Digest;
    let cache_id = format!("{:x}", sha2::Sha256::digest(url.as_bytes()));
    let directory = data_dir.join("cache").join("modpacks").join(cache_id);
    let extension = std::path::Path::new(&file_name).extension().and_then(|value| value.to_str()).unwrap_or("zip").to_ascii_lowercase();
    if !matches!(extension.as_str(), "zip" | "mrpack") { return Err(crate::error::AppError::InvalidInput("Extensão de modpack inválida".into())); }
    let target = pack::destination(&directory, &format!("package.{extension}"))?;
    if let Some(app) = app {
        use tauri::Emitter;
        let _ = app.emit("download-progress", crate::core::downloader::DownloadProgress {
            phase: "downloading".into(),
            total: 1,
            completed: 0,
            current_file: file_name.clone(),
            bytes_downloaded: 0,
            total_bytes: 0,
            speed: None,
        });
    }
    let client = pack::client()?;
    if pack::verify_existing(&target, None, None, None, true).await { return Ok(target.to_string_lossy().into_owned()); }
    let mut last_error = crate::error::AppError::InvalidState("Download failed".into());
    for attempt in 0..3 {
        pack::backoff(attempt, Some(&state.import_cancel)).await?;
        for url in &urls {
            let download = if let Some(app) = app {
                crate::core::mods::resumable::download_with_progress(&client, url, &target, Some(&state.import_cancel), app, &file_name).await
            } else {
                crate::core::mods::resumable::download(&client, url, &target, Some(&state.import_cancel)).await
            };
            match download {
                Ok(()) => {
                    if !pack::verify_existing(&target, None, None, None, true).await {
                        let _ = tokio::fs::remove_file(&target).await;
                        last_error = crate::error::AppError::InvalidInput("Arquivo corrompido: o pacote baixado não é um ZIP válido. Tente baixar novamente.".into());
                        continue;
                    }
                    return Ok(target.to_string_lossy().into_owned());
                }
                Err(error) => last_error = error,
            }
            pack::cancelled(Some(&state.import_cancel))?;
        }
    }
    Err(last_error)
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn mods_download_to_temp(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    url: String,
    fileName: String,
    operation_id: Option<String>,
) -> AppResult<String> {
    super::instances::instance_check_import_job(&state,operation_id.as_deref()).await?;
    mods_download_to_temp_inner(&state, url, fileName, Some(&app)).await
}

#[tauri::command]
pub fn curseforge_status() -> bool {
    crate::core::mods::curseforge::has_key()
}

#[tauri::command]
pub fn curseforge_get_key() -> Option<String> {
    crate::core::mods::curseforge::api_key()
}

#[tauri::command]
pub async fn curseforge_set_key(key: String) -> Result<(), String> {
    let trimmed = key.trim().to_string();
    crate::core::mods::curseforge::store_key(&trimmed)?;
    if let Ok(conn) = crate::db::shared_db().await {
        let _ = sqlx::query("INSERT INTO app_settings (key, value) VALUES ('curseforge_api_key', ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value")
            .bind(&trimmed)
            .execute(conn.pool())
            .await;
    }
    Ok(())
}

#[tauri::command]
pub async fn curseforge_remove_key() -> Result<(), String> {
    crate::core::mods::curseforge::remove_key()?;
    if let Ok(conn) = crate::db::shared_db().await {
        let _ = sqlx::query("DELETE FROM app_settings WHERE key = 'curseforge_api_key'")
            .execute(conn.pool())
            .await;
    }
    Ok(())
}

pub async fn curseforge_validate_key_core(http: &reqwest::Client) -> Result<bool, String> {
    crate::core::mods::curseforge::validate_key(http).await
}

#[tauri::command]
pub async fn curseforge_validate_key(state: State<'_, AppState>) -> Result<bool, String> {
    curseforge_validate_key_core(&state.http).await
}

pub fn extract_mod_name_from_jar(jar_path: &std::path::Path) -> Option<String> {
    let file = std::fs::File::open(jar_path).ok()?;
    let mut archive = zip::ZipArchive::new(std::io::BufReader::new(file)).ok()?;

    // 1. Try fabric.mod.json
    if let Ok(mut entry) = archive.by_name("fabric.mod.json") {
        if let Ok(json) = serde_json::from_reader::<_, serde_json::Value>(std::io::Read::take(&mut entry, 4 * 1024 * 1024)) {
            if let Some(name) = json.get("name").and_then(|n| n.as_str()) {
                if !name.trim().is_empty() {
                    return Some(name.trim().to_string());
                }
            }
            if let Some(id) = json.get("id").and_then(|i| i.as_str()) {
                if !id.trim().is_empty() {
                    return Some(id.trim().to_string());
                }
            }
        }
    }

    // 2. Try quilt.mod.json
    if let Ok(mut entry) = archive.by_name("quilt.mod.json") {
        if let Ok(json) = serde_json::from_reader::<_, serde_json::Value>(std::io::Read::take(&mut entry, 4 * 1024 * 1024)) {
            if let Some(name) = json.pointer("/quilt_loader/metadata/name").and_then(|n| n.as_str()) {
                if !name.trim().is_empty() {
                    return Some(name.trim().to_string());
                }
            }
        }
    }

    // 3. Try META-INF/neoforge.mods.toml or META-INF/mods.toml
    for toml_name in &["META-INF/neoforge.mods.toml", "META-INF/mods.toml"] {
        if let Ok(mut entry) = archive.by_name(toml_name) {
            use std::io::Read;
            let mut content = String::new();
            if entry.by_ref().take(1024 * 1024).read_to_string(&mut content).is_ok() {
                for line in content.lines() {
                    let trimmed = line.trim();
                    if trimmed.starts_with("displayName") {
                        if let Some(val) = trimmed.split('=').nth(1) {
                            let clean = val.trim().trim_matches('"').trim_matches('\'').trim();
                            if !clean.is_empty() && !clean.starts_with("${") {
                                return Some(clean.to_string());
                            }
                        }
                    }
                }
            }
        }
    }

    // 4. Try mcmod.info
    if let Ok(mut entry) = archive.by_name("mcmod.info") {
        if let Ok(json) = serde_json::from_reader::<_, serde_json::Value>(std::io::Read::take(&mut entry, 4 * 1024 * 1024)) {
            let item = if let Some(arr) = json.as_array() {
                arr.first()
            } else if let Some(modlist) = json.get("modList").and_then(|m| m.as_array()) {
                modlist.first()
            } else {
                Some(&json)
            };
            if let Some(item) = item {
                if let Some(name) = item.get("name").and_then(|n| n.as_str()) {
                    if !name.trim().is_empty() {
                        return Some(name.trim().to_string());
                    }
                }
            }
        }
    }

    None
}

fn mod_icon_dimensions_acceptable(width: u32, height: u32) -> bool {
    if width < 32 || height < 32 {
        return false;
    }
    let longer = width.max(height);
    let shorter = width.min(height);
    longer <= shorter * 3
}

#[cfg(test)]
mod icon_dimension_tests {
    use super::mod_icon_dimensions_acceptable;

    #[test]
    fn rejects_texture_fragments_and_banners() {
        assert!(!mod_icon_dimensions_acceptable(16, 16));
        assert!(!mod_icon_dimensions_acceptable(512, 64));
        assert!(mod_icon_dimensions_acceptable(128, 128));
        assert!(mod_icon_dimensions_acceptable(256, 128));
    }
}

fn mod_icon_data_url(bytes: &[u8]) -> Option<String> {
    use base64::Engine;
    use image::GenericImageView;
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(32 * 1024 * 1024);
    reader.limits(limits);
    let source = reader.decode().ok()?;
    let (width, height) = source.dimensions();
    if !mod_icon_dimensions_acceptable(width, height) {
        return None;
    }
    let icon = source.thumbnail(128, 128);
    let mut output = std::io::Cursor::new(Vec::new());
    icon.write_to(&mut output, image::ImageFormat::Png).ok()?;
    if output.get_ref().len() > 24_000 {
        output = std::io::Cursor::new(Vec::new());
        source.thumbnail(64, 64).write_to(&mut output, image::ImageFormat::Png).ok()?;
    }
    Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(output.into_inner())))
}

#[allow(dead_code)]
pub(crate) fn compact_mod_icon(icon: &str) -> String {
    use base64::Engine;
    if icon.len() > 32_768 && icon.len() < 2_700_000 && icon.starts_with("data:image/") {
        if let Some((header, encoded)) = icon.split_once(',') {
            if header.ends_with(";base64") {
                if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(encoded) {
                    if let Some(compact) = mod_icon_data_url(&bytes) { return compact; }
                }
            }
        }
    }
    icon.to_owned()
}

pub fn extract_mod_icon_from_jar(jar_path: &std::path::Path) -> Option<String> {
    type IconKey = (std::path::PathBuf, u64, Option<std::time::SystemTime>);
    #[derive(Default)]
    struct IconCache {
        entries: std::collections::HashMap<IconKey, Option<String>>,
        bytes: usize,
    }
    static CACHE: std::sync::LazyLock<std::sync::Mutex<IconCache>> = std::sync::LazyLock::new(|| std::sync::Mutex::new(IconCache::default()));
    let directory = jar_path.is_dir();
    let image_path = if directory { jar_path.join("pack.png") } else { jar_path.to_path_buf() };
    let metadata = std::fs::metadata(&image_path).ok()?;
    let key = (image_path.clone(), metadata.len(), metadata.modified().ok());
    if let Ok(cache) = CACHE.lock() {
        if let Some(icon) = cache.entries.get(&key) { return icon.clone(); }
    }
    let icon = if directory {
        if metadata.len() > 0 && metadata.len() < 2_000_000 {
            std::fs::read(image_path).ok().and_then(|bytes| mod_icon_data_url(&bytes))
        } else { None }
    } else { read_mod_icon_from_jar(jar_path) };
    if let Ok(mut cache) = CACHE.lock() {
        let bytes = icon.as_ref().map_or(0, String::len);
        if cache.entries.len() >= 4096 || cache.bytes + bytes > 32 * 1024 * 1024 {
            cache.entries.clear();
            cache.bytes = 0;
        }
        if !cache.entries.contains_key(&key) {
            cache.bytes += bytes;
            cache.entries.insert(key, icon.clone());
        }
    }
    icon
}

fn metadata_icon_path(value: &serde_json::Value) -> Option<String> {
    let path = value.as_str().map(str::to_owned).or_else(|| {
        value.as_object()?.iter().filter_map(|(size, path)| Some((size.parse::<u32>().ok()?, path.as_str()?)))
            .min_by_key(|(size, _)| size.abs_diff(128)).map(|(_, path)| path.to_owned())
    })?;
    let normalized = path.replace('\\', "/");
    Some(normalized.trim_start_matches('/').trim_start_matches("./").to_owned())
}

fn normalize_declared_icon_path(raw: &str) -> Option<String> {
    let clean = raw.trim().trim_matches('"').trim_matches('\'').trim();
    if clean.is_empty() || clean.contains("://") {
        return None;
    }
    let normalized = clean.replace('\\', "/");
    let mut parts: Vec<&str> = Vec::new();
    for part in normalized.split('/') {
        match part {
            "" | "." => {}
            ".." => return None,
            _ => parts.push(part),
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("/"))
    }
}

fn strip_json_trailing_commas(content: &str) -> String {
    let mut out = String::with_capacity(content.len());
    let mut chars = content.chars().peekable();
    let mut in_string = false;
    let mut escaped = false;
    while let Some(ch) = chars.next() {
        if in_string {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        if ch == '"' {
            in_string = true;
            out.push(ch);
            continue;
        }
        if ch == ',' {
            let mut lookahead = chars.clone();
            let next = loop {
                match lookahead.next() {
                    Some(c) if c.is_whitespace() => continue,
                    other => break other,
                }
            };
            if matches!(next, Some(']') | Some('}')) {
                continue;
            }
        }
        out.push(ch);
    }
    out
}

fn mcmod_entries(content: &str) -> Vec<(Option<String>, Option<String>)> {
    let content = content.trim_start_matches('\u{feff}');
    let parsed = serde_json::from_str::<serde_json::Value>(content)
        .or_else(|_| serde_json::from_str::<serde_json::Value>(&strip_json_trailing_commas(content)));
    if let Ok(json) = parsed {
        let items: Vec<&serde_json::Value> = if let Some(arr) = json.as_array() {
            arr.iter().collect()
        } else if let Some(arr) = json.get("modList").and_then(|l| l.as_array()) {
            arr.iter().collect()
        } else {
            vec![&json]
        };
        let entries: Vec<(Option<String>, Option<String>)> = items
            .into_iter()
            .map(|obj| {
                let id = obj
                    .get("modid")
                    .or_else(|| obj.get("modId"))
                    .and_then(|i| i.as_str())
                    .map(|i| i.trim().to_string())
                    .filter(|i| !i.is_empty());
                let logo = obj
                    .get("logoFile")
                    .and_then(|l| l.as_str())
                    .and_then(normalize_declared_icon_path);
                (id, logo)
            })
            .collect();
        if !entries.is_empty() {
            return entries;
        }
    }
    let mut entries: Vec<(Option<String>, Option<String>)> = Vec::new();
    let mut current: (Option<String>, Option<String>) = (None, None);
    let mut rest = content;
    loop {
        let id_at = rest.find("\"modid\"").or_else(|| rest.find("\"modId\""));
        let logo_at = rest.find("\"logoFile\"");
        let (at, is_logo) = match (id_at, logo_at) {
            (Some(i), Some(l)) if l < i => (l, true),
            (Some(i), _) => (i, false),
            (None, Some(l)) => (l, true),
            (None, None) => break,
        };
        let after = &rest[at..];
        let Some(colon) = after.find(':') else { break };
        let value_part = after[colon + 1..].trim_start();
        let Some(quoted) = value_part.strip_prefix('"') else {
            rest = &after[colon + 1..];
            continue;
        };
        let Some(end) = quoted.find('"') else { break };
        let value = &quoted[..end];
        if is_logo {
            current.1 = normalize_declared_icon_path(value);
        } else {
            if current.0.is_some() || current.1.is_some() {
                entries.push(std::mem::take(&mut current));
            }
            current.0 = Some(value.trim().to_string()).filter(|v| !v.is_empty());
        }
        rest = &quoted[end + 1..];
    }
    if current.0.is_some() || current.1.is_some() {
        entries.push(current);
    }
    entries
}

fn declared_mod_icon_data_url(bytes: &[u8]) -> Option<String> {
    use base64::Engine;
    use image::GenericImageView;
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(32 * 1024 * 1024);
    reader.limits(limits);
    let source = reader.decode().ok()?;
    let (width, height) = source.dimensions();
    if width < 8 || height < 8 || width.max(height) > width.min(height) * 8 {
        return None;
    }
    let icon = source.thumbnail(128, 128);
    let mut output = std::io::Cursor::new(Vec::new());
    icon.write_to(&mut output, image::ImageFormat::Png).ok()?;
    if output.get_ref().len() > 24_000 {
        output = std::io::Cursor::new(Vec::new());
        source.thumbnail(64, 64).write_to(&mut output, image::ImageFormat::Png).ok()?;
    }
    Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(output.into_inner())))
}

fn read_mod_icon_from_jar(jar_path: &std::path::Path) -> Option<String> {
    use std::io::Read;
    let file = std::fs::File::open(jar_path).ok()?;
    let mut archive = zip::ZipArchive::new(std::io::BufReader::new(file)).ok()?;

    let mut declared: Vec<String> = Vec::new();
    let mut mod_ids: Vec<String> = Vec::new();
    let mut push_id = |id: Option<String>, mod_ids: &mut Vec<String>| {
        if let Some(id) = id.map(|i| i.trim().to_string()).filter(|i| !i.is_empty()) {
            if !mod_ids.iter().any(|known| known.eq_ignore_ascii_case(&id)) {
                mod_ids.push(id);
            }
        }
    };
    let mut push_declared = |path: Option<String>, declared: &mut Vec<String>| {
        if let Some(path) = path.and_then(|p| normalize_declared_icon_path(&p)) {
            if !declared.iter().any(|known| known.eq_ignore_ascii_case(&path)) {
                declared.push(path);
            }
        }
    };

    if let Ok(mut entry) = archive.by_name("fabric.mod.json") {
        if let Ok(json) = serde_json::from_reader::<_, serde_json::Value>(std::io::Read::take(&mut entry, 4 * 1024 * 1024)) {
            push_id(json.get("id").and_then(|i| i.as_str()).map(str::to_owned), &mut mod_ids);
            push_declared(json.get("icon").and_then(metadata_icon_path), &mut declared);
        }
    }

    if let Ok(mut entry) = archive.by_name("quilt.mod.json") {
        if let Ok(json) = serde_json::from_reader::<_, serde_json::Value>(std::io::Read::take(&mut entry, 4 * 1024 * 1024)) {
            push_id(json.pointer("/quilt_loader/id").and_then(|i| i.as_str()).map(str::to_owned), &mut mod_ids);
            push_declared(json.pointer("/quilt_loader/metadata/icon").and_then(metadata_icon_path), &mut declared);
        }
    }

    for toml_name in &["META-INF/neoforge.mods.toml", "META-INF/mods.toml"] {
        if let Ok(mut entry) = archive.by_name(toml_name) {
            let mut content = String::new();
            if entry.by_ref().take(1024 * 1024).read_to_string(&mut content).is_ok() {
                if let Ok(document) = toml::from_str::<toml::Value>(&content) {
                    if let Some(mods) = document.get("mods").and_then(toml::Value::as_array) {
                        for info in mods {
                            push_id(info.get("modId").or_else(|| info.get("mod_id")).and_then(toml::Value::as_str).map(str::to_owned), &mut mod_ids);
                            push_declared(info.get("logoFile").and_then(toml::Value::as_str).map(str::to_owned), &mut declared);
                        }
                    }
                    push_declared(document.get("logoFile").and_then(toml::Value::as_str).map(str::to_owned), &mut declared);
                }
            }
        }
    }

    if let Ok(mut entry) = archive.by_name("mcmod.info") {
        let mut content = String::new();
        if entry.by_ref().take(1024 * 1024).read_to_string(&mut content).is_ok() {
            for (id, logo) in mcmod_entries(&content) {
                push_id(id, &mut mod_ids);
                push_declared(logo, &mut declared);
            }
        }
    }

    let entry_names: Vec<String> = archive.file_names().filter_map(|name| name.ok()).map(|name| name.into_owned()).collect();
    let resolve = |candidate: &str| -> Option<String> {
        entry_names
            .iter()
            .find(|name| name.eq_ignore_ascii_case(candidate))
            .cloned()
    };

    let mut declared_candidates: Vec<String> = Vec::new();
    for path in &declared {
        declared_candidates.push(path.clone());
        for mid in &mod_ids {
            declared_candidates.push(format!("assets/{}/{}", mid, path));
            declared_candidates.push(format!("assets/{}/textures/{}", mid, path));
            declared_candidates.push(format!("assets/{}/textures/gui/{}", mid, path));
        }
        if let Some(base) = path.rsplit('/').next() {
            for mid in &mod_ids {
                let prefix = format!("assets/{}/", mid).to_lowercase();
                let mut matches = entry_names.iter().filter(|name| {
                    let lower = name.to_lowercase();
                    lower.starts_with(&prefix)
                        && lower.rsplit('/').next() == Some(&base.to_lowercase())
                });
                if let Some(only) = matches.next() {
                    if matches.next().is_none() {
                        declared_candidates.push(only.clone());
                    }
                }
            }
        }
    }

    let mut guessed_candidates: Vec<String> = Vec::new();
    for mid in &mod_ids {
        for suffix in [
            "icon.png",
            "logo.png",
            "textures/icon.png",
            "textures/logo.png",
            "textures/gui/icon.png",
            "textures/gui/logo.png",
            "gui/icon.png",
            "gui/logo.png",
        ] {
            guessed_candidates.push(format!("assets/{}/{}", mid, suffix));
        }
    }
    guessed_candidates.push("icon.png".into());
    guessed_candidates.push("logo.png".into());
    if !jar_path.file_name().is_some_and(|name| name.to_string_lossy().contains(".jar")) {
        guessed_candidates.push("pack.png".into());
    }

    for (candidates, is_declared) in [(declared_candidates, true), (guessed_candidates, false)] {
        let mut seen: Vec<String> = Vec::new();
        for candidate in &candidates {
            let Some(actual) = resolve(candidate) else { continue };
            if seen.iter().any(|name| name.eq_ignore_ascii_case(&actual)) {
                continue;
            }
            seen.push(actual.clone());
            if let Ok(mut entry) = archive.by_name(&actual) {
                if entry.size() > 0 && entry.size() < 8_000_000 {
                    let mut buf = Vec::new();
                    if entry.by_ref().take(8_000_000).read_to_end(&mut buf).is_ok() && !buf.is_empty() {
                        let icon = if is_declared {
                            declared_mod_icon_data_url(&buf)
                        } else {
                            mod_icon_data_url(&buf)
                        };
                        if let Some(icon) = icon {
                            return Some(icon);
                        }
                    }
                }
            }
        }
    }

    None
}

pub async fn mods_resolve_names_core(
    state: &AppState,
    profile_id: String,
) -> AppResult<u32> {
    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, crate::db::models::ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&profile_id)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| crate::error::AppError::NotFound(format!("profile {profile_id} not found")))?;

    let mods_dir = std::path::PathBuf::from(&row.game_dir).join("mods");
    if !mods_dir.exists() {
        return Ok(0);
    }

    let mut renamed = 0u32;
    let mut entries = tokio::fs::read_dir(&mods_dir).await?;

    let mut candidates: Vec<(std::path::PathBuf, String, bool)> = Vec::new();

    while let Ok(Some(entry)) = entries.next_entry().await {
        let name = entry.file_name().to_string_lossy().to_string();
        let bare = name.strip_suffix(".disabled").unwrap_or(&name);
        let is_numeric_pair = if let Some(dollar_pos) = bare.find('_') {
            if bare[dollar_pos + 1..].ends_with(".jar") {
                let prefix = &bare[..dollar_pos];
                let suffix = bare[dollar_pos + 1..].strip_suffix(".jar").unwrap_or("");
                !prefix.is_empty() && !suffix.is_empty() && prefix.parse::<u64>().is_ok() && suffix.parse::<u64>().is_ok()
            } else {
                false
            }
        } else {
            false
        };

        let is_numeric_single = bare.strip_suffix(".jar").map(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit())).unwrap_or(false);

        if is_numeric_pair || is_numeric_single {
            candidates.push((entry.path(), name, is_numeric_pair));
        }
    }

    let pending_renames: Vec<(std::path::PathBuf, std::path::PathBuf)> = {
        let mods_dir = mods_dir.clone();
        let scan_targets = candidates.clone();
        tokio::task::spawn_blocking(move || {
            let mut out = Vec::new();
            for (entry_path, _name, _is_pair) in &scan_targets {
                let Some(jar_name) = extract_mod_name_from_jar(entry_path) else {
                    continue;
                };
                let safe_name = jar_name.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
                let new_name = if _name.ends_with(".disabled") {
                    format!("{}.jar.disabled", safe_name)
                } else {
                    format!("{}.jar", safe_name)
                };
                let new_path = entry_path.parent().unwrap_or(&mods_dir).join(&new_name);
                if new_path != *entry_path && !new_path.exists() {
                    out.push((entry_path.clone(), new_path));
                }
            }
            out
        })
        .await
        .map_err(|error| crate::error::AppError::Internal(error.to_string()))?
    };

    let mut resolved: std::collections::HashSet<std::path::PathBuf> = std::collections::HashSet::new();
    for (entry_path, new_path) in pending_renames {
        if tokio::fs::rename(&entry_path, &new_path).await.is_ok() {
            renamed += 1;
            resolved.insert(entry_path);
        }
    }

    let mut project_ids: Vec<u64> = Vec::new();
    let mut file_map: Vec<(std::path::PathBuf, String)> = Vec::new();

    for (entry_path, name, is_numeric_pair) in candidates {
        if resolved.contains(&entry_path) || !is_numeric_pair {
            continue;
        }
        let bare = name.strip_suffix(".disabled").unwrap_or(&name);
        if let Some(dollar_pos) = bare.find('_') {
            if let Ok(pid) = bare[..dollar_pos].parse::<u64>() {
                project_ids.push(pid);
                file_map.push((entry_path, name));
            }
        }
    }

    if !project_ids.is_empty() {
        let mod_names = crate::core::mods::curseforge::get_mod_names_batch(&state.http, &project_ids).await;

        for (i, (path, old_name)) in file_map.iter().enumerate() {
            if let Some(name) = mod_names.get(&project_ids[i]) {
                if !name.is_empty() && name != &project_ids[i].to_string() {
                    let safe_name = name.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
                    let is_disabled = old_name.ends_with(".disabled");
                    let new_name = if is_disabled {
                        format!("{}.jar.disabled", safe_name)
                    } else {
                        format!("{}.jar", safe_name)
                    };
                    let new_path = path.parent().unwrap_or(&mods_dir).join(&new_name);
                    if new_path != *path && !new_path.exists() {
                        if tokio::fs::rename(path, &new_path).await.is_ok() {
                            renamed += 1;
                            tracing::info!(old = %old_name, new = %new_name, "renamed mod file");
                        }
                    }
                }
            }
        }
    }

    if renamed > 0 {
        let _ = crate::db::schema::mods::reconcile_profile(&db, &profile_id, &mods_dir).await;
    }

    Ok(renamed)
}

#[tauri::command]
pub async fn mods_resolve_names(
    state: State<'_, AppState>,
    profile_id: String,
) -> AppResult<u32> {
    mods_resolve_names_core(&state, profile_id).await
}

pub async fn mods_resolve_icons_core(
    state: &AppState,
    profile_id: String,
) -> AppResult<u32> {
    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, crate::db::models::ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&profile_id)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| crate::error::AppError::NotFound(format!("profile {profile_id} not found")))?;

    let mods_dir = std::path::PathBuf::from(&row.game_dir).join("mods");
    if !mods_dir.exists() {
        return Ok(0);
    }

    let db_mods = crate::db::schema::mods::list_by_profile(&db, &profile_id).await.unwrap_or_default();
    let mut resolved_count = 0u32;
    let mut cf_project_ids: Vec<u64> = Vec::new();
    let mut mr_slugs: Vec<String> = Vec::new();

    for m in &db_mods {
        if m.source == "curseforge" {
            if let Ok(pid) = m.project_id.parse::<u64>() {
                cf_project_ids.push(pid);
            }
        } else if m.source == "modrinth" || m.source == "modrinth_fallback" {
            mr_slugs.push(m.project_id.clone());
        }
    }

    let manifest_path = std::path::PathBuf::from(&row.game_dir).join("manifest.json");
    if manifest_path.exists() {
        if let Ok(content) = tokio::fs::read_to_string(&manifest_path).await {
            if let Ok(manifest) = serde_json::from_str::<crate::commands::instances::CfManifest>(&content) {
                for f in manifest.files {
                    cf_project_ids.push(f.project_id);
                }
            }
        }
    }

    cf_project_ids.dedup();
    if !cf_project_ids.is_empty() {
        let logos = crate::core::mods::curseforge::get_mod_logos_batch(&state.http, &cf_project_ids).await;
        for (pid, url) in logos {
            let pid_str = pid.to_string();
            let _ = sqlx::query(
                "INSERT INTO mod_icons (key, icon_url) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET icon_url = excluded.icon_url"
            )
            .bind(&pid_str)
            .bind(&url)
            .execute(db.pool())
            .await;
            resolved_count += 1;

            for m in &db_mods {
                if m.project_id == pid_str {
                    let _ = sqlx::query(
                        "INSERT INTO mod_icons (key, icon_url) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET icon_url = excluded.icon_url"
                    )
                    .bind(&m.file_name)
                    .bind(&url)
                    .execute(db.pool())
                    .await;
                }
            }
        }
    }

    mr_slugs.dedup();
    if !mr_slugs.is_empty() {
        for chunk in mr_slugs.chunks(20) {
            let ids_param = serde_json::to_string(&chunk).unwrap_or_default();
            let url = format!("https://api.modrinth.com/v2/projects?ids={}", urlencoding::encode(&ids_param));
            if let Ok(resp) = state.http.get(&url).header("User-Agent", "Luxmc/1.6.5").send().await {
                if resp.status().is_success() {
                    if let Ok(projects) = resp.json::<Vec<serde_json::Value>>().await {
                        for p in projects {
                            if let (Some(id), Some(icon)) = (
                                p.get("id").and_then(|i| i.as_str()),
                                p.get("icon_url").and_then(|u| u.as_str())
                            ) {
                                let _ = sqlx::query(
                                    "INSERT INTO mod_icons (key, icon_url) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET icon_url = excluded.icon_url"
                                )
                                .bind(id)
                                .bind(icon)
                                .execute(db.pool())
                                .await;
                                for installed in db_mods.iter().filter(|installed| installed.project_id == id) {
                                    let _ = sqlx::query("INSERT INTO mod_icons (key, icon_url) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET icon_url = excluded.icon_url")
                                        .bind(&installed.file_name).bind(icon).execute(db.pool()).await;
                                }
                                resolved_count += 1;
                            }
                        }
                    }
                }
            }
        }
    }

    Ok(resolved_count)
}

#[tauri::command]
pub async fn mods_resolve_icons(
    state: State<'_, AppState>,
    profile_id: String,
) -> AppResult<u32> {
    mods_resolve_icons_core(&state, profile_id).await
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn mods_find_duplicates(profileId: String) -> AppResult<Vec<crate::core::mods::validation::DuplicateModGroup>> {
    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, crate::db::models::ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&profileId)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| AppError::NotFound(format!("profile {profileId} not found")))?;
    let root = std::path::PathBuf::from(&row.game_dir);
    tokio::task::spawn_blocking(move || crate::core::mods::validation::find_duplicate_mods(&root))
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn mods_resolve_duplicates(profileId: String, keepFiles: Option<Vec<String>>) -> AppResult<Vec<String>> {
    if crate::core::launcher::get_active_game_pid() != 0 {
        return Err(AppError::InvalidState("Feche o Minecraft antes de remover mods duplicados".into()));
    }
    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, crate::db::models::ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&profileId)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| AppError::NotFound(format!("profile {profileId} not found")))?;
    let root = std::path::PathBuf::from(&row.game_dir);
    let keep_set: Option<std::collections::HashSet<String>> = keepFiles.map(|list| list.into_iter().collect());
    tokio::task::spawn_blocking(move || crate::core::mods::validation::resolve_duplicate_mods(&root, keep_set.as_ref()))
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModRollbackInfo {
    pub created_at: String,
    pub mod_count: usize,
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn mods_rollback_snapshot(profileId: String) -> AppResult<ModRollbackInfo> {
    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, crate::db::models::ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&profileId)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| AppError::NotFound(format!("profile {profileId} not found")))?;

    let game_dir = std::path::PathBuf::from(&row.game_dir);
    tokio::task::spawn_blocking(move || -> AppResult<ModRollbackInfo> {
        let mods_dir = game_dir.join("mods");
        let rollback_dir = game_dir.join(".luxmc-mod-rollback");
        if rollback_dir.exists() {
            let _ = std::fs::remove_dir_all(&rollback_dir);
        }
        std::fs::create_dir_all(&rollback_dir)?;
        let mut count = 0usize;
        if mods_dir.is_dir() {
            for entry in std::fs::read_dir(&mods_dir)?.flatten() {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().to_string();
                if name.ends_with(".jar") || name.ends_with(".jar.disabled") {
                    std::fs::copy(&path, rollback_dir.join(&name))?;
                    count += 1;
                }
            }
        }
        let info = ModRollbackInfo {
            created_at: chrono::Local::now().format("%d/%m/%Y %H:%M").to_string(),
            mod_count: count,
        };
        std::fs::write(rollback_dir.join("snapshot.json"), serde_json::to_vec(&info)?)?;
        Ok(info)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn mods_rollback_status(profileId: String) -> AppResult<Option<ModRollbackInfo>> {
    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, crate::db::models::ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&profileId)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| AppError::NotFound(format!("profile {profileId} not found")))?;

    let meta_path = std::path::PathBuf::from(&row.game_dir)
        .join(".luxmc-mod-rollback")
        .join("snapshot.json");
    if !meta_path.is_file() {
        return Ok(None);
    }
    let raw = tokio::fs::read_to_string(&meta_path).await?;
    let info = serde_json::from_str::<ModRollbackInfo>(&raw).ok();
    Ok(info)
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn mods_rollback_restore(profileId: String) -> AppResult<usize> {
    if crate::core::launcher::get_active_game_pid() != 0 {
        return Err(AppError::InvalidState("Feche o Minecraft antes de reverter os mods".into()));
    }
    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, crate::db::models::ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&profileId)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| AppError::NotFound(format!("profile {profileId} not found")))?;

    let game_dir = std::path::PathBuf::from(&row.game_dir);
    let restored = tokio::task::spawn_blocking(move || -> AppResult<usize> {
        let rollback_dir = game_dir.join(".luxmc-mod-rollback");
        if !rollback_dir.is_dir() {
            return Err(AppError::NotFound("Nenhum snapshot de rollback encontrado".into()));
        }
        let mods_dir = game_dir.join("mods");
        std::fs::create_dir_all(&mods_dir)?;
        for entry in std::fs::read_dir(&mods_dir)?.flatten() {
            let path = entry.path();
            if path.is_file() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.ends_with(".jar") || name.ends_with(".jar.disabled") {
                    let _ = std::fs::remove_file(&path);
                }
            }
        }
        let mut count = 0usize;
        for entry in std::fs::read_dir(&rollback_dir)?.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if name.ends_with(".jar") || name.ends_with(".jar.disabled") {
                std::fs::copy(&path, mods_dir.join(&name))?;
                count += 1;
            }
        }
        let _ = std::fs::remove_dir_all(&rollback_dir);
        Ok(count)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))??;
    Ok(restored)
}

#[cfg(test)]
mod download_cancellation_tests {
    use super::*;

    #[test]
    fn mod_icons_are_bounded_and_source_is_preserved() {
        use base64::Engine;
        let source = image::DynamicImage::new_rgba8(1024, 512);
        let mut encoded = std::io::Cursor::new(Vec::new());
        source.write_to(&mut encoded, image::ImageFormat::Png).unwrap();
        let bytes = encoded.into_inner();
        let original = bytes.clone();
        let uri = mod_icon_data_url(&bytes).unwrap();
        let decoded = base64::engine::general_purpose::STANDARD.decode(uri.split_once(',').unwrap().1).unwrap();
        let thumbnail = image::load_from_memory(&decoded).unwrap();
        assert_eq!((thumbnail.width(), thumbnail.height()), (128, 64));
        assert_eq!(bytes, original);
        assert!(mod_icon_data_url(b"invalid image").is_none());
    }

    #[test]
    fn metadata_icons_use_best_resolution_and_normalized_paths() {
        assert_eq!(metadata_icon_path(&serde_json::json!({ "16": "tiny.png", "128": "./assets/logo.png", "512": "large.png" })), Some("assets/logo.png".into()));
        assert_eq!(metadata_icon_path(&serde_json::json!("/assets\\test\\logo.png")), Some("assets/test/logo.png".into()));
        assert_eq!(metadata_icon_path(&serde_json::json!({ "bad": 1 })), None);
    }

    #[test]
    fn missing_mod_icon_cache_expires_after_file_changes() {
        let path = std::env::temp_dir().join(format!("luxmc-icon-{}.jar", uuid::Uuid::new_v4()));
        std::fs::write(&path, b"not a jar").unwrap();
        assert!(extract_mod_icon_from_jar(&path).is_none());
        let file = std::fs::File::create(&path).unwrap();
        let mut archive = zip::ZipWriter::new(file);
        archive.start_file("icon.png", zip::write::SimpleFileOptions::default()).unwrap();
        let mut png = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgba8(64, 64).write_to(&mut png, image::ImageFormat::Png).unwrap();
        std::io::Write::write_all(&mut archive, &png.into_inner()).unwrap();
        archive.finish().unwrap();
        let original = std::fs::read(&path).unwrap();
        assert!(extract_mod_icon_from_jar(&path).is_some());
        assert_eq!(std::fs::read(&path).unwrap(), original);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn content_images_do_not_use_random_dependency_artwork() {
        let root = std::env::temp_dir().join(format!("luxmc-artwork-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("sample.jar");
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgba8(16,16).write_to(&mut bytes,image::ImageFormat::Png).unwrap();
        let png = bytes.into_inner();
        let mut archive = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        archive.start_file("assets/dependency/logo.png",zip::write::SimpleFileOptions::default()).unwrap();
        std::io::Write::write_all(&mut archive,&png).unwrap();
        archive.start_file("pack.png",zip::write::SimpleFileOptions::default()).unwrap();
        std::io::Write::write_all(&mut archive,&png).unwrap();
        archive.finish().unwrap();
        assert!(extract_mod_icon_from_jar(&path).is_none());
        let first = content_icon_key(&path,&std::fs::metadata(&path).unwrap());
        let other = root.join("other.jar"); std::fs::copy(&path,&other).unwrap();
        assert_ne!(first,content_icon_key(&other,&std::fs::metadata(&other).unwrap()));
        std::fs::remove_file(path).unwrap(); std::fs::remove_file(other).unwrap(); std::fs::remove_dir(root).unwrap();
    }

    #[test]
    fn pack_images_are_read_from_archives_and_folders_without_changing_files() {
        let root = std::env::temp_dir().join(format!("luxmc-pack-icons-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let mut png = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgba8(64, 64).write_to(&mut png, image::ImageFormat::Png).unwrap();
        let bytes = png.into_inner();
        std::fs::write(root.join("pack.png"), &bytes).unwrap();
        assert!(extract_mod_icon_from_jar(&root).unwrap().starts_with("data:image/png;base64,"));
        let archive_path = root.join("resources.zip");
        let mut archive = zip::ZipWriter::new(std::fs::File::create(&archive_path).unwrap());
        archive.start_file("pack.png", zip::write::SimpleFileOptions::default()).unwrap();
        std::io::Write::write_all(&mut archive, &bytes).unwrap();
        archive.finish().unwrap();
        let original = std::fs::read(&archive_path).unwrap();
        assert!(extract_mod_icon_from_jar(&archive_path).is_some());
        assert_eq!(std::fs::read(&archive_path).unwrap(), original);
        let first = content_icon_key(&archive_path, &std::fs::metadata(&archive_path).unwrap());
        std::fs::write(&archive_path, b"changed archive").unwrap();
        assert_ne!(first, content_icon_key(&archive_path, &std::fs::metadata(&archive_path).unwrap()));
        assert!(extract_mod_icon_from_jar(&archive_path).is_none());
        std::fs::remove_file(&archive_path).unwrap();
        std::fs::remove_file(root.join("pack.png")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }

    #[test]
    fn legacy_mcmod_logo_file_is_extracted_despite_windows_path_case_and_banner_shape() {
        let path = std::env::temp_dir().join(format!("luxmc-legacy-icon-{}.jar", uuid::Uuid::new_v4()));
        let mut png = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgba8(256, 64).write_to(&mut png, image::ImageFormat::Png).unwrap();
        let mut archive = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        archive.start_file("mcmod.info", zip::write::SimpleFileOptions::default()).unwrap();
        std::io::Write::write_all(&mut archive, br#"[{"modid":"codechickencore","name":"CodeChickenCore","logoFile":"assets\\CodeChickenCore\\textures\\gui\\logo.png",}]"#).unwrap();
        archive.start_file("assets/codechickencore/textures/gui/Logo.PNG", zip::write::SimpleFileOptions::default()).unwrap();
        std::io::Write::write_all(&mut archive, &png.into_inner()).unwrap();
        archive.finish().unwrap();
        assert!(extract_mod_icon_from_jar(&path).unwrap().starts_with("data:image/png;base64,"));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn legacy_mcmod_entries_after_the_first_and_empty_logo_file_still_resolve() {
        assert_eq!(
            mcmod_entries(r#"{"modListVersion":2,"modList":[{"modid":"core","logoFile":""},{"modid":"nei","logoFile":"./assets/nei/logo.png"}]}"#),
            vec![(Some("core".into()), None), (Some("nei".into()), Some("assets/nei/logo.png".into()))]
        );
        assert_eq!(normalize_declared_icon_path("../secret.png"), None);
        assert_eq!(normalize_declared_icon_path("https://example.test/logo.png"), None);
        let path = std::env::temp_dir().join(format!("luxmc-legacy-empty-logo-{}.jar", uuid::Uuid::new_v4()));
        let mut png = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgba8(128, 128).write_to(&mut png, image::ImageFormat::Png).unwrap();
        let mut archive = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        archive.start_file("mcmod.info", zip::write::SimpleFileOptions::default()).unwrap();
        std::io::Write::write_all(&mut archive, br#"[{"modid":"NotEnoughItems","name":"NotEnoughItems","logoFile":""}]"#).unwrap();
        archive.start_file("assets/notenoughitems/textures/gui/logo.png", zip::write::SimpleFileOptions::default()).unwrap();
        std::io::Write::write_all(&mut archive, &png.into_inner()).unwrap();
        archive.finish().unwrap();
        assert!(extract_mod_icon_from_jar(&path).is_some());
        std::fs::remove_file(path).unwrap();
    }

    #[tokio::test]
    async fn concurrent_download_cannot_reset_import_cancellation() {
        let state = AppState::default();
        let _guard = state.import_lock.lock().await;
        state.import_cancel.store(true, std::sync::atomic::Ordering::SeqCst);
        let result = mods_download_to_temp_core(&state, "https://cdn.modrinth.com/test.mrpack".into(), "test.mrpack".into()).await;
        assert!(result.is_err());
        assert!(state.import_cancel.load(std::sync::atomic::Ordering::SeqCst));
    }
}

#[cfg(test)]
mod datapack_target_tests {
    #[tokio::test]
    async fn installs_only_inside_the_selected_existing_world() {
        let temporary = std::fs::canonicalize(std::env::temp_dir()).unwrap();
        let root = temporary.join(format!("luxmc-datapack-test-{}", uuid::Uuid::new_v4()));
        let world = root.join("saves").join("Meu mundo");
        std::fs::create_dir_all(&world).unwrap();
        std::fs::write(world.join("level.dat"), b"fixture").unwrap();
        let game_dir = root.to_str().unwrap();
        let target = super::datapack_directory(game_dir, Some("Meu mundo")).await.unwrap();
        assert_eq!(target, std::fs::canonicalize(&world).unwrap().join("datapacks"));
        for invalid in [None, Some("../outro"), Some(".."), Some("missing"), Some("x\\y")] {
            assert!(super::datapack_directory(game_dir, invalid).await.is_err());
        }
        assert_eq!(std::fs::read(world.join("level.dat")).unwrap(), b"fixture");
        assert!(std::fs::canonicalize(&root).unwrap().starts_with(&temporary));
        std::fs::remove_dir_all(root).unwrap();
    }
}
