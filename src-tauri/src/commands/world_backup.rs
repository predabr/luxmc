use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldBackupEntry {
    pub file_name: String,
    pub file_path: String,
    pub size_bytes: u64,
    pub created_at: String,
    pub world_name: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldBackupSettings {
    pub enabled: bool,
    pub retention_count: u32,
}

impl Default for WorldBackupSettings {
    fn default() -> Self {
        Self { enabled: false, retention_count: 5 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldRestoreResult {
    pub world_name: String,
    pub restored_file_name: String,
    pub safety_backup: Option<WorldBackupEntry>,
}

pub fn backup_settings_from_value(value: &serde_json::Value) -> WorldBackupSettings {
    WorldBackupSettings {
        enabled: value["autoBackup"] == true,
        retention_count: value["backupRetentionCount"].as_u64().map(|n| n.clamp(1, 50) as u32).unwrap_or(5),
    }
}

async fn backup_settings() -> WorldBackupSettings {
    crate::commands::settings::settings_get().await.map(|value| backup_settings_from_value(&value)).unwrap_or_default()
}

#[tauri::command]
pub async fn world_backup_settings_get() -> AppResult<WorldBackupSettings> {
    Ok(backup_settings_from_value(&crate::commands::settings::settings_get().await?))
}

#[tauri::command]
pub async fn world_backup_settings_set(enabled: bool, retention_count: u32) -> AppResult<WorldBackupSettings> {
    let settings = WorldBackupSettings { enabled, retention_count: retention_count.clamp(1, 50) };
    crate::commands::settings::settings_set(serde_json::json!({
        "autoBackup": settings.enabled,
        "backupRetentionCount": settings.retention_count,
    })).await?;
    Ok(settings)
}

pub fn retention_victims(entries: &[WorldBackupEntry], keep_per_world: u32, protected: Option<&str>) -> std::collections::HashSet<String> {
    let keep = keep_per_world.max(1) as usize;
    let mut kept: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    let mut victims = std::collections::HashSet::new();
    for entry in entries {
        if Some(entry.file_name.as_str()) == protected {
            continue;
        }
        let count = kept.entry(entry.world_name.as_str()).or_insert(0);
        if *count < keep {
            *count += 1;
        } else {
            victims.insert(entry.file_name.clone());
        }
    }
    victims
}

async fn prune_retention(entries: &[WorldBackupEntry], keep_per_world: u32, protected: Option<&str>) -> usize {
    let victims = retention_victims(entries, keep_per_world, protected);
    let mut removed = 0;
    for entry in entries.iter().filter(|entry| victims.contains(&entry.file_name)) {
        if tokio::fs::remove_file(&entry.file_path).await.is_ok() {
            removed += 1;
        }
    }
    removed
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn instance_backup_world(state: tauri::State<'_,crate::state::AppState>, profileId: String, worldFolder: String) -> AppResult<WorldBackupEntry> {
    let _guard=state.launch_lock.try_lock().map_err(|_|AppError::InvalidState("Aguarde a preparação do Minecraft terminar".into()))?;
    instance_backup_world_core(profileId,worldFolder).await
}

#[allow(non_snake_case)]
pub async fn instance_backup_world_core(profileId: String, worldFolder: String) -> AppResult<WorldBackupEntry> {
    instance_backup_world_core_protected(profileId, worldFolder, None).await
}

#[allow(non_snake_case)]
async fn instance_backup_world_core_protected(profileId: String, worldFolder: String, protected: Option<&str>) -> AppResult<WorldBackupEntry> {
    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, crate::db::models::ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&profileId)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| AppError::NotFound(format!("profile {profileId} not found")))?;

    let saves_dir = PathBuf::from(&row.game_dir).join("saves");
    if crate::core::launcher::get_active_game_pid() != 0 { return Err(AppError::InvalidState("Feche o Minecraft antes de criar um backup consistente".into())); }
    let world_dir = crate::core::instance_paths::resolve_within(&saves_dir, &worldFolder)?;
    if !world_dir.is_dir() {
        return Err(AppError::NotFound("Pasta do mundo não encontrada".into()));
    }

    let backups_dir = PathBuf::from(&row.game_dir).join("backups_luxmc");
    tokio::fs::create_dir_all(&backups_dir).await?;

    let now_str = chrono::Local::now().format("%Y%m%d_%H%M%S%.9f").to_string();
    let zip_name = format!("{}_{}.zip", worldFolder, now_str);
    let zip_dest = backups_dir.join(&zip_name);

    let zip_dest_result = zip_dest.clone();
    let size_bytes = tokio::task::spawn_blocking(move || -> AppResult<u64> {
        let temporary = zip_dest.with_extension("zip.partial");
        let file = std::fs::File::create(&temporary)
            .map_err(|e| AppError::Internal(format!("Falha ao criar arquivo de backup: {e}")))?;
        let mut zip = zip::ZipWriter::new(file);

        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);

        add_folder_to_zip(&mut zip, &world_dir, "", options)?;
        zip.finish().map_err(|e| AppError::Internal(e.to_string()))?;
        std::fs::rename(&temporary,&zip_dest)?;

        Ok(std::fs::metadata(&zip_dest).map(|m| m.len()).unwrap_or(0))
    })
    .await
    .map_err(|error| AppError::Internal(error.to_string()))??;

    let settings = backup_settings().await;
    if let Ok(entries) = instance_list_world_backups(profileId.clone()).await {
        let own: Vec<WorldBackupEntry> = entries.into_iter().filter(|entry| entry.world_name == worldFolder).collect();
        prune_retention(&own, settings.retention_count, protected).await;
    }

    Ok(WorldBackupEntry {
        file_name: zip_name,
        file_path: zip_dest_result.to_string_lossy().to_string(),
        size_bytes,
        created_at: chrono::Local::now().format("%d/%m/%Y %H:%M").to_string(),
        world_name: worldFolder,
    })
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn instance_list_world_backups(
    profileId: String,
) -> AppResult<Vec<WorldBackupEntry>> {
    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, crate::db::models::ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&profileId)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| AppError::NotFound(format!("profile {profileId} not found")))?;

    let backups_dir = PathBuf::from(&row.game_dir).join("backups_luxmc");
    if !backups_dir.exists() {
        return Ok(Vec::new());
    }

    let mut result = Vec::new();
    if let Ok(mut entries) = tokio::fs::read_dir(&backups_dir).await {
        while let Ok(Some(entry)) = entries.next_entry().await {
            let path = entry.path();
            if path.extension().map_or(false, |e| e == "zip") {
                let name = entry.file_name().to_string_lossy().to_string();
                let meta = entry.metadata().await.ok();
                let size_bytes = meta.as_ref().map(|m| m.len()).unwrap_or(0);
                let created_at = meta
                    .and_then(|m| m.created().or_else(|_| m.modified()).ok())
                    .map(|st| chrono::DateTime::<chrono::Local>::from(st).format("%d/%m/%Y %H:%M").to_string())
                    .unwrap_or_else(|| "Recente".into());

                let world_name = name.rsplitn(3,'_').last().unwrap_or(&name).to_string();
                result.push(WorldBackupEntry {
                    file_name: name,
                    file_path: path.to_string_lossy().to_string(),
                    size_bytes,
                    created_at,
                    world_name,
                });
            }
        }
    }

    let timestamp=|name: &str| { let parts: Vec<_>=name.trim_end_matches(".zip").rsplitn(3,'_').collect(); format!("{}_{}",parts.get(1).unwrap_or(&""),parts.first().unwrap_or(&"")) };
    result.sort_by(|a,b| timestamp(&b.file_name).cmp(&timestamp(&a.file_name)));
    Ok(result)
}

fn add_folder_to_zip(
    zip: &mut zip::ZipWriter<std::fs::File>,
    dir: &std::path::Path,
    prefix: &str,
    options: zip::write::SimpleFileOptions,
) -> AppResult<()> {

    let listing = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) => return Err(e.into()),
    };
    {
        let entries = listing;
        for entry in entries {
            let entry = entry?;
            let path = entry.path();
            if entry.file_type()?.is_symlink() { return Err(AppError::InvalidInput("O mundo contém um link simbólico; backup interrompido".into())); }
            let name = entry.file_name().to_string_lossy().to_string();
            let zip_path = if prefix.is_empty() {
                name.clone()
            } else {
                format!("{}/{}", prefix, name)
            };

            if path.is_dir() {
                add_folder_to_zip(zip, &path, &zip_path, options)?;
            } else if path.is_file() {
                zip.start_file(&zip_path, options)?;
                std::io::copy(&mut std::fs::File::open(&path)?,zip)?;
            }
        }
    }
    Ok(())
}

