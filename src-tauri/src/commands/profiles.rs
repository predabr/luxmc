use chrono::Utc;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::db::models::ProfileRow;
use crate::error::{AppError, AppResult};

const PROTECTED_ROOTS: &[&str] = &[
    "/etc", "/usr", "/bin", "/sbin", "/boot", "/dev", "/proc", "/sys", "/run", "/var", "/lib",
    "/lib64", "/snap", "/System", "/Windows", "/Program Files",
];

fn validate_game_dir(path: &str) -> AppResult<()> {
    let trimmed = path.trim();
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." || trimmed.contains('\0') {
        return Err(AppError::InvalidInput("Caminho de diretório inválido".into()));
    }
    let candidate = std::path::Path::new(trimmed);
    if !candidate.is_absolute() {
        return Err(AppError::InvalidInput(
            "O diretório do jogo precisa ser um caminho absoluto".into(),
        ));
    }
    let mut parts = 0usize;
    let mut text = String::new();
    for component in candidate.components() {
        match component {
            std::path::Component::RootDir => {}
            std::path::Component::Prefix(_) => {}
            std::path::Component::CurDir | std::path::Component::ParentDir => {
                return Err(AppError::InvalidInput("Caminho de diretório inválido".into()));
            }
            std::path::Component::Normal(value) => {
                parts += 1;
                text.push('/');
                text.push_str(&value.to_string_lossy());
            }
        }
    }
    if parts < 3 {
        return Err(AppError::InvalidInput(
            "O diretório do jogo é raso demais para ser usado com segurança".into(),
        ));
    }
    if cfg!(windows) { text = text.to_ascii_lowercase(); }
    if PROTECTED_ROOTS.iter().any(|root| {
        let root = if cfg!(windows) { root.to_ascii_lowercase() } else { (*root).to_owned() };
        text == root || text.starts_with(&format!("{root}/"))
    }) {
        return Err(AppError::InvalidInput(
            "O diretório do jogo não pode ficar em uma pasta do sistema".into(),
        ));
    }
    Ok(())
}

fn validate_mc_version(value: &str) -> AppResult<String> {
    let version = value.trim().trim_matches('\'').trim_matches('"');
    if version.is_empty()
        || version.len() > 64
        || !version
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_' | b'+'))
    {
        return Err(AppError::InvalidInput("Selecione uma versão válida do Minecraft".into()));
    }
    Ok(version.to_owned())
}

#[cfg(test)]
mod path_tests {
    use super::validate_game_dir;

