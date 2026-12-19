use serde::{Deserialize, Serialize};
use tauri::Emitter;
use tauri::Manager;

use crate::core::downloader::DownloadManager;
use crate::core::java::JavaRuntimeManager;
use crate::core::launcher::GameLauncher;
use crate::core::minecraft;
use crate::db::models::AccountRow;
use crate::error::{AppError, AppResult};
use crate::state::AppState;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchRequest {
    pub session_id: Option<String>,
    pub version_id: String,
    pub account_id: String,
    pub profile_id: String,
    pub enable_vulkan: Option<bool>,
    pub skin_url: Option<String>,
    pub skin_variant: Option<String>,
    pub cape_url: Option<String>,
    pub server_ip: Option<String>,
    pub server_port: Option<u16>,
    #[serde(default)]
    pub quick_play_singleplayer: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchResponse {
    pub pid: u32,
    pub session_id: String,
}

pub fn compute_offline_uuid(username: &str) -> String {
    let digest = md5::compute(format!("OfflinePlayer:{}", username).as_bytes());
    let mut bytes = digest.0;
    bytes[6] = (bytes[6] & 0x0f) | 0x30;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    uuid::Uuid::from_bytes(bytes).simple().to_string()
}

pub(crate) async fn scan_before_launch(profile: &crate::db::models::ProfileRow, app: &Option<tauri::AppHandle>) -> AppResult<()> {
    let mods_dir = std::path::PathBuf::from(&profile.game_dir).join("mods");
    let mut result = tokio::task::spawn_blocking(move || crate::commands::shield::scan_mods_directory(&mods_dir))
        .await.map_err(|error| AppError::Internal(error.to_string()))?;
    if crate::commands::shield::has_confirmed_malware(&result) && crate::commands::shield::purge_for_launch(profile, &result).await? {
        crate::commands::shield::mark_result_purged(&mut result, profile);
    }
    if let Some(app) = app {
        if result.is_clean {
            app.emit("launcher-log", format!("Luxmc Shield: {} JARs conferidos em {:.2}s.", result.total_scanned, result.scan_time_ms as f64 / 1000.0)).ok();
        } else {
            app.emit("launcher-shield-warning", &result).ok();
            app.emit("launcher-log", format!("Luxmc Shield: {} arquivo(s) precisam de atenção.", result.threats.len())).ok();
        }
    }
    if result.purged {
        return Err(AppError::InvalidState("Luxmc Shield detectou e removeu arquivo(s) malicioso(s) da pasta mods antes do lançamento. Seus mundos e configurações foram preservados.".into()));
    }
    crate::commands::shield::enforce_scan(&result)
}

pub fn launch_game_core<'a>(
    state: &'a AppState,
    app: Option<tauri::AppHandle>,
    request: LaunchRequest,
) -> futures_util::future::BoxFuture<'a, AppResult<LaunchResponse>> {
    Box::pin(async move {
        let _guard = state.launch_lock.try_lock()
            .map_err(|_| AppError::InvalidState("Já existe um lançamento em andamento.".into()))?;
        let active_pid = crate::core::launcher::get_active_game_pid();
        if active_pid > 0 && is_process_alive(active_pid).await {
            return Err(AppError::InvalidState("O Minecraft já está aberto. Feche o jogo antes de iniciar outra instância.".into()));
        }
        if crate::core::launcher::session::current().is_none() {
            if let Some(previous) = crate::core::launcher::session::previous() {
                if previous.pid > 0 && previous.process_started_at.is_some()
                    && previous.process_started_at == crate::core::process::process_started_at(previous.pid)
                    && is_process_alive(previous.pid).await {
                    return Err(AppError::InvalidState("Um Minecraft da sessão anterior ainda está aberto. Feche esse jogo antes de iniciar outra instância.".into()));
                }
            }
        }
        let session_id = request.session_id.as_deref().map(uuid::Uuid::parse_str).transpose()
            .map_err(|_| AppError::InvalidInput("Identificador de sessão inválido.".into()))?;
        let session = crate::core::launcher::session::Session::begin(request.profile_id.clone(), request.version_id.clone(), app.clone(), session_id);
        let result = tokio::select! {
            biased;
            _ = session.cancelled() => {
                let pid = session.snapshot().pid;
                session.update(crate::core::launcher::session::Phase::Cancelled, "cancelled", None, None);
                if session.owns_process(pid) {
                    match stop_game(Some(pid)).await {
                        Err(error) => Err(error),
                        Ok(_) => Err(AppError::InvalidState("Abertura cancelada. Os arquivos válidos foram preservados.".into())),
                    }
                } else { Err(AppError::InvalidState("Abertura cancelada. Os arquivos válidos foram preservados.".into())) }
            }
            result = Box::pin(launch_game_inner(state, app.clone(), request, session.clone())) => result,
        };
        if let Err(error) = &result {
            session.update(crate::core::launcher::session::Phase::Failed, "failed", Some(error.to_string()), None);
            if let Some(app) = &app { crate::show_launcher(app); }
        }
        result
    })
}

