use serde::Serialize;
use tauri::State;

use crate::db::models::{AccountRow, ProfileRow};
use crate::state::AppState;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: &'static str,
    pub version: &'static str,
    pub identifier: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInitState {
    pub dev_mode: bool,
    pub account: Option<AccountRow>,
    pub profiles: Vec<ProfileRow>,
    pub active_profile_id: Option<String>,
    pub stress_test: bool,
    pub token_warning: Option<String>,
}

#[tauri::command]
pub async fn ping() -> Result<String, crate::error::AppError> {
    Ok("pong".into())
}

#[tauri::command]
pub fn app_restart(app: tauri::AppHandle) {
    app.request_restart();
}

#[tauri::command]
pub fn app_data_directory() -> crate::error::AppResult<String> {
    let directories = directories::ProjectDirs::from("io", "github", "Luxmc")
        .ok_or_else(|| crate::error::AppError::InvalidState("could not determine data dir".into()))?;
    Ok(directories.data_dir().to_string_lossy().into_owned())
}

#[tauri::command]
pub fn app_open_data_directory() -> crate::error::AppResult<()> {
    let path = app_data_directory()?;
    open::that(path).map_err(|error| crate::error::AppError::Internal(error.to_string()))
}

#[tauri::command]
pub fn app_info() -> AppInfo {
    AppInfo {
        name: "Luxmc",
        version: env!("CARGO_PKG_VERSION"),
        identifier: "io.github.luxmc",
    }
}

#[tauri::command]
pub fn app_system_locale() -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetUserDefaultUILanguage() -> u16;
            fn LCIDToLocaleName(locale: u32, name: *mut u16, length: i32, flags: u32) -> i32;
        }
        let mut name = [0u16; 85];
        let length = unsafe { LCIDToLocaleName(GetUserDefaultUILanguage() as u32, name.as_mut_ptr(), name.len() as i32, 0) };
        return (length > 1).then(|| String::from_utf16_lossy(&name[..length as usize - 1]));
    }
    #[cfg(not(target_os = "windows"))]
    {
        ["LC_ALL", "LC_MESSAGES", "LANG"].into_iter().find_map(|key| std::env::var(key).ok().filter(|value| !value.is_empty()))
    }
}

async fn fetch_mojang_textures(uuid: &str) -> Option<(String, Option<String>, Option<String>)> {
    let clean_uuid = uuid.replace('-', "");
    if clean_uuid.len() != 32 {
        return None;
    }
    let url = format!("https://sessionserver.mojang.com/session/minecraft/profile/{}", clean_uuid);
    let resp = crate::state::shared_http()
        .get(&url)
        .timeout(std::time::Duration::from_secs(4))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let body: serde_json::Value = resp.json().await.ok()?;
    let props = body.get("properties")?.as_array()?;
    let textures_prop = props.iter().find(|p| p.get("name").and_then(|n| n.as_str()) == Some("textures"))?;
    let b64 = textures_prop.get("value")?.as_str()?;
    use base64::Engine;
    let decoded = base64::engine::general_purpose::STANDARD.decode(b64).ok()?;
    let parsed: serde_json::Value = serde_json::from_slice(&decoded).ok()?;
    let textures = parsed.get("textures")?;
    let skin = textures.get("SKIN");
    let skin_url = skin.and_then(|s| s.get("url")).and_then(|u| u.as_str()).map(|s| {
        if s.starts_with("http://") {
            s.replacen("http://", "https://", 1)
        } else {
            s.to_string()
        }
    });
    let skin_variant = skin.and_then(|s| s.get("metadata")).and_then(|m| m.get("model")).and_then(|v| v.as_str()).map(|s| s.to_string());
    let cape_url = textures.get("CAPE").and_then(|c| c.get("url")).and_then(|u| u.as_str()).map(|s| {
        if s.starts_with("http://") {
            s.replacen("http://", "https://", 1)
        } else {
            s.to_string()
        }
    });
    skin_url.map(|s_url| (s_url, skin_variant, cape_url))
}

#[tauri::command]
pub async fn app_init(
    state: State<'_, AppState>,
) -> Result<AppInitState, crate::error::AppError> {
    app_init_core(&state).await
}