pub async fn automatic(profile_id: &str) -> AppResult<Vec<WorldBackupEntry>> {
    let settings = backup_settings_from_value(&crate::commands::settings::settings_get().await?);
    if !settings.enabled { return Ok(Vec::new()); }
    backup_all_worlds(profile_id, true).await
}

#[tauri::command]
pub async fn instance_backup_all_worlds(state: tauri::State<'_, crate::state::AppState>, profile_id: String) -> AppResult<Vec<WorldBackupEntry>> {
    let _guard = state.launch_lock.try_lock().map_err(|_| AppError::InvalidState("Aguarde a preparação do Minecraft terminar".into()))?;
    backup_all_worlds(&profile_id, false).await
}

async fn backup_all_worlds(profile_id: &str, only_stale: bool) -> AppResult<Vec<WorldBackupEntry>> {
    let settings = backup_settings().await;
    let db = crate::db::shared_db().await?;
    let game_dir: String = sqlx::query_scalar("SELECT game_dir FROM profiles WHERE id = ?").bind(profile_id).fetch_one(db.pool()).await?;
    let saves = PathBuf::from(&game_dir).join("saves");
    if !saves.is_dir() { return Ok(Vec::new()); }
    let existing = instance_list_world_backups(profile_id.into()).await?;
    let mut created = Vec::new();
    let mut first_error: Option<AppError> = None;
    let mut worlds = tokio::fs::read_dir(&saves).await?;
    while let Some(world) = worlds.next_entry().await? {
        if !world.file_type().await?.is_dir() || !world.path().join("level.dat").is_file() { continue; }
        let name = world.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') { continue; }
        let recent = existing.iter().filter(|backup| backup.world_name == name).any(|backup| std::fs::metadata(&backup.file_path).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|elapsed| elapsed.as_secs() < 86400));
        if only_stale && recent { continue; }
        match instance_backup_world_core(profile_id.into(), name).await {
            Ok(entry) => created.push(entry),
            Err(error) => { if first_error.is_none() { first_error = Some(error); } }
        }
    }
    let entries = instance_list_world_backups(profile_id.into()).await?;
    prune_retention(&entries, settings.retention_count, None).await;
    let raw = crate::commands::settings::settings_get().await.unwrap_or_default();
    let limit = raw["backupLimitGb"].as_u64().unwrap_or(5).clamp(1, 100) * 1024 * 1024 * 1024;
    let entries = instance_list_world_backups(profile_id.into()).await?;
    let mut size: u64 = entries.iter().map(|entry| entry.size_bytes).sum();
    let mut newest = std::collections::HashSet::new();
    let protected: std::collections::HashSet<String> = entries.iter().filter(|entry| newest.insert(entry.world_name.clone())).map(|entry| entry.file_name.clone()).collect();
    for entry in entries.iter().rev() {
        if size <= limit { break; }
        if protected.contains(&entry.file_name) { continue; }
        if tokio::fs::remove_file(&entry.file_path).await.is_ok() {
            size = size.saturating_sub(entry.size_bytes);
        }
    }
    match first_error {
        Some(error) => Err(error),
        None => Ok(created),
    }
}