async fn launch_game_inner(
    state: &AppState,
    app: Option<tauri::AppHandle>,
    request: LaunchRequest,
    session: std::sync::Arc<crate::core::launcher::session::Session>,
) -> AppResult<LaunchResponse> {

    if request.enable_vulkan == Some(false) {
        std::env::set_var("LUXMC_DISABLE_VULKAN", "1");
    } else {
        std::env::remove_var("LUXMC_DISABLE_VULKAN");
    }

    let emit_log = |msg: &str| {
        if let Some(ref a) = app {
            a.emit("launcher-log", msg).ok();
        }
        tracing::info!(target: "launch", "{}", msg);
    };

    let preparation_started = std::time::Instant::now();
    let mut phases=Vec::<serde_json::Value>::new();
    emit_log(&format!("Starting launch for version {}", request.version_id));

    let db = crate::db::shared_db().await?;

    let mut account: AccountRow =
        sqlx::query_as::<_, AccountRow>("SELECT * FROM accounts WHERE uuid = ? OR id = ? OR username = ?")
            .bind(&request.account_id)
            .bind(&request.account_id)
            .bind(&request.account_id)
            .fetch_optional(db.pool())
            .await?
            .unwrap_or_else(|| {
                let fallback_username = if request.account_id.contains("offline") {
                    request
                        .account_id
                        .replace("offline-", "")
                        .replace("offline_", "")
                } else {
                    "Player".to_string()
                };
                AccountRow {
                    id: request.account_id.clone(),
                    username: fallback_username,
                    uuid: request.account_id.clone(),
                    refresh_token: String::new(),
                    access_token: Some(String::new()),
                    expires_at: None,
                    created_at: chrono::Utc::now(),
                    updated_at: chrono::Utc::now(),
                    skin_url: None,
                    skin_variant: None,
                    cape_url: None,
                }
            });

    let mut profile =
        sqlx::query_as::<_, crate::db::models::ProfileRow>("SELECT * FROM profiles WHERE id = ?")
            .bind(&request.profile_id)
            .fetch_optional(db.pool())
            .await?
            .ok_or_else(|| {
                let msg = "No profile found. Please create a profile first.";
                emit_log(msg);
                AppError::NotFound(msg.into())
            })?;

    emit_log(&format!(
        "Account: {}, Version: {}, Profile: {}",
        account.username, profile.mc_version, profile.name
    ));

    let data_dir = crate::core::download_root::data_root();
    crate::core::instance_paths::isolate(&mut profile, &data_dir).await?;
    let backup_started = std::time::Instant::now();
    match crate::commands::world_backup::automatic(&profile.id).await {
        Ok(created) if !created.is_empty() => emit_log(&format!("Backup automático: {} mundo(s) protegido(s) antes de jogar.", created.len())),
        Ok(_) => {}
        Err(err) => {
            emit_log(&format!("Backup automático falhou ({err}); o lançamento continua sem um backup novo."));
            tracing::warn!(error = %err, "Automatic world backup failed before launch; launch continues");
        }
    }
    phases.push(serde_json::json!({"name":"backup","seconds":backup_started.elapsed().as_secs_f64()}));
    let verification_started=std::time::Instant::now();
    let fingerprint_profile = profile.clone();
    let verified = tokio::task::spawn_blocking(move || crate::core::launcher::launch_state::is_valid(&fingerprint_profile))
        .await.map_err(|error| AppError::Internal(error.to_string()))?;
    let already_played = profile.last_played.is_some();
    let fast_launch = !crate::commands::instance_lab::isolation_testing(&profile.id)? && (verified || (already_played && !profile.force_full_verification));

    if crate::commands::instance_lab::isolation_testing(&profile.id)? {
        emit_log("Diagnóstico de mods ativo: teste iniciado com a seleção temporária de JARs.");
    } else if fast_launch {
        emit_log("Fast Launch: integridade local preservada; verificação profunda ignorada.");
    } else {
        emit_log("Verificando integridade dos arquivos do modpack...");
        let integrity_started = std::time::Instant::now();
        crate::commands::instances::heal_modpack(state, &profile).await?;
        crate::commands::instances::repair_instance_duplicates(&profile).await?;
        let audit_root = std::path::PathBuf::from(&profile.game_dir);
        let deep = profile.force_full_verification;
        let mut audit = tokio::task::spawn_blocking({
            let audit_root = audit_root.clone();
            move || crate::core::mods::validation::audit(&audit_root, deep)
        }).await.map_err(|e| AppError::Internal(e.to_string()))??;
        if audit.errors.iter().any(|error| error.starts_with("Mod duplicado")) {
            let removed = tokio::task::spawn_blocking({
                let audit_root = audit_root.clone();
                move || crate::core::mods::validation::resolve_duplicate_mods(&audit_root, None)
            }).await.map_err(|e| AppError::Internal(e.to_string()))??;
            if !removed.is_empty() {
                emit_log(&format!("Luxmc removeu automaticamente {} mod(s) duplicado(s) antigo(s) para evitar falha ao iniciar (backup em .luxmc/removed-duplicates).", removed.len()));
                audit = tokio::task::spawn_blocking(move || crate::core::mods::validation::audit(&audit_root, deep)).await.map_err(|e| AppError::Internal(e.to_string()))??;
            }
        }
        if !audit.errors.is_empty() { return Err(AppError::InvalidInput(audit.errors.join("\n"))); }
        for warning in audit.warnings { emit_log(&warning); }
        crate::core::launcher::launch_state::store(&profile)?;
        if profile.force_full_verification {
            profile.force_full_verification = false;
            crate::db::schema::profiles::upsert(&db, &profile).await?;
        }
        emit_log(&format!("Integridade concluída em {:.1}s. Preparando Java e loader...", integrity_started.elapsed().as_secs_f32()));
    }

    phases.push(serde_json::json!({"name":"integrity","seconds":verification_started.elapsed().as_secs_f64()}));
    let metadata_started=std::time::Instant::now();
    let raw_req = request.version_id.trim().trim_matches('\'').trim_matches('"');
    let clean_req_ver = raw_req.split('-').next().unwrap_or(raw_req);
    let profile_mc_ver = profile.mc_version.trim().trim_matches('\'').trim_matches('"');

    let version_row = match crate::db::schema::versions::get(&db, raw_req).await? {
        Some(v) => v,
        None => {
            if let Ok(Some(v_clean)) = crate::db::schema::versions::get(&db, clean_req_ver).await {
                v_clean
            } else if let Ok(Some(v_prof)) = crate::db::schema::versions::get(&db, profile_mc_ver).await {
                v_prof
            } else {
                emit_log(&format!("Versão {} não encontrada localmente. Buscando manifesto oficial...", raw_req));
                let manifest = minecraft::fetch_version_manifest(&state.http).await?;
                if let Some(target) = manifest.versions.iter().find(|v| {
                    v.id == raw_req || v.id == clean_req_ver || v.id == profile_mc_ver
                }) {
                    let now = chrono::Utc::now().to_rfc3339();
                    let vrow = crate::db::schema::versions::VersionRow {
                        id: target.id.clone(),
                        version_type: target.version_type.clone(),
                        url: target.url.clone(),
                        time: target.release_time.clone(),
                        release_time: target.release_time.clone(),
                        fetched_at: now,
                    };
                    crate::db::schema::versions::upsert(&db, &vrow).await?;
                    vrow
                } else {
                    let msg = format!(
                        "Version {} (ou versão base {}) não encontrada no manifesto oficial. Atualize a lista de versões.",
                        raw_req, profile_mc_ver
                    );
                    emit_log(&msg);
                    return Err(AppError::NotFound(msg));
                }
            }
        }
    };

    let local_ver_json = data_dir.join("versions").join(raw_req).join(format!("{}.json", raw_req));
    let local_clean_ver_json = data_dir.join("versions").join(clean_req_ver).join(format!("{}.json", clean_req_ver));
    let local_prof_ver_json = data_dir.join("versions").join(profile_mc_ver).join(format!("{}.json", profile_mc_ver));

    emit_log(&format!("Fetching version detail for {}...", raw_req));
    let detail_request = if local_ver_json.exists() || local_clean_ver_json.exists() || local_prof_ver_json.exists() {
        Err(AppError::NotFound("Usando manifesto local em cache".into()))
    } else {
        minecraft::fetch_version_detail(&state.http, &version_row.url).await
    };
    let detail = match detail_request {
        Ok(d) => {
            let version_dir = data_dir.join("versions").join(&d.id);
            if tokio::fs::create_dir_all(&version_dir).await.is_ok() {
                let json_path = version_dir.join(format!("{}.json", d.id));
                if let Ok(serialized) = serde_json::to_string(&d) {
                    let _ = tokio::fs::write(&json_path, serialized).await;
                }
            }
            d
        }
        Err(err) => {
            if local_ver_json.exists() {
                emit_log("Modo offline ativo: carregando especificações locais da versão...");
                let content = tokio::fs::read_to_string(&local_ver_json).await
                    .map_err(AppError::Io)?;
                serde_json::from_str::<minecraft::VersionDetail>(&content)
                    .map_err(AppError::Serde)?
            } else if local_clean_ver_json.exists() {
                emit_log("Modo offline ativo: carregando especificações locais da versão base...");
                let content = tokio::fs::read_to_string(&local_clean_ver_json).await
                    .map_err(AppError::Io)?;
                serde_json::from_str::<minecraft::VersionDetail>(&content)
                    .map_err(AppError::Serde)?
            } else if local_prof_ver_json.exists() {
                emit_log("Modo offline ativo: carregando especificações da versão da instância...");
                let content = tokio::fs::read_to_string(&local_prof_ver_json).await
                    .map_err(AppError::Io)?;
                serde_json::from_str::<minecraft::VersionDetail>(&content)
                    .map_err(AppError::Serde)?
            } else {
                return Err(err);
            }
        }
    };

    emit_log(&format!(
        "Version detail fetched. Main class: {}",
        detail.main_class.as_deref().unwrap_or("unknown")
    ));

    emit_log("Verifying download...");
    phases.push(serde_json::json!({"name":"metadata","seconds":metadata_started.elapsed().as_secs_f64()}));
    let downloads_started=std::time::Instant::now();
    let mut downloader = DownloadManager::new(state.http.clone(), data_dir.clone());
    if let Some(ref a) = app {
        downloader = downloader.with_app(a.clone());
    }
    let mut java = JavaRuntimeManager::new(state.http.clone(), data_dir.clone());
    if let Some(ref a) = app {
        java = java.with_app(a.clone());
    }

    let assets_marker = detail.asset_index.as_ref().map(|index| downloader.assets_dir().join(format!(".complete_{}", index.id)));
    let assets_ready = downloader.fast_validate_assets(&detail).await;
    if assets_ready {
        if let Some(marker) = assets_marker.filter(|marker| !marker.exists()) {
            if let Some(parent) = marker.parent() {
                let _ = tokio::fs::create_dir_all(parent).await;
            }
            let _ = tokio::fs::write(marker, b"ok").await;
        }
    }
    let version_ready = assets_ready && downloader.fast_validate_version(&detail);
    if version_ready {
        emit_log("Arquivos do Minecraft e dependências estão no cache local; a instância pode ser preparada sem rede.");
    } else {
        downloader.download_version(&detail).await?;
    }
    emit_log("Download verified. Validating version...");
    emit_log("Version validated.");

    let launcher_defaults = load_launch_defaults(&db).await;
    let mut launcher = GameLauncher::new(downloader, java)
        .with_session(session.clone())
        .with_defaults(launcher_defaults)
        .with_fast_verified(fast_launch);
    phases.push(serde_json::json!({"name":"minecraftFiles","seconds":downloads_started.elapsed().as_secs_f64()}));
    let runtime_started=std::time::Instant::now();
    if let Some(ref a) = app {
        launcher = launcher.with_app(a.clone());
    }

    let game_dir = std::path::PathBuf::from(&profile.game_dir);
    tokio::fs::create_dir_all(&game_dir).await?;
    crate::core::luxmc_pack::prepare_java(&game_dir,&profile.mc_version).await?;


    let mut use_offline_session = false;
    if !account.refresh_token.is_empty() && account.expires_at.map_or(true, |expiry| expiry <= chrono::Utc::now() + chrono::Duration::minutes(10)) {
        let _guard = crate::core::auth::AUTH_REFRESH_LOCK.lock().await;
        if let Ok(Some(latest)) = crate::db::schema::accounts::get_by_id(&db, &account.id).await {
            account = latest;
        }
        if !account.refresh_token.is_empty() && account.expires_at.map_or(true, |expiry| expiry <= chrono::Utc::now() + chrono::Duration::minutes(10)) {
            let previous_refresh = account.refresh_token.clone();
            let client_id = crate::commands::auth::get_configured_client_id().await;
            match state.auth.refresh_account_with_client_id(&previous_refresh, Some(&client_id)).await {
                Ok(refreshed) => {
                    account.access_token = Some(refreshed.access_token.clone());
                    account.refresh_token = refreshed.refresh_token.clone();
                    account.expires_at = Some(chrono::DateTime::from_timestamp(refreshed.expires_at, 0).unwrap_or_default());
                    if account.skin_url.is_none() && refreshed.skin_url.is_some() {
                        account.skin_url = refreshed.skin_url;
                    }
                    if account.skin_variant.is_none() && refreshed.skin_variant.is_some() {
                        account.skin_variant = refreshed.skin_variant;
                    }
                    account.updated_at = chrono::Utc::now();
                    if let Err(error) = sqlx::query(
                        "UPDATE accounts SET access_token = ?, refresh_token = ?, expires_at = ?, updated_at = ?, skin_url = ?, skin_variant = ? WHERE id = ? AND refresh_token = ?",
                    )
                    .bind(&account.access_token)
                    .bind(&account.refresh_token)
                    .bind(&account.expires_at)
                    .bind(&account.updated_at)
                    .bind(&account.skin_url)
                    .bind(&account.skin_variant)
                    .bind(&account.id)
                    .bind(&previous_refresh)
                    .execute(db.pool())
                    .await
                    {
                        tracing::error!(
                            target: "auth",
                            "Falha ao persistir o refresh_token rotacionado para {}: {error}. A sessão pode exigir novo login na próxima execução.",
                            account.username
                        );
                    }
                }
                Err(error) => {
                    emit_log(&format!("Aviso: falha ao renovar a sessão Microsoft: {}", error));
                    let expired = account
                        .expires_at
                        .map(|exp| exp <= chrono::Utc::now() - chrono::Duration::minutes(5))
                        .unwrap_or(true);
                    if expired {
                        use_offline_session = true;
                        emit_log("A sessão Microsoft expirou e não há conexão disponível. Tentando abrir a instância em modo offline; recursos online do Minecraft não estarão disponíveis.");
                    }
                }
            }
        }
    }

    let token_str = account.access_token.as_deref().unwrap_or("");
    let is_real_msa = !use_offline_session
        && !token_str.is_empty()
        && !token_str.starts_with("offline")
        && !token_str.starts_with("token_")
        && !token_str.starts_with("dev-")
        && token_str.len() > 100;

    let (final_uuid, final_token, user_type) = if is_real_msa {
        (account.uuid.clone(), token_str.to_string(), "msa")
    } else {
        (compute_offline_uuid(&account.username), "-".to_string(), "mojang")
    };

    let effective_skin_url = request
        .skin_url
        .filter(|s| !s.trim().is_empty())
        .or_else(|| account.skin_url.filter(|s| !s.trim().is_empty()))
        .or_else(|| (!is_real_msa).then(|| format!("https://minotar.net/skin/{}", account.username)));

    let effective_skin_variant = request
        .skin_variant
        .filter(|s| !s.trim().is_empty())
        .or_else(|| account.skin_variant.filter(|s| !s.trim().is_empty()))
        .unwrap_or_else(|| "classic".to_string());

    let effective_cape_url = request
        .cape_url
        .filter(|c| !c.trim().is_empty())
        .or_else(|| account.cape_url.filter(|c| !c.trim().is_empty()));

    if let Some(hook) = profile.pre_launch_hook.as_deref() {
        scan_before_launch(&profile, &app).await?;
        emit_log(&format!("Executando hook pré-lançamento: {}", hook.trim()));
        let hook_env = crate::core::hooks::HookEnv {
            profile_id: &profile.id,
            profile_name: &profile.name,
            version_id: &detail.id,
            game_dir: &game_dir,
            exit_code: None,
        };
        crate::core::hooks::run("pré-lançamento", hook, &hook_env).await?;
        emit_log("Hook pré-lançamento concluído.");
    }

    emit_log(&format!(
        "Spawning Java process for {} ({}, {})...",
        account.username, user_type, final_uuid
    ));
    let pid = launcher
        .launch(
            &detail,
            &account.username,
            &final_uuid,
            &final_token,
            user_type,
            &game_dir,
            &profile,
            effective_skin_url.as_deref(),
            Some(&effective_skin_variant),
            effective_cape_url.as_deref(),
            request.server_ip.as_deref(),
            request.server_port,
            request.quick_play_singleplayer.as_deref(),
        )
        .await?;

    emit_log(&format!("Game launched with PID {}. Launcher preparation: {:.2}s", pid, preparation_started.elapsed().as_secs_f64()));
    phases.push(serde_json::json!({"name":"javaLoaderAndProcess","seconds":runtime_started.elapsed().as_secs_f64()}));
    let perf_profile_id = request.profile_id.clone();
    let perf_payload = serde_json::json!({"kind":"preparation","seconds":preparation_started.elapsed().as_secs_f64(),"pid":pid,"phases":phases});
    tokio::spawn(async move {
        let _ = crate::commands::experience::record_performance(&perf_profile_id, perf_payload).await;
    });
    Ok(LaunchResponse { pid, session_id: session.id() })
}

