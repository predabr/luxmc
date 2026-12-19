use serde::{Deserialize, Serialize};
use futures_util::StreamExt;
use tauri::{Emitter, Manager, State};
use uuid::Uuid;

use crate::db::models::ProfileRow;
use crate::error::{AppError, AppResult};
use crate::state::AppState;

fn is_valid_path_segment(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains("..")
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains('\0')
}

fn reject_invalid_segment(name: &str) -> AppResult<()> {
    if is_valid_path_segment(name) {
        Ok(())
    } else {
        Err(AppError::InvalidInput("Invalid path segment".into()))
    }
}

fn ensure_within(base: &std::path::Path, candidate: &std::path::Path) -> AppResult<std::path::PathBuf> {
    let canonical_base = base
        .canonicalize()
        .map_err(|_| AppError::InvalidInput("Invalid base path".into()))?;
    let canonical_candidate = candidate
        .canonicalize()
        .map_err(|_| AppError::NotFound("Path not found".into()))?;
    if !canonical_candidate.starts_with(&canonical_base) {
        return Err(AppError::InvalidInput("Path escapes its base directory".into()));
    }
    Ok(canonical_candidate)
}

fn dir_size_recursive(p: &std::path::Path) -> u64 {
    let mut total = 0u64;
    if let Ok(entries) = std::fs::read_dir(p) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                total += dir_size_recursive(&path);
            } else if let Ok(meta) = path.metadata() {
                total += meta.len();
            }
        }
    }
    total
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthCheckResult {
    pub client_jar: bool,
    pub natives: bool,
    pub mods_ok: bool,
    pub issues: Vec<String>,
    pub offline: OfflineCacheStatus,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OfflineCacheStatus {
    pub ready: bool,
    pub version_metadata: bool,
    pub client_jar: bool,
    pub libraries_cached: usize,
    pub libraries_total: usize,
    pub asset_index: bool,
    pub assets_cached: usize,
    pub assets_total: usize,
    pub java: bool,
    pub loader_profile: bool,
    pub loader_libraries_cached: usize,
    pub loader_libraries_total: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileTreeEntry {
    pub managed: bool,
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
    pub icon: Option<String>,
    #[serde(default)]
    pub icon_key: Option<String>,
    #[serde(default)]
    pub icon_resolved: bool,
}

const INSTANCE_EDITOR_MAX_BYTES: u64 = 300_000;

async fn resolve_instance_existing_path(profile_id: &str, requested_path: &str) -> AppResult<std::path::PathBuf> {
    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(profile_id)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| AppError::NotFound(format!("profile {profile_id} not found")))?;
    let game_dir = row.game_dir.clone();
    let requested = requested_path.to_string();
    tokio::task::spawn_blocking(move || -> AppResult<std::path::PathBuf> {
        let root = std::fs::canonicalize(&game_dir)?;
        let path = std::fs::canonicalize(&requested)?;
        if path == root || !path.starts_with(&root) {
            return Err(AppError::InvalidInput("O arquivo não pertence à instância".into()));
        }
        Ok(path)
    })
    .await
    .map_err(|error| AppError::Internal(error.to_string()))?
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn instance_file_read(profileId: String, path: String) -> AppResult<String> {
    let path = resolve_instance_existing_path(&profileId, &path).await?;
    tokio::task::spawn_blocking(move || -> AppResult<String> {
        let metadata = std::fs::metadata(&path)?;
        if !metadata.is_file() || metadata.len() > INSTANCE_EDITOR_MAX_BYTES {
            return Err(AppError::InvalidInput("O arquivo não pode ser aberto no editor".into()));
        }
        std::fs::read_to_string(path).map_err(AppError::Io)
    })
    .await
    .map_err(|error| AppError::Internal(error.to_string()))?
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn instance_file_write(profileId: String, path: String, content: String) -> AppResult<()> {
    if content.len() as u64 > INSTANCE_EDITOR_MAX_BYTES {
        return Err(AppError::InvalidInput("O conteúdo excede o limite do editor".into()));
    }
    let path = resolve_instance_existing_path(&profileId, &path).await?;
    crate::core::managed_skin::guard_change(&path)?;
    tokio::task::spawn_blocking(move || -> AppResult<()> {
        if !std::fs::metadata(&path)?.is_file() {
            return Err(AppError::InvalidInput("Apenas arquivos podem ser editados".into()));
        }
        std::fs::write(path, content).map_err(AppError::Io)
    })
    .await
    .map_err(|error| AppError::Internal(error.to_string()))?
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn instance_file_delete(profileId: String, path: String) -> AppResult<()> {
    let path = resolve_instance_existing_path(&profileId, &path).await?;
    crate::core::managed_skin::guard_change(&path)?;
    tokio::task::spawn_blocking(move || -> AppResult<()> {
        let metadata = std::fs::metadata(&path)?;
        if metadata.is_dir() {
            std::fs::remove_dir_all(path)?;
        } else if metadata.is_file() {
            std::fs::remove_file(path)?;
        } else {
            return Err(AppError::InvalidInput("Tipo de arquivo não suportado".into()));
        }
        Ok(())
    })
    .await
    .map_err(|error| AppError::Internal(error.to_string()))?
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenshotEntry {
    pub name: String,
    pub path: String,
    pub modified: String,
    pub data_url: Option<String>,
    pub thumb_path: Option<String>,
}

const THUMB_MAX_EDGE: u32 = 480;
const THUMB_QUALITY: u8 = 78;
const THUMB_MIN_SOURCE_BYTES: u64 = 120 * 1024;
const THUMB_GENERATION_BUDGET: usize = 150;

fn screenshot_thumb_cache_dir() -> Option<std::path::PathBuf> {
    directories::ProjectDirs::from("io", "github", "Luxmc")
        .map(|dirs| dirs.cache_dir().join("thumbs"))
}

/// Returns `(thumbnail_path, freshly_generated)`.
fn screenshot_thumb(
    src: &std::path::Path,
    cache_dir: &std::path::Path,
    allow_generate: bool,
) -> Option<(std::path::PathBuf, bool)> {
    let meta = std::fs::metadata(src).ok()?;
    let key = screenshot_thumb_key(src, &meta)?;
    let out = cache_dir.join(format!("{key}.jpg"));
    if out.is_file() {
        return Some((out, false));
    }
    if !allow_generate || meta.len() < THUMB_MIN_SOURCE_BYTES {
        return None;
    }

    let image = image::open(src).ok()?;
    let thumb = image.thumbnail(THUMB_MAX_EDGE, THUMB_MAX_EDGE);
    let rgb = image::DynamicImage::ImageRgb8(thumb.to_rgb8());
    let mut buffer = std::io::Cursor::new(Vec::new());
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buffer, THUMB_QUALITY)
        .encode_image(&rgb)
        .ok()?;
    let bytes = buffer.into_inner();
    if bytes.is_empty() {
        return None;
    }

    std::fs::create_dir_all(cache_dir).ok()?;
    let tmp = cache_dir.join(format!("{key}.{}.part", std::process::id()));
    std::fs::write(&tmp, &bytes).ok()?;
    std::fs::rename(&tmp, &out).ok()?;
    Some((out, true))
}

fn screenshot_thumb_key(src: &std::path::Path, meta: &std::fs::Metadata) -> Option<String> {
    use sha1::Digest;

    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs().to_string())
        .unwrap_or_default();
    Some(format!(
        "{:x}",
        sha1::Sha1::digest(
            format!("{}|{}|{}", src.to_string_lossy(), modified, meta.len()).as_bytes()
        )
    ))
}

#[tauri::command]
pub async fn instances_list() -> AppResult<Vec<ProfileRow>> {
    let db = crate::db::shared_db().await?;
    crate::db::schema::profiles::list(&db).await
}

#[tauri::command]
pub async fn instances_duplicate(id: String) -> AppResult<ProfileRow> {
    let db = crate::db::shared_db().await?;
    let existing = sqlx::query_as::<_, ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&id)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| crate::error::AppError::NotFound(format!("profile {id} not found")))?;

    let now = chrono::Utc::now();
    let new_name = format!("{} (copy)", existing.name);

    let base_instances_dir = directories::ProjectDirs::from("io", "github", "Luxmc")
        .map(|d| d.data_dir().join("instances"))
        .unwrap_or_else(|| {
            let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
            std::path::PathBuf::from(format!("{}/.local/share/luxmc/instances", home))
        });

    let new_id = Uuid::new_v4().to_string();
    let target_game_dir = base_instances_dir.join(&new_id).join(".minecraft");
    let target_dir_str = target_game_dir.to_string_lossy().to_string();

    let old_dir = std::path::PathBuf::from(&existing.game_dir);
    if old_dir.exists() && old_dir.is_dir() {
        let target_dir = target_game_dir.clone();
        tokio::task::spawn_blocking(move || -> crate::error::AppResult<()> {
            std::fs::create_dir_all(&target_dir)?;
            let mut copy_options = fs_extra::dir::CopyOptions::new();
            copy_options.content_only = true;
            copy_options.overwrite = true;
            fs_extra::dir::copy(&old_dir, &target_dir, &copy_options)
                .map_err(|e| crate::error::AppError::Internal(e.to_string()))?;
            Ok(())
        })
        .await
        .map_err(|e| crate::error::AppError::Internal(e.to_string()))??;
    }

    let row = ProfileRow {
        id: new_id,
        name: new_name,
        icon: existing.icon,
        mc_version: existing.mc_version,
        loader: existing.loader,
        loader_version: existing.loader_version,
        java_path: existing.java_path,
        jvm_args: existing.jvm_args,
        resolution_w: existing.resolution_w,
        resolution_h: existing.resolution_h,
        fullscreen: existing.fullscreen,
        game_dir: target_dir_str,
        created_at: now,
        updated_at: now,
        favorite: false,
        notes: None,
        last_played: None,
        launch_count: 0,
        mod_count: existing.mod_count,
        disk_usage: existing.disk_usage,
        ram_mb: existing.ram_mb,
        instance_group: existing.instance_group,
        auto_optimize: existing.auto_optimize,
        use_vulkan: existing.use_vulkan,
        use_gamemode: existing.use_gamemode,
        use_mangohud: existing.use_mangohud,
        force_dedicated_gpu: existing.force_dedicated_gpu,
        use_gamescope: existing.use_gamescope,
        gamescope_width: existing.gamescope_width,
        gamescope_height: existing.gamescope_height,
        gamescope_fsr: existing.gamescope_fsr,
        force_full_verification: false,
        pre_launch_hook: existing.pre_launch_hook.clone(),
        post_exit_hook: existing.post_exit_hook.clone(),
    };
    crate::core::luxmc_pack::prepare_java(std::path::Path::new(&row.game_dir), &row.mc_version).await?;
    crate::db::schema::profiles::upsert(&db, &row).await?;
    Ok(row)
}

#[cfg(target_os = "linux")]
fn scrub_appimage_env(cmd: &mut std::process::Command) {
    cmd.env_remove("LD_LIBRARY_PATH");
    cmd.env_remove("LD_PRELOAD");
    cmd.env_remove("APPDIR");
    cmd.env_remove("APPIMAGE");
    cmd.env_remove("OWD");
    cmd.env_remove("PYTHONPATH");
    cmd.env_remove("GIO_MODULE_DIR");
    cmd.env_remove("GSETTINGS_SCHEMA_DIR");
    cmd.env_remove("GTK_PATH");
    cmd.env_remove("GTK_EXE_PREFIX");
    cmd.env_remove("QT_PLUGIN_PATH");

    if let Ok(orig_ld) = std::env::var("LD_LIBRARY_PATH_ORIG") {
        cmd.env("LD_LIBRARY_PATH", orig_ld);
    }
    if let Ok(orig_xdg) = std::env::var("XDG_DATA_DIRS_ORIG") {
        cmd.env("XDG_DATA_DIRS", orig_xdg);
    }
}

pub fn open_folder_safe(path: &std::path::Path) -> AppResult<()> {
    if !path.exists() {
        let _ = std::fs::create_dir_all(path);
    }

    #[cfg(target_os = "linux")]
    {
        let mut gio_cmd = std::process::Command::new("gio");
        gio_cmd.args(["open", &path.to_string_lossy()]);
        scrub_appimage_env(&mut gio_cmd);
        if let Ok(mut child) = gio_cmd.spawn() {
            tokio::task::spawn_blocking(move || {
                let _ = child.wait();
            });
            return Ok(());
        }

        let mut xdg_cmd = std::process::Command::new("xdg-open");
        xdg_cmd.arg(path);
        scrub_appimage_env(&mut xdg_cmd);
        if let Ok(mut child) = xdg_cmd.spawn() {
            tokio::task::spawn_blocking(move || {
                let _ = child.wait();
            });
            return Ok(());
        }

        for fm in &["nautilus", "dolphin", "thunar", "nemo", "pcmanfm"] {
            let mut fm_cmd = std::process::Command::new(fm);
            fm_cmd.arg(path);
            scrub_appimage_env(&mut fm_cmd);
            if let Ok(mut child) = fm_cmd.spawn() {
                tokio::task::spawn_blocking(move || {
                    let _ = child.wait();
                });
                return Ok(());
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let mut cmd = std::process::Command::new("explorer.exe");
        cmd.arg(path);
        cmd.creation_flags(0x08000000);
        if let Ok(mut child) = cmd.spawn() {
            tokio::task::spawn_blocking(move || {
                let _ = child.wait();
            });
            return Ok(());
        }
    }

    open::that_detached(path).map_err(crate::error::AppError::Io)?;
    Ok(())
}

pub fn open_url_safe(url: &str) -> AppResult<()> {
    #[cfg(target_os = "linux")]
    {
        let mut gio_cmd = std::process::Command::new("gio");
        gio_cmd.args(["open", url]);
        scrub_appimage_env(&mut gio_cmd);
        if let Ok(mut child) = gio_cmd.spawn() {
            tokio::task::spawn_blocking(move || {
                let _ = child.wait();
            });
            return Ok(());
        }

        let mut xdg_cmd = std::process::Command::new("xdg-open");
        xdg_cmd.arg(url);
        scrub_appimage_env(&mut xdg_cmd);
        if let Ok(mut child) = xdg_cmd.spawn() {
            tokio::task::spawn_blocking(move || {
                let _ = child.wait();
            });
            return Ok(());
        }
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let mut cmd = std::process::Command::new("rundll32.exe");
        cmd.args(["url.dll,FileProtocolHandler", url]);
        cmd.creation_flags(0x08000000);
        if let Ok(mut child) = cmd.spawn() {
            tokio::task::spawn_blocking(move || {
                let _ = child.wait();
            });
            return Ok(());
        }
    }

    open::that_detached(url).map_err(crate::error::AppError::Io)?;
    Ok(())
}

#[tauri::command]
pub async fn instances_open_folder(id: String) -> AppResult<()> {
    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&id)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| crate::error::AppError::NotFound(format!("profile {id} not found")))?;

    let path = std::path::PathBuf::from(&row.game_dir);
    open_folder_safe(&path)?;
    Ok(())
}

#[tauri::command]
pub async fn instances_screenshots(
    id: String,
) -> AppResult<Vec<ScreenshotEntry>> {
    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&id)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| crate::error::AppError::NotFound(format!("profile {id} not found")))?;

    let dir = std::path::Path::new(&row.game_dir).join("screenshots");

    let entries = tokio::task::spawn_blocking(move || -> Vec<ScreenshotEntry> {
        if !dir.is_dir() {
            return Vec::new();
        }

        let mut entries = Vec::new();
        if let Ok(read_dir) = std::fs::read_dir(&dir) {
            for entry in read_dir.flatten() {
                let path = entry.path();

                let is_image = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| matches!(e.to_lowercase().as_str(), "png" | "jpg" | "jpeg"))
                    .unwrap_or(false);

                if !is_image {
                    continue;
                }

                let modified_time = entry.metadata().ok().and_then(|m| m.modified().ok());

                let modified_rfc3339 = modified_time
                    .map(|t| {
                        let dt: chrono::DateTime<chrono::Utc> = t.into();
                        dt.to_rfc3339()
                    })
                    .unwrap_or_default();

                entries.push((
                    modified_time,
                    ScreenshotEntry {
                        name: path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("")
                            .to_string(),
                        path: path.to_string_lossy().to_string(),
                        modified: modified_rfc3339,
                        data_url: None,
                        thumb_path: None,
                    },
                ));
            }
        }

        // Sort newest first
        entries.sort_by(|a, b| b.0.cmp(&a.0));

        let cache_dir = screenshot_thumb_cache_dir();
        let mut generation_budget = THUMB_GENERATION_BUDGET;

        // Provide a lightweight inline data URL only for the newest screenshots
        // when no cached thumbnail could be produced.
        use base64::Engine;
        entries
            .into_iter()
            .enumerate()
            .map(|(idx, (_, mut entry))| {
                let thumb = cache_dir.as_deref().and_then(|dir| {
                    screenshot_thumb(
                        std::path::Path::new(&entry.path),
                        dir,
                        generation_budget > 0,
                    )
                });
                if let Some((path, generated)) = thumb {
                    if generated {
                        generation_budget = generation_budget.saturating_sub(1);
                    }
                    entry.thumb_path = Some(path.to_string_lossy().to_string());
                    return entry;
                }

                if idx < 6 {
                    if let Ok(bytes) = std::fs::read(&entry.path) {
                        if bytes.len() <= 1500 * 1024 {
                            let ext = std::path::Path::new(&entry.path)
                                .extension()
                                .and_then(|e| e.to_str())
                                .unwrap_or("png")
                                .to_lowercase();
                            let mime = if ext == "jpg" || ext == "jpeg" {
                                "image/jpeg"
                            } else {
                                "image/png"
                            };
                            entry.data_url = Some(format!(
                                "data:{};base64,{}",
                                mime,
                                base64::prelude::BASE64_STANDARD.encode(&bytes)
                            ));
                        }
                    }
                }
                entry
            })
            .collect()
    })
    .await
    .map_err(|error| AppError::Internal(error.to_string()))?;

    Ok(entries)
}

/// Delete a screenshot file by its absolute path.
/// Only files inside a `screenshots/` sub-directory are accepted to prevent
/// path-traversal attacks.
#[tauri::command]
pub async fn screenshot_delete(path: String) -> AppResult<()> {
    let (canonical, thumb_key) = tokio::task::spawn_blocking(move || -> AppResult<(
        std::path::PathBuf,
        Option<String>,
    )> {
        let p = std::path::Path::new(&path);
        let canonical = p.canonicalize().map_err(|_| {
            crate::error::AppError::NotFound("Arquivo de screenshot não encontrado".to_string())
        })?;

        if !canonical.is_file() {
            return Err(crate::error::AppError::InvalidInput(
                "O caminho não aponta para um arquivo".to_string(),
            ));
        }

        let parent_is_screenshots = canonical
            .parent()
            .and_then(|parent| parent.file_name())
            .map_or(false, |name| name == "screenshots");

        if !parent_is_screenshots {
            return Err(crate::error::AppError::InvalidInput(
                "O arquivo deve estar diretamente dentro de uma pasta screenshots".to_string(),
            ));
        }

        let base_dir = directories::ProjectDirs::from("io", "github", "Luxmc")
            .ok_or_else(|| crate::error::AppError::Internal("Data dir unavailable".to_string()))?;
        let canonical_data = base_dir.data_dir().canonicalize().map_err(|_| {
            crate::error::AppError::Internal("Data dir not found".to_string())
        })?;

        if !canonical.starts_with(&canonical_data) {
            return Err(crate::error::AppError::InvalidInput(
                "Screenshot fora do diretório de dados do Luxmc".to_string(),
            ));
        }

        let thumb_key = std::fs::metadata(&canonical)
            .ok()
            .and_then(|meta| screenshot_thumb_key(p, &meta));
        Ok((canonical, thumb_key))
    })
    .await
    .map_err(|error| crate::error::AppError::Internal(error.to_string()))??;

    tokio::fs::remove_file(&canonical).await?;
    if let Some(key) = thumb_key {
        if let Some(dir) = screenshot_thumb_cache_dir() {
            let _ = tokio::fs::remove_file(dir.join(format!("{key}.jpg"))).await;
        }
    }
    Ok(())
}