#[tauri::command]
pub async fn world_backup_delete(profile_id: String, file_name: String) -> AppResult<()> {
    let entries = instance_list_world_backups(profile_id).await?;
    let entry = entries
        .into_iter()
        .find(|entry| entry.file_name == file_name)
        .ok_or_else(|| AppError::NotFound("Backup não encontrado".into()))?;
    tokio::fs::remove_file(&entry.file_path).await?;
    Ok(())
}

#[tauri::command]
pub async fn world_restore(state: tauri::State<'_,crate::state::AppState>,profile_id: String, file_name: String) -> AppResult<WorldRestoreResult> {
    let _guard=state.launch_lock.try_lock().map_err(|_|AppError::InvalidState("Aguarde a preparação do Minecraft terminar".into()))?;
    world_restore_core(profile_id,file_name).await
}

pub async fn world_restore_core(profile_id: String, file_name: String) -> AppResult<WorldRestoreResult> {
    if crate::core::launcher::get_active_game_pid() != 0 { return Err(AppError::InvalidState("Feche o Minecraft antes de restaurar".into())); }
    let entries = instance_list_world_backups(profile_id.clone()).await?;
    let entry = entries.into_iter().find(|entry| entry.file_name == file_name).ok_or_else(|| AppError::NotFound("Backup não encontrado".into()))?;
    let db = crate::db::shared_db().await?;
    let game_dir: String = sqlx::query_scalar("SELECT game_dir FROM profiles WHERE id = ?").bind(&profile_id).fetch_one(db.pool()).await?;
    let saves = PathBuf::from(&game_dir).join("saves");
    let world = crate::core::instance_paths::resolve_within(&saves,&entry.world_name)?;
    let staging = saves.join(format!(".restore-{}",uuid::Uuid::new_v4()));
    tokio::fs::create_dir_all(&staging).await?;
    let staging_copy = staging.clone();
    let backup_path = entry.file_path.clone();
    let extracted = tokio::task::spawn_blocking(move || -> AppResult<()> {
        extract_backup(std::path::Path::new(&backup_path),&staging_copy)?;
        Ok(())
    }).await.map_err(|e| AppError::Internal(e.to_string()))?;
    if let Err(error) = extracted { let _ = tokio::fs::remove_dir_all(&staging).await; return Err(error); }
    if crate::core::launcher::get_active_game_pid() != 0 { let _ = tokio::fs::remove_dir_all(&staging).await; return Err(AppError::InvalidState("O Minecraft foi aberto durante a restauração; feche-o e tente novamente".into())); }
    let safety_backup = if world.is_dir() {
        match instance_backup_world_core_protected(profile_id.clone(), entry.world_name.clone(), Some(&entry.file_name)).await {
            Ok(backup) => Some(backup),
            Err(error) => {
                let _ = tokio::fs::remove_dir_all(&staging).await;
                return Err(AppError::Internal(format!("Restauração cancelada: não foi possível criar o backup de segurança do mundo atual ({error}). O mundo atual não foi alterado.")));
            }
        }
    } else { None };
    let previous = saves.join(format!(".before-restore-{}",uuid::Uuid::new_v4()));
    let had_world = world.exists();
    if had_world {
        if let Err(error) = tokio::fs::rename(&world,&previous).await { let _ = tokio::fs::remove_dir_all(&staging).await; return Err(error.into()); }
    }
    if let Err(error) = tokio::fs::rename(&staging,&world).await { if had_world { let _ = tokio::fs::rename(&previous,&world).await; } return Err(error.into()); }
    if had_world {
        if let Err(error) = tokio::fs::remove_dir_all(&previous).await {
            tracing::warn!(error = %error, path = %previous.display(), "Restored world kept its pre-restore folder; safety backup zip exists");
        }
    }
    Ok(WorldRestoreResult { world_name: entry.world_name.clone(), restored_file_name: entry.file_name.clone(), safety_backup })
}