#[tauri::command]
pub async fn launch_game(
    app: tauri::AppHandle,
    request: LaunchRequest,
) -> AppResult<LaunchResponse> {
    tokio::spawn(async move {
        let state = app.state::<AppState>();
        launch_game_core(state.inner(), Some(app.clone()), request).await
    }).await.map_err(|error| AppError::Internal(format!("Falha na tarefa de lançamento: {error}")))?
}

pub async fn launch_game_daemon(
    state: &AppState,
    request: LaunchRequest,
) -> AppResult<LaunchResponse> {
    launch_game_core(state, None, request).await
}

async fn load_launch_defaults(db: &crate::db::Db) -> crate::core::launcher::LaunchDefaults {
    use sqlx::Row;
    let Ok(Some(row)) = sqlx::query("SELECT value FROM app_settings WHERE key = 'app'")
        .fetch_optional(db.pool())
        .await
    else {
        return crate::core::launcher::LaunchDefaults::default();
    };
    let raw: String = row.try_get("value").unwrap_or_default();
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return crate::core::launcher::LaunchDefaults::default();
    };
    crate::core::launcher::LaunchDefaults {
        ram_mb: value.get("maxRamMb").and_then(|v| v.as_i64()).filter(|v| *v >= 256),
        min_ram_mb: value.get("minRamMb").and_then(|v| v.as_i64()).filter(|v| *v > 0),
        java_path: value.get("javaPath").and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned),
        jvm_args: value.get("jvmArgs").and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned),
        mangohud: value.get("mangohud").and_then(|v| v.as_bool()),
        gamemode: value.get("gamemode").and_then(|v| v.as_bool()),
    }
}

