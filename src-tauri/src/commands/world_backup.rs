use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const MANIFEST_NAME: &str = ".luxmc-backup-manifest.json";
const MANIFEST_SCHEMA: u32 = 1;
const IO_BUFFER: usize = 256 * 1024;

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

async fn prune_retention_victims(entries: &[WorldBackupEntry], keep_per_world: u32, protected: Option<&str>) -> HashSet<String> {
    let victims = retention_victims(entries, keep_per_world, protected);
    let mut removed = HashSet::new();
    for entry in entries.iter().filter(|entry| victims.contains(&entry.file_name)) {
        if tokio::fs::remove_file(&entry.file_path).await.is_ok() {
            removed.insert(entry.file_name.clone());
        }
    }
    removed
}

async fn prune_retention(entries: &[WorldBackupEntry], keep_per_world: u32, protected: Option<&str>) -> usize {
    prune_retention_victims(entries, keep_per_world, protected).await.len()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WorldFile {
    path: String,
    size: u64,
    modified_ns: u64,
    #[serde(skip)]
    absolute: PathBuf,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BackupManifest {
    schema: u32,
    world: String,
    files: Vec<WorldFile>,
}

#[derive(Debug, Default)]
struct BackupStats {
    reused_files: usize,
    copied_files: usize,
    reused_bytes: u64,
    copied_bytes: u64,
    size_bytes: u64,
}

fn modified_ns(metadata: &std::fs::Metadata) -> u64 {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_nanos().min(u64::MAX as u128) as u64)
        .unwrap_or(0)
}

fn scan_world(world_dir: &Path) -> AppResult<Vec<WorldFile>> {
    let mut files = Vec::new();
    let mut stack = vec![(world_dir.to_path_buf(), String::new())];
    while let Some((dir, prefix)) = stack.pop() {
        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
            let file_type = entry.file_type()?;
            if file_type.is_symlink() {
                return Err(AppError::InvalidInput("O mundo contém um link simbólico; backup interrompido".into()));
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let relative = if prefix.is_empty() { name.clone() } else { format!("{prefix}/{name}") };
            if file_type.is_dir() {
                stack.push((entry.path(), relative));
            } else if file_type.is_file() {
                if relative == MANIFEST_NAME {
                    continue;
                }
                let metadata = entry.metadata()?;
                files.push(WorldFile {
                    path: relative,
                    size: metadata.len(),
                    modified_ns: modified_ns(&metadata),
                    absolute: entry.path(),
                });
            }
        }
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}

fn read_manifest(archive_path: &Path, world: &str) -> Option<BackupManifest> {
    let file = std::fs::File::open(archive_path).ok()?;
    let mut archive = zip::ZipArchive::new(std::io::BufReader::with_capacity(IO_BUFFER, file)).ok()?;
    let mut entry = archive.by_name(MANIFEST_NAME).ok()?;
    if entry.size() > 64 * 1024 * 1024 {
        return None;
    }
    let mut bytes = Vec::with_capacity(entry.size() as usize);
    entry.read_to_end(&mut bytes).ok()?;
    let manifest: BackupManifest = serde_json::from_slice(&bytes).ok()?;
    (manifest.schema == MANIFEST_SCHEMA && manifest.world == world).then_some(manifest)
}

fn unchanged_since(scan: &[WorldFile], manifest: &BackupManifest) -> bool {
    scan.len() == manifest.files.len()
        && scan.iter().zip(&manifest.files).all(|(current, saved)| {
            current.path == saved.path && current.size == saved.size && current.modified_ns == saved.modified_ns
        })
}

fn file_options(path: &str) -> zip::write::FileOptions {
    let extension = path.rsplit('.').next().unwrap_or_default().to_ascii_lowercase();
    let already_compressed = matches!(
        extension.as_str(),
        "mca" | "mcc" | "dat" | "dat_old" | "nbt" | "png" | "jpg" | "jpeg" | "webp" | "zip" | "jar" | "gz" | "ogg" | "mp3"
    );
    if already_compressed {
        zip::write::FileOptions::default()
            .compression_method(zip::CompressionMethod::Stored)
            .large_file(true)
    } else {
        zip::write::FileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .compression_level(Some(1))
            .large_file(true)
    }
}

fn ensure_unchanged(world_dir: &Path, scan: &[WorldFile]) -> AppResult<()> {
    let after = scan_world(world_dir)?;
    if after.len() != scan.len()
        || after.iter().zip(scan).any(|(current, before)| {
            current.path != before.path || current.size != before.size || current.modified_ns != before.modified_ns
        })
    {
        return Err(AppError::InvalidState(
            "O mundo mudou durante o backup; nenhum backup novo foi mantido. Feche o Minecraft e tente novamente.".into(),
        ));
    }
    Ok(())
}

fn write_backup_zip(
    world_dir: &Path,
    world: &str,
    scan: &[WorldFile],
    previous: Option<&Path>,
    previous_manifest: Option<BackupManifest>,
    temporary: &Path,
    destination: &Path,
) -> AppResult<BackupStats> {
    let result = write_backup_zip_inner(world_dir, world, scan, previous, previous_manifest, temporary, destination);
    if result.is_err() {
        let _ = std::fs::remove_file(temporary);
    }
    result
}

fn write_backup_zip_inner(
    world_dir: &Path,
    world: &str,
    scan: &[WorldFile],
    previous: Option<&Path>,
    previous_manifest: Option<BackupManifest>,
    temporary: &Path,
    destination: &Path,
) -> AppResult<BackupStats> {
    let mut stats = BackupStats::default();
    let previous_manifest = previous_manifest.or_else(|| previous.and_then(|path| read_manifest(path, world)));
    let reusable: HashMap<&str, &WorldFile> = previous_manifest
        .as_ref()
        .map(|manifest| manifest.files.iter().map(|file| (file.path.as_str(), file)).collect())
        .unwrap_or_default();
    let mut previous_archive = if reusable.is_empty() {
        None
    } else {
        previous
            .and_then(|path| std::fs::File::open(path).ok())
            .and_then(|file| zip::ZipArchive::new(std::io::BufReader::with_capacity(IO_BUFFER, file)).ok())
    };
    if previous_archive.is_none() {
        stats.reused_files = 0;
    }
    let output = std::fs::File::create(temporary)
        .map_err(|error| AppError::Internal(format!("Falha ao criar arquivo de backup: {error}")))?;
    let mut zip = zip::ZipWriter::new(std::io::BufWriter::with_capacity(IO_BUFFER, output));
    for file in scan {
        let mut reused = false;
        if let (Some(saved), Some(archive)) = (reusable.get(file.path.as_str()), previous_archive.as_mut()) {
            if saved.size == file.size && saved.modified_ns == file.modified_ns {
                if let Ok(entry) = archive.by_name(&file.path) {
                    if entry.size() == file.size
                        && matches!(entry.compression(), zip::CompressionMethod::Stored | zip::CompressionMethod::Deflated)
                    {
                        zip.raw_copy_file(entry)?;
                        reused = true;
                    }
                }
            }
        }
        if reused {
            stats.reused_files += 1;
            stats.reused_bytes += file.size;
        } else {
            zip.start_file(&file.path, file_options(&file.path))?;
            let source = std::fs::File::open(&file.absolute)?;
            let copied = std::io::copy(&mut std::io::BufReader::with_capacity(IO_BUFFER, source), &mut zip)?;
            if copied != file.size {
                return Err(AppError::InvalidState(
                    "O mundo mudou durante o backup; nenhum backup novo foi mantido. Feche o Minecraft e tente novamente.".into(),
                ));
            }
            stats.copied_files += 1;
            stats.copied_bytes += copied;
        }
    }
    let manifest = BackupManifest { schema: MANIFEST_SCHEMA, world: world.to_string(), files: scan.to_vec() };
    zip.start_file(MANIFEST_NAME, file_options(MANIFEST_NAME))?;
    zip.write_all(&serde_json::to_vec(&manifest)?)?;
    let mut writer = zip.finish().map_err(|error| AppError::Internal(error.to_string()))?;
    writer.flush()?;
    drop(writer);
    ensure_unchanged(world_dir, scan)?;
    std::fs::rename(temporary, destination)?;
    stats.size_bytes = std::fs::metadata(destination).map(|metadata| metadata.len()).unwrap_or(0);
    Ok(stats)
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

async fn create_backup_entry(
    game_dir: &Path,
    world_folder: &str,
    previous: Option<PathBuf>,
    scan: Option<Vec<WorldFile>>,
    previous_manifest: Option<BackupManifest>,
) -> AppResult<WorldBackupEntry> {
    if crate::core::launcher::get_active_game_pid() != 0 {
        return Err(AppError::InvalidState("Feche o Minecraft antes de criar um backup consistente".into()));
    }
    let saves_dir = game_dir.join("saves");
    let world_dir = crate::core::instance_paths::resolve_within(&saves_dir, world_folder)?;
    if !world_dir.is_dir() {
        return Err(AppError::NotFound("Pasta do mundo não encontrada".into()));
    }
    let backups_dir = game_dir.join("backups_luxmc");
    tokio::fs::create_dir_all(&backups_dir).await?;
    let zip_name = format!("{}_{}.zip", world_folder, chrono::Local::now().format("%Y%m%d_%H%M%S%.9f"));
    let zip_dest = backups_dir.join(&zip_name);
    let world_owned = world_folder.to_string();
    let dest_owned = zip_dest.clone();
    let stats = tokio::task::spawn_blocking(move || -> AppResult<BackupStats> {
        let started = std::time::Instant::now();
        let scan = match scan {
            Some(scan) => scan,
            None => scan_world(&world_dir)?,
        };
        let temporary = dest_owned.with_extension("zip.partial");
        let stats = write_backup_zip(&world_dir, &world_owned, &scan, previous.as_deref(), previous_manifest, &temporary, &dest_owned)?;
        tracing::info!(
            target: "launch-timing",
            world = %world_owned,
            files = scan.len(),
            reused_files = stats.reused_files,
            copied_files = stats.copied_files,
            reused_bytes = stats.reused_bytes,
            copied_bytes = stats.copied_bytes,
            backup_bytes = stats.size_bytes,
            elapsed_ms = started.elapsed().as_secs_f64() * 1000.0,
            "world backup written"
        );
        Ok(stats)
    })
    .await
    .map_err(|error| AppError::Internal(error.to_string()))??;
    Ok(WorldBackupEntry {
        file_name: zip_name,
        file_path: zip_dest.to_string_lossy().to_string(),
        size_bytes: stats.size_bytes,
        created_at: chrono::Local::now().format("%d/%m/%Y %H:%M").to_string(),
        world_name: world_folder.to_string(),
    })
}

#[allow(non_snake_case)]
async fn instance_backup_world_core_protected(profileId: String, worldFolder: String, protected: Option<&str>) -> AppResult<WorldBackupEntry> {
    let db = crate::db::shared_db().await?;
    let game_dir: String = sqlx::query_scalar("SELECT game_dir FROM profiles WHERE id = ?")
        .bind(&profileId)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| AppError::NotFound(format!("profile {profileId} not found")))?;
    let existing = instance_list_world_backups(profileId.clone()).await.unwrap_or_default();
    let previous = existing
        .iter()
        .find(|entry| entry.world_name == worldFolder)
        .map(|entry| PathBuf::from(&entry.file_path));
    let entry = create_backup_entry(Path::new(&game_dir), &worldFolder, previous, None, None).await?;
    let settings = backup_settings().await;
    let mut own: Vec<WorldBackupEntry> = vec![entry.clone()];
    own.extend(existing.into_iter().filter(|backup| backup.world_name == worldFolder));
    prune_retention(&own, settings.retention_count, protected).await;
    Ok(entry)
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

#[cfg(test)]
fn add_folder_to_zip(
    zip: &mut zip::ZipWriter<std::fs::File>,
    dir: &Path,
    prefix: &str,
    _options: zip::write::FileOptions,
) -> AppResult<()> {
    for file in scan_world(dir)? {
        let zip_path = if prefix.is_empty() { file.path.clone() } else { format!("{prefix}/{}", file.path) };
        zip.start_file(&zip_path, file_options(&file.path))?;
        let source = std::fs::File::open(&file.absolute)?;
        std::io::copy(&mut std::io::BufReader::with_capacity(IO_BUFFER, source), zip)?;
    }
    Ok(())
}

static AUTOMATIC_BACKUP_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub async fn automatic(profile_id: &str) -> AppResult<Vec<WorldBackupEntry>> {
    let _guard = AUTOMATIC_BACKUP_LOCK.lock().await;
    let raw = crate::commands::settings::settings_get().await?;
    if !backup_settings_from_value(&raw).enabled {
        return Ok(Vec::new());
    }
    backup_all_worlds(profile_id, true, &raw).await
}

#[tauri::command]
pub async fn instance_backup_all_worlds(state: tauri::State<'_, crate::state::AppState>, profile_id: String) -> AppResult<Vec<WorldBackupEntry>> {
    let _guard = state.launch_lock.try_lock().map_err(|_| AppError::InvalidState("Aguarde a preparação do Minecraft terminar".into()))?;
    let raw = crate::commands::settings::settings_get().await.unwrap_or_default();
    backup_all_worlds(&profile_id, false, &raw).await
}

async fn backup_all_worlds(profile_id: &str, only_unchanged_skip: bool, raw_settings: &serde_json::Value) -> AppResult<Vec<WorldBackupEntry>> {
    let settings = backup_settings_from_value(raw_settings);
    let db = crate::db::shared_db().await?;
    let game_dir: String = sqlx::query_scalar("SELECT game_dir FROM profiles WHERE id = ?").bind(profile_id).fetch_one(db.pool()).await?;
    let game_dir = PathBuf::from(game_dir);
    let saves = game_dir.join("saves");
    if !saves.is_dir() {
        return Ok(Vec::new());
    }
    let existing = instance_list_world_backups(profile_id.into()).await?;
    let mut names = Vec::new();
    let mut worlds = tokio::fs::read_dir(&saves).await?;
    while let Some(world) = worlds.next_entry().await? {
        if !world.file_type().await?.is_dir() || world.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        if world.path().join("level.dat").is_file() {
            names.push(world.file_name().to_string_lossy().into_owned());
        }
    }
    names.sort();
    let mut created = Vec::new();
    let mut first_error: Option<AppError> = None;
    let mut scans = Vec::with_capacity(names.len());
    for name in &names {
        let previous = existing
            .iter()
            .find(|backup| backup.world_name == *name)
            .map(|backup| PathBuf::from(&backup.file_path));
        let world_dir = saves.join(name);
        let scan_previous = previous.clone();
        let scan_name = name.clone();
        scans.push((name.clone(), previous, tokio::task::spawn_blocking(move || -> AppResult<(Vec<WorldFile>, Option<BackupManifest>, bool, f64)> {
            let started = std::time::Instant::now();
            let scan = scan_world(&world_dir)?;
            let manifest = scan_previous.as_deref().and_then(|path| read_manifest(path, &scan_name));
            let unchanged = manifest.as_ref().is_some_and(|manifest| unchanged_since(&scan, manifest));
            Ok((scan, manifest, unchanged, started.elapsed().as_secs_f64() * 1000.0))
        })));
    }
    for (name, previous, handle) in scans {
        let scanned = handle
            .await
            .map_err(|error| AppError::Internal(error.to_string()))
            .and_then(|result| result);
        let (scan, manifest, unchanged, scan_ms) = match scanned {
            Ok(result) => result,
            Err(error) => {
                if first_error.is_none() {
                    first_error = Some(error);
                }
                continue;
            }
        };
        if only_unchanged_skip && unchanged {
            tracing::info!(target: "launch-timing", world = %name, files = scan.len(), scan_ms, "world unchanged since last backup; skipping");
            continue;
        }
        match create_backup_entry(&game_dir, &name, previous, Some(scan), manifest).await {
            Ok(entry) => created.push(entry),
            Err(error) => {
                if first_error.is_none() {
                    first_error = Some(error);
                }
            }
        }
    }
    let mut entries = created.clone();
    entries.extend(existing);
    let removed = prune_retention_victims(&entries, settings.retention_count, None).await;
    entries.retain(|entry| !removed.contains(&entry.file_name));
    let limit = raw_settings["backupLimitGb"].as_u64().unwrap_or(5).clamp(1, 100) * 1024 * 1024 * 1024;
    let mut size: u64 = entries.iter().map(|entry| entry.size_bytes).sum();
    let mut newest = HashSet::new();
    let protected: HashSet<String> = entries
        .iter()
        .filter(|entry| newest.insert(entry.world_name.clone()))
        .map(|entry| entry.file_name.clone())
        .collect();
    for entry in entries.iter().rev() {
        if size <= limit {
            break;
        }
        if protected.contains(&entry.file_name) {
            continue;
        }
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
            if file.name() == MANIFEST_NAME { continue; }
            let target = crate::core::mods::pack_download::destination(staging,file.name())?;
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
        super::add_folder_to_zip(&mut writer,&world,"",zip::write::FileOptions::default()).unwrap();writer.finish().unwrap();
        super::extract_backup(&archive,&staging).unwrap();assert_eq!(std::fs::read(staging.join("region/r.0.0.mca")).unwrap(),b"world data");assert_eq!(std::fs::read(world.join("level.dat")).unwrap(),b"world metadata");
        let attack=root.join("attack.zip");let mut writer=zip::ZipWriter::new(std::fs::File::create(&attack).unwrap());writer.start_file("../escape.txt",zip::write::FileOptions::default()).unwrap();writer.write_all(b"escape").unwrap();writer.finish().unwrap();
        assert!(super::extract_backup(&attack,&staging).is_err());assert!(!root.join("escape.txt").exists());std::fs::remove_dir_all(root).unwrap();
    }
    fn fixture_world() -> (std::path::PathBuf, std::path::PathBuf) {
        let root = std::env::temp_dir().join(format!("luxmc-backup-perf-{}", uuid::Uuid::new_v4()));
        let world = root.join("Alpha");
        std::fs::create_dir_all(world.join("region")).unwrap();
        std::fs::write(world.join("level.dat"), b"level").unwrap();
        std::fs::write(world.join("region/r.0.0.mca"), vec![7u8; 4096]).unwrap();
        std::fs::write(world.join("notes.json"), b"{\"a\":1}").unwrap();
        (root, world)
    }

    #[test]
    fn manifest_detects_unchanged_and_changed_worlds() {
        let (root, world) = fixture_world();
        let scan = super::scan_world(&world).unwrap();
        let archive = root.join("Alpha_1.zip");
        let temporary = root.join("Alpha_1.zip.partial");
        super::write_backup_zip(&world, "Alpha", &scan, None, None, &temporary, &archive).unwrap();
        let manifest = super::read_manifest(&archive, "Alpha").unwrap();
        assert!(super::unchanged_since(&super::scan_world(&world).unwrap(), &manifest));
        assert!(super::read_manifest(&archive, "Beta").is_none());
        std::fs::write(world.join("region/r.0.0.mca"), vec![9u8; 8192]).unwrap();
        assert!(!super::unchanged_since(&super::scan_world(&world).unwrap(), &manifest));
        std::fs::write(world.join("region/r.0.0.mca"), vec![7u8; 4096]).unwrap();
        std::fs::write(world.join("extra.txt"), b"new").unwrap();
        assert!(!super::unchanged_since(&super::scan_world(&world).unwrap(), &manifest));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn incremental_backup_reuses_unchanged_entries_and_restores_current_files() {
        let (root, world) = fixture_world();
        let first = root.join("Alpha_1.zip");
        super::write_backup_zip(&world, "Alpha", &super::scan_world(&world).unwrap(), None, None, &root.join("a.partial"), &first).unwrap();
        std::fs::write(world.join("notes.json"), b"{\"a\":2,\"b\":3}").unwrap();
        let second = root.join("Alpha_2.zip");
        let stats = super::write_backup_zip(&world, "Alpha", &super::scan_world(&world).unwrap(), Some(&first), None, &root.join("b.partial"), &second).unwrap();
        assert_eq!(stats.reused_files, 2);
        assert_eq!(stats.copied_files, 1);
        let staging = root.join("restored");
        std::fs::create_dir_all(&staging).unwrap();
        super::extract_backup(&second, &staging).unwrap();
        assert_eq!(std::fs::read(staging.join("notes.json")).unwrap(), b"{\"a\":2,\"b\":3}");
        assert_eq!(std::fs::read(staging.join("region/r.0.0.mca")).unwrap(), vec![7u8; 4096]);
        assert!(!staging.join(super::MANIFEST_NAME).exists());
        let manifest = super::read_manifest(&second, "Alpha").unwrap();
        assert!(super::unchanged_since(&super::scan_world(&world).unwrap(), &manifest));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn already_compressed_world_files_are_stored_and_text_is_deflated() {
        let (root, world) = fixture_world();
        let archive_path = root.join("Alpha_1.zip");
        super::write_backup_zip(&world, "Alpha", &super::scan_world(&world).unwrap(), None, None, &root.join("a.partial"), &archive_path).unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&archive_path).unwrap()).unwrap();
        assert_eq!(archive.by_name("region/r.0.0.mca").unwrap().compression(), zip::CompressionMethod::Stored);
        assert_eq!(archive.by_name("level.dat").unwrap().compression(), zip::CompressionMethod::Stored);
        assert_eq!(archive.by_name("notes.json").unwrap().compression(), zip::CompressionMethod::Deflated);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn corrupt_or_foreign_previous_backup_falls_back_to_full_copy() {
        let (root, world) = fixture_world();
        let corrupt = root.join("corrupt.zip");
        std::fs::write(&corrupt, b"not a zip").unwrap();
        let archive = root.join("Alpha_1.zip");
        let stats = super::write_backup_zip(&world, "Alpha", &super::scan_world(&world).unwrap(), Some(&corrupt), None, &root.join("a.partial"), &archive).unwrap();
        assert_eq!(stats.reused_files, 0);
        assert_eq!(stats.copied_files, 3);
        assert!(super::read_manifest(&archive, "Alpha").is_some());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn change_during_backup_is_detected_and_reserved_manifest_is_not_scanned() {
        let (root, world) = fixture_world();
        std::fs::write(world.join(super::MANIFEST_NAME), b"leftover").unwrap();
        let scan = super::scan_world(&world).unwrap();
        assert_eq!(scan.len(), 3);
        assert!(super::ensure_unchanged(&world, &scan).is_ok());
        std::fs::write(world.join("level.dat"), b"changed level data").unwrap();
        assert!(super::ensure_unchanged(&world, &scan).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}
