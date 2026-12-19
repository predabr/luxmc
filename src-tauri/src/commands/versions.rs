use serde::{Deserialize, Serialize};
use tauri::Emitter;
use tauri::State;

use crate::core::downloader::DownloadManager;
use crate::core::java::JavaRuntimeManager;
use crate::core::minecraft::{self, VersionDetail, VersionSummary};
use crate::error::AppResult;
use crate::state::AppState;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionListResponse {
    pub versions: Vec<VersionSummary>,
    pub latest_release: String,
    pub latest_snapshot: String,
}

const VERSIONS_LIST_TTL: std::time::Duration = std::time::Duration::from_secs(60);

static VERSIONS_LIST_CACHE: std::sync::OnceLock<
    tokio::sync::Mutex<Option<(std::time::Instant, VersionListResponse)>>,
> = std::sync::OnceLock::new();

fn versions_list_cache() -> &'static tokio::sync::Mutex<Option<(std::time::Instant, VersionListResponse)>> {
    VERSIONS_LIST_CACHE.get_or_init(|| tokio::sync::Mutex::new(None))
}

async fn versions_list_from_db(db: &crate::db::Db) -> AppResult<VersionListResponse> {
    let cached = crate::db::schema::versions::list(db).await?;
    if cached.is_empty() {
        return Err(crate::error::AppError::Internal(
            "Nenhuma versão em cache".into(),
        ));
    }
    let versions: Vec<VersionSummary> = cached
        .iter()
        .map(|v| VersionSummary {
            id: v.id.clone(),
            version_type: v.version_type.clone(),
            url: v.url.clone(),
            release_time: v.release_time.clone(),
        })
        .collect();
    Ok(VersionListResponse {
        latest_release: versions
            .iter()
            .find(|v| v.version_type == "release")
            .map(|v| v.id.clone())
            .unwrap_or_default(),
        latest_snapshot: versions
            .iter()
            .find(|v| v.version_type == "snapshot")
            .map(|v| v.id.clone())
            .unwrap_or_default(),
        versions,
    })
}

pub async fn versions_list_core(http: &reqwest::Client) -> AppResult<VersionListResponse> {
    if let Some(cached) = versions_list_cache().lock().await.as_ref() {
        if cached.0.elapsed() < VERSIONS_LIST_TTL {
            return Ok(cached.1.clone());
        }
    }

    let db = crate::db::shared_db().await?;
    let manifest = match minecraft::fetch_version_manifest(http).await {
        Ok(manifest) => manifest,
        Err(error) => match versions_list_from_db(&db).await {
            Ok(response) => return Ok(response),
            Err(_) => return Err(error),
        },
    };
    let rows: Vec<crate::db::schema::versions::VersionRow> = manifest
        .versions
        .iter()
        .map(|v| crate::db::schema::versions::VersionRow {
            id: v.id.clone(),
            version_type: v.version_type.clone(),
            url: v.url.clone(),
            time: v.release_time.clone(),
            release_time: v.release_time.clone(),
            fetched_at: String::new(),
        })
        .collect();
    crate::db::schema::versions::upsert_many(&db, &rows).await?;

    let response = VersionListResponse {
        versions: manifest.versions,
        latest_release: manifest.latest.release,
        latest_snapshot: manifest.latest.snapshot,
    };

    *versions_list_cache().lock().await = Some((std::time::Instant::now(), response.clone()));
    Ok(response)
}

#[tauri::command]
pub async fn versions_list(state: State<'_, AppState>) -> AppResult<VersionListResponse> {
    versions_list_core(&state.http).await
}

async fn resolve_version_row(
    http: &reqwest::Client,
    db: &crate::db::Db,
    id: &str,
) -> AppResult<crate::db::schema::versions::VersionRow> {
    let clean = id.trim().trim_matches('\'').trim_matches('"');
    if let Some(row) = crate::db::schema::versions::get(db, clean).await? {
        return Ok(row);
    }
    let manifest = minecraft::fetch_version_manifest(http).await?;
    if let Some(target) = manifest.versions.iter().find(|v| v.id == clean) {
        let now = chrono::Utc::now().to_rfc3339();
        let row = crate::db::schema::versions::VersionRow {
            id: target.id.clone(),
            version_type: target.version_type.clone(),
            url: target.url.clone(),
            time: target.release_time.clone(),
            release_time: target.release_time.clone(),
            fetched_at: now,
        };
        crate::db::schema::versions::upsert(db, &row).await?;
        Ok(row)
    } else {
        Err(crate::error::AppError::NotFound(format!(
            "Versão {clean} não encontrada no banco de dados nem no manifesto oficial."
        )))
    }
}