async fn is_process_alive(pid: u32) -> bool {
    tokio::task::spawn_blocking(move || {
        let spid = sysinfo::Pid::from_u32(pid);
        let mut sys = sysinfo::System::new();
        sys.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[spid]), true);
        sys.process(spid).is_some()
    })
    .await
    .unwrap_or(false)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameLaunchStatus {
    running: bool,
    window_ready: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveGameMetrics {
    pub pid: u32,
    pub memory_mb: f64,
    pub cpu_percent: f32,
    pub uptime_secs: u64,
}

static GAME_METRICS_SYS: std::sync::LazyLock<std::sync::Mutex<sysinfo::System>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(sysinfo::System::new()));

#[tauri::command]
pub async fn active_game_metrics() -> AppResult<Option<ActiveGameMetrics>> {
    let pid = crate::core::launcher::get_active_game_pid();
    if pid == 0 {
        return Ok(None);
    }
    tokio::task::spawn_blocking(move || {
        let spid = sysinfo::Pid::from_u32(pid);
        let mut sys = GAME_METRICS_SYS.lock().unwrap_or_else(|e| e.into_inner());
        sys.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[spid]), true);
        let Some(proc) = sys.process(spid) else {
            return None;
        };
        let cores = sysinfo::System::physical_core_count().unwrap_or(1).max(1) as f32;
        Some(ActiveGameMetrics {
            pid,
            memory_mb: (proc.memory() as f64) / (1024.0 * 1024.0),
            cpu_percent: (proc.cpu_usage() / cores).clamp(0.0, 100.0),
            uptime_secs: proc.run_time(),
        })
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))
}