/// Open the screenshots folder in the system file manager.
#[tauri::command]
pub async fn screenshots_open_folder(profile_id: String) -> AppResult<()> {
    let db = crate::db::shared_db().await?;
    let row =
        sqlx::query_as::<_, crate::db::models::ProfileRow>("SELECT * FROM profiles WHERE id = ?")
            .bind(&profile_id)
            .fetch_optional(db.pool())
            .await?
            .ok_or_else(|| {
                crate::error::AppError::NotFound(format!("profile {profile_id} not found"))
            })?;

    let dir = std::path::Path::new(&row.game_dir).join("screenshots");
    open_folder_safe(&dir)?;
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct CfManifest {
    #[serde(flatten)]
    pub(crate) extra: std::collections::HashMap<String, serde_json::Value>,
    #[serde(default)]
    pub(crate) minecraft: CfMinecraft,
    #[serde(default)]
    pub(crate) files: Vec<CfFile>,
    #[serde(default)]
    pub(crate) overrides: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct CfMinecraft {
    #[serde(default)]
    pub(crate) version: String,
    #[serde(default, rename = "modLoaders", alias = "mod_loaders")]
    pub(crate) mod_loaders: Vec<CfModLoader>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct CfModLoader {
    #[serde(default)]
    pub(crate) primary: bool,
    #[serde(default)]
    pub(crate) id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct CfFile {
    #[serde(rename = "projectID", alias = "projectId", alias = "project_id")]
    pub(crate) project_id: u64,
    #[serde(rename = "fileID", alias = "fileId", alias = "file_id")]
    pub(crate) file_id: u64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct MrpackManifest {
    #[serde(flatten)]
    extra: std::collections::HashMap<String, serde_json::Value>,
    #[serde(default)]
    format_version: u32,
    #[serde(default)]
    game: serde_json::Value,
    #[serde(default)]
    version_id: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    summary: Option<String>,
    #[serde(default)]
    files: Vec<MrpackFile>,
    #[serde(default)]
    mods: Vec<MrpackMod>,
    #[serde(default)]
    dependencies: std::collections::HashMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct MrpackFile {
    path: String,
    #[serde(default)]
    hashes: std::collections::HashMap<String, String>,
    #[serde(default)]
    env: Option<MrpackEnv>,
    #[serde(default)]
    downloads: Vec<String>,
    #[serde(default)]
    file_size: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct MrpackEnv {
    #[serde(default)]
    client: Option<String>,
    #[serde(default)]
    server: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct MrpackMod {
    project_id: Option<String>,
    version_id: Option<String>,
    file_name: Option<String>,
    path: Option<String>,
    #[serde(default)]
    env: std::collections::HashMap<String, serde_json::Value>,
}

fn pack_version(value: &str) -> AppResult<String> {
    let value = value.trim().trim_matches('\'').trim_matches('"');
    if value.is_empty() || value.len() > 128 || value.contains(['/', '\\']) || crate::core::mods::pack_download::relative_path(value).is_err() {
        return Err(crate::error::AppError::InvalidInput("O pacote não informa uma versão válida do Minecraft ou do loader".into()));
    }
    Ok(value.to_owned())
}

fn mrpack_target(manifest: &MrpackManifest) -> AppResult<(String, &'static str, Option<String>)> {
    let raw = manifest.dependencies.get("minecraft").map(|value| value.as_str().unwrap_or_default())
        .or_else(|| manifest.game.as_str().filter(|value| *value != "minecraft"))
        .or_else(|| manifest.game.get("version").and_then(|value| value.as_str())).unwrap_or_default();
    let minecraft = pack_version(raw)?;
    let mut target = None;
    for (loader, aliases) in [
        ("fabric", &["fabric-loader", "fabric"][..]),
        ("forge", &["forge", "minecraft-forge"][..]),
        ("neoforge", &["neoforge", "neo-forge", "neoforged"][..]),
        ("quilt", &["quilt-loader", "quilt"][..]),
    ] {
        let mut version = None;
        for alias in aliases {
            if let Some(value) = manifest.dependencies.get(*alias) {
                let candidate = pack_version(value.as_str().unwrap_or_default())?;
                if version.as_ref().is_some_and(|previous| previous != &candidate) {
                    return Err(crate::error::AppError::InvalidInput("O pacote declara versões conflitantes do mesmo loader".into()));
                }
                version = Some(candidate);
            }
        }
        if let Some(version) = version {
            if target.is_some() { return Err(crate::error::AppError::InvalidInput("O pacote declara loaders incompatíveis entre si".into())); }
            target = Some((loader, Some(version)));
        }
    }
    let (loader, version) = target.unwrap_or(("vanilla", None));
    Ok((minecraft, loader, version))
}

fn curseforge_target(manifest: &CfManifest, minecraft: &str, fallback_loader: &str) -> AppResult<(String, String, String)> {
    let minecraft = pack_version(if manifest.minecraft.version.trim().is_empty() { minecraft } else { &manifest.minecraft.version })?;
    let declared = &manifest.minecraft.mod_loaders;
    let primary: Vec<_> = declared.iter().filter(|loader| loader.primary).collect();
    if primary.len() > 1 || (primary.is_empty() && declared.len() > 1) {
        return Err(crate::error::AppError::InvalidInput("O pacote não define um único loader principal".into()));
    }
    if let Some(loader) = primary.first().copied().or_else(|| declared.first()) {
        let (kind, version) = loader.id.split_once('-').ok_or_else(|| crate::error::AppError::InvalidInput("Loader do pacote sem versão".into()))?;
        let kind = kind.trim().to_ascii_lowercase();
        if !["fabric", "forge", "neoforge", "quilt"].contains(&kind.as_str()) { return Err(crate::error::AppError::InvalidInput(format!("Loader não suportado: {kind}"))); }
        return Ok((minecraft, kind, pack_version(version)?));
    }
    let kind = fallback_loader.trim().to_ascii_lowercase();
    let kind = if kind.is_empty() { "vanilla".to_owned() } else { kind };
    if !["vanilla", "fabric", "forge", "neoforge", "quilt"].contains(&kind.as_str()) { return Err(crate::error::AppError::InvalidInput(format!("Loader não suportado: {kind}"))); }
    Ok((minecraft, kind, String::new()))
}

fn count_enabled_mod_jars(game_dir: &std::path::Path) -> usize {
    let mods_dir = game_dir.join("mods");
    if !mods_dir.is_dir() {
        return 0;
    }
    std::fs::read_dir(mods_dir)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
                .filter(|entry| {
                    entry
                        .file_name()
                        .to_string_lossy()
                        .to_lowercase()
                        .ends_with(".jar")
                })
                .count()
        })
        .unwrap_or(0)
}

#[cfg(test)]
mod mod_count_tests {
    use super::*;

    #[test]
    fn counts_only_enabled_mod_jars() {
        let root = tempfile::tempdir().unwrap();
        let mods = root.path().join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::write(mods.join("a.jar"), []).unwrap();
        std::fs::write(mods.join("b.jar.disabled"), []).unwrap();
        std::fs::write(mods.join("notes.txt"), []).unwrap();
        std::fs::create_dir(mods.join("nested.jar")).unwrap();
        assert_eq!(count_enabled_mod_jars(root.path()), 1);
    }
}

pub async fn instance_sync_mod_count_core(profile_id: String) -> AppResult<i64> {
    let db = crate::db::shared_db().await?;
    let row: ProfileRow = sqlx::query_as("SELECT * FROM profiles WHERE id = ?")
        .bind(&profile_id)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| AppError::NotFound("Instance not found".into()))?;
    let count = count_enabled_mod_jars(std::path::Path::new(&row.game_dir)) as i64;
    sqlx::query("UPDATE profiles SET mod_count = ?, updated_at = ? WHERE id = ?")
        .bind(count)
        .bind(chrono::Utc::now())
        .bind(&profile_id)
        .execute(db.pool())
        .await?;
    Ok(count)
}

#[allow(non_snake_case)]
#[tauri::command]
pub async fn instance_sync_mod_count(profileId: String) -> AppResult<i64> {
    instance_sync_mod_count_core(profileId).await
}

fn smart_modpack_ram(user_ram: Option<i64>, mod_count: usize) -> i64 {
    if let Some(ram) = user_ram {
        if ram > 0 {
            return ram;
        }
    }

    let total = crate::core::optimizer::get_total_memory_mb();
    let os_reserve: i64 = 3072;
    let available = (total - os_reserve).max(1024);

    if mod_count >= 100 {
        let want = if total >= 32768 { 10240 } else if total >= 24576 { 8192 } else if total >= 16384 { 6144 } else if total >= 12288 { 5120 } else if total >= 8192 { 4096 } else { (total * 6 / 10).max(2048) };
        want.min(available)
    } else if mod_count >= 20 {
        let want = if total >= 16384 { 4096 } else if total >= 8192 { 3072 } else { 2048 };
        want.min(available)
    } else {
        let want = if total >= 8192 { 2560 } else { 2048 };
        want.min(available)
    }
}

fn smart_pvp_ram(user_ram: Option<i64>, mc_version: &str, mod_count: usize) -> i64 {
    if let Some(ram) = user_ram {
        if ram > 0 {
            return ram;
        }
    }
    let is_pvp = mc_version.starts_with("1.8") || mc_version.starts_with("1.7");
    if is_pvp {
        if mod_count > 10 { 3072 } else { 2048 }
    } else {
        smart_modpack_ram(None, mod_count)
    }
}

pub fn instance_cancel_import_core(state: &AppState) -> AppResult<()> {
    state.import_cancel.store(true, std::sync::atomic::Ordering::SeqCst);
    Ok(())
}

#[cfg(test)]
mod import_job_tests {
    use super::*;
    #[tokio::test]
    async fn cancellation_survives_download_to_import_and_cannot_cancel_the_next_job() {
        let state = AppState::default();
        let first = instance_begin_import_core(&state).await.unwrap();
        assert!(instance_cancel_import_job_core(&state,None).await.is_err());
        assert!(!state.import_cancel.load(std::sync::atomic::Ordering::SeqCst));
        instance_cancel_import_job_core(&state,Some(&first)).await.unwrap();
        let download = crate::commands::mods::mods_download_to_temp_core(&state,"invalid".into(),"test.mrpack".into()).await.unwrap_err();
        assert!(download.to_string().contains("cancelada"));
        let import = instance_import_mrpack_core(None,&state,"missing".into(),"test".into(),None,None).await.unwrap_err();
        assert!(import.to_string().contains("cancelada"));
        instance_end_import_core(&state,first.clone()).await.unwrap();
        let second = instance_begin_import_core(&state).await.unwrap();
        assert_ne!(first,second);
        assert!(instance_cancel_import_job_core(&state,Some(&first)).await.is_err());
        assert!(!state.import_cancel.load(std::sync::atomic::Ordering::SeqCst));
        instance_end_import_core(&state,second).await.unwrap();
    }
}

pub async fn instance_check_import_job(state: &AppState, operation_id: Option<&str>) -> AppResult<()> {
    let current = state.import_job_id.lock().await;
    if state.import_job.load(std::sync::atomic::Ordering::SeqCst) {
        if operation_id != Some(current.as_str()) { return Err(AppError::InvalidState("Outra instalação está em andamento.".into())); }
    } else if operation_id.is_some() { return Err(AppError::InvalidState("Esta instalação já terminou.".into())); }
    Ok(())
}

pub async fn instance_begin_import_core(state: &AppState) -> AppResult<String> {
    let _import = state.import_lock.try_lock().map_err(|_| AppError::InvalidState("Já existe uma importação em andamento.".into()))?;
    let mut current = state.import_job_id.lock().await;
    if state.import_job.load(std::sync::atomic::Ordering::SeqCst) { return Err(AppError::InvalidState("Já existe uma instalação na fila em andamento.".into())); }
    *current = uuid::Uuid::new_v4().to_string();
    state.import_cancel.store(false, std::sync::atomic::Ordering::SeqCst);
    state.import_job.store(true, std::sync::atomic::Ordering::SeqCst);
    Ok(current.clone())
}

#[tauri::command]
pub async fn instance_begin_import(state: State<'_, AppState>) -> AppResult<String> { instance_begin_import_core(&state).await }

pub async fn instance_end_import_core(state: &AppState, operation_id: String) -> AppResult<()> {
    let _import = state.import_lock.lock().await;
    let mut current = state.import_job_id.lock().await;
    if *current != operation_id { return Err(AppError::InvalidState("Esta instalação já terminou.".into())); }
    state.import_job.store(false, std::sync::atomic::Ordering::SeqCst);
    current.clear();
    Ok(())
}

#[tauri::command]
pub async fn instance_end_import(state: State<'_, AppState>, operation_id: String) -> AppResult<()> { instance_end_import_core(&state, operation_id).await }

pub async fn instance_cancel_import_job_core(state: &AppState, operation_id: Option<&str>) -> AppResult<()> {
    let current = state.import_job_id.lock().await;
    let active = state.import_job.load(std::sync::atomic::Ordering::SeqCst);
    if active && operation_id != Some(current.as_str()) || !active && operation_id.is_some() { return Err(AppError::InvalidState("Esta instalação já terminou ou pertence a outra operação.".into())); }
    instance_cancel_import_core(state)
}

#[tauri::command]
pub async fn instance_cancel_import(state: State<'_, AppState>, app: tauri::AppHandle, operation_id: Option<String>) -> AppResult<()> {
    instance_cancel_import_job_core(&state, operation_id.as_deref()).await?;
    let _ = app.emit("modpack-progress", serde_json::json!({"phase":"cancelling","current":0,"total":0,"status":"Cancelando a instalação…"}));
    let _import = state.import_lock.lock().await;
    app.emit(
        "modpack-progress",
        serde_json::json!({
            "phase": "cancelled",
            "current": 0,
            "total": 0,
            "percent": 0,
            "status": "Importação cancelada"
        }),
    )
    .ok();
    Ok(())
}


async fn cached_overrides(root: &std::path::Path) -> Option<std::sync::Arc<Vec<MrpackFile>>> {
    static CACHE: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<std::path::PathBuf, (String, std::sync::Arc<Vec<MrpackFile>>)>>> =
        std::sync::LazyLock::new(Default::default);
    let path = root.join(".luxmc/overrides.json");
    let metadata = tokio::fs::metadata(&path).await.ok()?;
    let stamp = crate::core::launcher::launch_state::metadata_stamp(&metadata)?;
    if let Some(cached) = CACHE.lock().ok().and_then(|cache| {
        cache.get(&path).filter(|(saved, _)| *saved == stamp).map(|(_, files)| files.clone())
    }) {
        return Some(cached);
    }
    let bytes = tokio::fs::read(&path).await.ok()?;
    let files = std::sync::Arc::new(serde_json::from_slice::<Vec<MrpackFile>>(&bytes).ok()?);
    if tokio::fs::metadata(&path).await.ok().and_then(|metadata| crate::core::launcher::launch_state::metadata_stamp(&metadata)).as_ref() == Some(&stamp) {
        if let Ok(mut cache) = CACHE.lock() {
            if cache.len() >= 16 { cache.clear(); }
            cache.insert(path, (stamp, files.clone()));
        }
    }
    Some(files)
}

pub(crate) async fn download_cf_mod_file(
    http: &reqwest::Client,
    cf_file: &CfFile,
    file_info: Option<&crate::core::mods::curseforge::CurseForgeFileInfo>,
    _display_name: Option<&str>,
    mods_dir: &std::path::Path,
    storage_mods_dir: &std::path::Path,
    profile_id: &str,
    _mc_version: Option<&str>,
    _loader: Option<&str>,
    cancel: Option<&std::sync::atomic::AtomicBool>,
    persist_record: bool,
) -> bool {
    use crate::core::mods::{curseforge, pack_download as pack};
    use sha1::Digest;

    let result: AppResult<()> = async {
        let metadata_path = mods_dir.parent().unwrap_or(mods_dir)
            .join(".luxmc").join("curseforge").join(format!("{}.json", cf_file.file_id));
        let cached = tokio::fs::read(&metadata_path).await.ok()
            .and_then(|bytes| serde_json::from_slice::<curseforge::CurseForgeFileInfo>(&bytes).ok());
        let info = if let Some(info) = file_info.cloned().or(cached) {
            info
        } else if let Some(single) = curseforge::get_file_single(http, cf_file.project_id, cf_file.file_id).await {
            single
        } else {
            curseforge::get_files_batch(http, &[cf_file.file_id]).await.remove(&cf_file.file_id)
                .ok_or_else(|| crate::error::AppError::InvalidState(format!(
                    "Metadados indisponíveis para CurseForge {}/{}. Configure a chave de API.", cf_file.project_id, cf_file.file_id)))?
        };
        if info.id != cf_file.file_id || info.mod_id != cf_file.project_id
            || info.file_name.contains(['/', '\\'])
        {
            return Err(crate::error::AppError::InvalidInput("Invalid CurseForge file metadata".into()));
        }
        let path = pack::destination(mods_dir, &info.file_name)?;
        let disabled = pack::destination(mods_dir, &format!("{}.disabled", info.file_name))?;
        let root = mods_dir.parent().unwrap_or(mods_dir);
        if let Some(overrides) = cached_overrides(root).await {
            if let Some(file) = overrides.iter().find(|file| file.path == format!("mods/{}", info.file_name)) {
                ensure_mrpack_file(&pack::client()?, root, file, cancel).await?;
                pack::atomic_write(&metadata_path, &serde_json::to_vec(&info)?).await?;
                return Ok(());
            }
        }
        for existing in [&path, &disabled] {
            if info.sha1.is_some() && pack::await_cancellable(pack::verify_existing(existing, info.size, info.sha1.as_deref(), None, true), cancel).await? { return Ok(()); }
        }
        for existing in [&path, &disabled] {
            if let Ok(bytes) = tokio::fs::read(existing).await {
                if let Some(bytes) = pack::await_cancellable(pack::verified_jar_bytes(bytes, info.size, info.sha1.as_deref()), cancel).await? {
                    pack::cancelled(cancel)?;
                    let mut persisted = info.clone();
                    persisted.sha1 = info.sha1.clone().or_else(|| Some(format!("{:x}", sha1::Sha1::digest(&bytes))));
                    persisted.size = Some(bytes.len() as u64);
                    pack::atomic_write(&metadata_path, &serde_json::to_vec(&persisted)?).await?;
                    return Ok(());
                }
            }
        }
        let shared_cache = pack::content_cache_root();
        if let Some(cache) = shared_cache.as_ref() {
            if let Some(bytes) = pack::await_cancellable(pack::cached_content(cache, info.size, info.sha1.as_deref(), None), cancel).await? {
                if zip::ZipArchive::new(std::io::Cursor::new(&bytes)).is_ok() {
                    pack::cancelled(cancel)?;
                    let target = if disabled.exists() { &disabled } else { &path };
                    pack::atomic_write(target, &bytes).await?;
                    crate::core::mods::validation::remember_verified_mod_archive(target, &bytes);
                    let storage = pack::destination(storage_mods_dir, &info.file_name)?;
                    if let Some(parent) = storage.parent() { let _ = tokio::fs::create_dir_all(parent).await; }
                    let _ = tokio::fs::remove_file(&storage).await;
                    if tokio::fs::hard_link(target, &storage).await.is_err() {
                        pack::atomic_write(&storage, &bytes).await?;
                    }
                    let mut persisted = info.clone();
                    persisted.size = Some(bytes.len() as u64);
                    pack::atomic_write(&metadata_path, &serde_json::to_vec(&persisted)?).await?;
                    if persist_record {
                        let db = crate::db::shared_db().await?;
                        let row = crate::db::schema::mods::ModRow {
                            profile_id: profile_id.to_string(), project_id: cf_file.project_id.to_string(),
                            version_id: cf_file.file_id.to_string(), file_name: info.file_name.clone(),
                            sha1: info.sha1.clone().unwrap_or_default(), source: "curseforge".into(), installed_at: String::new(),
                            content_type: "mod".into(),
                            world_name: None,
                        };
                        crate::db::schema::mods::upsert(&db, &row).await?;
                    }
                    tracing::debug!(file = %info.file_name, bytes = bytes.len(), "CurseForge file reused from verified cache");
                    return Ok(());
                }
            }
        }
        let mut urls = Vec::new();
        if let Some(url) = info.download_url.as_ref().filter(|url| !url.is_empty()) {
            urls.extend(pack::mirrors(url)?);
        }
        let p1 = cf_file.file_id / 1000;
        let p2 = cf_file.file_id % 1000;
        let encoded_name = urlencoding::encode(&info.file_name);
        for host in ["edge.forgecdn.net", "mediafilez.forgecdn.net", "media.forgecdn.net"] {
            let u1 = format!("https://{host}/files/{p1}/{p2}/{encoded_name}");
            if !urls.contains(&u1) { urls.push(u1); }
            let u2 = format!("https://{host}/files/{p1}/{p2:03}/{encoded_name}");
            if !urls.contains(&u2) { urls.push(u2); }
            let u3 = format!("https://{host}/files/{p1}/{p2}/{}", info.file_name);
            if !urls.contains(&u3) { urls.push(u3); }
        }
        let client = pack::client()?;
        for attempt in 0..3 {
            pack::cancelled(cancel)?;
            pack::backoff(attempt, cancel).await?;
            if attempt == 1 {
        if let Some(hash) = &info.sha1 {
            if let Ok(response) = http.get(format!("https://api.modrinth.com/v2/version_file/{hash}?algorithm=sha1"))
                .timeout(std::time::Duration::from_secs(4)).send().await {
                if response.status().is_success() {
                    if let Ok(data) = response.json::<serde_json::Value>().await {
                        if let Some(files) = data.get("files").and_then(|v| v.as_array()) {
                            for file in files {
                                if file.get("hashes").and_then(|v| v.get("sha1")).and_then(|v| v.as_str()) == Some(hash.as_str()) {
                                    if let Some(url) = file.get("url").and_then(|v| v.as_str()) { urls.push(url.to_owned()); }
                                }
                            }
                        }
                    }
                }
            }
        }
            }
            for url in &urls {
                pack::cancelled(cancel)?;
                let Ok(bytes) = pack::bytes(&client, url, cancel).await else { continue };
                let Some(bytes) = pack::await_cancellable(pack::verified_jar_bytes(bytes, info.size, info.sha1.as_deref()), cancel).await? else { continue };
                pack::cancelled(cancel)?;
                let target = if disabled.exists() { &disabled } else { &path };
                pack::atomic_write(target, &bytes).await?;
                if info.sha1.is_some() { crate::core::mods::validation::remember_verified_mod_archive(target, &bytes); }
                let storage = pack::destination(storage_mods_dir, &info.file_name)?;
                if let Some(parent) = storage.parent() { let _ = tokio::fs::create_dir_all(parent).await; }
                let _ = tokio::fs::remove_file(&storage).await;
                if tokio::fs::hard_link(target, &storage).await.is_err() {
                    pack::atomic_write(&storage, &bytes).await?;
                }
                if let Some(cache) = shared_cache.as_ref() { pack::cache_verified_content(cache, &bytes, info.sha1.as_deref(), None).await; }
                let mut persisted = info.clone();
                persisted.sha1 = info.sha1.clone().or_else(|| Some(format!("{:x}", sha1::Sha1::digest(&bytes))));
                persisted.size = Some(bytes.len() as u64);
                pack::atomic_write(&metadata_path, &serde_json::to_vec(&persisted)?).await?;
                if persist_record {
                  if let Ok(db) = crate::db::shared_db().await {
                    let row = crate::db::schema::mods::ModRow {
                        profile_id: profile_id.to_string(), project_id: cf_file.project_id.to_string(),
                        version_id: cf_file.file_id.to_string(), file_name: info.file_name.clone(),
                        sha1: persisted.sha1.unwrap_or_default(), source: "curseforge".into(), installed_at: String::new(),
                        content_type: "mod".into(),
                        world_name: None,
                    };
                    let _ = crate::db::schema::mods::upsert(&db, &row).await;
                  }
                }
                return Ok(());
            }
        }
        Err(crate::error::AppError::InvalidState(format!("Falha ao baixar {} (CurseForge {})", info.file_name, cf_file.file_id)))
    }.await;
    if let Err(error) = &result { tracing::warn!(%error, "CurseForge download failed"); }
    result.is_ok()
}

pub fn instance_import_modpack_core<'a>(
    app: Option<tauri::AppHandle>,
    state: &'a AppState,
    file_path: String,
    profile_name: String,
    mc_version: String,
    loader: String,
    icon: Option<String>,
    ram_mb: Option<i64>,
) -> futures_util::future::BoxFuture<'a, AppResult<ProfileRow>> {
    Box::pin(async move {
    let import_started=std::time::Instant::now();
    let _import = state.import_lock.try_lock().map_err(|_| crate::error::AppError::InvalidState("Já existe uma importação em andamento.".into()))?;
    if !state.import_job.load(std::sync::atomic::Ordering::SeqCst) { state.import_cancel.store(false, std::sync::atomic::Ordering::SeqCst); }
    crate::core::mods::pack_download::cancelled(Some(&state.import_cancel))?;
    tracing::info!(file_path = %file_path, profile_name = %profile_name, mc_version = %mc_version, loader = %loader, "instance_import_modpack called");
    type ModpackArchive = zip::ZipArchive<std::io::BufReader<std::fs::File>>;
    let (mut archive, mut manifest, root_prefix) = tokio::task::block_in_place(
        || -> AppResult<(ModpackArchive, CfManifest, String)> {
            let file = std::fs::File::open(&file_path).map_err(|e| {
                tracing::error!(file_path = %file_path, error = %e, "failed to open modpack zip");
                e
            })?;
            let file_size = file.metadata().map(|m| m.len()).unwrap_or(0);
            tracing::info!(size = file_size, "modpack zip opened");
            let mut archive = zip::ZipArchive::new(std::io::BufReader::new(file))
                .map_err(|e| {
                    tracing::error!(error = %e, "failed to parse zip archive");
                    crate::error::AppError::InvalidState(format!("invalid zip: {e}"))
                })?;
            tracing::info!(entries = archive.len(), "zip archive opened");

            let mut manifest_idx = None;
            let mut root_prefix = String::new();

            for i in 0..archive.len() {
                if let Ok(file) = archive.by_index(i) {
                    let name = file.name().unwrap_or_default().replace('\\', "/");
                    let clean = name.trim_start_matches('/');
                    if clean == "manifest.json" {
                        manifest_idx = Some(i);
                        root_prefix = String::new();
                        break;
                    } else if clean.ends_with("/manifest.json")  {
                        if let Some(prefix) = clean.strip_suffix("manifest.json") {
                            manifest_idx = Some(i);
                            root_prefix = prefix.to_string();
                        }
                    }
                }
            }

            let manifest_idx = manifest_idx.ok_or_else(|| {
                tracing::error!("manifest.json not found in zip");
                crate::error::AppError::NotFound("manifest.json not found in zip".into())
            })?;

            let manifest: CfManifest = {
                let entry = archive.by_index(manifest_idx).map_err(|e| {
                    tracing::error!(error = %e, "failed to read manifest entry");
                    crate::error::AppError::InvalidState(format!("failed to read manifest entry: {e}"))
                })?;
                if entry.size() > 8 * 1024 * 1024 { return Err(crate::error::AppError::InvalidInput("Manifest exceeds 8 MiB".into())); }
                serde_json::from_reader(entry).map_err(|e| {
                    tracing::error!(error = %e, "failed to parse manifest.json");
                    crate::error::AppError::InvalidState(format!("invalid manifest: {e}"))
                })?
            };
            tracing::info!(files = manifest.files.len(), prefix = %root_prefix, "manifest parsed");
            Ok((archive, manifest, root_prefix))
        },
    )?;

    let removed_manifest_duplicates = deduplicate_curseforge_files(&mut manifest.files)?;
    if removed_manifest_duplicates > 0 {
        tracing::info!(removed = removed_manifest_duplicates, "Repeated CurseForge manifest entries collapsed");
    }
    let (mc_version, loader, loader_version) = curseforge_target(&manifest, &mc_version, &loader)?;

    let profile_id = resumable_import_id(&file_path, &profile_name).await?;
    let resume_db = crate::db::shared_db().await?;
    if let Some(existing) = sqlx::query_as::<_,ProfileRow>("SELECT * FROM profiles WHERE id = ?").bind(&profile_id).fetch_optional(resume_db.pool()).await? { index_pack_mods(&existing).await?; return Ok(existing); }
    let data_dir = crate::core::download_root::data_root();
    let instance_dir = data_dir.join("instances").join(&profile_id).join(".minecraft");
    tokio::fs::create_dir_all(&instance_dir).await?;
    tokio::fs::write(instance_dir.join("manifest.json"), serde_json::to_vec_pretty(&manifest)?).await?;
    let mods_dir = instance_dir.join("mods");
    tokio::fs::create_dir_all(&mods_dir).await?;

    let storage_mods_dir = data_dir.join("mods").join(&profile_id);
    let _ = tokio::fs::create_dir_all(&storage_mods_dir).await;
    tracing::info!("directories created, extracting overrides");

    let overrides_folder = manifest
        .overrides
        .as_deref()
        .unwrap_or("overrides")
        .trim_matches('/')
        .trim_matches('\\');

    let full_overrides_prefix = format!("{}{}/", root_prefix, overrides_folder).to_ascii_lowercase();
    let fallback_overrides_prefix = format!("{}overrides/", root_prefix).to_ascii_lowercase();
    let fallback_client_prefix = format!("{}client-overrides/", root_prefix).to_ascii_lowercase();
    let fallback_client_dir = format!("{}client/", root_prefix).to_ascii_lowercase();
    let kubejs_prefix = format!("{}kubejs/", root_prefix).to_ascii_lowercase();
    let config_prefix = format!("{}config/", root_prefix).to_ascii_lowercase();
    let defaultconfigs_prefix = format!("{}defaultconfigs/", root_prefix).to_ascii_lowercase();
    let scripts_prefix = format!("{}scripts/", root_prefix).to_ascii_lowercase();
    let patchouli_prefix = format!("{}patchouli_books/", root_prefix).to_ascii_lowercase();
    let openloader_prefix = format!("{}openloader/", root_prefix).to_ascii_lowercase();
    let resourcepacks_prefix = format!("{}resourcepacks/", root_prefix).to_ascii_lowercase();
    let shaderpacks_prefix = format!("{}shaderpacks/", root_prefix).to_ascii_lowercase();
    let mods_prefix = format!("{}mods/", root_prefix).to_ascii_lowercase();

    let (override_paths, extracted_count) = tokio::task::block_in_place(
        || -> AppResult<(std::collections::HashSet<String>, usize)> {
        let mut override_paths = std::collections::HashSet::new();
        let mut extracted_count = 0;
        let mut extracted_size = 0u64;
        for i in 0..archive.len() {
            crate::core::mods::pack_download::cancelled(Some(&state.import_cancel))?;
            if let Ok(mut file) = archive.by_index(i) {
                let raw_name = file.name().unwrap_or_default().replace('\\', "/");
                let clean_name = raw_name.trim_start_matches('/');
                let lower_name = clean_name.to_ascii_lowercase();

                let rel_str = if lower_name.starts_with(&full_overrides_prefix) {
                    clean_name.get(full_overrides_prefix.len()..)
                } else if lower_name.starts_with(&fallback_overrides_prefix) {
                    clean_name.get(fallback_overrides_prefix.len()..)
                } else if lower_name.starts_with(&fallback_client_prefix) {
                    clean_name.get(fallback_client_prefix.len()..)
                } else if lower_name.starts_with(&fallback_client_dir) {
                    clean_name.get(fallback_client_dir.len()..)
                } else if lower_name.starts_with(&kubejs_prefix)
                    || lower_name.starts_with(&config_prefix)
                    || lower_name.starts_with(&defaultconfigs_prefix)
                    || lower_name.starts_with(&scripts_prefix)
                    || lower_name.starts_with(&patchouli_prefix)
                    || lower_name.starts_with(&openloader_prefix)
                    || lower_name.starts_with(&resourcepacks_prefix)
                    || lower_name.starts_with(&shaderpacks_prefix)
                    || lower_name.starts_with(&mods_prefix)
                {
                    clean_name.get(root_prefix.len()..)
                } else {
                    None
                };

                if let Some(rel) = rel_str {
                    if rel.is_empty() { continue; }
                    validate_pack_entry(rel)?;
                    let outpath = crate::core::mods::pack_download::destination(&instance_dir, rel)?;
                    if file.unix_mode().is_some_and(|mode| mode & 0o170000 == 0o120000)
                        || file.size() > 1024 * 1024 * 1024 || extracted_size > 8 * 1024 * 1024 * 1024 {
                        return Err(crate::error::AppError::InvalidInput("Unsafe pack archive entry".into()));
                    }
                    if file.is_dir() || clean_name.ends_with('/') {
                        std::fs::create_dir_all(&outpath)?;
                    } else {
                        if let Some(parent) = outpath.parent() { std::fs::create_dir_all(parent)?; }
                        let mut output = std::fs::File::create(&outpath)?;
                        let written = crate::core::mods::pack_download::copy_cancellable(
                            &mut std::io::Read::take(&mut file, 1024 * 1024 * 1024),
                            &mut output, Some(&state.import_cancel),
                        )?;
                        if written >= 1024 * 1024 * 1024 {
                            drop(output);
                            let _ = std::fs::remove_file(&outpath);
                            return Err(crate::error::AppError::InvalidInput("Unsafe pack archive entry".into()));
                        }
                        extracted_size = extracted_size.saturating_add(written);
                        if extracted_size > 8 * 1024 * 1024 * 1024 {
                            drop(output);
                            let _ = std::fs::remove_file(&outpath);
                            return Err(crate::error::AppError::InvalidInput("Pack archive exceeds the size limit".into()));
                        }
                        extracted_count += 1;
                        override_paths.insert(rel.to_owned());
                    }
                }
            }
        }
            Ok((override_paths, extracted_count))
        },
    )?;
    record_override_jars_cancellable(&instance_dir, &override_paths, Some(state.import_cancel.clone())).await?;
    tracing::info!(extracted = extracted_count, "overrides extraction completed");

    let file_ids: Vec<u64> = manifest.files.iter().map(|f| f.file_id).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    let file_infos = unique_curseforge_file_names(
        &manifest.files,
        crate::core::mods::curseforge::get_files_batch(&state.http, &file_ids).await,
    );
    tracing::info!(resolved_files = file_infos.len(), total = file_ids.len(), "resolved CurseForge batch metadata");

    let total_files = manifest.files.len() as u32;

    if let Some(ref a) = app {
        let _ = a.emit("modpack-progress", serde_json::json!({
            "phase": "downloading",
            "current": 0,
            "total": total_files,
            "percent": 0,
            "status": format!("Preparando download concorrente de {} mods...", total_files)
        }));
    }

    use futures_util::StreamExt;
    let completed_count = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    let mods_ok = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    let mods_fail = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));

    let files_stream = futures_util::stream::iter(manifest.files.clone()).map(|cf_file| {
        let http = state.http.clone();
        let cancel = state.import_cancel.clone();
        let file_info = file_infos.get(&cf_file.file_id).cloned();
        let display_name: Option<String> = None;
        let mods_dir = mods_dir.clone();
        let storage_mods_dir = storage_mods_dir.clone();
        let profile_id = profile_id.clone();
        let app_for_stream = app.clone();
        let completed = completed_count.clone();
        let ok_counter = mods_ok.clone();
        let fail_counter = mods_fail.clone();

        let mc_ver = mc_version.clone();
        let ld = loader.clone();

        async move {
            if cancel.load(std::sync::atomic::Ordering::SeqCst) {
                return;
            }

            let ok = download_cf_mod_file(
                &http,
                &cf_file,
                file_info.as_ref(),
                display_name.as_deref(),
                &mods_dir,
                &storage_mods_dir,
                &profile_id,
                Some(&mc_ver),
                Some(&ld),
                Some(&cancel),
                false,
            ).await;

            if ok {
                ok_counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            } else {
                fail_counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            }

            let current = completed.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
            let percent = ((current as f64 / total_files as f64) * 100.0) as u32;

            if !cfg!(windows) && current % 16 == 0 {
                crate::commands::optimizer::optimizer_trim_memory();
            }

            if let Some(ref a) = app_for_stream {
                let _ = a.emit("modpack-progress", serde_json::json!({
                    "phase": "downloading",
                    "current": current,
                    "total": total_files,
                    "percent": percent,
                    "status": format!("Baixando mods ({}/{})...", current, total_files)
                }));
            }
        }
    });

    files_stream.buffer_unordered(crate::core::downloader::max_concurrent_downloads().min(32)).for_each(|_| async {}).await;
    if !cfg!(windows) { crate::commands::optimizer::optimizer_trim_memory(); }

    crate::core::mods::pack_download::cancelled(Some(&state.import_cancel))?;
    if mods_fail.load(std::sync::atomic::Ordering::SeqCst) > 0 {
        return Err(crate::error::AppError::InvalidState(format!("Importação incompleta: {} arquivos pendentes. Verifique a chave CurseForge e tente novamente.", mods_fail.load(std::sync::atomic::Ordering::SeqCst))));
    }

    let final_ok = mods_ok.load(std::sync::atomic::Ordering::SeqCst);
    let final_fail = mods_fail.load(std::sync::atomic::Ordering::SeqCst);

    if let Some(ref a) = app {
        let _ = a.emit("modpack-progress", serde_json::json!({
            "phase": "indexing",
            "current": total_files,
            "total": total_files,
            "percent": 96,
            "status": format!("{} arquivos baixados. Registrando a instância...", final_ok)
        }));
    }
    tracing::info!(mods_ok = final_ok, mods_fail = final_fail, total = total_files, "curseforge modpack mod download summary");

    let mod_count = count_enabled_mod_jars(&instance_dir);

    let now = chrono::Utc::now();
    let profile_row = ProfileRow {
        id: profile_id,
        name: profile_name,
        icon: icon.unwrap_or_else(|| "default".into()),
        mc_version: mc_version.clone(),
        loader,
        loader_version: Some(loader_version),
        java_path: None,
        jvm_args: None,
        resolution_w: None,
        resolution_h: None,
        fullscreen: false,
        game_dir: instance_dir.to_string_lossy().to_string(),
        created_at: now,
        updated_at: now,
        favorite: false,
        notes: None,
        last_played: None,
        launch_count: 0,
        mod_count: mod_count as i64,
        disk_usage: 0,
        ram_mb: Some(smart_pvp_ram(ram_mb, &mc_version, mod_count)),
        instance_group: None,
        auto_optimize: true,
        use_vulkan: false,
        use_gamemode: cfg!(target_os = "linux"),
        use_mangohud: false,
        force_dedicated_gpu: false,
        use_gamescope: false,
        gamescope_width: None,
        gamescope_height: None,
        gamescope_fsr: false,
        force_full_verification: false,
        pre_launch_hook: None,
        post_exit_hook: None,
    };

    let registration_started = std::time::Instant::now();
    if let Some(handle)=&app {let _=handle.emit("modpack-progress",serde_json::json!({"phase":"validation","percent":96,"current":0,"total":0,"status":"Conferindo arquivos da instância…"}));}
    commit_import(state, &profile_row, app.as_ref()).await?;
    if let Some(handle)=&app {let _=handle.emit("modpack-progress",serde_json::json!({"phase":"complete","percent":100,"current":1,"total":1,"status":"Instância instalada e conferida."}));}
    let _=crate::commands::experience::record_performance(&profile_row.id,serde_json::json!({"kind":"installation","seconds":import_started.elapsed().as_secs_f64(),"pid":0,"phases":[{"name":"files","seconds":registration_started.duration_since(import_started).as_secs_f64()},{"name":"registration_and_validation","seconds":registration_started.elapsed().as_secs_f64()}]})).await;
    Ok(profile_row)
    })
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedProfileResult {
    #[serde(flatten)]
    pub profile: ProfileRow,
    pub imported_new: bool,
}

pub fn instance_import_ftb_core<'a>(
    app: Option<tauri::AppHandle>,
    state: &'a AppState,
    project_id: String,
    version_id: String,
    profile_name: String,
    icon: Option<String>,
    ram_mb: Option<i64>,
) -> futures_util::future::BoxFuture<'a, AppResult<ProfileRow>> {
    Box::pin(async move {
    use tauri::Emitter;
    use crate::core::mods::{ftb, pack_download as pack};
    let import_started = std::time::Instant::now();
    let _import = state.import_lock.try_lock().map_err(|_| crate::error::AppError::InvalidState("Já existe uma importação em andamento.".into()))?;
    if !state.import_job.load(std::sync::atomic::Ordering::SeqCst) { state.import_cancel.store(false, std::sync::atomic::Ordering::SeqCst); }
    pack::cancelled(Some(&state.import_cancel))?;
    let meta = ftb::version(&state.http, &project_id, &version_id).await?;
    let files = ftb::pack_files(&state.http, &project_id, &version_id).await?;
    if files.is_empty() { return Err(crate::error::AppError::InvalidState("A versão do Feed The Beast não listou arquivos para instalar.".into())); }
    let mc_version = ftb::target_minecraft(&meta).ok_or_else(|| crate::error::AppError::InvalidInput("A versão do FTB não informou a versão do Minecraft.".into()))?;
    let (loader, loader_version) = ftb::target_loader(&meta).ok_or_else(|| crate::error::AppError::InvalidInput("A versão do FTB não informou o loader.".into()))?;
    if !matches!(loader.as_str(), "forge" | "neoforge" | "fabric" | "quilt") { return Err(crate::error::AppError::InvalidInput(format!("Loader {loader} não é compatível com o Luxmc."))); }
    let version_name = meta["name"].as_str().unwrap_or(&version_id).to_owned();
    let pack_name = ftb::pack_project(&state.http, &project_id).await.map(|pack| pack["name"].as_str().unwrap_or_default().to_owned()).unwrap_or_default();
    tracing::info!(project = %project_id, version = %version_id, files = files.len(), "instance_import_ftb started");

    let profile_id = uuid::Uuid::new_v4().to_string();
    let data_dir = crate::core::download_root::data_root();
    let instance_dir = data_dir.join("instances").join(&profile_id).join(".minecraft");
    tokio::fs::create_dir_all(&instance_dir).await?;
    tokio::fs::create_dir_all(instance_dir.join("mods")).await?;
    if let Some(app) = &app { let _ = app.emit("modpack-progress", serde_json::json!({"phase":"downloading","current":0,"total":files.len(),"percent":1,"status":format!("Baixando {} arquivos do Feed The Beast...", files.len())})); }

    let total = files.len() as u32;
    let completed = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    let failures = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    let root = instance_dir.clone();
    let http = state.http.clone();
    let cancel = state.import_cancel.clone();
    let app_stream = app.clone();
    let owned = std::sync::Arc::new(tokio::sync::Mutex::new(Vec::<(String, String)>::new()));
    let concurrency = crate::core::downloader::max_concurrent_downloads().clamp(4, 24);
    futures_util::stream::iter(files).map(|file| {
        let root = root.clone();
        let http = http.clone();
        let cancel = cancel.clone();
        let completed = completed.clone();
        let failures = failures.clone();
        let app = app_stream.clone();
        let owned = owned.clone();
        async move {
            if cancel.load(std::sync::atomic::Ordering::SeqCst) { return; }
            let destination = match pack::destination(&root, &file.path) { Ok(path) => path, Err(_) => { failures.fetch_add(1, std::sync::atomic::Ordering::SeqCst); return; } };
            let sha1 = Some(file.sha1.as_str()).filter(|value| !value.is_empty());
            let size = Some(file.size).filter(|value| *value > 0);
            if file.size == 0 || file.url.trim().is_empty() {
                if let Some(parent) = destination.parent() { let _ = tokio::fs::create_dir_all(parent).await; }
                if tokio::fs::write(&destination, []).await.is_err() {
                    failures.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    return;
                }
            } else if !pack::verify_existing(&destination, size, sha1, None, false).await {
                let temporary = destination.with_extension(format!("luxmc-{}.part", uuid::Uuid::new_v4()));
                if let Some(parent) = destination.parent() { let _ = tokio::fs::create_dir_all(parent).await; }
                let urls = pack::mirrors(&file.url).unwrap_or_else(|_| vec![file.url.clone()]);
                let mut attempt = 0u32;
                let mut failure: Option<String> = None;
                while attempt < 4 {
                    attempt += 1;
                    if cancel.load(std::sync::atomic::Ordering::SeqCst) { failure = Some("cancelado".into()); break; }
                    let url = &urls[(attempt as usize - 1) % urls.len()];
                    match crate::core::mods::resumable::download(&http, url, &temporary, Some(&cancel)).await {
                        Ok(()) if pack::verify_existing(&temporary, size, sha1, None, false).await => { failure = None; break; }
                        Ok(()) => failure = Some(format!("Arquivo corrompido: {}", file.name)),
                        Err(error) => failure = Some(error.to_string()),
                    }
                    if attempt < 4 { tokio::time::sleep(std::time::Duration::from_millis(400 * u64::from(attempt))).await; }
                }
                let downloaded = match failure {
                    None => tokio::fs::rename(&temporary, &destination).await.map_err(|error| error.to_string()),
                    Some(error) => {
                        let _ = tokio::fs::remove_file(&temporary).await;
                        tracing::warn!(file = %file.path, attempts = attempt, error = %error, "FTB file download failed");
                        failures.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        return;
                    }
                };
                if let Err(error) = downloaded {
                    let _ = tokio::fs::remove_file(&temporary).await;
                    tracing::warn!(file = %file.path, error = %error, "FTB file could not be moved into place");
                    failures.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    return;
                }
            }
            owned.lock().await.push((file.path.clone(), file.sha1.clone()));
            let current = completed.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
            if let Some(app) = &app {
                if current > 0 {
                    let _ = app.emit("modpack-progress", serde_json::json!({
                        "phase": "downloading", "current": current, "total": total,
                        "percent": ((current as f64 / total as f64) * 92.0) as u32,
                        "status": format!("Baixando mods ({current}/{total})...")
                    }));
                }
            }
        }
    }).buffer_unordered(concurrency).for_each(|_| async {}).await;
    pack::cancelled(Some(&state.import_cancel))?;
    let failed = failures.load(std::sync::atomic::Ordering::SeqCst);
    if failed > 0 { return Err(crate::error::AppError::InvalidState(format!("Importação incompleta: {failed} arquivos não foram baixados. Tente novamente."))); }
    let owned = owned.lock().await.clone();
    let owned_paths: Vec<String> = owned.iter().map(|(path, _)| path.clone()).collect();
    let owned_hashes: serde_json::Map<String, serde_json::Value> = owned.iter().filter(|(_, sha1)| !sha1.is_empty()).map(|(path, sha1)| (path.clone(), serde_json::Value::String(sha1.clone()))).collect();
    let index = serde_json::json!({
        "source": "ftb", "projectId": project_id, "sourceVersionId": version_id, "versionName": version_name,
        "packName": pack_name, "minecraft": mc_version, "loader": loader, "loaderVersion": loader_version,
        "files": owned_paths, "hashes": owned_hashes, "installedAt": chrono::Utc::now().to_rfc3339()
    });
    pack::atomic_write(&instance_dir.join(".luxmc/ftb-pack.json"), &serde_json::to_vec_pretty(&index)?).await?;
    let mod_count = owned_paths.iter().filter(|path| path.starts_with("mods/") && path.to_lowercase().ends_with(".jar")).count();
    if let Some(app) = &app { let _ = app.emit("modpack-progress", serde_json::json!({"phase":"indexing","current":total,"total":total,"percent":96,"status":"Registrando a instância..."})); }

    let now = chrono::Utc::now();
    let profile_row = ProfileRow {
        id: profile_id,
        name: profile_name,
        icon: icon.unwrap_or_else(|| "default".into()),
        mc_version: mc_version.clone(),
        loader: loader.clone(),
        loader_version: Some(loader_version),
        java_path: None,
        jvm_args: None,
        resolution_w: None,
        resolution_h: None,
        fullscreen: false,
        game_dir: instance_dir.to_string_lossy().to_string(),
        created_at: now,
        updated_at: now,
        favorite: false,
        notes: None,
        last_played: None,
        launch_count: 0,
        mod_count: mod_count as i64,
        disk_usage: 0,
        ram_mb: Some(smart_pvp_ram(ram_mb, &mc_version, mod_count)),
        instance_group: None,
        auto_optimize: true,
        use_vulkan: false,
        use_gamemode: cfg!(target_os = "linux"),
        use_mangohud: false,
        force_dedicated_gpu: false,
        use_gamescope: false,
        gamescope_width: None,
        gamescope_height: None,
        gamescope_fsr: false,
        force_full_verification: false,
        pre_launch_hook: None,
        post_exit_hook: None,
    };
    let registration_started = std::time::Instant::now();
    if let Some(handle) = &app { let _ = handle.emit("modpack-progress", serde_json::json!({"phase":"validation","percent":96,"current":0,"total":0,"status":"Conferindo arquivos da instância…"})); }
    commit_import(state, &profile_row, app.as_ref()).await?;
    if let Some(handle) = &app { let _ = handle.emit("modpack-progress", serde_json::json!({"phase":"complete","percent":100,"current":1,"total":1,"status":"Instância instalada e conferida."})); }
    let _ = crate::commands::experience::record_performance(&profile_row.id, serde_json::json!({"kind":"installation","seconds":import_started.elapsed().as_secs_f64(),"pid":0,"phases":[{"name":"files","seconds":registration_started.duration_since(import_started).as_secs_f64()},{"name":"registration_and_validation","seconds":registration_started.elapsed().as_secs_f64()}]})).await;
    Ok(profile_row)
    })
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn instance_import_ftb(
    app: tauri::AppHandle,
    projectId: String,
    versionId: String,
    profileName: String,
    icon: Option<String>,
    ramMb: Option<i64>,
    operationId: Option<String>,
) -> AppResult<ImportedProfileResult> {
    tokio::spawn(async move {
    let state = app.state::<AppState>();
    instance_check_import_job(&state, operationId.as_deref()).await?;
    let started = chrono::Utc::now();
    let profile = instance_import_ftb_core(Some(app.clone()), &state, projectId, versionId, profileName, icon, ramMb).await?;
    Ok(ImportedProfileResult { imported_new: profile.created_at >= started, profile })
    }).await.map_err(|error| crate::error::AppError::Internal(error.to_string()))?
}

fn count_mods_in_dir(instance_dir: &std::path::Path) -> usize {
    std::fs::read_dir(instance_dir.join("mods"))
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| {
                    entry.file_type().is_ok_and(|kind| kind.is_file())
                        && entry
                            .path()
                            .extension()
                            .and_then(|ext| ext.to_str())
                            .is_some_and(|ext| ext.eq_ignore_ascii_case("jar"))
                })
                .count()
        })
        .unwrap_or(0)
}