    #[test]
    fn instance_paths_require_absolute_deep_non_system_directories() {
        assert!(validate_game_dir("relative/path").is_err());
        assert!(validate_game_dir("/").is_err());
        assert!(validate_game_dir("..").is_err());
        #[cfg(windows)]
        {
            assert!(validate_game_dir("C:\\wInDoWs\\System32\\instance").is_err());
            assert!(validate_game_dir("C:\\PROGRAM FILES\\Java\\instance").is_err());
            assert!(validate_game_dir("C:\\Users\\Example\\Games\\instance").is_ok());
        }
        #[cfg(not(windows))]
        {
            assert!(validate_game_dir("/etc/config/instance").is_err());
            assert!(validate_game_dir("/home/example/games/instance").is_ok());
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileCreate {
    pub name: String,
    pub icon: Option<String>,
    pub mc_version: String,
    pub loader: String,
    pub loader_version: Option<String>,
    pub java_path: Option<String>,
    pub jvm_args: Option<String>,
    pub resolution_w: Option<i64>,
    pub resolution_h: Option<i64>,
    pub fullscreen: Option<bool>,
    pub game_dir: Option<String>,
    #[serde(default)]
    pub favorite: Option<bool>,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub ram_mb: Option<i64>,
    #[serde(default)]
    pub instance_group: Option<String>,
    #[serde(default)]
    pub auto_optimize: Option<bool>,
    #[serde(default)]
    pub use_vulkan: Option<bool>,
    #[serde(default)]
    pub use_gamemode: Option<bool>,
    #[serde(default)]
    pub use_mangohud: Option<bool>,
    #[serde(default)]
    pub force_dedicated_gpu: Option<bool>,
    #[serde(default)]
    pub use_gamescope: Option<bool>,
    #[serde(default)]
    pub gamescope_width: Option<Option<i64>>,
    #[serde(default)]
    pub gamescope_height: Option<Option<i64>>,
    #[serde(default)]
    pub gamescope_fsr: Option<bool>,
    #[serde(default)]
    pub force_full_verification: Option<bool>,
    #[serde(default)]
    pub pre_launch_hook: Option<Option<String>>,
    #[serde(default)]
    pub post_exit_hook: Option<Option<String>>,
}

fn deserialize_double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    Deserialize::deserialize(deserializer).map(Some)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileUpdate {
    pub id: String,
    pub name: Option<String>,
    pub icon: Option<String>,
    pub mc_version: Option<String>,
    pub loader: Option<String>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub loader_version: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub java_path: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub jvm_args: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub resolution_w: Option<Option<i64>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub resolution_h: Option<Option<i64>>,
    pub fullscreen: Option<bool>,
    pub game_dir: Option<String>,
    pub favorite: Option<bool>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub notes: Option<Option<String>>,
    pub last_played: Option<String>,
    pub launch_count: Option<i64>,
    pub mod_count: Option<i64>,
    pub disk_usage: Option<i64>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub ram_mb: Option<Option<i64>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub instance_group: Option<Option<String>>,
    pub auto_optimize: Option<bool>,
    pub use_vulkan: Option<bool>,
    pub use_gamemode: Option<bool>,
    pub use_mangohud: Option<bool>,
    pub force_dedicated_gpu: Option<bool>,
    pub use_gamescope: Option<bool>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub gamescope_width: Option<Option<i64>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub gamescope_height: Option<Option<i64>>,
    pub gamescope_fsr: Option<bool>,
    pub force_full_verification: Option<bool>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub pre_launch_hook: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub post_exit_hook: Option<Option<String>>,
}

#[tauri::command]
pub async fn profiles_list() -> AppResult<Vec<ProfileRow>> {
    let db = crate::db::shared_db().await?;
    crate::db::schema::profiles::list(&db).await
}

#[tauri::command]
pub async fn profiles_get(id: String) -> AppResult<ProfileRow> {
    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&id)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| crate::error::AppError::NotFound(format!("profile {id} not found")))?;
    Ok(row)
}

#[tauri::command]
pub async fn profiles_create(
    input: ProfileCreate,
) -> AppResult<ProfileRow> {
    let mc_version = validate_mc_version(&input.mc_version)?;
    let db = crate::db::shared_db().await?;
    let now = Utc::now();
    let id = Uuid::new_v4().to_string();
    let game_dir = match input.game_dir {
        Some(value) => {
            let trimmed = value.trim().to_string();
            validate_game_dir(&trimmed)?;
            trimmed
        }
        None => {
            let base = directories::ProjectDirs::from("io", "github", "Luxmc")
                .map(|d| d.data_dir().to_string_lossy().to_string())
                .unwrap_or_else(|| {
                    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
                    format!("{}/.local/share/luxmc", home)
                });
            format!("{}/instances/{}/.minecraft", base, id)
        }
    };
    let (default_gamemode, default_mangohud) = if input.use_gamemode.is_none() || input.use_mangohud.is_none() {
        use sqlx::Row;
        if let Ok(Some(settings_row)) = sqlx::query("SELECT value FROM app_settings WHERE key = 'app'")
            .fetch_optional(db.pool())
            .await
        {
            let raw: String = settings_row.try_get("value").unwrap_or_default();
            let parsed = serde_json::from_str::<serde_json::Value>(&raw).unwrap_or(serde_json::Value::Null);
            (
                parsed.get("gamemode").and_then(|v| v.as_bool()).unwrap_or_else(crate::core::linux::gamemode::is_gamemode_available),
                parsed.get("mangohud").and_then(|v| v.as_bool()).unwrap_or(false),
            )
        } else {
            (crate::core::linux::gamemode::is_gamemode_available(), false)
        }
    } else {
        (cfg!(target_os = "linux"), false)
    };
    let mut row = ProfileRow {
        id,
        name: input.name,
        icon: input.icon.unwrap_or_else(|| "grass_block".into()),
        mc_version,
        loader: input.loader,
        loader_version: input.loader_version,
        java_path: input.java_path,
        jvm_args: input.jvm_args,
        resolution_w: input.resolution_w,
        resolution_h: input.resolution_h,
        fullscreen: input.fullscreen.unwrap_or(false),
        game_dir,
        created_at: now,
        updated_at: now,
        favorite: input.favorite.unwrap_or(false),
        notes: input.notes,
        last_played: None,
        launch_count: 0,
        mod_count: 0,
        disk_usage: 0,
        ram_mb: input.ram_mb,
        instance_group: input.instance_group,
        auto_optimize: input.auto_optimize.unwrap_or(true),
        use_vulkan: input.use_vulkan.unwrap_or(false),
        use_gamemode: input.use_gamemode.unwrap_or(default_gamemode),
        use_mangohud: input.use_mangohud.unwrap_or(default_mangohud),
        force_dedicated_gpu: input.force_dedicated_gpu.unwrap_or(false),
        use_gamescope: input.use_gamescope.unwrap_or(false),
        gamescope_width: input.gamescope_width.unwrap_or(None),
        gamescope_height: input.gamescope_height.unwrap_or(None),
        gamescope_fsr: input.gamescope_fsr.unwrap_or(false),
        force_full_verification: input.force_full_verification.unwrap_or(false),
        pre_launch_hook: input.pre_launch_hook.flatten().filter(|v| !v.trim().is_empty()),
        post_exit_hook: input.post_exit_hook.flatten().filter(|v| !v.trim().is_empty()),
    };
    crate::db::schema::profiles::upsert(&db, &row).await?;
    let base = directories::ProjectDirs::from("io", "github", "Luxmc").ok_or_else(|| crate::error::AppError::InvalidState("Diretório de dados indisponível".into()))?;
    crate::core::instance_paths::isolate(&mut row, base.data_dir()).await?;
    crate::core::luxmc_pack::prepare_java(std::path::Path::new(&row.game_dir),&row.mc_version).await?;
    Ok(row)
}

#[tauri::command]
pub async fn profiles_update(
    input: ProfileUpdate,
) -> AppResult<ProfileRow> {
    let db = crate::db::shared_db().await?;
    let existing = sqlx::query_as::<_, ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&input.id)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| {
            crate::error::AppError::NotFound(format!("profile {} not found", input.id))
        })?;

    let game_dir = match input.game_dir {
        Some(value) => {
            let trimmed = value.trim().to_string();
            validate_game_dir(&trimmed)?;
            trimmed
        }
        None => existing.game_dir.clone(),
    };

    let now = Utc::now();
    let new_mc_version = match input.mc_version {
        Some(value) => validate_mc_version(&value)?,
        None => existing.mc_version.clone(),
    };
    let resolved_name = {
        let base_name = input.name.unwrap_or_else(|| existing.name.clone());
        if new_mc_version != existing.mc_version
            && !existing.mc_version.is_empty()
            && base_name.trim() == existing.name.trim()
            && base_name.contains(&existing.mc_version)
        {
            base_name.replacen(&existing.mc_version, &new_mc_version, 1)
        } else {
            base_name
        }
    };
    let row = ProfileRow {
        id: existing.id,
        name: resolved_name,
        icon: input.icon.unwrap_or(existing.icon),
        mc_version: new_mc_version,
        loader: input.loader.unwrap_or(existing.loader),
        loader_version: input.loader_version.unwrap_or(existing.loader_version),
        java_path: input.java_path.unwrap_or(existing.java_path),
        jvm_args: input.jvm_args.unwrap_or(existing.jvm_args),
        resolution_w: input.resolution_w.unwrap_or(existing.resolution_w),
        resolution_h: input.resolution_h.unwrap_or(existing.resolution_h),
        fullscreen: input.fullscreen.unwrap_or(existing.fullscreen),
        game_dir,
        created_at: existing.created_at,
        updated_at: now,
        favorite: input.favorite.unwrap_or(existing.favorite),
        notes: input.notes.unwrap_or(existing.notes),
        last_played: input
            .last_played
            .and_then(|s| s.parse().ok())
            .or(existing.last_played),
        launch_count: input.launch_count.unwrap_or(existing.launch_count),
        mod_count: input.mod_count.unwrap_or(existing.mod_count),
        disk_usage: input.disk_usage.unwrap_or(existing.disk_usage),
        ram_mb: input.ram_mb.unwrap_or(existing.ram_mb),
        instance_group: input.instance_group.unwrap_or(existing.instance_group),
        auto_optimize: input.auto_optimize.unwrap_or(existing.auto_optimize),
        use_vulkan: input.use_vulkan.unwrap_or(existing.use_vulkan),
        use_gamemode: input.use_gamemode.unwrap_or(existing.use_gamemode),
        use_mangohud: input.use_mangohud.unwrap_or(existing.use_mangohud),
        force_dedicated_gpu: input.force_dedicated_gpu.unwrap_or(existing.force_dedicated_gpu),
        use_gamescope: input.use_gamescope.unwrap_or(existing.use_gamescope),
        gamescope_width: input.gamescope_width.unwrap_or(existing.gamescope_width),
        gamescope_height: input.gamescope_height.unwrap_or(existing.gamescope_height),
        gamescope_fsr: input.gamescope_fsr.unwrap_or(existing.gamescope_fsr),
        force_full_verification: input.force_full_verification.unwrap_or(existing.force_full_verification),
        pre_launch_hook: input.pre_launch_hook.unwrap_or(existing.pre_launch_hook).filter(|v| !v.trim().is_empty()),
        post_exit_hook: input.post_exit_hook.unwrap_or(existing.post_exit_hook).filter(|v| !v.trim().is_empty()),
    };
    crate::db::schema::profiles::upsert(&db, &row).await?;
    Ok(row)
}