#[tauri::command]
pub async fn launch_session_status() -> AppResult<Option<crate::core::launcher::session::Snapshot>> {
    if let Some(session) = crate::core::launcher::session::current() { return Ok(Some(session.snapshot())); }
    let mut previous = crate::core::launcher::session::previous();
    if let Some(value) = &mut previous {
        if !value.phase.terminal() {
            value.failed_stage = Some(value.stage.clone());
            value.phase = crate::core::launcher::session::Phase::Failed;
            value.error = Some("A sessão anterior foi interrompida. Consulte os logs antes de tentar novamente.".into());
        }
    }
    Ok(previous)
}

#[tauri::command]
pub async fn cancel_launch(session_id: String) -> AppResult<bool> {
    Ok(crate::core::launcher::session::current().is_some_and(|session| session.request_cancel(&session_id)))
}

#[tauri::command]
pub async fn game_launch_status(pid: u32, session_id: Option<String>) -> AppResult<GameLaunchStatus> {
    let owner = crate::core::launcher::session::current().is_some_and(|session| {
        session_id.as_ref().map_or(true, |id| id == &session.id()) && session.owns_process(pid)
    });
    let running = owner && crate::core::launcher::get_active_game_pid() == pid && is_process_alive(pid).await;
    let window_ready = running && crate::core::process::has_visible_window(pid);
    Ok(GameLaunchStatus { running, window_ready })
}