fn extract_backup(source: &std::path::Path, staging: &std::path::Path) -> AppResult<()> {
        let mut archive = zip::ZipArchive::new(std::fs::File::open(source)?)?;
        let mut total = 0u64;
        for index in 0..archive.len() {
            let mut file = archive.by_index(index)?;
            if file.unix_mode().is_some_and(|mode| mode & 0o170000 == 0o120000) { return Err(AppError::InvalidInput("Link simbólico no backup".into())); }
            total = total.saturating_add(file.size());
            if total > 32 * 1024 * 1024 * 1024 { return Err(AppError::InvalidInput("Backup descompactado acima de 32 GiB".into())); }
            let target = crate::core::mods::pack_download::destination(staging,&file.name().unwrap_or_default())?;
            if file.is_dir() { std::fs::create_dir_all(target)?; }
            else { if let Some(parent) = target.parent() { std::fs::create_dir_all(parent)?; } std::io::copy(&mut file,&mut std::fs::File::create(target)?)?; }
        }
        if !staging.join("level.dat").is_file() { return Err(AppError::InvalidInput("O backup não contém level.dat".into())); }
    Ok(())
}

#[cfg(test)]
mod tests {
    fn entry(world: &str, stamp: &str) -> super::WorldBackupEntry {
        super::WorldBackupEntry {
            file_name: format!("{world}_{stamp}.zip"),
            file_path: format!("/backups/{world}_{stamp}.zip"),
            size_bytes: 1,
            created_at: String::new(),
            world_name: world.into(),
        }
    }