pub fn instance_import_atlauncher_core<'a>(
    app: Option<tauri::AppHandle>,
    state: &'a AppState,
    project_id: String,
    version_id: String,
    profile_name: String,
    icon: Option<String>,
    ram_mb: Option<i64>,
) -> futures_util::future::BoxFuture<'a, AppResult<ProfileRow>> {
    Box::pin(async move {
        use crate::core::mods::{atlauncher, pack_download as pack};
        use tauri::Emitter;

        let import_started = std::time::Instant::now();
        let _import = state.import_lock.try_lock().map_err(|_| {
            crate::error::AppError::InvalidState("Já existe uma importação em andamento.".into())
        })?;
        if !state.import_job.load(std::sync::atomic::Ordering::SeqCst) {
            state
                .import_cancel
                .store(false, std::sync::atomic::Ordering::SeqCst);
        }
        pack::cancelled(Some(&state.import_cancel))?;

        if let Some(app) = &app {
            let _ = app.emit(
                "modpack-progress",
                serde_json::json!({
                    "phase": "downloading",
                    "current": 0,
                    "total": 1,
                    "percent": 1,
                    "status": "Consultando modpack no ATLauncher..."
                }),
            );
        }

        let atl_pack = atlauncher::get_pack(&state.http, &project_id).await?;
        let pack_safe = atlauncher::safe_name(&atl_pack.name);
        let chosen_version = if version_id.trim().is_empty()
            || version_id.trim().eq_ignore_ascii_case("latest")
        {
            atlauncher::ordered_versions(&atl_pack)
                .first()
                .map(|v| v.version.clone())
                .ok_or_else(|| {
                    crate::error::AppError::NotFound(
                        "Nenhuma versão encontrada para este modpack ATLauncher.".into(),
                    )
                })?
        } else {
            version_id.trim().to_owned()
        };

        let manifest =
            atlauncher::fetch_version_manifest(&state.http, &pack_safe, &chosen_version).await?;
        let mc_version = if !manifest.minecraft.trim().is_empty() {
            manifest.minecraft.trim().to_owned()
        } else {
            atl_pack
                .versions
                .iter()
                .find(|v| v.version == chosen_version)
                .map(|v| v.minecraft.clone())
                .filter(|v| !v.trim().is_empty())
                .ok_or_else(|| {
                    crate::error::AppError::InvalidInput(
                        "A versão do ATLauncher não informou a versão do Minecraft.".into(),
                    )
                })?
        };
        let (loader, loader_version) = atlauncher::resolve_loader(&manifest);
        let files = atlauncher::collect_required_files(&manifest);
        tracing::info!(
            project = %project_id,
            safe_name = %pack_safe,
            version = %chosen_version,
            mc = %mc_version,
            loader = %loader,
            files = files.len(),
            "instance_import_atlauncher started"
        );

        let profile_id = uuid::Uuid::new_v4().to_string();
        let data_dir = crate::core::download_root::data_root();
        let instance_dir = data_dir.join("instances").join(&profile_id).join(".minecraft");
        tokio::fs::create_dir_all(&instance_dir).await?;
        tokio::fs::create_dir_all(instance_dir.join("mods")).await?;
        tokio::fs::create_dir_all(instance_dir.join(".luxmc")).await?;

        let total = files.len() as u32;
        if let Some(app) = &app {
            let _ = app.emit(
                "modpack-progress",
                serde_json::json!({
                    "phase": "downloading",
                    "current": 0,
                    "total": total,
                    "percent": 3,
                    "status": format!("Baixando {} arquivos do ATLauncher...", total)
                }),
            );
        }

        let completed = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let failures = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let owned = std::sync::Arc::new(tokio::sync::Mutex::new(Vec::<String>::new()));
        let root = instance_dir.clone();
        let http = state.http.clone();
        let cancel = state.import_cancel.clone();
        let app_stream = app.clone();
        let concurrency = crate::core::downloader::max_concurrent_downloads().clamp(4, 20);

        futures_util::stream::iter(files)
            .map(|file| {
                let root = root.clone();
                let http = http.clone();
                let cancel = cancel.clone();
                let completed = completed.clone();
                let failures = failures.clone();
                let app = app_stream.clone();
                let owned = owned.clone();
                async move {
                    if cancel.load(std::sync::atomic::Ordering::SeqCst) {
                        return;
                    }
                    let destination = match pack::destination(&root, &file.relative_path) {
                        Ok(path) => path,
                        Err(err) => {
                            tracing::warn!(path = %file.relative_path, error = %err, "Unsafe ATLauncher file path");
                            failures.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                            return;
                        }
                    };
                    let mut attempt = 0u32;
                    let mut last_err: Option<String> = None;
                    while attempt < 3 {
                        attempt += 1;
                        if cancel.load(std::sync::atomic::Ordering::SeqCst) {
                            return;
                        }
                        match atlauncher::download_file_to_path(
                            &http,
                            &file.url,
                            &destination,
                            file.md5.as_deref(),
                            Some(&cancel),
                        )
                        .await
                        {
                            Ok(()) => {
                                last_err = None;
                                break;
                            }
                            Err(err) => {
                                last_err = Some(err.to_string());
                                if attempt < 3 {
                                    tokio::time::sleep(std::time::Duration::from_millis(
                                        400 * u64::from(attempt),
                                    ))
                                    .await;
                                }
                            }
                        }
                    }
                    if let Some(err) = last_err {
                        tracing::warn!(
                            file = %file.relative_path,
                            url = %file.url,
                            error = %err,
                            "ATLauncher mod download failed"
                        );
                        failures.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        return;
                    }
                    owned.lock().await.push(file.relative_path.clone());
                    let current =
                        completed.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
                    if let Some(app) = &app {
                        let percent = if total == 0 {
                            82
                        } else {
                            3 + ((current as f64 / total as f64) * 79.0) as u32
                        };
                        let _ = app.emit(
                            "modpack-progress",
                            serde_json::json!({
                                "phase": "downloading",
                                "current": current,
                                "total": total,
                                "percent": percent,
                                "status": format!("Baixando mods ({current}/{total})...")
                            }),
                        );
                    }
                }
            })
            .buffer_unordered(concurrency)
            .for_each(|_| async {})
            .await;

        pack::cancelled(Some(&state.import_cancel))?;
        let failed = failures.load(std::sync::atomic::Ordering::SeqCst);
        if failed > 0 {
            let _ = tokio::fs::remove_dir_all(data_dir.join("instances").join(&profile_id)).await;
            return Err(crate::error::AppError::InvalidState(format!(
                "Importação ATLauncher incompleta: {failed} arquivos não foram baixados."
            )));
        }

        let mut owned_paths = owned.lock().await.clone();

        if manifest.no_configs != Some(true) {
            if let Some(app) = &app {
                let _ = app.emit(
                    "modpack-progress",
                    serde_json::json!({
                        "phase": "extracting",
                        "current": total,
                        "total": total,
                        "percent": 86,
                        "status": "Baixando e extraindo configurações do ATLauncher..."
                    }),
                );
            }
            let configs_url = atlauncher::configs_zip_url(&pack_safe, &chosen_version);
            let configs_zip = instance_dir.join(".luxmc").join("configs.zip");
            let resp = state
                .http
                .get(&configs_url)
                .timeout(std::time::Duration::from_secs(120))
                .send()
                .await;
            match resp {
                Ok(r) if r.status() == reqwest::StatusCode::NOT_FOUND => {
                    tracing::info!(pack = %pack_safe, version = %chosen_version, "ATLauncher pack has no Configs.zip (404); continuing");
                }
                Ok(r) if r.status().is_success() => {
                    drop(r);
                    atlauncher::download_file_to_path(
                        &state.http,
                        &configs_url,
                        &configs_zip,
                        None,
                        Some(&state.import_cancel),
                    )
                    .await?;
                    let zip_clone = configs_zip.clone();
                    let target_clone = instance_dir.clone();
                    let cancel_clone = state.import_cancel.clone();
                    let extracted = tokio::task::spawn_blocking(move || {
                        atlauncher::extract_zip_safely(&zip_clone, &target_clone, Some(&cancel_clone))
                    })
                    .await
                    .map_err(|e| crate::error::AppError::Internal(e.to_string()))??;
                    let _ = tokio::fs::remove_file(&configs_zip).await;
                    owned_paths.extend(extracted);
                }
                Ok(r) => {
                    tracing::warn!(status = %r.status(), url = %configs_url, "ATLauncher Configs.zip returned non-success; continuing");
                }
                Err(err) => {
                    tracing::warn!(error = %err, url = %configs_url, "ATLauncher Configs.zip request failed; continuing");
                }
            }
        }

        pack::cancelled(Some(&state.import_cancel))?;

        let index = serde_json::json!({
            "source": "atlauncher",
            "projectId": atl_pack.id.to_string(),
            "slug": pack_safe,
            "packName": atl_pack.name,
            "sourceVersionId": chosen_version,
            "versionName": chosen_version,
            "minecraft": mc_version,
            "loader": loader,
            "loaderVersion": loader_version,
            "files": owned_paths,
            "installedAt": chrono::Utc::now().to_rfc3339()
        });
        pack::atomic_write(
            &instance_dir.join(".luxmc/atlauncher-pack.json"),
            &serde_json::to_vec_pretty(&index)?,
        )
        .await?;

        let mod_count = count_mods_in_dir(&instance_dir);
        if let Some(app) = &app {
            let _ = app.emit(
                "modpack-progress",
                serde_json::json!({
                    "phase": "indexing",
                    "current": total,
                    "total": total,
                    "percent": 94,
                    "status": "Registrando a instância..."
                }),
            );
        }

        let resolved_name = if profile_name.trim().is_empty() {
            atl_pack.name.clone()
        } else {
            profile_name
        };
        let resolved_icon = icon
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| atlauncher::icon_url(&atl_pack.name));

        let now = chrono::Utc::now();
        let profile_row = ProfileRow {
            id: profile_id,
            name: resolved_name,
            icon: resolved_icon,
            mc_version: mc_version.clone(),
            loader: loader.clone(),
            loader_version,
            java_path: None,
            jvm_args: None,
            resolution_w: None,
            resolution_h: None,
            fullscreen: false,
            game_dir: instance_dir.to_string_lossy().to_string(),
            created_at: now,
            updated_at: now,
            favorite: false,
            notes: None,
            last_played: None,
            launch_count: 0,
            mod_count: mod_count as i64,
            disk_usage: 0,
            ram_mb: Some(smart_pvp_ram(ram_mb, &mc_version, mod_count)),
            instance_group: None,
            auto_optimize: true,
            use_vulkan: false,
            use_gamemode: cfg!(target_os = "linux"),
            use_mangohud: false,
            force_dedicated_gpu: false,
            use_gamescope: false,
            gamescope_width: None,
            gamescope_height: None,
            gamescope_fsr: false,
            force_full_verification: false,
            pre_launch_hook: None,
            post_exit_hook: None,
        };

        let registration_started = std::time::Instant::now();
        if let Some(handle) = &app {
            let _ = handle.emit(
                "modpack-progress",
                serde_json::json!({
                    "phase": "validation",
                    "percent": 96,
                    "current": 0,
                    "total": 0,
                    "status": "Conferindo arquivos da instância…"
                }),
            );
        }
        commit_import(state, &profile_row, app.as_ref()).await?;
        if let Some(handle) = &app {
            let _ = handle.emit(
                "modpack-progress",
                serde_json::json!({
                    "phase": "complete",
                    "percent": 100,
                    "current": 1,
                    "total": 1,
                    "status": "Instância instalada e conferida."
                }),
            );
        }
        let _ = crate::commands::experience::record_performance(
            &profile_row.id,
            serde_json::json!({
                "kind": "installation",
                "seconds": import_started.elapsed().as_secs_f64(),
                "pid": 0,
                "phases": [
                    {"name": "files", "seconds": registration_started.duration_since(import_started).as_secs_f64()},
                    {"name": "registration_and_validation", "seconds": registration_started.elapsed().as_secs_f64()}
                ]
            }),
        )
        .await;
        Ok(profile_row)
    })
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn instance_import_atlauncher(
    app: tauri::AppHandle,
    projectId: String,
    versionId: String,
    profileName: String,
    icon: Option<String>,
    ramMb: Option<i64>,
    operationId: Option<String>,
) -> AppResult<ImportedProfileResult> {
    tokio::spawn(async move {
        let state = app.state::<AppState>();
        instance_check_import_job(&state, operationId.as_deref()).await?;
        let started = chrono::Utc::now();
        let profile = instance_import_atlauncher_core(
            Some(app.clone()),
            &state,
            projectId,
            versionId,
            profileName,
            icon,
            ramMb,
        )
        .await?;
        Ok(ImportedProfileResult {
            imported_new: profile.created_at >= started,
            profile,
        })
    })
    .await
    .map_err(|error| crate::error::AppError::Internal(error.to_string()))?
}