async fn wait_for_process_exit(pid: u32, timeout_ms: u64) -> bool {
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(timeout_ms);
    loop {
        if !is_process_alive(pid).await {
            return true;
        }
        if std::time::Instant::now() >= deadline {
            return false;
        }
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    }
}

fn is_owned_crash_assistant(name: &std::ffi::OsStr, command: &[std::ffi::OsString], cwd: Option<&std::path::Path>, game_dir: &std::path::Path, game_pid: u32) -> bool {
    if !matches!(name.to_string_lossy().to_ascii_lowercase().as_str(), "java" | "java.exe" | "javaw" | "javaw.exe")
        || !command.iter().any(|argument| argument == "dev.kostromdan.mods.crash_assistant.app.class_loading.Boot") {
        return false;
    }
    let Some(argument) = command.windows(2).find(|pair| pair[0] == "--args-file").map(|pair| &pair[1]) else { return false; };
    let path = std::path::Path::new(argument);
    let Some(timestamp) = path.file_name().and_then(|name| name.to_str()).and_then(|name| name.strip_prefix(&format!("{game_pid}_"))).and_then(|name| name.strip_suffix("_args.info")) else { return false; };
    if timestamp.is_empty() || !timestamp.bytes().all(|byte| byte.is_ascii_digit()) { return false; }
    let path = if path.is_absolute() { path.to_path_buf() } else if let Some(cwd) = cwd { cwd.join(path) } else { return false; };
    let Ok(path) = path.canonicalize() else { return false; };
    let Ok(owned) = game_dir.join("local/crash_assistant").canonicalize() else { return false; };
    path.is_file() && path.parent() == Some(owned.as_path())
}