    #[test]
    fn retention_keeps_newest_n_per_world_independently() {
        let entries = vec![
            entry("Alpha", "20260103_100000"),
            entry("Beta", "20260103_090000"),
            entry("Alpha", "20260102_100000"),
            entry("Alpha", "20260101_100000"),
            entry("Beta", "20260101_090000"),
        ];
        let victims = super::retention_victims(&entries, 2, None);
        assert_eq!(victims.len(), 1);
        assert!(victims.contains("Alpha_20260101_100000.zip"));
        assert!(super::retention_victims(&entries, 5, None).is_empty());
        let victims = super::retention_victims(&entries, 1, None);
        assert_eq!(victims.len(), 3);
        assert!(!victims.contains("Alpha_20260103_100000.zip"));
        assert!(!victims.contains("Beta_20260103_090000.zip"));
    }

    #[test]
    fn retention_never_deletes_protected_or_newest() {
        let entries = vec![
            entry("Alpha", "20260103_100000"),
            entry("Alpha", "20260102_100000"),
            entry("Alpha", "20260101_100000"),
        ];
        let victims = super::retention_victims(&entries, 1, Some("Alpha_20260101_100000.zip"));
        assert_eq!(victims.len(), 1);
        assert!(victims.contains("Alpha_20260102_100000.zip"));
        assert_eq!(super::retention_victims(&entries, 0, None).len(), 2);
    }

    #[test]
    fn backup_settings_parse_defaults_and_clamps() {
        let defaults = super::backup_settings_from_value(&serde_json::Value::Null);
        assert!(!defaults.enabled);
        assert_eq!(defaults.retention_count, 5);
        let parsed = super::backup_settings_from_value(&serde_json::json!({"autoBackup": true, "backupRetentionCount": 12}));
        assert!(parsed.enabled);
        assert_eq!(parsed.retention_count, 12);
        assert_eq!(super::backup_settings_from_value(&serde_json::json!({"backupRetentionCount": 0})).retention_count, 1);
        assert_eq!(super::backup_settings_from_value(&serde_json::json!({"backupRetentionCount": 999})).retention_count, 50);
        assert_eq!(super::backup_settings_from_value(&serde_json::json!({"backupRetentionCount": "x"})).retention_count, 5);
    }

    #[tokio::test]
    async fn prune_retention_removes_only_victim_files() {
        let root = std::env::temp_dir().join(format!("luxmc-retention-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let mut entries = Vec::new();
        for stamp in ["20260103_100000", "20260102_100000", "20260101_100000"] {
            let mut e = entry("Alpha", stamp);
            e.file_path = root.join(&e.file_name).to_string_lossy().into_owned();
            std::fs::write(&e.file_path, b"zip").unwrap();
            entries.push(e);
        }
        let removed = super::prune_retention(&entries, 2, None).await;
        assert_eq!(removed, 1);
        assert!(root.join("Alpha_20260103_100000.zip").exists());
        assert!(root.join("Alpha_20260102_100000.zip").exists());
        assert!(!root.join("Alpha_20260101_100000.zip").exists());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn roundtrip_keeps_nested_world_files_and_rejects_traversal() {
        use std::io::Write;
        let root=std::env::temp_dir().join(format!("luxmc-world-{}",uuid::Uuid::new_v4()));
        let world=root.join("world");let staging=root.join("restored");
        std::fs::create_dir_all(world.join("region")).unwrap();std::fs::create_dir_all(&staging).unwrap();
        std::fs::write(world.join("level.dat"),b"world metadata").unwrap();std::fs::write(world.join("region/r.0.0.mca"),b"world data").unwrap();
        let archive=root.join("backup.zip");let mut writer=zip::ZipWriter::new(std::fs::File::create(&archive).unwrap());
        super::add_folder_to_zip(&mut writer,&world,"",zip::write::SimpleFileOptions::default()).unwrap();writer.finish().unwrap();
        super::extract_backup(&archive,&staging).unwrap();assert_eq!(std::fs::read(staging.join("region/r.0.0.mca")).unwrap(),b"world data");assert_eq!(std::fs::read(world.join("level.dat")).unwrap(),b"world metadata");
        let attack=root.join("attack.zip");let mut writer=zip::ZipWriter::new(std::fs::File::create(&attack).unwrap());writer.start_file("../escape.txt",zip::write::SimpleFileOptions::default()).unwrap();writer.write_all(b"escape").unwrap();writer.finish().unwrap();
        assert!(super::extract_backup(&attack,&staging).is_err());assert!(!root.join("escape.txt").exists());std::fs::remove_dir_all(root).unwrap();
    }
}