pub fn instance_import_technic_core<'a>(
    app: Option<tauri::AppHandle>,
    state: &'a AppState,
    project_id: String,
    version_id: String,
    profile_name: String,
    icon: Option<String>,
    ram_mb: Option<i64>,
) -> futures_util::future::BoxFuture<'a, AppResult<ProfileRow>> {
    Box::pin(async move {
        use crate::core::mods::{atlauncher, pack_download as pack, technic};
        use tauri::Emitter;

        let import_started = std::time::Instant::now();
        let _import = state.import_lock.try_lock().map_err(|_| {
            crate::error::AppError::InvalidState("Já existe uma importação em andamento.".into())
        })?;
        if !state.import_job.load(std::sync::atomic::Ordering::SeqCst) {
            state
                .import_cancel
                .store(false, std::sync::atomic::Ordering::SeqCst);
        }
        pack::cancelled(Some(&state.import_cancel))?;

        if let Some(app) = &app {
            let _ = app.emit(
                "modpack-progress",
                serde_json::json!({
                    "phase": "downloading",
                    "current": 0,
                    "total": 1,
                    "percent": 1,
                    "status": "Consultando modpack no Technic Platform..."
                }),
            );
        }

        let detail = technic::fetch_pack_detail(&state.http, &project_id).await?;
        let slug = detail.name.clone();
        let display_name = detail
            .display_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&slug)
            .to_owned();

        let profile_id = uuid::Uuid::new_v4().to_string();
        let data_dir = crate::core::download_root::data_root();
        let instance_dir = data_dir.join("instances").join(&profile_id).join(".minecraft");
        tokio::fs::create_dir_all(&instance_dir).await?;
        tokio::fs::create_dir_all(instance_dir.join("mods")).await?;
        tokio::fs::create_dir_all(instance_dir.join(".luxmc")).await?;

        let mut owned_paths: Vec<String> = Vec::new();
        let chosen_version: String;
        let mc_version: String;
        let loader: String;
        let loader_version: Option<String>;

        if let Some(solder_url) = detail
            .solder
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            // Case A: Technic Solder pack
            chosen_version = if !version_id.trim().is_empty()
                && !version_id.trim().eq_ignore_ascii_case("latest")
            {
                version_id.trim().to_owned()
            } else if let Ok(solder_pack) =
                technic::fetch_solder_pack(&state.http, solder_url, &slug).await
            {
                solder_pack
                    .recommended
                    .filter(|s| !s.trim().is_empty())
                    .or_else(|| solder_pack.latest.filter(|s| !s.trim().is_empty()))
                    .or_else(|| solder_pack.builds.last().cloned())
                    .or_else(|| detail.version.clone())
                    .unwrap_or_else(|| "latest".into())
            } else {
                detail
                    .version
                    .clone()
                    .unwrap_or_else(|| "latest".into())
            };

            let build =
                technic::fetch_solder_build(&state.http, solder_url, &slug, &chosen_version)
                    .await?;
            let mods: Vec<_> = build
                .mods
                .into_iter()
                .filter(|m| m.url.as_deref().is_some_and(|u| !u.trim().is_empty()))
                .collect();
            if mods.is_empty() {
                let _ = tokio::fs::remove_dir_all(data_dir.join("instances").join(&profile_id)).await;
                return Err(crate::error::AppError::InvalidState(
                    "Esta versão Solder do Technic não listou pacotes para baixar.".into(),
                ));
            }

            tracing::info!(
                slug = %slug,
                version = %chosen_version,
                mods = mods.len(),
                "instance_import_technic (Solder) started"
            );

            let total = mods.len() as u32;
            let zip_stage_dir = instance_dir.join(".luxmc").join("technic-zips");
            tokio::fs::create_dir_all(&zip_stage_dir).await?;

            if let Some(app) = &app {
                let _ = app.emit(
                    "modpack-progress",
                    serde_json::json!({
                        "phase": "downloading",
                        "current": 0,
                        "total": total,
                        "percent": 3,
                        "status": format!("Baixando {} pacotes Solder do Technic...", total)
                    }),
                );
            }

            let completed = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
            let failures = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
            let downloaded_zips =
                std::sync::Arc::new(tokio::sync::Mutex::new(Vec::<(usize, std::path::PathBuf)>::new()));
            let http = state.http.clone();
            let cancel = state.import_cancel.clone();
            let app_stream = app.clone();
            let stage_clone = zip_stage_dir.clone();
            let concurrency = crate::core::downloader::max_concurrent_downloads().clamp(4, 20);

            futures_util::stream::iter(mods.into_iter().enumerate())
                .map(|(idx, entry)| {
                    let http = http.clone();
                    let cancel = cancel.clone();
                    let completed = completed.clone();
                    let failures = failures.clone();
                    let app = app_stream.clone();
                    let downloaded_zips = downloaded_zips.clone();
                    let stage = stage_clone.clone();
                    async move {
                        if cancel.load(std::sync::atomic::Ordering::SeqCst) {
                            return;
                        }
                        let url = entry.url.unwrap_or_default();
                        let target_zip = stage.join(format!("{idx:05}.zip"));
                        let mut attempt = 0u32;
                        let mut last_err: Option<String> = None;
                        while attempt < 3 {
                            attempt += 1;
                            if cancel.load(std::sync::atomic::Ordering::SeqCst) {
                                return;
                            }
                            match atlauncher::download_file_to_path(
                                &http,
                                &url,
                                &target_zip,
                                entry.md5.as_deref().filter(|m| !m.trim().is_empty()),
                                Some(&cancel),
                            )
                            .await
                            {
                                Ok(()) => {
                                    last_err = None;
                                    break;
                                }
                                Err(err) => {
                                    last_err = Some(err.to_string());
                                    if attempt < 3 {
                                        tokio::time::sleep(std::time::Duration::from_millis(
                                            400 * u64::from(attempt),
                                        ))
                                        .await;
                                    }
                                }
                            }
                        }
                        if let Some(err) = last_err {
                            tracing::warn!(
                                mod_name = %entry.name,
                                url = %url,
                                error = %err,
                                "Technic Solder mod download failed"
                            );
                            failures.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                            return;
                        }
                        downloaded_zips.lock().await.push((idx, target_zip));
                        let current =
                            completed.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
                        if let Some(app) = &app {
                            let percent = 3 + ((current as f64 / total as f64) * 70.0) as u32;
                            let _ = app.emit(
                                "modpack-progress",
                                serde_json::json!({
                                    "phase": "downloading",
                                    "current": current,
                                    "total": total,
                                    "percent": percent,
                                    "status": format!("Baixando pacotes Solder ({current}/{total})...")
                                }),
                            );
                        }
                    }
                })
                .buffer_unordered(concurrency)
                .for_each(|_| async {})
                .await;

            pack::cancelled(Some(&state.import_cancel))?;
            let failed = failures.load(std::sync::atomic::Ordering::SeqCst);
            if failed > 0 {
                let _ = tokio::fs::remove_dir_all(data_dir.join("instances").join(&profile_id)).await;
                return Err(crate::error::AppError::InvalidState(format!(
                    "Importação Technic incompleta: {failed} pacotes não foram baixados."
                )));
            }

            let mut zips = downloaded_zips.lock().await.clone();
            zips.sort_by_key(|(idx, _)| *idx);
            let extract_total = zips.len();
            for (pos, (_, zip_path)) in zips.into_iter().enumerate() {
                pack::cancelled(Some(&state.import_cancel))?;
                let target_clone = instance_dir.clone();
                let cancel_clone = state.import_cancel.clone();
                let zip_clone = zip_path.clone();
                let extracted = tokio::task::spawn_blocking(move || {
                    technic::extract_pack_zip_safely(&zip_clone, &target_clone, Some(&cancel_clone))
                })
                .await
                .map_err(|e| crate::error::AppError::Internal(e.to_string()))??;
                let _ = tokio::fs::remove_file(&zip_path).await;
                owned_paths.extend(extracted);
                if let Some(app) = &app {
                    let done = pos + 1;
                    let percent = 74 + ((done as f64 / extract_total.max(1) as f64) * 18.0) as u32;
                    let _ = app.emit(
                        "modpack-progress",
                        serde_json::json!({
                            "phase": "extracting",
                            "current": done,
                            "total": extract_total,
                            "percent": percent,
                            "status": format!("Extraindo pacotes ({done}/{extract_total})...")
                        }),
                    );
                }
            }
            let _ = tokio::fs::remove_dir_all(&zip_stage_dir).await;

            let mc_hint = build
                .minecraft
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .or_else(|| detail.minecraft.as_deref().filter(|s| !s.trim().is_empty()));
            let (detected_mc, detected_loader, detected_loader_ver) =
                technic::detect_loader_from_game_dir(&instance_dir, mc_hint);

            mc_version = detected_mc;
            if let Some(forge_ver) = build
                .forge
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                let cleaned = forge_ver
                    .strip_prefix(&format!("{mc_version}-"))
                    .unwrap_or(forge_ver)
                    .to_owned();
                loader = "forge".into();
                loader_version = Some(cleaned);
            } else {
                loader = detected_loader;
                loader_version = detected_loader_ver;
            }
        } else if let Some(zip_url) = detail
            .url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            // Case B: Direct Zip pack
            chosen_version = if !version_id.trim().is_empty()
                && !version_id.trim().eq_ignore_ascii_case("latest")
            {
                version_id.trim().to_owned()
            } else {
                detail
                    .version
                    .clone()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| "latest".into())
            };

            tracing::info!(
                slug = %slug,
                version = %chosen_version,
                url = %zip_url,
                "instance_import_technic (Direct Zip) started"
            );

            if let Some(app) = &app {
                let _ = app.emit(
                    "modpack-progress",
                    serde_json::json!({
                        "phase": "downloading",
                        "current": 0,
                        "total": 1,
                        "percent": 15,
                        "status": format!("Baixando arquivo do modpack {}...", display_name)
                    }),
                );
            }

            let temp_zip = instance_dir.join(".luxmc").join("technic-pack.zip");
            let mut attempt = 0u32;
            let mut last_err: Option<crate::error::AppError> = None;
            while attempt < 3 {
                attempt += 1;
                pack::cancelled(Some(&state.import_cancel))?;
                match atlauncher::download_file_to_path(
                    &state.http,
                    zip_url,
                    &temp_zip,
                    None,
                    Some(&state.import_cancel),
                )
                .await
                {
                    Ok(()) => {
                        last_err = None;
                        break;
                    }
                    Err(err) => {
                        last_err = Some(err);
                        if attempt < 3 {
                            tokio::time::sleep(std::time::Duration::from_millis(
                                500 * u64::from(attempt),
                            ))
                            .await;
                        }
                    }
                }
            }
            if let Some(err) = last_err {
                let _ = tokio::fs::remove_dir_all(data_dir.join("instances").join(&profile_id)).await;
                return Err(err);
            }

            if let Some(app) = &app {
                let _ = app.emit(
                    "modpack-progress",
                    serde_json::json!({
                        "phase": "extracting",
                        "current": 1,
                        "total": 1,
                        "percent": 70,
                        "status": "Extraindo arquivos do modpack Technic..."
                    }),
                );
            }

            let zip_clone = temp_zip.clone();
            let target_clone = instance_dir.clone();
            let cancel_clone = state.import_cancel.clone();
            let extracted = tokio::task::spawn_blocking(move || {
                technic::extract_pack_zip_safely(&zip_clone, &target_clone, Some(&cancel_clone))
            })
            .await
            .map_err(|e| crate::error::AppError::Internal(e.to_string()))??;
            let _ = tokio::fs::remove_file(&temp_zip).await;
            owned_paths.extend(extracted);

            let (detected_mc, detected_loader, detected_loader_ver) =
                technic::detect_loader_from_game_dir(
                    &instance_dir,
                    detail.minecraft.as_deref(),
                );
            mc_version = detected_mc;
            loader = detected_loader;
            loader_version = detected_loader_ver;
        } else {
            let _ = tokio::fs::remove_dir_all(data_dir.join("instances").join(&profile_id)).await;
            return Err(crate::error::AppError::InvalidState(
                "Este modpack do Technic não disponibiliza download direto nem servidor Solder."
                    .into(),
            ));
        }

        pack::cancelled(Some(&state.import_cancel))?;

        let index = serde_json::json!({
            "source": "technic",
            "projectId": slug,
            "slug": slug,
            "packName": display_name,
            "sourceVersionId": chosen_version,
            "versionName": chosen_version,
            "minecraft": mc_version,
            "loader": loader,
            "loaderVersion": loader_version,
            "solder": detail.solder,
            "files": owned_paths,
            "installedAt": chrono::Utc::now().to_rfc3339()
        });
        pack::atomic_write(
            &instance_dir.join(".luxmc/technic-pack.json"),
            &serde_json::to_vec_pretty(&index)?,
        )
        .await?;

        let mod_count = count_mods_in_dir(&instance_dir);
        if let Some(app) = &app {
            let _ = app.emit(
                "modpack-progress",
                serde_json::json!({
                    "phase": "indexing",
                    "current": 1,
                    "total": 1,
                    "percent": 94,
                    "status": "Registrando a instância..."
                }),
            );
        }

        let resolved_name = if profile_name.trim().is_empty() {
            display_name
        } else {
            profile_name
        };
        let resolved_icon = icon
            .filter(|s| !s.trim().is_empty())
            .or_else(|| {
                detail
                    .icon
                    .as_ref()
                    .and_then(|m| m.url.clone())
                    .filter(|u| !u.trim().is_empty())
            })
            .unwrap_or_else(|| "default".into());

        let now = chrono::Utc::now();
        let profile_row = ProfileRow {
            id: profile_id,
            name: resolved_name,
            icon: resolved_icon,
            mc_version: mc_version.clone(),
            loader: loader.clone(),
            loader_version,
            java_path: None,
            jvm_args: None,
            resolution_w: None,
            resolution_h: None,
            fullscreen: false,
            game_dir: instance_dir.to_string_lossy().to_string(),
            created_at: now,
            updated_at: now,
            favorite: false,
            notes: None,
            last_played: None,
            launch_count: 0,
            mod_count: mod_count as i64,
            disk_usage: 0,
            ram_mb: Some(smart_pvp_ram(ram_mb, &mc_version, mod_count)),
            instance_group: None,
            auto_optimize: true,
            use_vulkan: false,
            use_gamemode: cfg!(target_os = "linux"),
            use_mangohud: false,
            force_dedicated_gpu: false,
            use_gamescope: false,
            gamescope_width: None,
            gamescope_height: None,
            gamescope_fsr: false,
            force_full_verification: false,
            pre_launch_hook: None,
            post_exit_hook: None,
        };

        let registration_started = std::time::Instant::now();
        if let Some(handle) = &app {
            let _ = handle.emit(
                "modpack-progress",
                serde_json::json!({
                    "phase": "validation",
                    "percent": 96,
                    "current": 0,
                    "total": 0,
                    "status": "Conferindo arquivos da instância…"
                }),
            );
        }
        commit_import(state, &profile_row, app.as_ref()).await?;
        if let Some(handle) = &app {
            let _ = handle.emit(
                "modpack-progress",
                serde_json::json!({
                    "phase": "complete",
                    "percent": 100,
                    "current": 1,
                    "total": 1,
                    "status": "Instância instalada e conferida."
                }),
            );
        }
        let _ = crate::commands::experience::record_performance(
            &profile_row.id,
            serde_json::json!({
                "kind": "installation",
                "seconds": import_started.elapsed().as_secs_f64(),
                "pid": 0,
                "phases": [
                    {"name": "files", "seconds": registration_started.duration_since(import_started).as_secs_f64()},
                    {"name": "registration_and_validation", "seconds": registration_started.elapsed().as_secs_f64()}
                ]
            }),
        )
        .await;
        Ok(profile_row)
    })
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn instance_import_technic(
    app: tauri::AppHandle,
    projectId: String,
    versionId: String,
    profileName: String,
    icon: Option<String>,
    ramMb: Option<i64>,
    operationId: Option<String>,
) -> AppResult<ImportedProfileResult> {
    tokio::spawn(async move {
        let state = app.state::<AppState>();
        instance_check_import_job(&state, operationId.as_deref()).await?;
        let started = chrono::Utc::now();
        let profile = instance_import_technic_core(
            Some(app.clone()),
            &state,
            projectId,
            versionId,
            profileName,
            icon,
            ramMb,
        )
        .await?;
        Ok(ImportedProfileResult {
            imported_new: profile.created_at >= started,
            profile,
        })
    })
    .await
    .map_err(|error| crate::error::AppError::Internal(error.to_string()))?
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn instance_import_modpack(
    app: tauri::AppHandle,
    file_path: String,
    profile_name: String,
    mc_version: String,
    loader: String,
    icon: Option<String>,
    ram_mb: Option<i64>,
    operation_id: Option<String>,
) -> AppResult<ImportedProfileResult> {
    tokio::spawn(async move {
    let state = app.state::<AppState>();
    instance_check_import_job(&state, operation_id.as_deref()).await?;
    let started = chrono::Utc::now();
    let profile = instance_import_modpack_core(Some(app.clone()), &state, file_path, profile_name, mc_version, loader, icon, ram_mb).await?;
    Ok(ImportedProfileResult { imported_new: profile.created_at >= started, profile })
    }).await.map_err(|error| crate::error::AppError::Internal(error.to_string()))?
}

#[allow(non_snake_case)]
pub fn instance_repair_modpack_core<'a>(
    app: Option<tauri::AppHandle>,
    state: &'a AppState,
    profileId: String,
) -> futures_util::future::BoxFuture<'a, AppResult<u32>> {
    Box::pin(async move {
    crate::commands::instance_lab::ensure_isolation_idle(&profileId)?;
    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&profileId)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| crate::error::AppError::NotFound(format!("profile {profileId} not found")))?;

    let root = std::path::Path::new(&row.game_dir);
    let mods_dir = root.join("mods");
    tokio::fs::create_dir_all(&mods_dir).await?;
    let before = {
        let scan_dir = mods_dir.clone();
        tokio::task::spawn_blocking(move || -> std::io::Result<std::collections::HashMap<_, _>> {
            let map: std::collections::HashMap<_, _> = std::fs::read_dir(scan_dir)?
                .flatten()
                .filter_map(|entry| entry.metadata().ok().map(|meta| (entry.file_name(), (meta.len(), meta.modified().ok()))))
                .collect();
            Ok(map)
        })
        .await
        .map_err(|error| crate::error::AppError::Internal(error.to_string()))??
    };
    let _ = tokio::fs::remove_file(root.join(".luxmc/.healed")).await;
    heal_modpack(state, &row).await?;
    let duplicates = repair_instance_duplicates(&row).await?;
    let repaired = {
        let scan_dir = mods_dir.clone();
        tokio::task::spawn_blocking(move || -> std::io::Result<u32> {
            Ok(std::fs::read_dir(scan_dir)?
                .flatten()
                .filter(|entry| {
                    entry.metadata().ok().is_some_and(|meta| before.get(&entry.file_name()) != Some(&(meta.len(), meta.modified().ok())))
                })
                .count() as u32)
        })
        .await
        .map_err(|error| crate::error::AppError::Internal(error.to_string()))??
    };
    let check_root = root.to_path_buf();
    let audit = tokio::task::spawn_blocking(move || crate::core::mods::validation::audit(&check_root, false))
        .await.map_err(|error| crate::error::AppError::Internal(error.to_string()))??;
    if !audit.errors.is_empty() {
        return Err(crate::error::AppError::InvalidInput(audit.errors.join("\n")));
    }
    index_pack_mods(&row).await?;
    let repaired = repaired + duplicates as u32;
    if let Some(app) = app {
        let _ = app.emit("modpack-progress", serde_json::json!({ "phase": "complete", "percent": 100, "current": repaired, "total": repaired, "status": format!("{repaired} arquivos recuperados") }));
    }
    Ok(repaired)
    })
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn instance_repair_modpack(
    app: tauri::AppHandle,
    profileId: String,
) -> AppResult<u32> {
    tokio::spawn(async move {
        let state = app.state::<AppState>();
        instance_repair_modpack_core(Some(app.clone()), state.inner(), profileId).await
    }).await.map_err(|error| crate::error::AppError::Internal(error.to_string()))?
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn instance_health_check(
    profileId: String,
) -> AppResult<HealthCheckResult> {
    instance_health_check_inner(profileId, true).await
}

pub(crate) async fn instance_health_check_light(
    profile_id: String,
) -> AppResult<HealthCheckResult> {
    instance_health_check_inner(profile_id, false).await
}

async fn instance_health_check_inner(
    profile_id: String,
    include_offline: bool,
) -> AppResult<HealthCheckResult> {
    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&profile_id)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| {
            crate::error::AppError::NotFound(format!("profile {profile_id} not found"))
        })?;

    let data_dir = crate::core::download_root::data_root();

    let client_jar = data_dir
        .join("versions")
        .join(&row.mc_version)
        .join(format!("{}.jar", row.mc_version));
    let client_jar_ok = tokio::fs::metadata(&client_jar).await.is_ok_and(|metadata| metadata.is_file() && metadata.len() > 0);

    let version_path = data_dir.join("versions").join(&row.mc_version).join(format!("{}.json", row.mc_version));
    let version_bytes = tokio::fs::read(&version_path).await.ok();
    let detail = version_bytes
        .as_deref()
        .and_then(|bytes| serde_json::from_slice::<crate::core::minecraft::VersionDetail>(bytes).ok())
        .filter(|detail| detail.id == row.mc_version);
    let manager = crate::core::downloader::DownloadManager::new(
        crate::state::shared_http().clone(),
        data_dir.to_path_buf(),
    );
    let natives_ok = if let Some(detail) = detail.as_ref() {
        manager.natives_ready(detail).await?
    } else {
        false
    };

    let mut mods_error: Option<String> = None;
    let mods_dir = std::path::Path::new(&row.game_dir).join("mods");
    let mods_ok = match crate::db::schema::mods::reconcile_profile(&db, &profile_id, &mods_dir).await
    {
        Ok(_) => true,
        Err(error) => {
            mods_error = Some(format!("Falha ao sincronizar a lista de mods: {error}"));
            false
        }
    };

    let mut issues = Vec::new();
    if !client_jar_ok {
        issues.push(format!("O arquivo principal do Minecraft {} não foi encontrado.", row.mc_version));
    }
    if !natives_ok {
        issues.push(format!("As bibliotecas nativas do Minecraft {} não foram baixadas ou estão incompletas.", row.mc_version));
    }
    if let Some(error) = mods_error {
        issues.push(error);
    }

    let offline = if include_offline {
        let offline_profile = row.clone();
        let offline_detail = detail.clone();
        let offline_data_dir = data_dir.clone();
        tokio::task::spawn_blocking(move || {
            offline_cache_status(&offline_profile, offline_detail.as_ref(), &offline_data_dir)
        })
        .await
        .map_err(|error| AppError::Internal(error.to_string()))?
    } else {
        OfflineCacheStatus::default()
    };
    Ok(HealthCheckResult {
        client_jar: client_jar_ok,
        natives: natives_ok,
        mods_ok,
        issues,
        offline,
    })
}

fn offline_cache_status(
    profile: &ProfileRow,
    detail: Option<&crate::core::minecraft::VersionDetail>,
    data_dir: &std::path::Path,
) -> OfflineCacheStatus {
    let version_id = profile.mc_version.trim();
    let version_dir = data_dir.join("versions").join(version_id);
    let metadata_path = version_dir.join(format!("{version_id}.json"));
    let version_metadata = detail.is_some() && metadata_path.is_file();
    let client_path = version_dir.join(format!("{version_id}.jar"));
    let client_jar = detail.is_some_and(|detail| {
        let Some(download) = detail.downloads.as_ref().map(|downloads| &downloads.client) else {
            return client_path.is_file();
        };
        std::fs::metadata(&client_path)
            .is_ok_and(|metadata| metadata.is_file() && metadata.len() == download.size && download.size > 0)
    });

    let (libraries_cached, libraries_total) = detail
        .map(|detail| minecraft_library_cache_counts(detail, data_dir))
        .unwrap_or_default();
    let (asset_index, assets_cached, assets_total) = detail
        .map(|detail| asset_cache_counts(detail, data_dir))
        .unwrap_or_default();

    let major = detail.map(|detail| {
        let mut major = detail.java_major_version();
        let clean = profile.clean_mc_version();
        major = major.max(crate::core::minecraft::detect_java_major_from_version_id(&clean));
        if (clean.starts_with("1.21") || clean.starts_with("1.20.5") || clean.starts_with("1.20.6")) && major < 21 {
            major = 21;
        }
        major
    });
    let java = major.is_some_and(|major| {
        crate::core::java::JavaRuntimeManager::new(
            crate::state::shared_http().clone(),
            data_dir.to_path_buf(),
        )
        .locate_existing(major)
        .is_some()
    });

    let (loader_profile, loader_libraries_cached, loader_libraries_total) =
        loader_cache_counts(profile, data_dir);
    let libraries_ready = libraries_cached == libraries_total;
    let assets_ready = asset_index && assets_total == assets_cached;
    let loader_ready = loader_profile
        && loader_libraries_cached == loader_libraries_total;
    let ready = version_metadata
        && client_jar
        && libraries_ready
        && assets_ready
        && java
        && loader_ready;

    OfflineCacheStatus {
        ready,
        version_metadata,
        client_jar,
        libraries_cached,
        libraries_total,
        asset_index,
        assets_cached,
        assets_total,
        java,
        loader_profile,
        loader_libraries_cached,
        loader_libraries_total,
    }
}

fn minecraft_library_cache_counts(
    detail: &crate::core::minecraft::VersionDetail,
    data_dir: &std::path::Path,
) -> (usize, usize) {
    let libraries_dir = data_dir.join("libraries");
    let os = crate::core::launcher::platform_mojang_name(crate::core::launcher::current_platform());
    let mut paths = std::collections::HashSet::new();
    for library in &detail.libraries {
        if !crate::core::launcher::is_library_allowed(library) {
            continue;
        }
        if let Some(downloads) = library.downloads.as_ref() {
            if downloads.artifact.is_some() {
                paths.insert(crate::core::launcher::lib_path_from_name(&libraries_dir, &library.name));
            }
            if let Some(classifiers) = downloads.classifiers.as_ref() {
                for classifier in classifiers.keys().filter(|classifier| {
                    (classifier.starts_with(&format!("natives-{os}"))
                        || os == "osx" && classifier.starts_with("natives-macos"))
                        && crate::core::launcher::is_native_classifier_allowed(classifier)
                }) {
                    paths.insert(crate::core::launcher::lib_path_from_name(
                        &libraries_dir,
                        &format!("{}:{classifier}", library.name),
                    ));
                }
            }
        } else if let Some(classifier) = library
            .natives
            .as_ref()
            .and_then(|natives| natives.get(os))
        {
            let classifier = classifier.replace(
                "${arch}",
                if cfg!(target_arch = "x86") { "32" } else { "64" },
            );
            paths.insert(crate::core::launcher::lib_path_from_name(
                &libraries_dir,
                &format!("{}:{classifier}", library.name),
            ));
        } else if library.downloads.is_none() {
            paths.insert(crate::core::launcher::lib_path_from_name(&libraries_dir, &library.name));
        }
    }
    let total = paths.len();
    let cached = paths
        .iter()
        .filter(|path| std::fs::metadata(path).is_ok_and(|metadata| metadata.is_file() && metadata.len() > 0))
        .count();
    (cached, total)
}

fn asset_cache_counts(
    detail: &crate::core::minecraft::VersionDetail,
    data_dir: &std::path::Path,
) -> (bool, usize, usize) {
    let Some(index) = detail.asset_index.as_ref() else {
        return (true, 0, 0);
    };
    let index_path = data_dir.join("assets").join("indexes").join(format!("{}.json", index.id));
    let Ok(bytes) = std::fs::read(index_path) else {
        return (false, 0, 0);
    };
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return (false, 0, 0);
    };
    let Some(objects) = value.get("objects").and_then(serde_json::Value::as_object) else {
        return (false, 0, 0);
    };
    let total = objects.len();
    let cached = objects
        .values()
        .filter_map(|object| {
            Some((
                object.get("hash")?.as_str()?,
                object.get("size").and_then(serde_json::Value::as_u64),
            ))
        })
        .filter(|(hash, _)| hash.len() >= 2 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .filter(|(hash, size)| {
            let path = data_dir.join("assets").join("objects").join(&hash[..2]).join(hash);
            std::fs::metadata(path).is_ok_and(|metadata| {
                metadata.is_file() && size.map_or(true, |size| metadata.len() == size)
            })
        })
        .count();
    (true, cached, total)
}

fn loader_cache_counts(profile: &ProfileRow, data_dir: &std::path::Path) -> (bool, usize, usize) {
    let loader = profile.loader.to_ascii_lowercase();
    if loader == "vanilla" {
        return (true, 0, 0);
    }
    let Some(version) = profile.loader_version.as_deref().map(str::trim).filter(|version| !version.is_empty()) else {
        return (false, 0, 0);
    };
    let clean_mc = profile.clean_mc_version();
    let libraries_dir = data_dir.join("libraries");

    if matches!(loader.as_str(), "fabric" | "legacyfabric" | "babric" | "quilt") {
        let (base, cache_dir) = match loader.as_str() {
            "fabric" => ("https://meta.fabricmc.net/v2", ".luxmc-fabric"),
            "legacyfabric" => ("https://meta.legacyfabric.net/v2", ".luxmc-fabric"),
            "babric" => ("https://meta.babric.glass-launcher.net/v2", ".luxmc-fabric"),
            "quilt" => ("https://meta.quiltmc.org/v3", ".luxmc-quilt"),
            _ => unreachable!(),
        };
        let profile_url = format!("{base}/versions/loader/{clean_mc}/{version}/profile/json");
        let key = format!("{:016x}.json", xxhash_rust::xxh3::xxh3_64(profile_url.as_bytes()));
        let path = libraries_dir.join(cache_dir).join(key);
        let Ok(bytes) = std::fs::read(path) else {
            return (false, 0, 0);
        };
        return count_loader_libraries(&bytes, &libraries_dir);
    }

    if !matches!(loader.as_str(), "forge" | "neoforge") {
        return (false, 0, 0);
    }
    let normalized_version = version
        .strip_prefix("forge-")
        .or_else(|| version.strip_prefix("neoforge-"))
        .unwrap_or(version);
    let versions_dir = data_dir.join("versions");
    let Ok(entries) = std::fs::read_dir(&versions_dir) else {
        return (false, 0, 0);
    };
    let expected_marker = if loader == "neoforge" { "neoforge" } else { "forge" };
    let selected = entries.flatten().find_map(|entry| {
        let id = entry.file_name().to_string_lossy().to_string();
        if !id.to_ascii_lowercase().starts_with(&clean_mc.to_ascii_lowercase())
            || !id.to_ascii_lowercase().contains(expected_marker)
            || !id.contains(normalized_version)
        {
            return None;
        }
        let json_path = entry.path().join(format!("{id}.json"));
        std::fs::read(json_path).ok()
    });
    let Some(bytes) = selected else {
        return (false, 0, 0);
    };
    let (profile_cached, cached, total) = count_loader_libraries(&bytes, &libraries_dir);
    if !profile_cached {
        return (false, 0, 0);
    }

    let installer_version = if loader == "forge" {
        if normalized_version.starts_with(&clean_mc) {
            normalized_version.to_owned()
        } else {
            format!("{clean_mc}-{normalized_version}")
        }
    } else if clean_mc == "1.20.1" {
        if normalized_version.starts_with("1.20.1-") {
            normalized_version.to_owned()
        } else {
            format!("1.20.1-{normalized_version}")
        }
    } else {
        normalized_version.to_owned()
    };
    let (group, artifact) = if loader == "neoforge" && clean_mc == "1.20.1" {
        ("net/neoforged/forge", "forge")
    } else if loader == "neoforge" {
        ("net/neoforged/neoforge", "neoforge")
    } else {
        ("net/minecraftforge/forge", "forge")
    };
    let installer = libraries_dir
        .join(group)
        .join(&installer_version)
        .join(format!("{artifact}-{installer_version}-installer.jar"));
    (installer.is_file(), cached, total)
}