pub(crate) async fn stop_owned_crash_assistant(game_dir: std::path::PathBuf, game_pid: u32) -> AppResult<()> {
    let stopped = tokio::task::spawn_blocking(move || {
        let mut system = sysinfo::System::new();
        system.refresh_processes_specifics(sysinfo::ProcessesToUpdate::All, true, sysinfo::ProcessRefreshKind::nothing().with_cmd(sysinfo::UpdateKind::Always).with_cwd(sysinfo::UpdateKind::Always));
        system.processes().iter().filter_map(|(pid, process)| {
            if !is_owned_crash_assistant(process.name(), process.cmd(), process.cwd(), &game_dir, game_pid) { return None; }
            let _ = process.kill();
            Some(pid.as_u32())
        }).collect::<Vec<_>>()
    }).await.map_err(|error| AppError::Internal(error.to_string()))?;
    for pid in stopped {
        if !wait_for_process_exit(pid, 3_000).await { return Err(AppError::InvalidState("O auxiliar do modpack ainda está encerrando; aguarde antes de excluir a instância.".into())); }
    }
    Ok(())
}

#[tauri::command]
pub async fn stop_game(pid: Option<u32>) -> AppResult<bool> {
    let target_pid = match pid {
        Some(p) if p > 0 => p,
        _ => crate::core::launcher::get_active_game_pid(),
    };

    if target_pid == 0 {
        return Ok(false);
    }
    if crate::core::launcher::get_active_game_pid() != target_pid
        || !crate::core::launcher::session::current().is_some_and(|session| session.owns_process(target_pid)) {
        return Err(AppError::InvalidState("Esse processo não pertence à sessão ativa do Luxmc.".into()));
    }
    #[cfg(windows)]
    let _process_guard = crate::core::launcher::session::current()
        .and_then(|session| session.snapshot().process_started_at)
        .ok_or_else(|| AppError::InvalidState("Não foi possível confirmar a identidade do Minecraft.".into()))
        .and_then(|creation| crate::core::process::hold_owned_process(target_pid, creation).map_err(AppError::Io))?;

    tracing::info!(target: "launch", "Terminating Minecraft process with PID {}", target_pid);

    let game_dir = crate::core::launcher::get_active_game_dir().filter(|_| crate::core::launcher::get_active_game_pid() == target_pid);
    if let Some(game_dir) = game_dir.as_ref() {
        let crash_dir = game_dir.join("local").join("crash_assistant");
        if crash_dir.is_dir() {
            let normal_stop = crash_dir.join(format!("normal_stop_pid{}.tmp", target_pid));
            let prevent_window = crash_dir.join(format!("prevent_crash_assistant_window_pid{}.tmp", target_pid));
            let _ = tokio::fs::write(&normal_stop, b"").await;
            let _ = tokio::fs::write(&prevent_window, b"").await;
        }
    }

    #[cfg(unix)]
    let exited = {
        let _ = crate::core::process::tokio_command("pkill")
            .args(["-TERM", "-P", &target_pid.to_string()])
            .output()
            .await;
        let _ = crate::core::process::tokio_command("kill")
            .args(["-TERM", &target_pid.to_string()])
            .output()
            .await;
        wait_for_process_exit(target_pid, 6_000).await
    };

    #[cfg(windows)]
    let exited = {
        let _ = crate::core::process::tokio_command("taskkill")
            .args(["/PID", &target_pid.to_string(), "/T"])
            .output()
            .await;
        wait_for_process_exit(target_pid, 6_000).await
    };

    if !exited {
        tracing::info!(target: "launch", "PID {} ignored graceful shutdown, forcing termination", target_pid);
        #[cfg(unix)]
        {
            let _ = crate::core::process::tokio_command("pkill")
                .args(["-9", "-P", &target_pid.to_string()])
                .output()
                .await;

            let _ = crate::core::process::tokio_command("kill")
                .args(["-9", "--", &format!("-{}", target_pid)])
                .output()
                .await;

            let _ = crate::core::process::tokio_command("kill")
                .args(["-9", &target_pid.to_string()])
                .output()
                .await;
        }

        #[cfg(windows)]
        {
            let _ = crate::core::process::tokio_command("taskkill")
                .args(["/PID", &target_pid.to_string(), "/F", "/T"])
                .output()
                .await;
        }

    } else {
        #[cfg(unix)]
        {
            let _ = crate::core::process::tokio_command("pkill")
                .args(["-KILL", "-P", &target_pid.to_string()])
                .output()
                .await;
        }
        #[cfg(windows)]
        {
            let _ = crate::core::process::tokio_command("taskkill")
                .args(["/PID", &target_pid.to_string(), "/T", "/F"])
                .output()
                .await;
        }
        tracing::info!(target: "launch", "PID {} stopped gracefully", target_pid);
    }

    if !wait_for_process_exit(target_pid, 3_000).await { return Err(AppError::InvalidState("O Minecraft ainda está encerrando; aguarde antes de excluir a instância.".into())); }
    if let Some(game_dir) = game_dir { stop_owned_crash_assistant(game_dir, target_pid).await?; }
    for _ in 0..60 {
        if crate::core::launcher::get_active_game_pid() != target_pid { break; }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    if crate::core::launcher::get_active_game_pid() == target_pid {
        crate::core::launcher::clear_active_game_pid();
        crate::core::launcher::clear_active_game_dir();
    }
    Ok(true)
}

#[cfg(test)]
mod stop_tests {
    use super::*;

    #[test]
    fn repair_futures_fit_the_windows_dispatch_stack() {
        std::thread::Builder::new().stack_size(1024 * 1024).spawn(|| {
            let state = AppState::default();
            let game = crate::commands::instance_tools::instance_repair_core(None, &state.http, "missing".into());
            let pack = crate::commands::instances::instance_repair_modpack_core(None, &state, "missing".into());
            assert!(std::mem::size_of_val(&game) <= 64 * 1024);
            assert!(std::mem::size_of_val(&pack) <= 64 * 1024);
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
            runtime.block_on(async {
                assert!(game.await.is_err());
                assert!(pack.await.is_err());
            });
        }).unwrap().join().unwrap();
    }

    #[test]
    fn launch_future_fits_the_windows_dispatch_stack() {
        let bytes = std::thread::Builder::new().stack_size(1024 * 1024).spawn(|| {
            let state = AppState::default();
            let request = LaunchRequest {
                session_id: None,
                version_id: "26.3".into(), account_id: "fixture".into(), profile_id: "fixture".into(),
                enable_vulkan: None, skin_url: None, skin_variant: None, cape_url: None,
                server_ip: None, server_port: None, quick_play_singleplayer: None,
            };
            let future = launch_game_core(&state, None, request);
            let bytes = std::mem::size_of_val(&future);
            let _guard = state.launch_lock.try_lock().unwrap();
            let result = futures_util::FutureExt::now_or_never(future).unwrap();
            assert!(matches!(result, Err(AppError::InvalidState(_))));
            bytes
        }).unwrap().join().unwrap();
        eprintln!("launch future: {bytes} bytes");
        assert!(bytes <= 64 * 1024, "Launch future consumes {bytes} bytes before its first poll");
    }

    #[test]
    fn crash_assistant_matches_only_the_exact_game_session_and_directory() {
        let game = tempfile::tempdir().unwrap();
        let other = tempfile::tempdir().unwrap();
        let directory = game.path().join("local/crash_assistant");
        std::fs::create_dir_all(&directory).unwrap();
        let arguments = directory.join("123_1791592651499_args.info");
        std::fs::write(&arguments, "fixture").unwrap();
        let command = vec!["javaw.exe".into(), "dev.kostromdan.mods.crash_assistant.app.class_loading.Boot".into(), "--args-file".into(), arguments.clone().into_os_string()];
        assert!(is_owned_crash_assistant(std::ffi::OsStr::new("javaw.exe"), &command, Some(game.path()), game.path(), 123));
        assert!(!is_owned_crash_assistant(std::ffi::OsStr::new("javaw.exe"), &command, Some(game.path()), game.path(), 456));
        assert!(!is_owned_crash_assistant(std::ffi::OsStr::new("other.exe"), &command, Some(game.path()), game.path(), 123));
        assert!(!is_owned_crash_assistant(std::ffi::OsStr::new("javaw.exe"), &command, Some(game.path()), other.path(), 123));
        let relative = vec![command[0].clone(), command[1].clone(), command[2].clone(), "local/crash_assistant/123_1791592651499_args.info".into()];
        assert!(is_owned_crash_assistant(std::ffi::OsStr::new("javaw.exe"), &relative, Some(game.path()), game.path(), 123));
        assert!(!is_owned_crash_assistant(std::ffi::OsStr::new("javaw.exe"), &relative, Some(other.path()), game.path(), 123));
        assert!(!is_owned_crash_assistant(std::ffi::OsStr::new("javaw.exe"), &relative, None, game.path(), 123));
    }
}