#[tauri::command]
pub async fn profiles_delete(id: String) -> AppResult<()> {
    if id.is_empty()
        || id.len() > 128
        || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(AppError::InvalidInput("ID de instância inválido".into()));
    }
    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&id)
        .fetch_optional(db.pool())
        .await?.ok_or_else(|| AppError::NotFound("Instância não encontrada".into()))?;
    let base_dir = directories::ProjectDirs::from("io", "github", "Luxmc")
        .ok_or_else(|| AppError::InvalidState("Diretório de dados do launcher indisponível".into()))?;
    let others = sqlx::query_scalar::<_, String>("SELECT game_dir FROM profiles WHERE id != ?")
        .bind(&id).fetch_all(db.pool()).await?.into_iter().map(std::path::PathBuf::from).collect::<Vec<_>>();
    let active = (crate::core::launcher::get_active_game_pid() != 0)
        .then(crate::core::launcher::get_active_game_dir).flatten();
    crate::core::instance_paths::remove_instance_data(base_dir.data_dir(), &id, std::path::Path::new(&row.game_dir), &others, active.as_deref()).await?;
    let legacy_mods = base_dir.data_dir().join("mods").join(&id);
    if legacy_mods.is_dir() {
        let _ = tokio::fs::remove_dir_all(&legacy_mods).await;
    }
    crate::db::schema::profiles::delete(&db, &id).await
}