fn count_loader_libraries(bytes: &[u8], libraries_dir: &std::path::Path) -> (bool, usize, usize) {
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(bytes) else {
        return (false, 0, 0);
    };
    if value.get("mainClass").and_then(serde_json::Value::as_str).is_none() {
        return (false, 0, 0);
    }
    let Some(libraries) = value.get("libraries").and_then(serde_json::Value::as_array) else {
        return (false, 0, 0);
    };
    let os = crate::core::launcher::platform_mojang_name(crate::core::launcher::current_platform());
    let mut paths = std::collections::HashSet::new();
    for library in libraries {
        let Some(name) = library.get("name").and_then(serde_json::Value::as_str) else {
            continue;
        };
        if let Some(classifier) = library
            .get("natives")
            .and_then(|natives| natives.get(os))
            .and_then(serde_json::Value::as_str)
        {
            let classifier = classifier.replace(
                "${arch}",
                if cfg!(target_arch = "x86") { "32" } else { "64" },
            );
            paths.insert(crate::core::launcher::lib_path_from_name(
                &libraries_dir.to_path_buf(),
                &format!("{name}:{classifier}"),
            ));
        } else if let Some(relative) = library
            .get("downloads")
            .and_then(|downloads| downloads.get("artifact"))
            .and_then(|artifact| artifact.get("path"))
            .and_then(serde_json::Value::as_str)
        {
            let relative_path = std::path::Path::new(relative);
            if relative_path.components().all(|part| matches!(part, std::path::Component::Normal(_))) {
                paths.insert(libraries_dir.join(relative_path));
            }
        } else {
            paths.insert(crate::core::launcher::lib_path_from_name(
                &libraries_dir.to_path_buf(),
                name,
            ));
        }
    }
    let total = paths.len();
    let cached = paths
        .iter()
        .filter(|path| std::fs::metadata(path).is_ok_and(|metadata| metadata.is_file() && metadata.len() > 0))
        .count();
    (total > 0, cached, total)
}

fn compute_dir_size(dir: &std::path::Path) -> u64 {
    compute_dir_size_bounded(dir, 0, 3)
}

fn compute_dir_size_bounded(dir: &std::path::Path, current_depth: usize, max_depth: usize) -> u64 {
    if current_depth > max_depth {
        return 0;
    }
    let mut total = 0;
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            if let Ok(meta) = entry.metadata() {
                if meta.is_dir() {
                    total += compute_dir_size_bounded(&entry.path(), current_depth + 1, max_depth);
                } else {
                    total += meta.len();
                }
            }
        }
    }
    total
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn instance_file_tree(
    profileId: String,
    subPath: Option<String>,
) -> AppResult<Vec<FileTreeEntry>> {
    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&profileId)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| {
            crate::error::AppError::NotFound(format!("profile {profileId} not found"))
        })?;

    let base = if let Some(ref sub) = subPath {
        crate::core::instance_paths::resolve_within(
            std::path::Path::new(&row.game_dir),
            sub,
        )?
    } else {
        std::path::PathBuf::from(&row.game_dir)
    };

    let mut raw_entries = Vec::new();
    let mut keys_needed = std::collections::HashSet::new();

    if base.is_dir() {
        let scanned = tokio::task::spawn_blocking(move || -> AppResult<Vec<(String, std::path::PathBuf, bool, std::fs::Metadata, bool)>> {
            let mut raw = Vec::new();
            for entry in std::fs::read_dir(&base)? {
                let entry = entry?;
                let path = entry.path();
                let metadata = entry.metadata()?;
                let is_dir = metadata.is_dir();
                let is_jar_or_zip = !is_dir && path.extension().map_or(false, |e| {
                    let s = e.to_string_lossy().to_lowercase();
                    s == "jar" || s == "zip" || s == "disabled"
                });
                let fname = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();

                raw.push((fname, path, is_dir, metadata, is_jar_or_zip));
            }
            Ok(raw)
        })
        .await
        .map_err(|error| AppError::Internal(error.to_string()))??;

        for (_, path, _, metadata, is_jar_or_zip) in &scanned {
            if *is_jar_or_zip || metadata.is_dir() {
                keys_needed.insert(crate::commands::mods::content_icon_key(path, metadata));

            }
        }
        raw_entries = scanned;
    }

    let cached_icons: std::collections::HashMap<String, String> = if !keys_needed.is_empty() {
        let keys_vec: Vec<String> = keys_needed.into_iter().collect();
        let mut map = std::collections::HashMap::new();
        for chunk in keys_vec.chunks(200) {
            let placeholders = chunk.iter().map(|_| "?").collect::<Vec<_>>().join(",");
            let query_str = format!("SELECT key, icon_url FROM mod_icons WHERE key IN ({})", placeholders);
            let mut query = sqlx::query_as::<_, (String, String)>(&query_str);
            for k in chunk {
                query = query.bind(k);
            }
            if let Ok(rows) = query.fetch_all(db.pool()).await {
                for (k, v) in rows {
                    map.insert(k, v);
                }
            }
        }
        map
    } else {
        std::collections::HashMap::new()
    };

    let is_content = subPath.as_deref().is_some_and(|path| matches!(path, "mods" | "resourcepacks" | "shaderpacks") || path.ends_with("/datapacks"));
    let mut entries = tokio::task::spawn_blocking(move || {
        raw_entries.sort_by_cached_key(|entry| entry.0.to_lowercase());
        let mut inline_budget = 1024 * 1024usize;
        let mut eager_budget = if is_content { 12usize } else { 0 };
        raw_entries.into_iter().map(|(name, path, is_dir, metadata, _)| {
            let key = crate::commands::mods::content_icon_key(&path, &metadata);
            let cached = cached_icons.get(&key);
            let mut icon = cached.filter(|value| !value.starts_with("missing:") && !value.is_empty()).filter(|value| {
                if !value.starts_with("data:") { return true; }
                if value.len() > inline_budget { return false; }
                inline_budget -= value.len(); true
            }).cloned();
            if icon.is_none() && eager_budget > 0 && !is_dir {
                eager_budget -= 1;
                if let Some(extracted) = crate::commands::mods::extract_mod_icon_from_jar(&path).filter(|icon| icon.len() <= inline_budget) {
                    inline_budget -= extracted.len();
                    icon = Some(extracted);
                }
            }
            let icon_resolved = icon.is_some() || cached.is_some_and(|value| crate::commands::content_icons::cache_is_resolved(value) && (!value.starts_with("data:") || icon.is_some()));
            FileTreeEntry { managed:crate::core::managed_skin::is_managed(&path), name, path: path.to_string_lossy().to_string(), is_dir, size: if is_dir && !is_content { compute_dir_size(&path) } else { metadata.len() }, icon, icon_key: Some(key), icon_resolved }
        }).collect::<Vec<_>>()
    }).await.map_err(|error| AppError::Internal(error.to_string()))?;

    entries.sort_by(|a, b| {
        if a.is_dir == b.is_dir {
            a.name.to_lowercase().cmp(&b.name.to_lowercase())
        } else if a.is_dir {
            std::cmp::Ordering::Less
        } else {
            std::cmp::Ordering::Greater
        }
    });

    Ok(entries)
}

#[cfg(test)]
async fn record_override_jars(root: &std::path::Path, paths: &std::collections::HashSet<String>) -> AppResult<()> { record_override_jars_cancellable(root, paths, None).await }

async fn record_override_jars_cancellable(root: &std::path::Path, paths: &std::collections::HashSet<String>, cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>) -> AppResult<()> {
    use crate::core::mods::pack_download as pack;
    use futures_util::StreamExt;
    let mut tasks = Vec::new();
    for path in paths.iter().filter(|path| path.to_lowercase().ends_with(".jar")) {
        tasks.push((path.clone(), pack::destination(root,path)?, pack::destination(&root.join(".luxmc/overrides"),path)?));
    }
    let files = futures_util::stream::iter(tasks).map(|(path, source, target)| { let cancel = cancel.clone(); async move {
        pack::cancelled(cancel.as_deref())?;
        let bytes = tokio::fs::read(source).await?;
        let size = bytes.len() as u64;
        let hashing_cancel = cancel.clone();
        let (bytes, hash) = tokio::task::spawn_blocking(move || -> AppResult<_> {
            use sha2::Digest;
            let mut hash = sha2::Sha512::new();
            for chunk in bytes.chunks(65536) { pack::cancelled(hashing_cancel.as_deref())?; hash.update(chunk); }
            Ok((bytes, format!("{:x}", hash.finalize())))
        }).await.map_err(|error| AppError::Internal(error.to_string()))??;
        pack::cancelled(cancel.as_deref())?;
        pack::atomic_write(&target, &bytes).await?;
        Ok::<_,AppError>(MrpackFile { path: path.clone(), hashes: [("sha512".to_string(),hash)].into_iter().collect(), env: None, downloads: Vec::new(), file_size: Some(size) })
    }}).buffer_unordered(2).collect::<Vec<_>>().await;
    pack::cancelled(cancel.as_deref())?;
    let mut files = files.into_iter().collect::<AppResult<Vec<_>>>()?;
    files.sort_by(|a,b| a.path.cmp(&b.path));
    pack::atomic_write(&root.join(".luxmc/overrides.json"), &serde_json::to_vec(&files)?).await
}

fn validate_pack_entry(path: &str) -> AppResult<()> {
    let normalized = path.replace('\\', "/").to_lowercase();
    let first = normalized.split('/').next().unwrap_or_default();
    if [".luxmc", "manifest.json", "modrinth.index.json"].contains(&first) {
        return Err(crate::error::AppError::InvalidInput("Pack attempts to overwrite launcher metadata".into()));
    }
    crate::core::mods::pack_download::relative_path(path)?;
    Ok(())
}

fn deduplicate_curseforge_files(files: &mut Vec<CfFile>) -> AppResult<usize> {
    let original_len = files.len();
    let mut projects = std::collections::HashMap::<u64, u64>::new();
    let mut unique = Vec::with_capacity(files.len());
    for file in std::mem::take(files) {
        if let Some(project_id) = projects.get(&file.file_id) {
            if *project_id != file.project_id {
                return Err(crate::error::AppError::InvalidInput(format!(
                    "O manifesto associa o arquivo CurseForge {} a mais de um projeto.",
                    file.file_id
                )));
            }
            continue;
        }
        projects.insert(file.file_id, file.project_id);
        unique.push(file);
    }
    let removed = original_len.saturating_sub(unique.len());
    *files = unique;
    Ok(removed)
}

fn unique_curseforge_file_names(
    files: &[CfFile],
    mut infos: std::collections::HashMap<u64, crate::core::mods::curseforge::CurseForgeFileInfo>,
) -> std::collections::HashMap<u64, crate::core::mods::curseforge::CurseForgeFileInfo> {
    let mut names = std::collections::HashSet::new();
    let mut unique = std::collections::HashMap::with_capacity(infos.len());
    for file in files {
        let Some(mut info) = infos.remove(&file.file_id) else { continue; };
        let original_name = info.file_name.clone();
        if names.insert(original_name.to_ascii_lowercase()) {
            unique.insert(file.file_id, info);
            continue;
        }
        let (stem, extension) = original_name.rsplit_once('.').unwrap_or((&original_name, ""));
        let extension = if extension.is_empty() { String::new() } else { format!(".{extension}") };
        let mut suffix = 0u32;
        loop {
            let marker = if suffix == 0 { format!(".luxmc-{}", file.file_id) } else { format!(".luxmc-{}-{suffix}", file.file_id) };
            let candidate = format!("{stem}{marker}{extension}");
            if names.insert(candidate.to_ascii_lowercase()) {
                info.file_name = candidate;
                unique.insert(file.file_id, info);
                break;
            }
            suffix += 1;
        }
    }
    unique
}

fn mrpack_file_hash<'a>(file: &'a MrpackFile, algorithm: &str) -> Option<&'a str> {
    file.hashes.iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(algorithm))
        .map(|(_, hash)| hash.as_str())
}

fn same_mrpack_content(left: &MrpackFile, right: &MrpackFile) -> bool {
    if matches!((left.file_size, right.file_size), (Some(a), Some(b)) if a != b) {
        return false;
    }
    ["sha512", "sha1"].iter().any(|algorithm| {
        mrpack_file_hash(left, algorithm).zip(mrpack_file_hash(right, algorithm))
            .is_some_and(|(left, right)| left.eq_ignore_ascii_case(right))
    })
}

fn normalize_mrpack_files(files: &mut Vec<MrpackFile>) -> AppResult<usize> {
    let mut reserved = std::collections::HashSet::new();
    for file in files.iter() {
        validate_pack_entry(&file.path)?;
        if file.env.as_ref().and_then(|env| env.client.as_deref()) != Some("unsupported") {
            reserved.insert(file.path.replace('\\', "/").to_ascii_lowercase());
        }
    }

    let mut seen = std::collections::HashMap::<String, usize>::new();
    let mut normalized = Vec::with_capacity(files.len());
    let mut removed = 0;
    for mut file in std::mem::take(files) {
        file.path = file.path.replace('\\', "/");
        if file.env.as_ref().and_then(|env| env.client.as_deref()) == Some("unsupported") {
            removed += 1;
            continue;
        }
        let original_key = file.path.to_ascii_lowercase();
        let Some(&previous_index) = seen.get(&original_key) else {
            seen.insert(original_key, normalized.len());
            normalized.push(file);
            continue;
        };
        let previous = &normalized[previous_index];
        if same_mrpack_content(previous, &file) {
            removed += 1;
            continue;
        }
        if !original_key.starts_with("mods/") || !original_key.ends_with(".jar") {
            return Err(crate::error::AppError::InvalidInput(format!(
                "O modpack contém arquivos diferentes no mesmo caminho: {}",
                file.path
            )));
        }
        let digest = mrpack_file_hash(&file, "sha512")
            .or_else(|| mrpack_file_hash(&file, "sha1"))
            .filter(|value| !value.is_empty())
            .ok_or_else(|| crate::error::AppError::InvalidInput(format!(
                "Não é possível resolver caminhos de mods duplicados sem hash: {}",
                file.path
            )))?;
        let (directory, filename) = file.path.rsplit_once('/').unwrap_or(("", &file.path));
        let (stem, extension) = filename.rsplit_once('.').unwrap_or((filename, ""));
        let prefix = &digest[..digest.len().min(12)];
        let mut suffix = 0u32;
        loop {
            let marker = if suffix == 0 { format!(".luxmc-{prefix}") } else { format!(".luxmc-{prefix}-{suffix}") };
            let alias = if extension.is_empty() {
                format!("{stem}{marker}")
            } else {
                format!("{stem}{marker}.{extension}")
            };
            let path = if directory.is_empty() { alias } else { format!("{directory}/{alias}") };
            let key = path.to_ascii_lowercase();
            if reserved.insert(key.clone()) {
                file.path = path;
                seen.insert(key, normalized.len());
                normalized.push(file);
                break;
            }
            suffix += 1;
        }
    }
    *files = normalized;
    Ok(removed)
}

async fn ensure_mrpack_file(
    http: &reqwest::Client,
    root: &std::path::Path,
    file: &MrpackFile,
    cancel: Option<&std::sync::atomic::AtomicBool>,
) -> AppResult<()> {
    use crate::core::mods::pack_download as pack;
    pack::cancelled(cancel)?;
    if file.env.as_ref().and_then(|env| env.client.as_deref()) == Some("unsupported") { return Ok(()); }
    let path = pack::destination(root, &file.path)?;
    let sha1 = file.hashes.get("sha1").map(String::as_str);
    let sha512 = file.hashes.get("sha512").map(String::as_str);
    if sha1.is_none() && sha512.is_none() {
        return Err(crate::error::AppError::InvalidInput(format!("Hash ausente: {}", file.path)));
    }
    let disabled = pack::destination(root, &format!("{}.disabled", file.path))?;
    for existing in [&path, &disabled] {
        if pack::await_cancellable(pack::verify_existing(existing, file.file_size, sha1, sha512, false), cancel).await? { return Ok(()); }
    }
    let target = if disabled.exists() { &disabled } else { &path };
    let cache = pack::destination(&root.join(".luxmc/overrides"), &file.path)?;
    if let Ok(bytes) = tokio::fs::read(cache).await {
        if let Some(bytes) = pack::await_cancellable(pack::verified_bytes(bytes, file.file_size, sha1, sha512), cancel).await? {
            pack::cancelled(cancel)?;
            pack::atomic_write(target, &bytes).await?;
            crate::core::mods::validation::remember_verified_mod_archive(target, &bytes);
            return Ok(());
        }
    }
    let shared_cache = pack::content_cache_root();
    if let Some(cache) = shared_cache.as_ref() {
        if let Some(bytes) = pack::await_cancellable(pack::cached_content(cache, file.file_size, sha1, sha512), cancel).await? {
            pack::cancelled(cancel)?;
            pack::atomic_write(target, &bytes).await?;
            crate::core::mods::validation::remember_verified_mod_archive(target, &bytes);
            tracing::debug!(file = %file.path, bytes = bytes.len(), "Pack file reused from verified cache");
            return Ok(());
        }
    }
    for attempt in 0..3 {
        pack::cancelled(cancel)?;
        pack::backoff(attempt, cancel).await?;
        for url in &file.downloads {
            let Ok(bytes) = pack::bytes(http, url, cancel).await else { continue };
            if let Some(bytes) = pack::await_cancellable(pack::verified_bytes(bytes, file.file_size, sha1, sha512), cancel).await? {
                pack::cancelled(cancel)?;
                pack::atomic_write(target, &bytes).await?;
                crate::core::mods::validation::remember_verified_mod_archive(target, &bytes);
                if let Some(cache) = shared_cache.as_ref() { pack::cache_verified_content(cache, &bytes, sha1, sha512).await; }
                return Ok(());
            }
        }
    }
    pack::cancelled(cancel)?;
    Err(crate::error::AppError::InvalidState(format!("Arquivo ausente ou inválido: {}", file.path)))
}

pub(crate) async fn repair_instance_duplicates(profile: &ProfileRow) -> AppResult<usize> { repair_import_duplicates(profile, None).await }

async fn repair_import_duplicates(profile: &ProfileRow, cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>) -> AppResult<usize> {
    if crate::core::launcher::get_active_game_pid() != 0 && crate::core::launcher::get_active_game_dir().as_deref() == Some(std::path::Path::new(&profile.game_dir)) { return Ok(0); }
    let db = crate::db::shared_db().await?;
    let mut preferred: std::collections::HashSet<String> = crate::db::schema::mods::list_by_profile(&db, &profile.id).await?.into_iter().map(|row| row.file_name).collect();
    let root = std::path::PathBuf::from(&profile.game_dir);
    let cf_path = root.join("manifest.json");
    let cf_bytes = tokio::fs::read(&cf_path).await.ok();
    let mut cf_entries = Vec::new();
    if let Some(bytes) = &cf_bytes {
        let manifest: CfManifest = serde_json::from_slice(bytes)?;
        for file in manifest.files {
            let metadata = root.join(format!(".luxmc/curseforge/{}.json", file.file_id));
            if let Ok(bytes) = tokio::fs::read(metadata).await {
                if let Ok(info) = serde_json::from_slice::<crate::core::mods::curseforge::CurseForgeFileInfo>(&bytes) {
                    if info.id == file.file_id && info.mod_id == file.project_id && is_valid_path_segment(&info.file_name) {
                        preferred.insert(info.file_name.clone());
                        cf_entries.push((file.file_id, info.file_name));
                    }
                }
            }
        }
    }
    let mut pack_pinned: std::collections::HashSet<_> = cf_entries.iter().map(|(_, name)| name.clone()).collect();
    let mr_bytes = tokio::fs::read(root.join("modrinth.index.json")).await.ok();
    if let Some(bytes) = &mr_bytes {
        let manifest: MrpackManifest = serde_json::from_slice(&bytes)?;
        pack_pinned.extend(manifest.files.into_iter().filter_map(|file|file.path.strip_prefix("mods/").filter(|name|is_valid_path_segment(name)).map(str::to_owned)));
        preferred.extend(pack_pinned.iter().cloned());
    }
    let override_bytes = tokio::fs::read(root.join(".luxmc/overrides.json")).await.ok();
    if let Some(bytes) = &override_bytes {
        let overrides: Vec<MrpackFile> = serde_json::from_slice(bytes)?;
        for file in overrides {
            if let Some(name) = file.path.strip_prefix("mods/").filter(|name| is_valid_path_segment(name)) {
                let path = root.join("mods").join(name);
                if crate::core::mods::pack_download::verify_existing(&path, file.file_size, file.hashes.get("sha1").map(String::as_str), file.hashes.get("sha512").map(String::as_str), false).await {
                    pack_pinned.insert(name.to_owned());
                }
            }
        }
        preferred.extend(pack_pinned.iter().cloned());
    }
    let ftb_bytes = tokio::fs::read(root.join(".luxmc/ftb-pack.json")).await.ok();
    let mut ftb_active: std::collections::HashSet<String> = std::collections::HashSet::new();
    if let Some(bytes) = &ftb_bytes {
        if let Ok(index) = serde_json::from_slice::<serde_json::Value>(bytes) {
            for path in index["files"].as_array().into_iter().flatten().filter_map(|value| value.as_str()) {
                if let Some(name) = path.strip_prefix("mods/").filter(|name| is_valid_path_segment(name)) {
                    if root.join("mods").join(name).is_file() { ftb_active.insert(name.to_owned()); }
                    pack_pinned.insert(name.to_owned());
                    preferred.insert(name.to_owned());
                }
            }
        }
    }
    let mr_active: std::collections::HashSet<_> = pack_pinned.iter().filter(|name|root.join("mods").join(name).is_file()).cloned().collect();
    let loader = profile.loader.clone();
    let repair_root = root.clone();
    let before_active: std::collections::HashSet<_> = cf_entries.iter().filter(|(_, name)| root.join("mods").join(name).is_file()).map(|(id, _)| *id).collect();
    let repaired = tokio::task::spawn_blocking(move || {
        crate::core::mods::validation::select_pack_duplicate_versions_for_loader(&repair_root, &pack_pinned, &mut preferred, &loader);
        crate::core::mods::validation::repair_duplicates_cancellable(&repair_root, &preferred, cancel.as_deref())
    })
        .await.map_err(|error| crate::error::AppError::Internal(error.to_string()))??;
    if repaired > 0 {
        if let Some(bytes) = override_bytes {
            let removed: std::collections::HashSet<_> = mr_active.iter().filter(|name| !root.join("mods").join(name).exists()).cloned().collect();
            if !removed.is_empty() {
                let backup = root.join(".luxmc/removed-duplicates").join(format!("overrides-{}.json", uuid::Uuid::new_v4()));
                crate::core::mods::pack_download::atomic_write(&backup, &bytes).await?;
                let mut files: Vec<MrpackFile> = serde_json::from_slice(&bytes)?;
                files.retain(|file| !file.path.strip_prefix("mods/").is_some_and(|name| removed.contains(name)));
                crate::core::mods::pack_download::atomic_write(&root.join(".luxmc/overrides.json"), &serde_json::to_vec(&files)?).await?;
            }
        }
        if let Some(bytes) = mr_bytes {
            let removed: std::collections::HashSet<_> = mr_active.into_iter().filter(|name|!root.join("mods").join(name).exists()).collect();
            if !removed.is_empty() {
                let backup = root.join(".luxmc/removed-duplicates").join(format!("modrinth-index-{}.json",uuid::Uuid::new_v4()));
                crate::core::mods::pack_download::atomic_write(&backup,&bytes).await?;
                let mut manifest: serde_json::Value = serde_json::from_slice(&bytes)?;
                if let Some(files) = manifest["files"].as_array_mut() { files.retain(|file| !file["path"].as_str().and_then(|path|path.strip_prefix("mods/")).is_some_and(|name|removed.contains(name))); }
                crate::core::mods::pack_download::atomic_write(&root.join("modrinth.index.json"),&serde_json::to_vec_pretty(&manifest)?).await?;
            }
        }
        let removed: std::collections::HashSet<_> = cf_entries.iter().filter(|(id, name)| before_active.contains(id) && !root.join("mods").join(name).exists()).map(|(id, _)| *id).collect();
        if !removed.is_empty() {
            if let Some(bytes) = cf_bytes {
                let backup = root.join(".luxmc/removed-duplicates").join(format!("manifest-{}.json", uuid::Uuid::new_v4()));
                crate::core::mods::pack_download::atomic_write(&backup, &bytes).await?;
                let mut manifest: serde_json::Value = serde_json::from_slice(&bytes)?;
                if let Some(files) = manifest["files"].as_array_mut() {
                    files.retain(|file| !file.get("fileID").or_else(|| file.get("fileId")).or_else(|| file.get("file_id")).and_then(|id| id.as_u64()).is_some_and(|id| removed.contains(&id)));
                }
                crate::core::mods::pack_download::atomic_write(&cf_path, &serde_json::to_vec_pretty(&manifest)?).await?;
            }
        }
        if let Some(bytes) = ftb_bytes {
            let removed: std::collections::HashSet<_> = ftb_active.into_iter().filter(|name| !root.join("mods").join(name).exists()).collect();
            if !removed.is_empty() {
                let mut index: serde_json::Value = serde_json::from_slice(&bytes)?;
                if let Some(files) = index["files"].as_array_mut() {
                    files.retain(|value| value.as_str().and_then(|path| path.strip_prefix("mods/")).is_none_or(|name| !removed.contains(name)));
                }
                if let Some(hashes) = index["hashes"].as_object_mut() {
                    hashes.retain(|path, _| path.strip_prefix("mods/").is_none_or(|name| !removed.contains(name)));
                }
                crate::core::mods::pack_download::atomic_write(&root.join(".luxmc/ftb-pack.json"), &serde_json::to_vec_pretty(&index)?).await?;
            }
        }
        let root = std::path::PathBuf::from(&profile.game_dir).join("mods");
        let active = tokio::task::spawn_blocking(move || -> AppResult<Vec<String>> {
            Ok(std::fs::read_dir(root)?.filter_map(Result::ok).filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()) && entry.path().extension().is_some_and(|extension| extension == "jar")).map(|entry| entry.file_name().to_string_lossy().into_owned()).collect())
        }).await.map_err(|error| crate::error::AppError::Internal(error.to_string()))??;
        sqlx::query("UPDATE profiles SET mod_count = ? WHERE id = ?").bind(active.len() as i64).bind(&profile.id).execute(db.pool()).await?;
        for row in crate::db::schema::mods::list_by_profile(&db, &profile.id).await? {
            if row.file_name.ends_with(".jar") && !active.contains(&row.file_name) { sqlx::query("DELETE FROM mods WHERE profile_id = ? AND project_id = ?").bind(&profile.id).bind(row.project_id).execute(db.pool()).await?; }
        }
    }
    Ok(repaired)
}

async fn prepare_imported_launch(state: &AppState, profile: &ProfileRow, app: Option<&tauri::AppHandle>) -> AppResult<()> {
    let started = std::time::Instant::now();
    crate::core::mods::pack_download::cancelled(Some(&state.import_cancel))?;
    let cancel = state.import_cancel.clone();
    let profile = profile.clone();
    let handle = app.cloned();
    let root = std::path::PathBuf::from(&profile.game_dir);
    let audit = tokio::task::spawn_blocking(move || -> AppResult<_> {
        let progress = |current: usize, total: usize| {
            if let Some(app) = &handle {
                let _ = app.emit("modpack-progress", serde_json::json!({"phase":"validation","percent":96 + (current * 2 / total.max(1)),"current":current,"total":total,"status":format!("Conferindo arquivos: {current} de {total}…")}));
            }
        };
        crate::core::mods::validation::audit_with_progress(&root, false, Some(&cancel), &progress)
    }).await.map_err(|error| crate::error::AppError::Internal(error.to_string()))??;
    tracing::info!(seconds = started.elapsed().as_secs_f64(), archives_phase = "archive_audit", "Modpack registration phase completed");
    if audit.errors.iter().any(|error| error.starts_with("Mod duplicado")) {
        repair_import_duplicates(&profile, Some(state.import_cancel.clone())).await?;
    }
    let cancel = state.import_cancel.clone();
    tokio::task::spawn_blocking(move || -> AppResult<()> {
        let root = std::path::Path::new(&profile.game_dir);
        let audit = if audit.errors.iter().any(|error| error.starts_with("Mod duplicado")) { crate::core::mods::validation::audit_cancellable(root, false, Some(&cancel))? } else { audit };
        crate::core::mods::pack_download::cancelled(Some(&cancel))?;
        if !audit.errors.is_empty() { return Err(crate::error::AppError::InvalidInput(audit.errors.join("\n"))); }
        crate::core::launcher::launch_state::store(&profile)?;
        crate::core::mods::pack_download::cancelled(Some(&cancel))
    }).await.map_err(|error| crate::error::AppError::Internal(error.to_string()))?
}