pub async fn app_init_core(
    state: &AppState,
) -> Result<AppInitState, crate::error::AppError> {
    let dev_mode = std::env::var("LUXMC_DEV_MODE").unwrap_or_default() == "1";
    let stress_test = std::env::var("LUXMC_STRESS_TEST").unwrap_or_default() == "1";
    let db = crate::db::shared_db().await?;

    let (profiles, settings) = tokio::try_join!(
        crate::db::schema::profiles::list(&db),
        async {
            use sqlx::Row;
            let row = sqlx::query("SELECT value FROM app_settings WHERE key = 'app'")
                .fetch_optional(db.pool())
                .await?;
            let val = match row {
                Some(r) => {
                    let raw: String = r.try_get("value")?;
                    serde_json::from_str(&raw).unwrap_or(serde_json::Value::Null)
                }
                None => serde_json::Value::Null,
            };
            Ok::<serde_json::Value, crate::error::AppError>(val)
        }
    )?;
    let _ = crate::commands::settings::apply_stored_download_limit(&db).await;

    let signed_out = settings
        .get("signedOut")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    let active_account_id = settings
        .get("activeAccountId")
        .and_then(|v| v.as_str());

    let mut account = if signed_out {
        None
    } else if let Some(id) = active_account_id {
        if let Ok(Some(acc)) = crate::db::schema::accounts::get_by_id(&db, id).await {
            Some(acc)
        } else {
            crate::db::schema::accounts::list(&db).await?.into_iter().next()
        }
    } else {
        crate::db::schema::accounts::list(&db).await?.into_iter().next()
    };

    let mut token_warning: Option<String> = None;

    if let Some(ref acc) = account {
        if !acc.refresh_token.is_empty() {
            let now = chrono::Utc::now();
            let is_expired = match acc.expires_at {
                Some(exp) => exp <= now + chrono::Duration::minutes(30),
                None => true,
            };
            if is_expired {
                let auth = state.auth.clone();
                let acc_snapshot = acc.clone();
                let client_id = crate::commands::auth::get_configured_client_id().await;
                let (tx, rx) = tokio::sync::oneshot::channel::<Result<AccountRow, String>>();
                tokio::spawn(async move {
                    let _guard = crate::core::auth::AUTH_REFRESH_LOCK.lock().await;
                    let Ok(bg_db) = crate::db::shared_db().await else {
                        let _ = tx.send(Err("Banco de dados indisponível".into()));
                        return;
                    };
                    let Some(latest) = crate::db::schema::accounts::get_by_id(&bg_db, &acc_snapshot.id).await.ok().flatten() else {
                        return;
                    };
                    if latest.refresh_token.is_empty()
                        || latest.refresh_token != acc_snapshot.refresh_token
                        || latest.expires_at.is_some_and(|exp| exp > chrono::Utc::now() + chrono::Duration::minutes(30))
                    {
                        let _ = tx.send(Ok(latest));
                        return;
                    }
                    match auth.refresh_account_with_client_id(&latest.refresh_token, Some(&client_id)).await {
                        Ok(mut refreshed) => {
                            crate::commands::auth::preserve_local_appearance(&mut refreshed, &latest);
                            let is_custom_cape = latest.cape_url.as_deref().map(|c| {
                                let trimmed = c.trim();
                                !trimmed.is_empty()
                                    && !trimmed.starts_with("https://textures.minecraft.net/")
                                    && !trimmed.starts_with("http://textures.minecraft.net/")
                            }).unwrap_or(false);
                            let effective_cape = if is_custom_cape {
                                latest.cape_url.clone()
                            } else {
                                refreshed.cape_url.or_else(|| latest.cape_url.clone())
                            };

                            let updated_row = AccountRow {
                                id: latest.id.clone(),
                                username: refreshed.username.clone(),
                                uuid: latest.uuid.clone(),
                                refresh_token: refreshed.refresh_token.clone(),
                                access_token: Some(refreshed.access_token.clone()),
                                expires_at: Some(chrono::DateTime::from_timestamp(refreshed.expires_at, 0).unwrap_or_default()),
                                created_at: latest.created_at,
                                updated_at: chrono::Utc::now(),
                                skin_url: refreshed.skin_url.or_else(|| latest.skin_url.clone()),
                                skin_variant: refreshed.skin_variant.or_else(|| latest.skin_variant.clone()),
                                cape_url: effective_cape,
                            };
                            match sqlx::query(
                                "UPDATE accounts SET username = ?, refresh_token = ?, access_token = ?, expires_at = ?, updated_at = ?, skin_url = ?, skin_variant = ?, cape_url = ? WHERE id = ? AND refresh_token = ?",
                            )
                            .bind(&updated_row.username)
                            .bind(&updated_row.refresh_token)
                            .bind(&updated_row.access_token)
                            .bind(&updated_row.expires_at)
                            .bind(&updated_row.updated_at)
                            .bind(&updated_row.skin_url)
                            .bind(&updated_row.skin_variant)
                            .bind(&updated_row.cape_url)
                            .bind(&latest.id)
                            .bind(&latest.refresh_token)
                            .execute(bg_db.pool())
                            .await
                            {
                                Ok(result) if result.rows_affected() > 0 => {
                                    let _ = tx.send(Ok(updated_row));
                                }
                                Ok(_) => {}
                                Err(error) => {
                                    tracing::error!(
                                        target: "auth",
                                        "Falha ao persistir o refresh_token rotacionado para {}: {error}",
                                        updated_row.username
                                    );
                                    let _ = tx.send(Ok(updated_row));
                                }
                            }
                        }
                        Err(error) => {
                            tracing::warn!(target: "auth", "Falha ao renovar a sessão Microsoft: {}", error);
                            let _ = tx.send(Err(error.to_string()));
                        }
                    }
                });

                match tokio::time::timeout(std::time::Duration::from_millis(900), rx).await {
                    Ok(Ok(Ok(updated_row))) => {
                        account = Some(updated_row);
                    }
                    Ok(Ok(Err(error))) => {
                        token_warning = Some(format!(
                            "Não foi possível renovar a sessão Microsoft ({}). Faça login novamente se o Minecraft não iniciar.",
                            error
                        ));
                    }
                    _ => {}
                }
            }
        }
    }

    if let Some(ref mut acc) = account {
        let is_custom_cape = acc.cape_url.as_deref().map(|c| {
            let trimmed = c.trim();
            !trimmed.is_empty()
                && !trimmed.starts_with("https://textures.minecraft.net/")
                && !trimmed.starts_with("http://textures.minecraft.net/")
        }).unwrap_or(false);

        let needs_mojang_skin = acc.skin_url.is_none() && !acc.refresh_token.is_empty() && !acc.uuid.is_empty();
        let mut changed = false;
        if acc.skin_url.is_none() || acc.skin_url.as_deref().unwrap_or("").trim().is_empty() {
            acc.skin_url = Some(format!("https://minotar.net/skin/{}", acc.username));
            changed = true;
        }
        if changed {
            acc.updated_at = chrono::Utc::now();
            if let Err(error) = crate::db::schema::accounts::upsert(&db, acc).await {
                tracing::error!(target: "auth", "Falha ao salvar a conta {}: {error}", acc.username);
            }
        }
        if needs_mojang_skin {
            let bg_acc = acc.clone();
            tokio::spawn(async move {
                if let Some((skin_url, skin_variant, cape_url)) = fetch_mojang_textures(&bg_acc.uuid).await {
                    if let Ok(bg_db) = crate::db::shared_db().await {
                        let mut updated = bg_acc;
                        updated.skin_url = Some(skin_url);
                        if updated.skin_variant.is_none() && skin_variant.is_some() {
                            updated.skin_variant = skin_variant;
                        }
                        if !is_custom_cape && updated.cape_url.is_none() && cape_url.is_some() {
                            updated.cape_url = cape_url;
                        }
                        updated.updated_at = chrono::Utc::now();
                        let _ = crate::db::schema::accounts::upsert(&bg_db, &updated).await;
                    }
                }
            });
        }
    }

    let active_profile_id = settings
        .get("activeProfileId")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    Ok(AppInitState {
        dev_mode,
        account,
        profiles,
        active_profile_id,
        stress_test,
        token_warning,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemSpecs {
    pub os_distro: String,
    pub kernel_version: String,
    pub arch: String,
    pub total_ram_mb: u64,
    pub launcher_version: String,
    pub gpu_vendor: String,
    pub gpu_renderer: String,
    pub gpu_supports_zink: bool,
}

#[tauri::command]
pub async fn get_system_specs() -> SystemSpecs {
    tokio::task::spawn_blocking(collect_system_specs)
        .await
        .unwrap_or_else(|error| SystemSpecs {
            os_distro: format!("Erro ao coletar specs: {error}"),
            kernel_version: String::new(),
            arch: std::env::consts::ARCH.to_string(),
            total_ram_mb: 0,
            launcher_version: env!("CARGO_PKG_VERSION").to_string(),
            gpu_vendor: "Desconhecido".into(),
            gpu_renderer: "Driver Padrão".into(),
            gpu_supports_zink: false,
        })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkThroughputSample {
    pub received_bytes_per_second: u64,
    pub transmitted_bytes_per_second: u64,
    pub sample_milliseconds: u64,
}

#[tauri::command]
pub async fn network_throughput_sample() -> crate::error::AppResult<NetworkThroughputSample> {
    let mut networks = tokio::task::spawn_blocking(sysinfo::Networks::new_with_refreshed_list)
        .await
        .map_err(|error| crate::error::AppError::Internal(error.to_string()))?;
    let sample_milliseconds: u64 = 400;
    tokio::time::sleep(std::time::Duration::from_millis(sample_milliseconds)).await;
    let (received, transmitted) = tokio::task::spawn_blocking(move || {
        networks.refresh(true);
        let received: u64 = networks.iter().map(|(_, data)| data.received()).sum();
        let transmitted: u64 = networks.iter().map(|(_, data)| data.transmitted()).sum();
        (received, transmitted)
    })
    .await
    .map_err(|error| crate::error::AppError::Internal(error.to_string()))?;
    Ok(NetworkThroughputSample {
        received_bytes_per_second: received * 1000 / sample_milliseconds,
        transmitted_bytes_per_second: transmitted * 1000 / sample_milliseconds,
        sample_milliseconds,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemResourceSample {
    pub cpu_percent: f32,
    pub used_memory_mb: u64,
    pub total_memory_mb: u64,
    pub sample_milliseconds: u64,
}

#[tauri::command]
pub async fn system_resource_sample() -> SystemResourceSample {
    let sample_milliseconds: u64 = 300;
    let Ok(mut system) = tokio::task::spawn_blocking(|| {
        let mut system = sysinfo::System::new();
        system.refresh_cpu_all();
        system.refresh_memory();
        system
    })
    .await else {
        return SystemResourceSample {
            cpu_percent: 0.0,
            used_memory_mb: 0,
            total_memory_mb: 0,
            sample_milliseconds,
        };
    };
    tokio::time::sleep(std::time::Duration::from_millis(sample_milliseconds)).await;
    tokio::task::spawn_blocking(move || {
        system.refresh_cpu_all();
        system.refresh_memory();
        let used_memory = system.total_memory().saturating_sub(system.available_memory());
        SystemResourceSample {
            cpu_percent: system.global_cpu_usage(),
            used_memory_mb: used_memory / 1_048_576,
            total_memory_mb: system.total_memory() / 1_048_576,
            sample_milliseconds,
        }
    })
    .await
    .unwrap_or(SystemResourceSample {
        cpu_percent: 0.0,
        used_memory_mb: 0,
        total_memory_mb: 0,
        sample_milliseconds,
    })
}

fn collect_system_specs() -> SystemSpecs {
    let raw_name = sysinfo::System::name().unwrap_or_else(|| {
        if cfg!(target_os = "windows") {
            "Windows".to_string()
        } else if cfg!(target_os = "macos") {
            "macOS".to_string()
        } else {
            "Linux Generic".to_string()
        }
    });

    let os_version = sysinfo::System::os_version().unwrap_or_default();
    let os_distro = if !os_version.is_empty() && !raw_name.contains(&os_version) {
        format!("{} {}", raw_name, os_version)
    } else {
        raw_name
    };

    let kernel_version = sysinfo::System::kernel_version().unwrap_or_else(|| {
        std::env::consts::OS.to_string()
    });

    let total_ram_mb = crate::core::optimizer::get_total_memory_mb() as u64;

    let gpu = crate::core::optimizer::detect_gpu();

    SystemSpecs {
        os_distro,
        kernel_version,
        arch: std::env::consts::ARCH.to_string(),
        total_ram_mb,
        launcher_version: env!("CARGO_PKG_VERSION").to_string(),
        gpu_vendor: gpu.vendor,
        gpu_renderer: gpu.renderer,
        gpu_supports_zink: gpu.supports_zink,
    }
}

static LAST_OVERLAY_TOGGLE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn trigger_overlay_toggle(app: &tauri::AppHandle) {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    let mut prev = LAST_OVERLAY_TOGGLE.load(std::sync::atomic::Ordering::SeqCst);
    loop {
        if now.saturating_sub(prev) < 500 {
            return;
        }
        match LAST_OVERLAY_TOGGLE.compare_exchange_weak(
            prev,
            now,
            std::sync::atomic::Ordering::SeqCst,
            std::sync::atomic::Ordering::SeqCst,
        ) {
            Ok(_) => break,
            Err(actual) => prev = actual,
        }
    }

    use tauri::Emitter;
    let _ = app.emit("luxmc-toggle-overlay", ());
}

#[tauri::command]
pub fn client_overlay_close(app: tauri::AppHandle) -> Result<(), String> {
    use tauri::Manager;
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_always_on_top(false);
    }
    Ok(())
}

fn is_disallowed_remote_ip(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(v4) => {
            let o = v4.octets();
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_broadcast()
                || v4.is_documentation()
                || v4.is_unspecified()
                || v4.is_multicast()
                || (o[0] == 100 && (o[1] & 0b1100_0000) == 0b0100_0000)
        }
        std::net::IpAddr::V6(v6) => {
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (v6.segments()[0] & 0xfe00) == 0xfc00
                || (v6.segments()[0] & 0xffc0) == 0xfe80
                || v6.to_ipv4_mapped().is_some_and(|v4| is_disallowed_remote_ip(std::net::IpAddr::V4(v4)))
        }
    }
}

async fn validate_public_https_url(raw: &str) -> Option<reqwest::Url> {
    let parsed = reqwest::Url::parse(raw).ok()?;
    if parsed.scheme() != "https" || !parsed.username().is_empty() || parsed.password().is_some() {
        return None;
    }
    let host = parsed.host_str()?.to_ascii_lowercase();
    if host.is_empty() || host == "localhost" || host.ends_with(".localhost") || host.ends_with(".local") || host.ends_with(".internal") {
        return None;
    }
    if let Ok(ip) = host.trim_start_matches('[').trim_end_matches(']').parse::<std::net::IpAddr>() {
        if is_disallowed_remote_ip(ip) {
            return None;
        }
    }
    let port = parsed.port_or_known_default().unwrap_or(443);
    let resolved: Vec<std::net::SocketAddr> = tokio::net::lookup_host((host.as_str(), port)).await.ok()?.collect();
    if resolved.is_empty() || resolved.iter().any(|addr| is_disallowed_remote_ip(addr.ip())) {
        return None;
    }
    Some(parsed)
}

#[tauri::command]
pub async fn util_image_data_url(_state: State<'_, AppState>, url: String) -> crate::error::AppResult<Option<String>> {
    let url = url.trim().to_string();
    if url.len() > 2048 || url.split_whitespace().count() != 1 {
        return Ok(None);
    }
    let mut current = match validate_public_https_url(&url).await {
        Some(valid) => valid,
        None => return Ok(None),
    };
    let client = crate::state::shared_no_redirect_http();
    let mut response_opt = None;
    for _ in 0..=3 {
        let resp = match client.get(current.clone()).timeout(std::time::Duration::from_secs(12)).send().await {
            Ok(resp) => resp,
            Err(_) => return Ok(None),
        };
        if resp.status().is_redirection() {
            let Some(loc) = resp.headers().get(reqwest::header::LOCATION).and_then(|v| v.to_str().ok()) else {
                return Ok(None);
            };
            let Ok(next_url) = current.join(loc) else {
                return Ok(None);
            };
            let Some(validated) = validate_public_https_url(next_url.as_str()).await else {
                return Ok(None);
            };
            current = validated;
            continue;
        }
        response_opt = Some(resp);
        break;
    }
    let Some(response) = response_opt else {
        return Ok(None);
    };
    if !response.status().is_success() {
        return Ok(None);
    }
    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !content_type.starts_with("image/") {
        return Ok(None);
    }
    if let Some(length) = response.content_length() {
        if length > 8_000_000 {
            return Ok(None);
        }
    }
    let bytes = match response.bytes().await {
        Ok(bytes) => bytes,
        Err(_) => return Ok(None),
    };
    if bytes.is_empty() || bytes.len() > 8_000_000 {
        return Ok(None);
    }
    tokio::task::spawn_blocking(move || {
        let mut reader = image::ImageReader::new(std::io::Cursor::new(&bytes)).with_guessed_format().ok()?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(4096);
        limits.max_image_height = Some(4096);
        limits.max_alloc = Some(64 * 1024 * 1024);
        reader.limits(limits);
        let source = reader.decode().ok()?;
        let scaled = source.thumbnail(512, 512);
        let mut output = std::io::Cursor::new(Vec::new());
        scaled.write_to(&mut output, image::ImageFormat::Png).ok()?;
        use base64::Engine as _;
        Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(output.into_inner())))
    })
    .await
    .map_err(|error| crate::error::AppError::Internal(error.to_string()))
}