pub async fn versions_detail_core(http: &reqwest::Client, id: &str) -> AppResult<VersionDetail> {
    let db = crate::db::shared_db().await?;
    let row = resolve_version_row(http, &db, id).await?;
    minecraft::fetch_version_detail(http, &row.url).await
}

#[tauri::command]
pub async fn versions_detail(state: State<'_, AppState>, id: String) -> AppResult<VersionDetail> {
    versions_detail_core(&state.http, &id).await
}

pub async fn versions_download_core(
    http: &reqwest::Client,
    id: &str,
) -> AppResult<()> {
    let db = crate::db::shared_db().await?;
    let row = resolve_version_row(http, &db, id).await?;

    let detail = minecraft::fetch_version_detail(http, &row.url).await?;

    let data_dir = crate::core::download_root::data_root();

    let major = detail.java_major_version();
    let java = JavaRuntimeManager::new(http.clone(), data_dir.clone());
    let _ = java.ensure_java(major).await;

    let downloader = DownloadManager::new(http.clone(), data_dir);
    downloader.download_version(&detail).await?;
    crate::core::launcher::extract_natives(&downloader, &detail, None).await?;
    Ok(())
}

#[tauri::command]
pub async fn versions_download(
    state: State<'_, AppState>,
    app: tauri::AppHandle,
    id: String,
) -> AppResult<()> {
    let clean = id.trim().trim_matches('\'').trim_matches('"');
    app.emit(
        "launcher-log",
        format!("Preparing to download version {}", clean),
    )
    .ok();

    let db = crate::db::shared_db().await?;
    let row = resolve_version_row(&state.http, &db, clean).await?;

    app.emit(
        "launcher-log",
        format!("Fetching version manifest for {}...", clean),
    )
    .ok();
    let detail = minecraft::fetch_version_detail(&state.http, &row.url).await?;

    let data_dir = crate::core::download_root::data_root();

    let major = detail.java_major_version();
    app.emit(
        "launcher-log",
        format!("Java {} required for version {}", major, clean),
    )
    .ok();

    let java = JavaRuntimeManager::new(state.http.clone(), data_dir.clone()).with_app(app.clone());
    let java_result = java.ensure_java(major).await;
    match &java_result {
        Ok(path) => {
            app.emit("launcher-log", format!("Java ready: {}", path.display()))
                .ok();
        }
        Err(e) => {
            app.emit("launcher-log", format!("Java warning: {}", e))
                .ok();
        }
    }

    let downloader = DownloadManager::new(state.http.clone(), data_dir).with_app(app.clone());
    downloader.download_version(&detail).await?;
    crate::core::launcher::extract_natives(&downloader, &detail, Some(&app)).await?;
    Ok(())
}

pub async fn versions_check_installed_core(id: &str) -> AppResult<bool> {
    let clean = id.trim().trim_matches('\'').trim_matches('"');
    let data_dir = crate::core::download_root::data_root();
    let client_jar = data_dir
        .join("versions")
        .join(clean)
        .join(format!("{}.jar", clean));
    Ok(client_jar.exists())
}

#[tauri::command]
pub async fn versions_check_installed(id: String) -> AppResult<bool> {
    versions_check_installed_core(&id).await
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionCacheEntry {
    pub id: String,
    pub metadata: bool,
    pub client_jar: bool,
}

#[tauri::command]
pub async fn versions_cache_list() -> AppResult<Vec<VersionCacheEntry>> {
    let versions_dir = crate::core::download_root::data_root().join("versions");
    let entries = tokio::task::spawn_blocking(move || -> AppResult<Vec<VersionCacheEntry>> {
        let mut cached = Vec::new();
        let Ok(directories) = std::fs::read_dir(versions_dir) else {
            return Ok(cached);
        };
        for directory in directories.flatten() {
            let path = directory.path();
            if !path.is_dir() {
                continue;
            }
            let id = directory.file_name().to_string_lossy().to_string();
            if id.is_empty() || id.contains('/') || id.contains('\\') || id.contains("..") {
                continue;
            }
            let metadata_path = path.join(format!("{id}.json"));
            let metadata = std::fs::read(&metadata_path)
                .ok()
                .and_then(|bytes| serde_json::from_slice::<VersionDetail>(&bytes).ok())
                .is_some_and(|detail| detail.id == id);
            let client_path = path.join(format!("{id}.jar"));
            let client_jar = std::fs::metadata(client_path)
                .is_ok_and(|metadata| metadata.is_file() && metadata.len() > 0);
            if metadata || client_jar {
                cached.push(VersionCacheEntry { id, metadata, client_jar });
            }
        }
        cached.sort_by(|left, right| left.id.cmp(&right.id));
        Ok(cached)
    })
    .await
    .map_err(|error| crate::error::AppError::Internal(error.to_string()))??;
    Ok(entries)
}