async fn commit_import(state: &AppState, profile: &ProfileRow, app: Option<&tauri::AppHandle>) -> AppResult<()> {
    let started = std::time::Instant::now();
    crate::core::mods::pack_download::cancelled(Some(&state.import_cancel))?;
    let duplicates = repair_import_duplicates(profile, Some(state.import_cancel.clone())).await?;
    if duplicates > 0 {
        tracing::info!(removed = duplicates, profile_id = %profile.id, "Duplicate pack mods repaired before registration");
    }
    crate::core::mods::pack_download::cancelled(Some(&state.import_cancel))?;
    prepare_imported_launch(state, profile, app).await?;
    tracing::info!(seconds = started.elapsed().as_secs_f64(), archives_phase = "audit_and_launch_state", "Modpack registration phase completed");
    let started = std::time::Instant::now();
    crate::core::luxmc_pack::prepare_java(std::path::Path::new(&profile.game_dir),&profile.mc_version).await?;
    crate::core::mods::pack_download::cancelled(Some(&state.import_cancel))?;
    let db = crate::db::shared_db().await?;
    if let Some(app) = app { let _ = app.emit("modpack-progress", serde_json::json!({"phase":"indexing","percent":99,"current":0,"total":0,"status":"Salvando sua biblioteca…"})); }
    crate::db::schema::profiles::upsert(&db, profile).await?;
    let result = index_pack_mods(profile).await.and_then(|_| crate::core::mods::pack_download::cancelled(Some(&state.import_cancel)));
    tracing::info!(seconds = started.elapsed().as_secs_f64(), archives_phase = "essentials_and_database", "Modpack registration phase completed");
    if result.is_err() { crate::db::schema::profiles::delete(&db, &profile.id).await?; }
    result
}

async fn index_pack_mods(profile: &ProfileRow) -> AppResult<()> {
    let db = crate::db::shared_db().await?;
    let root = std::path::Path::new(&profile.game_dir);
    let cf = root.join("manifest.json");
    let mut rows_to_insert: Vec<crate::db::schema::mods::ModRow> = Vec::new();

    if cf.exists() {
        if let Ok(bytes) = tokio::fs::read(&cf).await {
            if let Ok(manifest) = serde_json::from_slice::<CfManifest>(&bytes) {
                let rows = futures_util::stream::iter(manifest.files).map(|file| {
                    let meta_path = root.join(format!(".luxmc/curseforge/{}.json", file.file_id));
                    let profile_id = profile.id.clone();
                    async move {
                        let bytes = tokio::fs::read(meta_path).await.ok()?;
                        let info = serde_json::from_slice::<crate::core::mods::curseforge::CurseForgeFileInfo>(&bytes).ok()?;
                        Some(crate::db::schema::mods::ModRow { profile_id, project_id:file.project_id.to_string(), version_id:file.file_id.to_string(), file_name:info.file_name, sha1:info.sha1.unwrap_or_default(), source:"curseforge".into(), installed_at:String::new(), content_type:"mod".into(), world_name: None })
                    }
                }).buffer_unordered(8).collect::<Vec<_>>().await;
                rows_to_insert.extend(rows.into_iter().flatten());
            }
        }
    }

    let mr = root.join("modrinth.index.json");
    if mr.exists() {
        if let Ok(bytes) = tokio::fs::read(&mr).await {
            if let Ok(manifest) = serde_json::from_slice::<MrpackManifest>(&bytes) {
                for file in manifest.files {
                    if !file.path.starts_with("mods/") || !file.path.ends_with(".jar") || file.env.as_ref().and_then(|env| env.client.as_deref()) == Some("unsupported") { continue; }
                    for url in &file.downloads {
                        let Ok(url) = reqwest::Url::parse(url) else { continue };
                        if url.host_str() != Some("cdn.modrinth.com") { continue; }
                        let parts: Vec<_> = url.path_segments().into_iter().flatten().collect();
                        if parts.len() < 5 || parts[0] != "data" || parts[2] != "versions" { continue; }
                        rows_to_insert.push(crate::db::schema::mods::ModRow {
                            profile_id: profile.id.clone(),
                            project_id: parts[1].to_owned(),
                            version_id: parts[3].to_owned(),
                            file_name: file.path.trim_start_matches("mods/").to_owned(),
                            sha1: file.hashes.get("sha1").cloned().unwrap_or_default(),
                            source: "modrinth".into(),
                            installed_at: String::new(),
                            content_type: "mod".into(),
                            world_name: None,
                        });
                        break;
                    }
                }
            }
        }
    }

    if !rows_to_insert.is_empty() {
        let mut tx = db.pool().begin().await?;
        for row in rows_to_insert {
            let _ = sqlx::query(
                "INSERT INTO mods (profile_id, project_id, version_id, file_name, sha1, source, installed_at)
                 VALUES (?, ?, ?, ?, ?, ?, datetime('now'))
                 ON CONFLICT(profile_id, project_id) DO UPDATE SET
                    version_id = excluded.version_id,
                    file_name = excluded.file_name,
                    sha1 = excluded.sha1,
                    source = excluded.source"
            )
            .bind(&row.profile_id)
            .bind(&row.project_id)
            .bind(&row.version_id)
            .bind(&row.file_name)
            .bind(&row.sha1)
            .bind(&row.source)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
    }
    let folder = root.join("mods");
    let count = tokio::task::spawn_blocking(move || -> std::io::Result<i64> {
        if !folder.is_dir() { return Ok(0); }
        Ok(std::fs::read_dir(folder)?.filter_map(Result::ok).filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()) && entry.path().extension().is_some_and(|extension| extension == "jar")).count() as i64)
    }).await.map_err(|error| AppError::Internal(error.to_string()))??;
    sqlx::query("UPDATE profiles SET mod_count = ?, disk_usage = 0, updated_at = ? WHERE id = ?").bind(count).bind(chrono::Utc::now()).bind(&profile.id).execute(db.pool()).await?;
    crate::commands::storage::invalidate_report().await;
    Ok(())
}

fn prominence_ftb_files(name: &str, config: &str) -> Vec<CfFile> {
    if !name.starts_with("Prominence") { return Vec::new(); }
    let prefix = "https://www.curseforge.com/api/v1/mods/";
    let mut files = std::collections::BTreeMap::new();
    for line in config.lines().filter(|line| line.contains("[action_type:openlink]")) {
        let Some((_, url)) = line.split_once(" = ") else { continue; };
        let Some(path) = url.trim().strip_prefix(prefix) else { continue; };
        let parts: Vec<_> = path.split('/').collect();
        if parts.len() != 4 || parts[1] != "files" || parts[3] != "download" { continue; }
        let (Ok(project_id), Ok(mut file_id)) = (parts[0].parse::<u64>(), parts[2].parse::<u64>()) else { continue; };
        if ![438496, 438495, 889915, 438497].contains(&project_id) || file_id == 0 { continue; }
        if project_id == 438497 && file_id == 6130783 {
            file_id = 7499808;
        }
        files.entry(project_id).or_insert(file_id);
    }
    files.into_iter().map(|(project_id, file_id)| CfFile {project_id, file_id}).collect()
}

pub(crate) fn heal_modpack<'a>(state: &'a AppState, profile: &'a ProfileRow) -> futures_util::future::BoxFuture<'a, AppResult<()>> {
    Box::pin(async move {
    let root = std::path::Path::new(&profile.game_dir);
    let healed_stamp = root.join(".luxmc/.healed");
    let mr_path = root.join("modrinth.index.json");
    let cf_path = root.join("manifest.json");
    let override_index = root.join(".luxmc/overrides.json");
    let mods_dir = root.join("mods");

    if healed_stamp.is_file() && mods_dir.is_dir() && !profile.force_full_verification {
        let profile = profile.clone();
        let unchanged = tokio::task::spawn_blocking(move || crate::core::launcher::launch_state::is_valid(&profile))
            .await.map_err(|error| crate::error::AppError::Internal(error.to_string()))?;
        if unchanged { return Ok(()); }
    }

    use crate::core::mods::pack_download as pack;
    if override_index.exists() {
        let files: Vec<MrpackFile> = serde_json::from_slice(&tokio::fs::read(override_index).await?)?;
        let client = pack::client()?;
        let results = futures_util::stream::iter(files).map(|file| {
            let client = client.clone();
            let root = root.to_path_buf();
            async move { ensure_mrpack_file(&client, &root, &file, None).await }
        }).buffer_unordered(8).collect::<Vec<_>>().await;
        for result in results { result?; }
    }
    if mr_path.exists() {
        let manifest: MrpackManifest = serde_json::from_slice(&tokio::fs::read(mr_path).await?)?;
        let client = pack::client()?;
        let addons = if let Ok(config) = tokio::fs::read_to_string(root.join("config/fancymenu/customization/noftbquests.txt")).await {
            prominence_ftb_files(manifest.name.as_deref().unwrap_or_default(), &config)
        } else { Vec::new() };
        let results = futures_util::stream::iter(manifest.files)
            .map(|file| {
                let client = client.clone();
                let root = root.to_path_buf();
                async move { ensure_mrpack_file(&client, &root, &file, None).await }
            })
            .buffer_unordered(crate::core::downloader::max_concurrent_downloads().min(32)).collect::<Vec<_>>().await;
        for result in results { result?; }
        let storage = root.join(".luxmc/mods");
        let db = crate::db::shared_db().await?;
        let installed = crate::db::schema::mods::list_by_profile(&db, &profile.id).await?;
        for file in addons {
            let already_installed = installed.iter().any(|item| item.source == "curseforge"
                && item.project_id == file.project_id.to_string()
                && item.version_id == file.file_id.to_string()
                && (root.join("mods").join(&item.file_name).is_file()
                    || root.join("mods").join(format!("{}.disabled", item.file_name)).is_file()));
            if already_installed { continue; }
            for old in installed.iter().filter(|i| i.source == "curseforge" && i.project_id == file.project_id.to_string()) {
                let _ = tokio::fs::remove_file(root.join("mods").join(&old.file_name)).await;
                let _ = tokio::fs::remove_file(root.join("mods").join(format!("{}.disabled", old.file_name))).await;
            }
            if !download_cf_mod_file(&state.http, &file, None, None, &root.join("mods"), &storage,
                &profile.id, Some(&profile.mc_version), Some(&profile.loader), None, true).await {
                return Err(crate::error::AppError::InvalidState(format!(
                    "Não foi possível instalar o complemento FTB {}/{} exigido pelo Prominence.",
                    file.project_id, file.file_id)));
            }
        }
    }
    if cf_path.exists() {
        let manifest: CfManifest = serde_json::from_slice(&tokio::fs::read(cf_path).await?)?;
        let storage = root.join(".luxmc").join("mods");
        let results = futures_util::stream::iter(manifest.files)
            .map(|file| {
                let http = state.http.clone();
                let mods_dir = root.join("mods");
                let storage = storage.clone();
                let profile_id = profile.id.clone();
                let mc_version = profile.mc_version.clone();
                let loader = profile.loader.clone();
                async move {
                    if !download_cf_mod_file(
                        &http,
                        &file,
                        None,
                        None,
                        &mods_dir,
                        &storage,
                        &profile_id,
                        Some(&mc_version),
                        Some(&loader),
                        None,
                        true,
                    )
                    .await
                    {
                        Err(crate::error::AppError::InvalidState(format!(
                            "Não foi possível recuperar o arquivo CurseForge {}/{}. Repare o modpack antes de iniciar.",
                            file.project_id, file.file_id
                        )))
                    } else {
                        Ok(())
                    }
                }
            })
            .buffer_unordered(crate::core::downloader::max_concurrent_downloads().min(32))
            .collect::<Vec<_>>()
            .await;
        for result in results {
            result?;
        }
    }
    if profile.loader.eq_ignore_ascii_case("fabric") || profile.loader.eq_ignore_ascii_case("quilt") {
        let _ = crate::core::loaders::fabric::ensure_fabric_api(&state.http, &root.join("mods"), &profile.mc_version).await;
    }
    tokio::fs::create_dir_all(root.join(".luxmc")).await?;
    crate::core::mods::pack_download::atomic_write(&healed_stamp, b"healed").await?;
    Ok(())
    })
}

#[allow(dead_code)]
pub(crate) async fn ensure_modpack_shaders(http: &reqwest::Client, root: &std::path::Path) -> AppResult<()> {
    let mods_dir = root.join("mods");
    let mut has_shader_mod = false;

    if let Ok(mut entries) = tokio::fs::read_dir(&mods_dir).await {
        while let Ok(Some(entry)) = entries.next_entry().await {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if name.ends_with(".jar")
                && (name.contains("oculus")
                    || name.contains("iris")
                    || name.contains("euphoria")
                    || name.contains("optifine")
                    || name.contains("shader"))
            {
                has_shader_mod = true;
                break;
            }
        }
    }

    let config_dir = root.join("config");
    if !has_shader_mod {
        if config_dir.join("iris.properties").exists()
            || config_dir.join("oculus.properties").exists()
            || root.join("optionsshaders.txt").exists()
        {
            has_shader_mod = true;
        }
    }

    if !has_shader_mod {
        return Ok(());
    }

    let shaderpacks_dir = root.join("shaderpacks");
    if let Err(e) = tokio::fs::create_dir_all(&shaderpacks_dir).await {
        tracing::warn!("Não foi possível criar pasta shaderpacks: {}", e);
    }

    let mut has_existing_pack = false;
    if let Ok(mut entries) = tokio::fs::read_dir(&shaderpacks_dir).await {
        while let Ok(Some(entry)) = entries.next_entry().await {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if name.ends_with(".zip") || entry.file_type().await.map_or(false, |ft| ft.is_dir()) {
                has_existing_pack = true;
                break;
            }
        }
    }

    if has_existing_pack {
        tracing::info!("Modpack já possui shaders em shaderpacks/. Nada a baixar.");
        return Ok(());
    }

    tracing::info!("Modpack com suporte a shaders detectado, mas sem shaderpacks. Baixando Complementary Reimagined...");

    let mut download_url = "https://cdn.modrinth.com/data/HVnmMxH1/versions/Bqen1mJX/ComplementaryReimagined_r5.9.3.zip".to_string();

    if let Ok(resp) = http
        .get("https://api.modrinth.com/v2/project/complementary-reimagined/version")
        .header("User-Agent", concat!("Luxmc/", env!("CARGO_PKG_VERSION")))
        .send()
        .await
    {
        if let Ok(json) = resp.json::<serde_json::Value>().await {
            if let Some(arr) = json.as_array() {
                if let Some(first_ver) = arr.first() {
                    if let Some(files) = first_ver.get("files").and_then(|f| f.as_array()) {
                        if let Some(primary) = files.iter().find(|f| f.get("primary").and_then(|p| p.as_bool()).unwrap_or(false))
                            .or_else(|| files.first())
                        {
                            if let Some(url) = primary.get("url").and_then(|u| u.as_str()) {
                                download_url = url.to_string();
                            }
                        }
                    }
                }
            }
        }
    }

    let dest_file = shaderpacks_dir.join("ComplementaryReimagined.zip");
    match http.get(&download_url).send().await {
        Ok(resp) if resp.status().is_success() => {
            if let Ok(bytes) = resp.bytes().await {
                if let Ok(_) = tokio::fs::write(&dest_file, &bytes).await {
                    tracing::info!("Complementary Reimagined baixado com sucesso em {:?}", dest_file);

                    let options_shaders = root.join("optionsshaders.txt");
                    if !options_shaders.exists() {
                        let _ = tokio::fs::write(&options_shaders, "shaderPack=ComplementaryReimagined.zip\n").await;
                    }

                    for prop_name in ["iris.properties", "oculus.properties"] {
                        let p = config_dir.join(prop_name);
                        if p.exists() {
                            if let Ok(content) = tokio::fs::read_to_string(&p).await {
                                if !content.contains("shaderPack=") || content.contains("shaderPack=OFF") {
                                    let mut new_content = String::new();
                                    for line in content.lines() {
                                        if line.starts_with("shaderPack=") {
                                            new_content.push_str("shaderPack=ComplementaryReimagined.zip\n");
                                        } else if line.starts_with("enableShaders=") {
                                            new_content.push_str("enableShaders=true\n");
                                        } else {
                                            new_content.push_str(line);
                                            new_content.push('\n');
                                        }
                                    }
                                    let _ = tokio::fs::write(&p, new_content).await;
                                }
                            }
                        }
                    }
                }
            }
        }
        err => {
            tracing::warn!("Falha ao baixar shaderpack automático: {:?}", err);
        }
    }

    Ok(())
}

pub fn instance_import_mrpack_core<'a>(
    app: Option<tauri::AppHandle>,
    state: &'a AppState,
    file_path: String,
    profile_name: String,
    icon: Option<String>,
    ram_mb: Option<i64>,
) -> futures_util::future::BoxFuture<'a, AppResult<ProfileRow>> {
    Box::pin(async move {
    let import_started=std::time::Instant::now();
    let _import = state.import_lock.try_lock().map_err(|_| crate::error::AppError::InvalidState("Já existe uma importação em andamento.".into()))?;
    if !state.import_job.load(std::sync::atomic::Ordering::SeqCst) { state.import_cancel.store(false, std::sync::atomic::Ordering::SeqCst); }
    crate::core::mods::pack_download::cancelled(Some(&state.import_cancel))?;
    tracing::info!(file_path = %file_path, profile_name = %profile_name, "instance_import_mrpack called");
    type MrpackArchive = zip::ZipArchive<std::io::BufReader<std::fs::File>>;
    let (mut archive, mut manifest, root_prefix) = tokio::task::block_in_place(
        || -> AppResult<(MrpackArchive, MrpackManifest, String)> {
            let file = std::fs::File::open(&file_path).map_err(|e| {
                tracing::error!(file_path = %file_path, error = %e, "failed to open mrpack zip");
                e
            })?;
            let mut archive = zip::ZipArchive::new(std::io::BufReader::new(file))
                .map_err(|e| crate::error::AppError::InvalidState(format!("invalid zip: {e}")))?;

            let mut manifest_idx = None;
            let mut root_prefix = String::new();

            for i in 0..archive.len() {
                if let Ok(f) = archive.by_index(i) {
                    let name = f.name().unwrap_or_default().replace('\\', "/");
                    let clean = name.trim_start_matches('/');
                    if clean == "modrinth.index.json" {
                        manifest_idx = Some(i);
                        root_prefix = String::new();
                        break;
                    } else if clean.ends_with("/modrinth.index.json")  {
                        if let Some(prefix) = clean.strip_suffix("modrinth.index.json") {
                            manifest_idx = Some(i);
                            root_prefix = prefix.to_string();
                        }
                    }
                }
            }

            let manifest_idx = manifest_idx.ok_or_else(|| {
                crate::error::AppError::NotFound("modrinth.index.json not found in mrpack".into())
            })?;

            let manifest: MrpackManifest = {
                let entry = archive.by_index(manifest_idx).map_err(|e| {
                    crate::error::AppError::InvalidState(format!("failed to read modrinth.index.json entry: {e}"))
                })?;
                if entry.size() > 8 * 1024 * 1024 { return Err(crate::error::AppError::InvalidInput("Manifest exceeds 8 MiB".into())); }
                serde_json::from_reader(entry).map_err(|e| {
                    crate::error::AppError::InvalidState(format!("invalid mrpack manifest: {e}"))
                })?
            };
            Ok((archive, manifest, root_prefix))
        },
    )?;

    let (mc_version, loader, loader_version) = mrpack_target(&manifest)?;

    let profile_id = resumable_import_id(&file_path, &profile_name).await?;
    let resume_db = crate::db::shared_db().await?;
    if let Some(existing) = sqlx::query_as::<_,ProfileRow>("SELECT * FROM profiles WHERE id = ?").bind(&profile_id).fetch_optional(resume_db.pool()).await? { index_pack_mods(&existing).await?; return Ok(existing); }
    let data_dir = crate::core::download_root::data_root();
    let instance_dir = data_dir.join("instances").join(&profile_id).join(".minecraft");
    let mods_dir = instance_dir.join("mods");
    tokio::fs::create_dir_all(&mods_dir).await?;

    let storage_mods_dir = data_dir.join("mods").join(&profile_id);
    let _ = tokio::fs::create_dir_all(&storage_mods_dir).await;

    use crate::core::mods::pack_download as pack;
    if manifest.files.is_empty() && !manifest.mods.is_empty() {
        let resolved = futures_util::stream::iter(manifest.mods.clone()).map(|entry| {
            let client = crate::core::mods::ModrinthClient::new(state.http.clone());
            let mc_version = mc_version.clone();
            let cancel = state.import_cancel.clone();
            async move {
            pack::cancelled(Some(&cancel))?;
            if entry.env.get("client").and_then(|value| value.as_str()) == Some("unsupported") { return Ok::<_, crate::error::AppError>(None); }
            let project = entry.project_id.as_deref().ok_or_else(|| crate::error::AppError::InvalidInput("Missing project ID".into()))?;
            let version = entry.version_id.as_deref().ok_or_else(|| crate::error::AppError::InvalidInput("Missing version ID".into()))?;
            let detail = client.get_version_detail(project, version, &mc_version).await?;
            let file = detail.files.first().ok_or_else(|| crate::error::AppError::InvalidInput("Missing mod file".into()))?;
            Ok(Some(MrpackFile {
                path: entry.path.clone().unwrap_or_else(|| format!("mods/{}", entry.file_name.as_deref().unwrap_or(&file.filename))),
                hashes: [("sha1".to_string(), file.sha1.clone())].into_iter().collect(),
                env: None, downloads: vec![file.url.clone()], file_size: Some(file.size),
            }))
            }
        }).buffer_unordered(8).collect::<Vec<_>>().await;
        for file in resolved { if let Some(file) = file? { manifest.files.push(file); } }
    }
    let removed_manifest_duplicates = normalize_mrpack_files(&mut manifest.files)?;
    if removed_manifest_duplicates > 0 {
        tracing::info!(removed = removed_manifest_duplicates, "Repeated Modrinth manifest entries normalized");
    }
    pack::atomic_write(&instance_dir.join(".luxmc/source-modrinth.index.json"), &serde_json::to_vec(&manifest)?).await?;
    let mut paths = std::collections::HashSet::new();
    for file in &manifest.files {
        validate_pack_entry(&file.path)?;
        let path = pack::relative_path(&file.path)?;
        if !paths.insert(path.to_string_lossy().to_lowercase()) {
            return Err(crate::error::AppError::InvalidInput(format!("Duplicate pack path: {}", file.path)));
        }
    }
    let total_mrpack_files = manifest.files.len() as u32;
    let download_client = pack::client()?;
    let completed = std::sync::atomic::AtomicU32::new(0);
    let results = futures_util::stream::iter(manifest.files.clone()).map(|file| {
        let http = &download_client;
        let root = &instance_dir;
        let completed = &completed;
        let app = &app;
        async move {
            let result = ensure_mrpack_file(http, root, &file, Some(&state.import_cancel)).await;
            let current = completed.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
            if let Some(app) = app.as_ref().filter(|_| current > 0) {
                let _ = app.emit("modpack-progress", serde_json::json!({
                    "phase": "downloading", "current": current, "total": total_mrpack_files,
                    "percent": current * 100 / total_mrpack_files.max(1),
                    "status": format!("Verificando arquivos ({current}/{total_mrpack_files})")
                }));
            }
            result
        }
    }).buffer_unordered(crate::core::downloader::max_concurrent_downloads().min(32)).collect::<Vec<_>>().await;
    pack::cancelled(Some(&state.import_cancel))?;
    for result in results { result?; }

    let overridden = tokio::task::block_in_place(
        || -> AppResult<std::collections::HashSet<String>> {
        let mut overridden = std::collections::HashSet::new();
        let mut extracted_size = 0u64;
        for folder in ["overrides", "client-overrides"] {
            let prefix = format!("{root_prefix}{folder}/");
            let prefix_lower = prefix.to_ascii_lowercase();
            for i in 0..archive.len() {
                pack::cancelled(Some(&state.import_cancel))?;
                let mut file = archive.by_index(i)?;
                let raw_name = file.name().unwrap_or_default().replace('\\', "/");
                let name = raw_name.trim_start_matches('/');
                let name_lower = name.to_ascii_lowercase();
                let relative = if name_lower.starts_with(&prefix_lower) && name.len() > prefix.len() {
                    &name[prefix.len()..]
                } else {
                    continue;
                };
                if relative.is_empty() { continue; }
                validate_pack_entry(relative)?;
                let outpath = pack::destination(&instance_dir, relative)?;
                if file.unix_mode().is_some_and(|mode| mode & 0o170000 == 0o120000) {
                    return Err(crate::error::AppError::InvalidInput("Symlinks are not allowed in packs".into()));
                }
                extracted_size = extracted_size.saturating_add(file.size());
                if file.size() > 1024 * 1024 * 1024 || extracted_size > 8 * 1024 * 1024 * 1024 {
                    return Err(crate::error::AppError::InvalidInput("Pack extraction limit exceeded".into()));
                }
                if file.is_dir() || name.ends_with('/') {
                    std::fs::create_dir_all(outpath)?;
                } else {
                    if let Some(parent) = outpath.parent() { std::fs::create_dir_all(parent)?; }
                    let mut output = std::fs::File::create(&outpath)?;
                    pack::copy_cancellable(&mut file, &mut output, Some(&state.import_cancel))?;
                    overridden.insert(relative.to_owned());
                }
            }
        }
            Ok(overridden)
        },
    )?;
    record_override_jars_cancellable(&instance_dir, &overridden, Some(state.import_cancel.clone())).await?;
    manifest.files.retain(|file| !overridden.contains(&file.path.replace('\\', "/")));
    pack::atomic_write(&instance_dir.join("modrinth.index.json"), &serde_json::to_vec_pretty(&manifest)?).await?;
    let installed_mods_count = count_enabled_mod_jars(&instance_dir);
    pack::cancelled(Some(&state.import_cancel))?;

    if let Some(ref a) = app {
        let _ = a.emit("modpack-progress", serde_json::json!({
            "phase": "indexing",
            "current": total_mrpack_files,
            "total": total_mrpack_files,
            "percent": 96,
            "status": format!("Arquivos baixados. Registrando {} mods...", installed_mods_count)
        }));
    }

    let now = chrono::Utc::now();
    let profile_row = ProfileRow {
        id: profile_id,
        name: profile_name,
        icon: icon.unwrap_or_else(|| "default".into()),
        mc_version: mc_version.clone(),
        loader: loader.into(),
        loader_version,
        java_path: None,
        jvm_args: None,
        resolution_w: None,
        resolution_h: None,
        fullscreen: false,
        game_dir: instance_dir.to_string_lossy().to_string(),
        created_at: now,
        updated_at: now,
        favorite: false,
        notes: None,
        last_played: None,
        launch_count: 0,
        mod_count: installed_mods_count as i64,
        disk_usage: 0,
        ram_mb: Some(smart_pvp_ram(ram_mb, &mc_version, installed_mods_count)),
        instance_group: None,
        auto_optimize: true,
        use_vulkan: false,
        use_gamemode: cfg!(target_os = "linux"),
        use_mangohud: false,
        force_dedicated_gpu: false,
        use_gamescope: false,
        gamescope_width: None,
        gamescope_height: None,
        gamescope_fsr: false,
        force_full_verification: false,
        pre_launch_hook: None,
        post_exit_hook: None,
    };

    let registration_started = std::time::Instant::now();
    if let Some(handle)=&app {let _=handle.emit("modpack-progress",serde_json::json!({"phase":"validation","percent":96,"current":0,"total":0,"status":"Conferindo arquivos da instância…"}));}
    commit_import(state, &profile_row, app.as_ref()).await?;
    if let Some(handle)=&app {let _=handle.emit("modpack-progress",serde_json::json!({"phase":"complete","percent":100,"current":1,"total":1,"status":"Instância instalada e conferida."}));}
    let _=crate::commands::experience::record_performance(&profile_row.id,serde_json::json!({"kind":"installation","seconds":import_started.elapsed().as_secs_f64(),"pid":0,"phases":[{"name":"files","seconds":registration_started.duration_since(import_started).as_secs_f64()},{"name":"registration_and_validation","seconds":registration_started.elapsed().as_secs_f64()}]})).await;
    Ok(profile_row)
    })
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn instance_import_mrpack(
    app: tauri::AppHandle,
    file_path: String,
    profile_name: String,
    icon: Option<String>,
    ram_mb: Option<i64>,
    operation_id: Option<String>,
) -> AppResult<ImportedProfileResult> {
    tokio::spawn(async move {
    let state = app.state::<AppState>();
    instance_check_import_job(&state, operation_id.as_deref()).await?;
    let started = chrono::Utc::now();
    let profile = instance_import_mrpack_core(Some(app.clone()), &state, file_path, profile_name, icon, ram_mb).await?;
    Ok(ImportedProfileResult { imported_new: profile.created_at >= started, profile })
    }).await.map_err(|error| crate::error::AppError::Internal(error.to_string()))?
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn instance_export(
    profileId: String,
    destPath: String,
) -> AppResult<String> {
    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&profileId)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| {
            crate::error::AppError::NotFound(format!("profile {profileId} not found"))
        })?;

    let mods_db = crate::db::schema::mods::list_by_profile(&db, &profileId).await?;

    let manifest = serde_json::json!({
        "name": row.name,
        "mcVersion": row.mc_version,
        "loader": row.loader,
        "loaderVersion": row.loader_version,
        "mods": mods_db.iter().map(|m| serde_json::json!({
            "projectId": m.project_id,
            "versionId": m.version_id,
            "fileName": m.file_name,
            "source": m.source,
        })).collect::<Vec<_>>(),
        "exportedAt": chrono::Utc::now().to_rfc3339(),
        "launcher": "Luxmc",
    });

    let manifest_json = serde_json::to_string_pretty(&manifest)
        .map_err(|e| crate::error::AppError::InvalidState(format!("serialize error: {e}")))?;
    let result_path = destPath.clone();
    tokio::task::spawn_blocking(move || -> AppResult<()> {
        std::fs::write(&destPath, manifest_json.as_bytes()).map_err(|e| {
            crate::error::AppError::InvalidState(format!("cannot create export file: {e}"))
        })
    })
    .await
    .map_err(|error| crate::error::AppError::Internal(error.to_string()))??;

    Ok(result_path)
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn instance_set_notes(
    profileId: String,
    notes: Option<String>,
) -> AppResult<()> {
    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&profileId)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| {
            crate::error::AppError::NotFound(format!("profile {profileId} not found"))
        })?;

    let now = chrono::Utc::now();
    let updated = ProfileRow {
        notes,
        updated_at: now,
        ..row
    };
    crate::db::schema::profiles::upsert(&db, &updated).await?;
    Ok(())
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn instance_set_favorite(
    profileId: String,
    favorite: bool,
) -> AppResult<()> {
    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&profileId)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| {
            crate::error::AppError::NotFound(format!("profile {profileId} not found"))
        })?;

    let now = chrono::Utc::now();
    let updated = ProfileRow {
        favorite,
        updated_at: now,
        ..row
    };
    crate::db::schema::profiles::upsert(&db, &updated).await?;
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldPlayerItem {
    pub slot: i32,
    pub id: String,
    pub count: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldDetail {
    pub name: String,
    pub folder_name: String,
    pub icon_base64: Option<String>,
    pub last_played: Option<i64>,
    pub game_mode: Option<String>,
    pub size_bytes: u64,
    pub seed: Option<i64>,
    pub spawn_x: Option<i32>,
    pub spawn_y: Option<i32>,
    pub spawn_z: Option<i32>,
    pub version_name: Option<String>,
    pub difficulty: Option<String>,
    pub hardcore: Option<bool>,
    pub player_health: Option<f32>,
    pub player_level: Option<i32>,
    pub day_count: Option<i64>,
    pub snapshots_count: Option<usize>,
    pub player_inventory: Option<Vec<WorldPlayerItem>>,
}

#[derive(Debug, Clone, Deserialize)]
struct LevelDatRoot {
    #[serde(rename = "Data")]
    data: Option<LevelDataCompound>,
}

#[derive(Debug, Clone, Deserialize)]
struct LevelDataCompound {
    #[serde(rename = "LevelName")]
    level_name: Option<String>,
    #[serde(rename = "GameType")]
    game_type: Option<i32>,
    hardcore: Option<u8>,
    #[serde(rename = "SpawnX")]
    spawn_x: Option<i32>,
    #[serde(rename = "SpawnY")]
    spawn_y: Option<i32>,
    #[serde(rename = "SpawnZ")]
    spawn_z: Option<i32>,
    #[serde(rename = "RandomSeed")]
    random_seed: Option<i64>,
    #[serde(rename = "WorldGenSettings")]
    world_gen_settings: Option<WorldGenSettingsCompound>,
    #[serde(rename = "Time")]
    time: Option<i64>,
    #[serde(rename = "DayTime")]
    day_time: Option<i64>,
    #[serde(rename = "Difficulty")]
    difficulty: Option<u8>,
    #[serde(rename = "Version")]
    version: Option<VersionCompound>,
    #[serde(rename = "Player")]
    player: Option<PlayerDataCompound>,
}

#[derive(Debug, Clone, Deserialize)]
struct WorldGenSettingsCompound {
    seed: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
struct VersionCompound {
    #[serde(rename = "Name")]
    name: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct NbtInventoryItem {
    #[serde(rename = "Slot", default)]
    slot: Option<i8>,
    #[serde(rename = "id", default)]
    id: Option<String>,
    #[serde(rename = "Count", default)]
    count_byte: Option<i8>,
    #[serde(rename = "count", default)]
    count_int: Option<i32>,
}

#[derive(Debug, Clone, Deserialize)]
struct PlayerDataCompound {
    #[serde(rename = "Health")]
    health: Option<f32>,
    #[serde(rename = "XpLevel")]
    xp_level: Option<i32>,
    #[serde(rename = "Inventory", default)]
    inventory: Option<Vec<NbtInventoryItem>>,
}

fn parse_level_dat(level_dat_path: &std::path::Path) -> Option<LevelDataCompound> {
    use std::io::Read;
    let file = std::fs::File::open(level_dat_path).ok()?;
    let mut decoder = flate2::read::GzDecoder::new(file).take(32 * 1024 * 1024);
    let mut decompressed = Vec::new();
    decoder.read_to_end(&mut decompressed).ok()?;
    let root: LevelDatRoot = fastnbt::from_bytes(&decompressed).ok()?;
    root.data
}

fn parse_player_inventory(
    player_data: Option<&PlayerDataCompound>,
    world_dir: &std::path::Path,
) -> Option<Vec<WorldPlayerItem>> {
    let mut raw_items = player_data
        .and_then(|p| p.inventory.clone())
        .unwrap_or_default();

    if raw_items.is_empty() {
        let playerdata_dir = world_dir.join("playerdata");
        if playerdata_dir.is_dir() {
            if let Ok(entries) = std::fs::read_dir(&playerdata_dir) {
                let mut best_file: Option<std::path::PathBuf> = None;
                let mut best_time = std::time::UNIX_EPOCH;
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.extension().and_then(|e| e.to_str()) == Some("dat") {
                        if let Ok(meta) = path.metadata() {
                            if let Ok(mtime) = meta.modified() {
                                if mtime > best_time {
                                    best_time = mtime;
                                    best_file = Some(path);
                                }
                            }
                        }
                    }
                }
                if let Some(p) = best_file {
                    use std::io::Read;
                    if let Ok(file) = std::fs::File::open(&p) {
                        let mut decoder = flate2::read::GzDecoder::new(file).take(32 * 1024 * 1024);
                        let mut decompressed = Vec::new();
                        if decoder.read_to_end(&mut decompressed).is_ok() {
                            if let Ok(player) = fastnbt::from_bytes::<PlayerDataCompound>(&decompressed) {
                                if let Some(inv) = player.inventory {
                                    raw_items = inv;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if raw_items.is_empty() {
        return None;
    }

    let mut items: Vec<WorldPlayerItem> = raw_items
        .into_iter()
        .filter_map(|it| {
            let id = it.id?;
            if id.is_empty() {
                return None;
            }
            let count = it
                .count_int
                .or_else(|| it.count_byte.map(|b| b as i32))
                .unwrap_or(1);
            let slot = it.slot.map(|s| s as i32).unwrap_or(0);
            Some(WorldPlayerItem { slot, id, count })
        })
        .collect();

    items.sort_by_key(|it| it.slot);
    if items.is_empty() {
        None
    } else {
        Some(items)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldSnapshotInfo {
    pub id: String,
    pub filename: String,
    pub folder_name: String,
    pub label: String,
    pub created_at: i64,
    pub size_bytes: u64,
}

pub(crate) fn inspect_world_dir(
    path: &std::path::Path,
    snapshots_base: &std::path::Path,
) -> Option<WorldDetail> {
    if !path.is_dir() {
        return None;
    }
    let folder_name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let mut world_name = folder_name.clone();

    let icon_path = path.join("icon.png");
    let icon_base64 = if icon_path.exists() {
        if let Ok(bytes) = std::fs::read(&icon_path) {
            use base64::Engine;
            Some(format!(
                "data:image/png;base64,{}",
                base64::engine::general_purpose::STANDARD.encode(&bytes)
            ))
        } else {
            None
        }
    } else {
        None
    };

    let total_size = dir_size_recursive(path);

    let last_played = path
        .metadata()
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64);

    let mut game_mode = "Sobrevivência".to_string();
    let mut seed = None;
    let mut spawn_x = None;
    let mut spawn_y = None;
    let mut spawn_z = None;
    let mut version_name = None;
    let mut difficulty = None;
    let mut hardcore = None;
    let mut player_health = None;
    let mut player_level = None;
    let mut day_count = None;
    let mut player_inventory = None;

    let level_dat_path = path.join("level.dat");
    if level_dat_path.is_file() {
        if let Some(data) = parse_level_dat(&level_dat_path) {
            if let Some(lvl_name) = data.level_name {
                if !lvl_name.trim().is_empty() {
                    world_name = lvl_name;
                }
            }

            if data.hardcore == Some(1) {
                game_mode = "Hardcore".to_string();
                hardcore = Some(true);
            } else {
                game_mode = match data.game_type {
                    Some(1) => "Criativo".to_string(),
                    Some(2) => "Aventura".to_string(),
                    Some(3) => "Espectador".to_string(),
                    _ => "Sobrevivência".to_string(),
                };
                hardcore = Some(false);
            }

            seed = data.random_seed.or_else(|| data.world_gen_settings.and_then(|w| w.seed));
            spawn_x = data.spawn_x;
            spawn_y = data.spawn_y;
            spawn_z = data.spawn_z;
            version_name = data.version.and_then(|v| v.name);
            difficulty = match data.difficulty {
                Some(0) => Some("Pacífico".to_string()),
                Some(1) => Some("Fácil".to_string()),
                Some(2) => Some("Normal".to_string()),
                Some(3) => Some("Difícil".to_string()),
                _ => None,
            };
            player_health = data.player.as_ref().and_then(|p| p.health);
            player_level = data.player.as_ref().and_then(|p| p.xp_level);
            day_count = data.day_time.or(data.time).map(|t| (t / 24000).max(1));
            player_inventory = parse_player_inventory(data.player.as_ref(), path);
        }
    }

    let world_snapshots_dir = snapshots_base.join(&folder_name);
    let snapshots_count = if world_snapshots_dir.is_dir() {
        std::fs::read_dir(&world_snapshots_dir)
            .ok()
            .map(|entries| {
                entries
                    .flatten()
                    .filter(|e| e.path().extension().map_or(false, |ext| ext == "zst"))
                    .count()
            })
    } else {
        Some(0)
    };

    Some(WorldDetail {
        name: world_name,
        folder_name,
        icon_base64,
        last_played,
        game_mode: Some(game_mode),
        size_bytes: total_size,
        seed,
        spawn_x,
        spawn_y,
        spawn_z,
        version_name,
        difficulty,
        hardcore,
        player_health,
        player_level,
        day_count,
        snapshots_count,
        player_inventory,
    })
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn instance_worlds_list(
    profileId: String,
) -> AppResult<Vec<WorldDetail>> {
    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&profileId)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| {
            crate::error::AppError::NotFound(format!("profile {profileId} not found"))
        })?;

    let saves_dir = std::path::PathBuf::from(&row.game_dir).join("saves");
    let snapshots_base = std::path::PathBuf::from(&row.game_dir).join("snapshots");

    let list = tokio::task::spawn_blocking(move || {
        let mut list = Vec::new();
        if saves_dir.is_dir() {
            if let Ok(entries) = std::fs::read_dir(&saves_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_dir() {
                        if let Some(detail) = inspect_world_dir(&path, &snapshots_base) {
                            list.push(detail);
                        }
                    }
                }
            }
        }
        list
    })
    .await
    .map_err(|error| AppError::Internal(error.to_string()))?;

    Ok(list)
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn instance_world_snapshot_create(
    profileId: String,
    folderName: String,
    label: Option<String>,
) -> AppResult<WorldSnapshotInfo> {
    if folderName.is_empty() || folderName.contains("..") || folderName.contains('/') || folderName.contains('\\') {
        return Err(crate::error::AppError::InvalidInput("Invalid folder name".into()));
    }
    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&profileId)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| crate::error::AppError::NotFound(format!("profile {profileId} not found")))?;

    let world_dir = std::path::PathBuf::from(&row.game_dir).join("saves").join(&folderName);
    if !world_dir.is_dir() {
        return Err(crate::error::AppError::NotFound("World directory not found".into()));
    }

    let snapshots_dir = std::path::PathBuf::from(&row.game_dir).join("snapshots").join(&folderName);
    tokio::fs::create_dir_all(&snapshots_dir).await?;

    let timestamp = chrono::Utc::now().timestamp();
    let safe_label = label
        .as_deref()
        .unwrap_or("Manual")
        .trim()
        .replace(|c: char| !c.is_alphanumeric() && c != '_' && c != '-', "");
    let filename = format!("snapshot_{}_{}.tar.zst", timestamp, if safe_label.is_empty() { "Auto" } else { &safe_label });
    let dest_path = snapshots_dir.join(&filename);

    tokio::task::spawn_blocking(move || -> AppResult<()> {
        let file = std::fs::File::create(&dest_path)?;
        let zstd_writer = zstd::Encoder::new(file, 3)?.auto_finish();
        let mut tar_builder = tar::Builder::new(zstd_writer);
        tar_builder.append_dir_all(".", &world_dir)?;
        tar_builder.finish()?;
        Ok(())
    })
    .await
    .map_err(|error| crate::error::AppError::Internal(error.to_string()))??;

    let size_bytes = std::path::Path::new(&snapshots_dir).join(&filename).metadata().map(|m| m.len()).unwrap_or(0);
    Ok(WorldSnapshotInfo {
        id: format!("{}_{}", folderName, timestamp),
        filename,
        folder_name: folderName,
        label: if safe_label.is_empty() { "Auto".to_string() } else { safe_label },
        created_at: timestamp,
        size_bytes,
    })
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn instance_world_snapshots_list(
    profileId: String,
    folderName: String,
) -> AppResult<Vec<WorldSnapshotInfo>> {
    if folderName.is_empty() || folderName.contains("..") || folderName.contains('/') || folderName.contains('\\') {
        return Err(crate::error::AppError::InvalidInput("Invalid folder name".into()));
    }
    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&profileId)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| crate::error::AppError::NotFound(format!("profile {profileId} not found")))?;

    let snapshots_dir = std::path::PathBuf::from(&row.game_dir).join("snapshots").join(&folderName);
    let mut list = tokio::task::spawn_blocking(move || -> Vec<WorldSnapshotInfo> {
        let mut list = Vec::new();
        if snapshots_dir.is_dir() {
            if let Ok(entries) = std::fs::read_dir(&snapshots_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    let fname = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    if fname.ends_with(".tar.zst") && fname.starts_with("snapshot_") {
                        let meta = entry.metadata().ok();
                        let size_bytes = meta.as_ref().map(|m| m.len()).unwrap_or(0);
                        let created_at = meta
                            .and_then(|m| m.modified().ok())
                            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                            .map(|d| d.as_secs() as i64)
                            .unwrap_or_else(|| chrono::Utc::now().timestamp());

                        let parts: Vec<&str> = fname.trim_end_matches(".tar.zst").splitn(3, '_').collect();
                        let label = if parts.len() >= 3 { parts[2].to_string() } else { "Snapshot".to_string() };

                        list.push(WorldSnapshotInfo {
                            id: fname.clone(),
                            filename: fname,
                            folder_name: folderName.clone(),
                            label,
                            created_at,
                            size_bytes,
                        });
                    }
                }
            }
        }
        list
    })
    .await
    .map_err(|error| crate::error::AppError::Internal(error.to_string()))?;

    list.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(list)
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn instance_world_snapshot_restore(
    profileId: String,
    folderName: String,
    filename: String,
) -> AppResult<()> {
    reject_invalid_segment(&folderName)?;
    reject_invalid_segment(&filename)?;
    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&profileId)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| crate::error::AppError::NotFound(format!("profile {profileId} not found")))?;

    let game_dir = std::path::PathBuf::from(&row.game_dir);
    let snapshot_file = game_dir.join("snapshots").join(&folderName).join(&filename);
    if !snapshot_file.is_file() {
        return Err(crate::error::AppError::NotFound("Snapshot archive not found".into()));
    }
    let snapshot_file = ensure_within(&game_dir.join("snapshots"), &snapshot_file)?;

    let saves_dir = game_dir.join("saves");
    let world_dir = saves_dir.join(&folderName);
    if world_dir.is_dir() {
        let _ = tokio::fs::remove_dir_all(&world_dir).await;
    }
    tokio::fs::create_dir_all(&world_dir).await?;

    tokio::task::spawn_blocking(move || -> AppResult<()> {
        let file = std::fs::File::open(&snapshot_file)?;
        let zstd_reader = zstd::Decoder::new(file)?;
        let mut archive = tar::Archive::new(zstd_reader);
        archive.unpack(&world_dir)?;
        Ok(())
    })
    .await
    .map_err(|error| crate::error::AppError::Internal(error.to_string()))??;

    Ok(())
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn instance_world_snapshot_delete(
    profileId: String,
    folderName: String,
    filename: String,
) -> AppResult<()> {
    reject_invalid_segment(&folderName)?;
    reject_invalid_segment(&filename)?;
    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&profileId)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| crate::error::AppError::NotFound(format!("profile {profileId} not found")))?;

    let snapshots_dir = std::path::PathBuf::from(&row.game_dir).join("snapshots");
    let snapshot_file = snapshots_dir.join(&folderName).join(&filename);
    if !snapshot_file.is_file() {
        return Ok(());
    }
    let snapshot_file = ensure_within(&snapshots_dir, &snapshot_file)?;
    tokio::task::spawn_blocking(move || -> AppResult<()> {
        std::fs::remove_file(&snapshot_file)?;
        Ok(())
    })
    .await
    .map_err(|error| crate::error::AppError::Internal(error.to_string()))??;

    Ok(())
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn instance_world_inspect_region(
    profileId: String,
    folderName: String,
    regionFile: Option<String>,
) -> AppResult<Option<crate::core::minecraft::anvil::RegionSummary>> {
    reject_invalid_segment(&folderName)?;
    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&profileId)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| crate::error::AppError::NotFound(format!("profile {profileId} not found")))?;

    let target_file = regionFile.unwrap_or_else(|| "r.0.0.mca".to_string());
    reject_invalid_segment(&target_file)?;
    let region_dir = std::path::PathBuf::from(&row.game_dir)
        .join("saves")
        .join(&folderName)
        .join("region");
    let region_path = region_dir.join(&target_file);
    let region_path = match ensure_within(&region_dir, &region_path) {
        Ok(p) => p,
        Err(_) => return Ok(None),
    };

    let summary = tokio::task::spawn_blocking(
        move || -> Option<crate::core::minecraft::anvil::RegionSummary> {
            if region_path.is_file() {
                crate::core::minecraft::anvil::inspect_region_file(&region_path)
            } else {
                None
            }
        },
    )
    .await
    .map_err(|error| crate::error::AppError::Internal(error.to_string()))?;
    Ok(summary)
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn upnp_open_port(port: u16, leaseDurationSecs: Option<u32>) -> crate::core::network::upnp::UpnpPortMappingResult {
    crate::core::network::upnp::open_port_upnp(port, leaseDurationSecs.unwrap_or(7200)).await
}

#[tauri::command]
pub async fn upnp_close_port(port: u16) -> bool {
    crate::core::network::upnp::close_port_upnp(port).await
}


#[tauri::command]
#[allow(non_snake_case)]
pub async fn instance_world_delete(
    profileId: String,
    folderName: String,
) -> AppResult<()> {
    if folderName.is_empty()
        || folderName.contains("..")
        || folderName.contains('/')
        || folderName.contains('\\')
    {
        return Err(crate::error::AppError::InvalidInput(
            "Invalid folder name".into(),
        ));
    }

    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&profileId)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| {
            crate::error::AppError::NotFound(format!("profile {profileId} not found"))
        })?;

    let game_dir = std::path::PathBuf::from(&row.game_dir);
    tokio::task::spawn_blocking(move || -> AppResult<()> {
        let world_path = game_dir.join("saves").join(folderName);
        let Ok(canonical_world) = world_path.canonicalize() else { return Ok(()) };
        let canonical_saves = world_path.parent().and_then(|parent| parent.canonicalize().ok()).unwrap_or_else(|| game_dir.join("saves"));
        if !canonical_world.starts_with(&canonical_saves) || !canonical_world.is_dir() {
            return Err(crate::error::AppError::InvalidInput("Invalid world path".into()));
        }
        std::fs::remove_dir_all(&canonical_world)?;
        Ok(())
    })
    .await
    .map_err(|error| crate::error::AppError::Internal(error.to_string()))??;

    Ok(())
}

struct WorldImportStaging {
    path: std::path::PathBuf,
}

impl WorldImportStaging {
    fn new(game_dir: &std::path::Path) -> AppResult<Self> {
        let path = game_dir.join(".luxmc/world-imports").join(Uuid::new_v4().to_string());
        std::fs::create_dir_all(&path)?;
        Ok(Self { path })
    }
}

impl Drop for WorldImportStaging {
    fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.path); }
}

fn import_world_source(game_dir: &str, source_path: &str) -> AppResult<std::path::PathBuf> {
    let src = std::path::PathBuf::from(source_path);
    if !src.exists() {
        return Err(crate::error::AppError::NotFound(format!(
            "Source path not found: {}",
            source_path
        )));
    }

    let saves_dir = std::path::PathBuf::from(&game_dir).join("saves");
    std::fs::create_dir_all(&saves_dir)?;

    let get_unique_dir = |base_name: &str| -> std::path::PathBuf {
        let clean: String = base_name
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let clean = clean.trim();
        let clean = if clean.is_empty() {
            "Mundo_Importado"
        } else {
            clean
        };
        let mut target = saves_dir.join(clean);
        let mut counter = 1;
        while target.exists() {
            target = saves_dir.join(format!("{} ({})", clean, counter));
            counter += 1;
        }
        target
    };

    let staging = WorldImportStaging::new(std::path::Path::new(&game_dir))?;
    let target_dir = staging.path.clone();
    let destination: std::path::PathBuf;

    if src.is_file()
        && src
            .extension()
            .map_or(false, |ext| ext.eq_ignore_ascii_case("zip"))
    {
        let file = std::fs::File::open(&src)?;
        let mut archive = zip::ZipArchive::new(file)
            .map_err(|e| crate::error::AppError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, e)))?;

        let mut level_dat_prefix: Option<String> = None;
        let mut default_folder_name = src
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Mundo_Importado".into());

        for i in 0..archive.len() {
            if let Ok(entry) = archive.by_index(i) {
                let name = entry.name().unwrap_or_default().replace('\\', "/");
                if name.ends_with("level.dat") {
                    let prefix = if name == "level.dat" {
                        "".to_string()
                    } else {
                        name.trim_end_matches("level.dat").to_string()
                    };
                    if let Some(parent) = prefix.trim_end_matches('/').split('/').last() {
                        if !parent.is_empty() {
                            default_folder_name = parent.to_string();
                        }
                    }
                    level_dat_prefix = Some(prefix);
                    break;
                }
            }
        }

        destination = get_unique_dir(&default_folder_name);
        std::fs::create_dir_all(&target_dir)?;

        let prefix = level_dat_prefix.unwrap_or_default();

        for i in 0..archive.len() {
            let mut file = archive.by_index(i)
                .map_err(|e| crate::error::AppError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, e)))?;
            let entry_name = file.name().unwrap_or_default().replace('\\', "/");

            if !prefix.is_empty() && !entry_name.starts_with(&prefix) {
                continue;
            }

            let rel_name = if !prefix.is_empty() {
                entry_name.strip_prefix(&prefix).unwrap_or(&entry_name)
            } else {
                &entry_name
            };

            let rel_path = std::path::Path::new(rel_name);
            if rel_path.components().any(|c| {
                matches!(
                    c,
                    std::path::Component::ParentDir
                        | std::path::Component::RootDir
                        | std::path::Component::Prefix(_)
                )
            }) {
                continue;
            }

            let out_path = target_dir.join(rel_path);
            if file.is_dir() {
                std::fs::create_dir_all(&out_path)?;
            } else {
                if let Some(parent) = out_path.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                let mut out_file = std::fs::File::create(&out_path)?;
                std::io::copy(&mut file, &mut out_file)?;
            }
        }
    } else if src.is_dir() {
        let actual_world_src = if src.join("level.dat").is_file() {
            src.clone()
        } else {
            let mut found = None;
            if let Ok(entries) = std::fs::read_dir(&src) {
                for e in entries.flatten() {
                    if e.path().is_dir() && e.path().join("level.dat").is_file() {
                        found = Some(e.path());
                        break;
                    }
                }
            }
            found.unwrap_or(src.clone())
        };

        let folder_name = actual_world_src
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Mundo_Importado".into());
        destination = get_unique_dir(&folder_name);

        let mut options = fs_extra::dir::CopyOptions::new();
        options.copy_inside = true;
        std::fs::create_dir_all(&target_dir)?;
        fs_extra::dir::copy(&actual_world_src, &target_dir, &options)
            .map_err(|e| crate::error::AppError::Io(std::io::Error::new(std::io::ErrorKind::Other, e)))?;

        let sub = target_dir.join(&folder_name);
        if sub.join("level.dat").is_file() {
            if let Ok(entries) = std::fs::read_dir(&sub) {
                for e in entries.flatten() {
                    let dest = target_dir.join(e.file_name());
                    let _ = std::fs::rename(e.path(), dest);
                }
            }
            let _ = std::fs::remove_dir(sub);
        }
    } else {
        return Err(crate::error::AppError::InvalidInput(
            "Invalid world source: must be a directory or .zip file".into(),
        ));
    }
    if parse_level_dat(&target_dir.join("level.dat")).is_none() {
        return Err(AppError::InvalidInput("O arquivo não contém um mundo Minecraft válido. Os mundos existentes foram preservados.".into()));
    }
    std::fs::rename(&target_dir, &destination)?;
    Ok(destination)
}

#[cfg(test)]
mod live_world_import_tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn importing_the_same_world_creates_a_new_save_without_touching_the_active_one() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source/World");
        let game = root.path().join("game");
        std::fs::create_dir_all(&source).unwrap();
        let nbt = fastnbt::to_bytes(&serde_json::json!({"Data":{"LevelName":"Fixture"}})).unwrap();
        let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        gzip.write_all(&nbt).unwrap();
        let level = gzip.finish().unwrap();
        std::fs::write(source.join("level.dat"), &level).unwrap();
        let first = import_world_source(game.to_str().unwrap(), source.to_str().unwrap()).unwrap();
        std::fs::write(first.join("session.lock"), b"active session").unwrap();
        let second = import_world_source(game.to_str().unwrap(), source.to_str().unwrap()).unwrap();
        assert_ne!(first, second);
        let archive_path = root.path().join("download.zip");
        let mut archive = zip::ZipWriter::new(std::fs::File::create(&archive_path).unwrap());
        archive.start_file("World/level.dat", zip::write::SimpleFileOptions::default()).unwrap();
        archive.write_all(&level).unwrap();
        archive.start_file("World/region/r.0.0.mca", zip::write::SimpleFileOptions::default()).unwrap();
        archive.write_all(b"region fixture").unwrap();
        archive.finish().unwrap();
        let third = import_world_source(game.to_str().unwrap(), archive_path.to_str().unwrap()).unwrap();
        assert_ne!(first, third);
        assert_ne!(second, third);
        for folder in [&first, &second, &third] {
            assert_eq!(folder.parent(), Some(game.join("saves").as_path()));
            assert_eq!(std::fs::read(folder.join("level.dat")).unwrap(), level);
        }
        assert_eq!(std::fs::read(third.join("region/r.0.0.mca")).unwrap(), b"region fixture");
        assert_eq!(std::fs::read(first.join("session.lock")).unwrap(), b"active session");
        assert_eq!(std::fs::read_dir(game.join(".luxmc/world-imports")).unwrap().count(), 0);
    }

    #[test]
    fn invalid_worlds_never_appear_in_saves_and_staging_is_cleaned() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("invalid");
        let game = root.path().join("game");
        std::fs::create_dir(&source).unwrap();
        std::fs::write(source.join("level.dat"), b"not nbt").unwrap();
        assert!(import_world_source(game.to_str().unwrap(), source.to_str().unwrap()).is_err());
        assert_eq!(std::fs::read_dir(game.join("saves")).unwrap().count(), 0);
        assert_eq!(std::fs::read_dir(game.join(".luxmc/world-imports")).unwrap().count(), 0);
    }
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn instance_world_import(
    profileId: String,
    sourcePath: String,
) -> AppResult<WorldDetail> {
    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&profileId)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| {
            crate::error::AppError::NotFound(format!("profile {profileId} not found"))
        })?;

    let snapshots_base = std::path::PathBuf::from(&row.game_dir).join("snapshots");
    let game_dir = row.game_dir.clone();
    let target_dir = tokio::task::spawn_blocking(move || import_world_source(&game_dir, &sourcePath))
    .await
    .map_err(|error| crate::error::AppError::Internal(error.to_string()))??;

    inspect_world_dir(&target_dir, &snapshots_base)
        .ok_or_else(|| crate::error::AppError::InvalidInput("Failed to read imported world level.dat".into()))
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn instance_mod_toggle(
    profileId: String,
    fileName: String,
    enabled: bool,
) -> AppResult<String> {
    crate::commands::instance_lab::ensure_isolation_idle(&profileId)?;
    if fileName.is_empty() || fileName.contains("..") || fileName.contains('/') || fileName.contains('\\') {
        return Err(crate::error::AppError::InvalidInput("Invalid file name".into()));
    }

    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&profileId)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| crate::error::AppError::NotFound(format!("profile {profileId} not found")))?;

    let mods_dir = std::path::PathBuf::from(&row.game_dir).join("mods");
    let current_path = mods_dir.join(&fileName);

    let lower = fileName.to_ascii_lowercase();
    let new_name = if enabled {
        if lower.ends_with(".jar.disabled") {
            fileName[..fileName.len() - ".disabled".len()].to_string()
        } else {
            fileName.clone()
        }
    } else if lower.ends_with(".jar") {
        format!("{}.disabled", fileName)
    } else {
        fileName.clone()
    };

    let result_name = new_name.clone();
    tokio::task::spawn_blocking(move || -> AppResult<()> {
        let target_path = mods_dir.join(&new_name);
        if current_path.exists() && current_path != target_path {
            std::fs::rename(&current_path, &target_path)?;
        }
        Ok(())
    })
    .await
    .map_err(|error| crate::error::AppError::Internal(error.to_string()))??;

    Ok(result_name)
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn instance_mod_delete(
    profileId: String,
    fileName: String,
) -> AppResult<()> {
    crate::commands::instance_lab::ensure_isolation_idle(&profileId)?;
    if fileName.is_empty() || fileName.contains("..") || fileName.contains('/') || fileName.contains('\\') {
        return Err(crate::error::AppError::InvalidInput("Invalid file name".into()));
    }

    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&profileId)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| crate::error::AppError::NotFound(format!("profile {profileId} not found")))?;

    let game_dir = row.game_dir.clone();
    let reconcile_profile_id = profileId.clone();
    let alternate_dirs = alternate_content_dirs(&profileId);
    let delete_file_name = fileName.clone();
    tokio::task::spawn_blocking(move || -> AppResult<()> {
        let mods_dir = std::path::PathBuf::from(&game_dir).join("mods");
        remove_content_file(&mods_dir, &alternate_dirs, &delete_file_name)?;
        Ok(())
    })
    .await
    .map_err(|error| crate::error::AppError::Internal(error.to_string()))??;

    crate::db::schema::mods::delete_by_file_name_and_type(&db, &profileId, &fileName, "mod").await?;
    crate::db::schema::mods::reconcile_profile(
        &db,
        &reconcile_profile_id,
        &std::path::PathBuf::from(&row.game_dir).join("mods"),
    )
    .await?;
    Ok(())
}

fn alternate_content_dirs(profile_id: &str) -> Vec<std::path::PathBuf> {
    let mut dirs = Vec::new();
    if let Some(base) = directories::ProjectDirs::from("io", "github", "Luxmc") {
        dirs.push(base.data_dir().join("mods").join(profile_id));
        dirs.push(base.data_local_dir().join("mods").join(profile_id));
    }
    dirs
}

fn remove_content_file(
    primary_dir: &std::path::Path,
    alternate_dirs: &[std::path::PathBuf],
    file_name: &str,
) -> AppResult<bool> {
    if file_name.is_empty()
        || file_name.contains("..")
        || file_name.contains('/')
        || file_name.contains('\\')
    {
        return Err(crate::error::AppError::InvalidInput("Invalid file name".into()));
    }
    let mut candidates = vec![
        primary_dir.join(file_name),
        primary_dir.join(format!("{file_name}.disabled")),
    ];
    let mut allowed_dirs = vec![primary_dir.to_path_buf()];
    allowed_dirs.extend_from_slice(alternate_dirs);
    for dir in alternate_dirs {
        candidates.push(dir.join(file_name));
        candidates.push(dir.join(format!("{file_name}.disabled")));
    }
    let mut removed = false;
    for candidate in candidates {
        let Ok(canonical) = candidate.canonicalize() else { continue };
        if !canonical.is_file()
            || !allowed_dirs.iter().any(|dir| {
                dir.canonicalize()
                    .map(|root| canonical.starts_with(root))
                    .unwrap_or(false)
            })
        {
            continue;
        }
        std::fs::remove_file(&canonical)?;
        removed = true;
    }
    Ok(removed)
}

fn files_are_identical(first: &std::path::Path, second: &std::path::Path) -> AppResult<bool> {
    use sha1::{Digest, Sha1};
    if std::fs::metadata(first)?.len() != std::fs::metadata(second)?.len() {
        return Ok(false);
    }
    fn digest(path: &std::path::Path) -> std::io::Result<Vec<u8>> {
        use std::io::Read;
        let mut file = std::fs::File::open(path)?;
        let mut hasher = Sha1::new();
        let mut buffer = [0u8; 64 * 1024];
        loop {
            let read = file.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            hasher.update(&buffer[..read]);
        }
        Ok(hasher.finalize().to_vec())
    }
    Ok(digest(first)? == digest(second)?)
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn instance_mod_add(
    profileId: String,
    sourcePath: String,
) -> AppResult<String> {
    crate::commands::instance_lab::ensure_isolation_idle(&profileId)?;
    let src = std::path::PathBuf::from(&sourcePath);
    if !src.is_file() {
        return Err(crate::error::AppError::NotFound("Source file does not exist".into()));
    }
    if !src.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| ext.eq_ignore_ascii_case("jar")) {
        return Err(AppError::InvalidInput("Selecione um arquivo .jar de mod".into()));
    }
    let probe_path = src.clone();
    let (fabric, quilt, neoforge, forge) = tokio::task::spawn_blocking(move || -> AppResult<(bool, bool, bool, bool)> {
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&probe_path)?)
            .map_err(|_| AppError::InvalidInput("O arquivo .jar está corrompido ou não é um arquivo ZIP válido".into()))?;
        let fabric = archive.by_name("fabric.mod.json").is_ok();
        let quilt = archive.by_name("quilt.mod.json").is_ok();
        let neoforge = archive.by_name("META-INF/neoforge.mods.toml").is_ok();
        let forge = archive.by_name("META-INF/mods.toml").is_ok() || archive.by_name("mcmod.info").is_ok();
        Ok((fabric, quilt, neoforge, forge))
    })
    .await
    .map_err(|error| crate::error::AppError::Internal(error.to_string()))??;
    let has_metadata = fabric || quilt || neoforge || forge;

    let file_name = src
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| crate::error::AppError::InvalidInput("Invalid source filename".into()))?
        .to_string();

    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&profileId)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| crate::error::AppError::NotFound(format!("profile {profileId} not found")))?;
    if row.loader == "vanilla" {
        return Err(AppError::InvalidInput(
            "Instâncias Vanilla não carregam mods; escolha Fabric, Quilt, Forge ou NeoForge".into(),
        ));
    }
    if has_metadata {
        let compatible = match row.loader.as_str() {
            "fabric" | "legacyfabric" | "babric" => fabric,
            "quilt" => quilt || fabric,
            "forge" => forge,
            "neoforge" => neoforge || forge,
            _ => false,
        };
        if !compatible {
            return Err(AppError::InvalidInput(format!(
                "Este .jar é de outro loader; a instância usa {}.",
                row.loader
            )));
        }
    }

    let mods_dir = std::path::PathBuf::from(&row.game_dir).join("mods");
    let dest = mods_dir.join(&file_name);
    let identical = dest.exists() && files_are_identical(&src, &dest)?;
    let reconcile_dir = mods_dir.clone();
    let result_file_name = file_name.clone();
    tokio::task::spawn_blocking(move || -> AppResult<()> {
        if !mods_dir.exists() {
            std::fs::create_dir_all(&mods_dir)?;
        }

        if dest.exists() {
            if !identical {
                return Err(AppError::InvalidInput(format!(
                    "Já existe um arquivo chamado {file_name} com conteúdo diferente nesta instância."
                )));
            }
        } else if std::fs::hard_link(&src, &dest).is_err() {
            std::fs::copy(&src, &dest)?;
        }
        Ok(())
    })
    .await
    .map_err(|error| crate::error::AppError::Internal(error.to_string()))??;
    crate::db::schema::mods::reconcile_profile(&db, &profileId, &reconcile_dir).await?;

    Ok(result_file_name)
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn instance_mod_add_bytes(
    profileId: String,
    fileName: String,
    dataBase64: String,
) -> AppResult<String> {
    use base64::Engine as _;

    if fileName.is_empty()
        || fileName.contains("..")
        || fileName.contains('/')
        || fileName.contains('\\')
        || fileName.contains('\0')
    {
        return Err(AppError::InvalidInput("Invalid file name".into()));
    }
    if !fileName.to_ascii_lowercase().ends_with(".jar") {
        return Err(AppError::InvalidInput("Apenas ficheiros .jar podem ser importados".into()));
    }

    const MAX_BYTES: usize = 128 * 1024 * 1024;
    if dataBase64.len() > (MAX_BYTES / 3) * 4 + 8 {
        return Err(AppError::InvalidInput(
            "Ficheiro demasiado grande para importação por arrastar (máximo 128 MB)".into(),
        ));
    }

    let bytes = tokio::task::spawn_blocking(move || -> AppResult<Vec<u8>> {
        base64::engine::general_purpose::STANDARD
            .decode(dataBase64.as_bytes())
            .or_else(|_| base64::engine::general_purpose::STANDARD_NO_PAD.decode(dataBase64.as_bytes()))
            .map_err(|_| AppError::InvalidInput("Não foi possível ler o conteúdo do ficheiro".into()))
    })
    .await
    .map_err(|error| crate::error::AppError::Internal(error.to_string()))??;
    if bytes.is_empty() || bytes.len() > MAX_BYTES {
        return Err(AppError::InvalidInput(
            "Ficheiro vazio ou acima do limite de 128 MB".into(),
        ));
    }

    let dir = std::env::temp_dir().join(format!("luxmc-import-{}", Uuid::new_v4()));
    tokio::fs::create_dir_all(&dir).await?;
    let path = dir.join(&fileName);

    let result = match tokio::fs::write(&path, &bytes).await {
        Ok(()) => instance_mod_add(profileId, path.to_string_lossy().to_string()).await,
        Err(e) => Err(AppError::Io(e)),
    };

    let _ = tokio::fs::remove_dir_all(&dir).await;
    result
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn instance_mods_open_folder(
    profileId: String,
) -> AppResult<()> {
    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&profileId)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| crate::error::AppError::NotFound(format!("profile {profileId} not found")))?;

    let mods_dir = std::path::PathBuf::from(&row.game_dir).join("mods");
    open_folder_safe(&mods_dir)?;
    Ok(())
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn instance_pack_add(
    profileId: String,
    packType: String,
    sourcePath: String,
    worldName: Option<String>,
) -> AppResult<String> {
    let src = std::path::PathBuf::from(&sourcePath);
    if !src.is_file() {
        return Err(crate::error::AppError::NotFound("Source file does not exist".into()));
    }

    let file_name = src
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| crate::error::AppError::InvalidInput("Invalid source filename".into()))?
        .to_string();
    if file_name.contains("..") || file_name.contains('/') || file_name.contains('\\') {
        return Err(crate::error::AppError::InvalidInput("Invalid source filename".into()));
    }
    let extension = std::path::Path::new(&file_name)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase());
    match extension.as_deref() {
        Some("zip") | Some("jar") => {}
        _ => {
            return Err(crate::error::AppError::InvalidInput(
                "Packs devem ser ficheiros .zip ou .jar".into(),
            ))
        }
    }

    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&profileId)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| crate::error::AppError::NotFound(format!("profile {profileId} not found")))?;

    let folder_name = match packType.as_str() {
        "shaders" | "shaderpacks" => "shaderpacks",
        "datapacks" => "datapacks",
        _ => "resourcepacks",
    };

    let target_dir = if packType == "datapacks" { super::mods::datapack_directory(&row.game_dir, worldName.as_deref()).await? } else { std::path::PathBuf::from(&row.game_dir).join(folder_name) };
    let result_file_name = file_name.clone();
    tokio::task::spawn_blocking(move || -> AppResult<()> {

        if !target_dir.exists() {
            std::fs::create_dir_all(&target_dir)?;
        }

        let dest = target_dir.join(&file_name);
        std::fs::copy(&src, &dest)?;
        Ok(())
    })
    .await
    .map_err(|error| crate::error::AppError::Internal(error.to_string()))??;

    Ok(result_file_name)
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn instance_pack_delete(
    profileId: String,
    packType: String,
    fileName: String,
    worldName: Option<String>,
) -> AppResult<()> {
    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&profileId)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| crate::error::AppError::NotFound(format!("profile {profileId} not found")))?;

    let folder_name = match packType.as_str() {
        "shaders" | "shaderpacks" => "shaderpacks",
        "datapacks" => "datapacks",
        _ => "resourcepacks",
    };
    let content_type = match folder_name {
        "shaderpacks" => "shader",
        "datapacks" => "datapack",
        _ => "resourcepack",
    };

    if fileName.is_empty() || fileName.contains("..") || fileName.contains('/') || fileName.contains('\\') {
        return Err(crate::error::AppError::InvalidInput("Invalid file name".into()));
    }

    let pack_dir = if packType == "datapacks" { super::mods::datapack_directory(&row.game_dir, worldName.as_deref()).await? } else { std::path::PathBuf::from(&row.game_dir).join(folder_name) };
    let alternate_dirs = if packType == "datapacks" {
        Vec::new()
    } else {
        alternate_content_dirs(&profileId).into_iter().map(|dir| dir.join(folder_name)).collect()
    };
    let delete_file_name = fileName.clone();
    tokio::task::spawn_blocking(move || -> AppResult<()> {
        let target_path = pack_dir.join(&delete_file_name);
        crate::core::managed_skin::guard_change(&target_path)?;
        remove_content_file(&pack_dir, &alternate_dirs, &delete_file_name)?;
        Ok(())
    })
    .await
    .map_err(|error| crate::error::AppError::Internal(error.to_string()))??;

    crate::db::schema::mods::delete_by_file_name_and_type(&db, &profileId, &fileName, content_type).await?;
    Ok(())
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn instance_pack_open_folder(
    profileId: String,
    packType: String,
    worldName: Option<String>,
) -> AppResult<()> {
    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&profileId)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| crate::error::AppError::NotFound(format!("profile {profileId} not found")))?;

    let folder_name = match packType.as_str() {
        "shaders" | "shaderpacks" => "shaderpacks",
        "datapacks" => "datapacks",
        _ => "resourcepacks",
    };

    let target_dir = if packType == "datapacks" { super::mods::datapack_directory(&row.game_dir, worldName.as_deref()).await? } else { std::path::PathBuf::from(&row.game_dir).join(folder_name) };
    open_folder_safe(&target_dir)?;
    Ok(())
}

pub async fn instance_install_quick_pack_core(
    http: &reqwest::Client,
    profile_id: String,
    pack_type: String,
    project_id: String,
) -> AppResult<String> {
    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&profile_id)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| crate::error::AppError::NotFound(format!("profile {profile_id} not found")))?;

    let folder_name = match pack_type.as_str() {
        "shaders" | "shaderpacks" => "shaderpacks",
        "datapacks" => "datapacks",
        _ => "resourcepacks",
    };

    let target_dir = std::path::PathBuf::from(&row.game_dir).join(folder_name);
    tokio::fs::create_dir_all(&target_dir).await?;

    let version_url = format!("https://api.modrinth.com/v2/project/{}/version", project_id);
    let resp = http.get(&version_url)
        .header("User-Agent", "Luxmc/1.6.5")
        .timeout(std::time::Duration::from_secs(20))
        .send()
        .await
        .map_err(|e| crate::error::AppError::Internal(format!("Falha ao conectar com Modrinth: {e}")))?;

    let versions: serde_json::Value = resp.json().await
        .map_err(|e| crate::error::AppError::InvalidState(format!("Resposta inválida de versões: {e}")))?;

    let ver_list = versions.as_array()
        .ok_or_else(|| crate::error::AppError::NotFound("Nenhuma versão encontrada para este pacote".into()))?;

    let mut download_info: Option<(String, String)> = None;
    for ver in ver_list {
        if let Some(files) = ver.get("files").and_then(|f| f.as_array()) {
            for f in files {
                let url = f.get("url").and_then(|u| u.as_str()).unwrap_or("");
                let filename = f.get("filename").and_then(|n| n.as_str()).unwrap_or("");
                if !url.is_empty() && !filename.is_empty() {
                    download_info = Some((url.to_string(), filename.to_string()));
                    break;
                }
            }
        }
        if download_info.is_some() {
            break;
        }
    }

    let (dl_url, filename) = download_info
        .ok_or_else(|| crate::error::AppError::NotFound("Arquivo para download não encontrado".into()))?;

    let file_resp = http.get(&dl_url)
        .header("User-Agent", "Luxmc/1.6.5")
        .timeout(std::time::Duration::from_secs(60))
        .send()
        .await
        .map_err(|e| crate::error::AppError::Internal(format!("Falha no download: {e}")))?;

    let bytes = file_resp.bytes().await
        .map_err(|e| crate::error::AppError::Internal(format!("Falha ao ler dados do arquivo: {e}")))?;

    let dest = target_dir.join(&filename);
    tokio::fs::write(&dest, &bytes).await?;

    Ok(filename)
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn instance_install_quick_pack(
    state: State<'_, AppState>,
    profileId: String,
    packType: String,
    projectId: String,
) -> AppResult<String> {
    instance_install_quick_pack_core(&state.http, profileId, packType, projectId).await
}

#[cfg(test)]
mod modpack_integrity_tests {
    use super::*;
    use sha2::Digest;

    fn root() -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("luxmc-pack-test-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    fn entry(path: &str, bytes: &[u8]) -> MrpackFile {
        MrpackFile {
            path: path.into(), hashes: [("sha512".into(), format!("{:x}", sha2::Sha512::digest(bytes)))].into_iter().collect(),
            env: None, downloads: Vec::new(), file_size: Some(bytes.len() as u64),
        }
    }

    #[test]
    fn identical_modrinth_manifest_paths_are_downloaded_once() {
        let bytes = b"same mod archive";
        let mut files = vec![entry("mods/example.jar", bytes), entry("mods/EXAMPLE.jar", bytes)];

        assert_eq!(normalize_mrpack_files(&mut files).unwrap(), 1);
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].path, "mods/example.jar");
    }

    #[test]
    fn conflicting_modrinth_mod_paths_get_distinct_names_for_version_repair() {
        let mut files = vec![entry("mods/example.jar", b"older archive"), entry("mods/example.jar", b"newer archive")];

        assert_eq!(normalize_mrpack_files(&mut files).unwrap(), 0);
        assert_eq!(files.len(), 2);
        assert_ne!(files[0].path, files[1].path);
        assert!(files.iter().all(|file| file.path.starts_with("mods/") && file.path.ends_with(".jar")));
    }

    #[test]
    fn conflicting_non_modrinth_paths_are_rejected() {
        let mut files = vec![entry("config/example.json", b"first"), entry("config/example.json", b"second")];

        assert!(normalize_mrpack_files(&mut files).is_err());
    }

    #[test]
    fn duplicate_curseforge_ids_are_collapsed_and_colliding_names_are_preserved() {
        let mut files = vec![
            CfFile { project_id: 1, file_id: 10 },
            CfFile { project_id: 1, file_id: 10 },
            CfFile { project_id: 2, file_id: 20 },
        ];
        assert_eq!(deduplicate_curseforge_files(&mut files).unwrap(), 1);

        let info = |id, mod_id| crate::core::mods::curseforge::CurseForgeFileInfo {
            id, mod_id, file_name: "shared.jar".into(), download_url: None, size: None, sha1: None,
        };
        let names = unique_curseforge_file_names(
            &files,
            [(10, info(10, 1)), (20, info(20, 2))].into_iter().collect(),
        );
        assert_eq!(names.len(), 2);
        assert_ne!(names[&10].file_name, names[&20].file_name);
    }

    #[tokio::test]
    async fn repair_does_not_skip_integrity_for_populated_mods_directory() {
        let root = root();
        std::fs::create_dir_all(root.join("mods")).unwrap();
        for index in 0..6 { std::fs::write(root.join(format!("mods/other-{index}.jar")), b"unrelated").unwrap(); }
        std::fs::create_dir_all(root.join(".luxmc")).unwrap();
        std::fs::write(root.join(".luxmc/overrides.json"), serde_json::to_vec(&vec![entry("mods/missing.jar", b"expected")]).unwrap()).unwrap();
        let profile: ProfileRow = serde_json::from_value(serde_json::json!({
            "id": "integrity", "name": "Integrity", "icon": "default", "mcVersion": "1.20.1", "loader": "fabric",
            "fullscreen": false, "gameDir": root, "createdAt": chrono::Utc::now(), "updatedAt": chrono::Utc::now()
        })).unwrap();
        assert!(heal_modpack(&AppState::default(), &profile).await.is_err());
        assert_eq!(std::fs::read_dir(root.join("mods")).unwrap().count(), 6);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[tokio::test]
    async fn preserves_disabled_mods_and_restores_override_bytes() {
        let root = root();
        let bytes = b"the exact override jar bytes";
        std::fs::create_dir_all(root.join("mods")).unwrap();
        std::fs::write(root.join("mods/a.jar"), bytes).unwrap();
        record_override_jars(&root, &["mods/a.jar".into()].into_iter().collect()).await.unwrap();
        std::fs::rename(root.join("mods/a.jar"), root.join("mods/a.jar.disabled")).unwrap();
        let client = crate::core::mods::pack_download::client().unwrap();
        ensure_mrpack_file(&client, &root, &entry("mods/a.jar", bytes), None).await.unwrap();
        assert!(!root.join("mods/a.jar").exists());
        std::fs::write(root.join("mods/a.jar.disabled"), b"").unwrap();
        ensure_mrpack_file(&client, &root, &entry("mods/a.jar", bytes), None).await.unwrap();
        assert_eq!(std::fs::read(root.join("mods/a.jar.disabled")).unwrap(), bytes);
        assert!(!root.join("mods/a.jar").exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn unrelated_jars_cannot_satisfy_a_missing_manifest_entry() {
        let root = root();
        std::fs::create_dir_all(root.join("mods")).unwrap();
        std::fs::write(root.join("mods/library-extra.jar"), b"unrelated").unwrap();
        std::fs::write(root.join("mods/library-helper.jar"), b"unrelated").unwrap();
        let client = crate::core::mods::pack_download::client().unwrap();
        assert!(ensure_mrpack_file(&client, &root, &entry("mods/library.jar", b"expected"), None).await.is_err());
        assert!(root.join("mods/library-extra.jar").exists());
        assert!(root.join("mods/library-helper.jar").exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn cancellation_prevents_writes_and_reserved_metadata_is_rejected() {
        let root = root();
        let cancel = std::sync::atomic::AtomicBool::new(true);
        let client = crate::core::mods::pack_download::client().unwrap();
        assert!(ensure_mrpack_file(&client, &root, &entry("mods/a.jar", b"valid"), Some(&cancel)).await.is_err());
        assert!(!root.join("mods").exists());
        for path in [".luxmc/overrides.json", "manifest.json", "MODRINTH.INDEX.JSON", "mods/../../escape"] {
            assert!(validate_pack_entry(path).is_err());
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn prominence_addons_use_only_published_ftb_links() {
        let config = "[executable_action_instance:a][action_type:openlink] = https://www.curseforge.com/api/v1/mods/438496/files/6431736/download\n[executable_action_instance:b][action_type:openlink] = https://www.curseforge.com/api/v1/mods/438496/files/6431736/download\n[executable_action_instance:c][action_type:openlink] = https://untrusted.invalid/api/v1/mods/438495/files/6164052/download\n[executable_action_instance:d][action_type:openlink] = https://www.curseforge.com/api/v1/mods/123/files/456/download";
        let files = prominence_ftb_files("Prominence II", config);
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].project_id, 438496);
        assert_eq!(files[0].file_id, 6431736);
        assert!(prominence_ftb_files("Another pack", config).is_empty());
    }

    #[test]
    fn curseforge_manifest_roundtrip_preserves_ids_and_loader() {
        let manifest: CfManifest = serde_json::from_str(r#"{"minecraft":{"version":"1.20.1","modLoaders":[{"id":"forge-47.2.0"}]},"files":[{"projectID":42,"fileID":1234}]}"#).unwrap();
        let serialized = serde_json::to_value(&manifest).unwrap();
        assert_eq!(serialized["files"][0]["projectID"], 42);
        let legacy: CfManifest = serde_json::from_str(r#"{"minecraft":{"mod_loaders":[{"id":"fabric-0.16.0"}]},"files":[{"project_id":42,"file_id":1234}]}"#).unwrap();
        assert_eq!(legacy.files[0].file_id, 1234);
        assert_eq!(legacy.minecraft.mod_loaders[0].id, "fabric-0.16.0");
    }

    #[test]
    fn pack_targets_require_explicit_valid_versions_and_one_loader() {
        for (dependencies, expected) in [
            (serde_json::json!({"minecraft":"26.3","fabric-loader":"0.19.5"}), "fabric"),
            (serde_json::json!({"minecraft":"1.12.2","forge":"14.23.5.2860"}), "forge"),
            (serde_json::json!({"minecraft":"1.21.1","neoforge":"21.1.1"}), "neoforge"),
            (serde_json::json!({"minecraft":"1.20.1","quilt-loader":"0.28.0"}), "quilt"),
            (serde_json::json!({"minecraft":"3D Shareware v1.34"}), "vanilla"),
        ] {
            let manifest: MrpackManifest = serde_json::from_value(serde_json::json!({"game":"minecraft","dependencies":dependencies})).unwrap();
            assert_eq!(mrpack_target(&manifest).unwrap().1,expected);
        }
        for dependencies in [
            serde_json::json!({}), serde_json::json!({"minecraft":null}), serde_json::json!({"minecraft":"../../escape"}),
            serde_json::json!({"minecraft":"1.20.1","forge":"47.2.0","fabric-loader":"0.16.0"}),
            serde_json::json!({"minecraft":"1.20.1","fabric":"0.15.0","fabric-loader":"0.16.0"}),
            serde_json::json!({"minecraft":"1.20.1","forge":{}}),
        ] {
            let manifest: MrpackManifest = serde_json::from_value(serde_json::json!({"game":"minecraft","dependencies":dependencies})).unwrap();
            assert!(mrpack_target(&manifest).is_err());
        }
        let manifest: CfManifest = serde_json::from_value(serde_json::json!({"minecraft":{"version":"1.12.2","modLoaders":[{"id":"forge-14.23.5.2860"}]}})).unwrap();
        assert_eq!(curseforge_target(&manifest,"26.3","fabric").unwrap(),("1.12.2".into(),"forge".into(),"14.23.5.2860".into()));
        let vanilla: CfManifest = serde_json::from_value(serde_json::json!({})).unwrap();
        assert_eq!(curseforge_target(&vanilla,"26.3","").unwrap().1,"vanilla");
        assert!(curseforge_target(&vanilla,"","").is_err());
        let ambiguous: CfManifest = serde_json::from_value(serde_json::json!({"minecraft":{"version":"1.20.1","modLoaders":[{"id":"forge-47.2.0"},{"id":"fabric-0.16.0"}]}})).unwrap();
        assert!(curseforge_target(&ambiguous,"","").is_err());
    }
}

async fn resumable_import_id(path: &str, name: &str) -> AppResult<String> {
    use sha2::Digest;
    let source = tokio::fs::canonicalize(path).await?;
    let meta = tokio::fs::metadata(&source).await?;
    let resume_job = source.file_stem().and_then(|value|value.to_str()).is_some_and(|value|Uuid::parse_str(value).is_ok());
    let fingerprint = if resume_job {format!("{}:{name}",source.display())} else {format!("{}:{name}:{}:{:?}",source.display(),meta.len(),meta.modified())};
    let key = format!("{:x}",sha2::Sha256::digest(fingerprint.as_bytes()));
    let base = directories::ProjectDirs::from("io","github","Luxmc").ok_or_else(|| crate::error::AppError::InvalidState("Cache indisponível".into()))?;
    let folder = base.cache_dir().join("installation-jobs");
    tokio::fs::create_dir_all(&folder).await?;
    let marker = folder.join(key);
    let db = crate::db::shared_db().await?;
    if let Ok(id) = tokio::fs::read_to_string(&marker).await {
        if Uuid::parse_str(&id).is_ok() && (resume_job || sqlx::query_scalar::<_,i64>("SELECT COUNT(*) FROM profiles WHERE id = ?").bind(&id).fetch_one(db.pool()).await? == 0) { return Ok(id); }
    }
    let id = Uuid::new_v4().to_string();
    crate::core::mods::pack_download::atomic_write(&marker,id.as_bytes()).await?;
    Ok(id)
}
