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

struct AbortOnDrop<T>(Option<tokio::task::JoinHandle<T>>);

impl<T> Drop for AbortOnDrop<T> {
    fn drop(&mut self) {
        if let Some(handle) = self.0.take() {
            handle.abort();
        }
    }
}

pub(crate) async fn scan_before_launch(profile: &crate::db::models::ProfileRow, app: &Option<tauri::AppHandle>) -> AppResult<()> {
    let shield_started = std::time::Instant::now();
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
    tracing::info!(target: "launch_timing", "[launch-timing] shield_before_launch jars={} clean={} ms={}", result.total_scanned, result.is_clean, shield_started.elapsed().as_millis());
    crate::commands::shield::enforce_scan(&result)
}

/// Candidatos de versão em ordem de prioridade, sem duplicatas
/// (ex.: "1.21.1" gera raw == clean == profile e antes eram 3 consultas/stats iguais).
fn version_candidates(raw_req: &str, profile_mc_ver: &str) -> Vec<String> {
    let clean_req_ver = raw_req.split('-').next().unwrap_or(raw_req);
    let mut candidates: Vec<String> = Vec::with_capacity(3);
    for candidate in [raw_req, clean_req_ver, profile_mc_ver] {
        if !candidates.iter().any(|existing| existing == candidate) {
            candidates.push(candidate.to_string());
        }
    }
    candidates
}

/// Resolve o VersionDetail (cache local ou rede). Roda numa task própria para
/// sobrepor isolate/fingerprint/integridade/backup/auth: depende só de
/// version_id + mc_version do perfil + data_dir, nunca do resultado da
/// integridade — o lançamento continua bloqueado se a integridade falhar,
/// apenas o cache oficial de metadados pode ter sido aquecido.
async fn resolve_version_detail(
    db: std::sync::Arc<crate::db::Db>,
    http: reqwest::Client,
    data_dir: std::path::PathBuf,
    raw_req: String,
    profile_mc_ver: String,
    app: Option<tauri::AppHandle>,
) -> AppResult<minecraft::VersionDetail> {
    let emit_log = |msg: &str| {
        if let Some(ref a) = app {
            a.emit("launcher-log", msg).ok();
        }
        tracing::info!(target: "launch", "{}", msg);
    };
    let candidates = version_candidates(&raw_req, &profile_mc_ver);
    // Cache local primeiro: havendo JSON local, o detalhe vem dele e a linha
    // em mc_versions (e o possível fetch do manifesto oficial, timeout de
    // 12s) era trabalho serial jogado fora, pois version_row.url só é usado
    // para buscar o detalhe na rede.
    let local_json = candidates.iter()
        .map(|candidate| data_dir.join("versions").join(candidate).join(format!("{candidate}.json")))
        .find(|path| path.exists());
    if let Some(local_json) = local_json {
        emit_log("Modo offline ativo: carregando especificações locais da versão...");
        let content = tokio::fs::read(&local_json).await.map_err(AppError::Io)?;
        return serde_json::from_slice::<minecraft::VersionDetail>(&content).map_err(AppError::Serde);
    }
    let mut version_row = None;
    for (index, candidate) in candidates.iter().enumerate() {
        match crate::db::schema::versions::get(&db, candidate).await {
            Ok(Some(row)) => { version_row = Some(row); break; }
            Ok(None) => {}
            // Preserva a semântica anterior: erro na consulta principal propaga,
            // erros nos fallbacks são ignorados.
            Err(error) if index == 0 => return Err(error),
            Err(_) => {}
        }
    }
    let version_row = match version_row {
        Some(row) => row,
        None => {
            emit_log(&format!("Versão {} não encontrada localmente. Buscando manifesto oficial...", raw_req));
            let manifest = minecraft::fetch_version_manifest(&http).await?;
            let Some(target) = manifest.versions.iter().find(|v| candidates.iter().any(|candidate| candidate == &v.id)) else {
                let msg = format!(
                    "Version {} (ou versão base {}) não encontrada no manifesto oficial. Atualize a lista de versões.",
                    raw_req, profile_mc_ver
                );
                emit_log(&msg);
                return Err(AppError::NotFound(msg));
            };
            let now = chrono::Utc::now().to_rfc3339();
            let row = crate::db::schema::versions::VersionRow {
                id: target.id.clone(),
                version_type: target.version_type.clone(),
                url: target.url.clone(),
                time: target.release_time.clone(),
                release_time: target.release_time.clone(),
                fetched_at: now,
            };
            crate::db::schema::versions::upsert(&db, &row).await?;
            row
        }
    };
    emit_log(&format!("Fetching version detail for {}...", raw_req));
    let detail = minecraft::fetch_version_detail(&http, &version_row.url).await?;
    // Escrita atômica (temp + rename): esta task pode ser abortada se a
    // integridade falhar ou o lançamento for cancelado, e um JSON truncado
    // envenenaria o cache local usado pelos próximos lançamentos.
    let version_dir = data_dir.join("versions").join(&detail.id);
    if tokio::fs::create_dir_all(&version_dir).await.is_ok() {
        if let Ok(serialized) = serde_json::to_string(&detail) {
            let temporary = version_dir.join(format!(".{}.{}.part", detail.id, uuid::Uuid::new_v4()));
            if tokio::fs::write(&temporary, serialized).await.is_ok()
                && tokio::fs::rename(&temporary, version_dir.join(format!("{}.json", detail.id))).await.is_err() {
                let _ = tokio::fs::remove_file(&temporary).await;
            }
        }
    }
    Ok(detail)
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
        let previous = if crate::core::launcher::session::current().is_none() {
            crate::core::launcher::session::previous()
                .filter(|previous| previous.pid > 0 && previous.process_started_at.is_some())
        } else {
            None
        };
        // As duas checagens são independentes e ambas consultam o SO (sysinfo):
        // rodam em paralelo. Para a sessão anterior, o started_at idêntico já
        // prova que o processo (o mesmo, não um PID reciclado) está vivo, então
        // o is_process_alive extra era uma segunda consulta duplicada; e o
        // process_started_at síncrono sai do worker async via spawn_blocking.
        let (active_alive, previous_alive) = tokio::join!(
            async { active_pid > 0 && is_process_alive(active_pid).await },
            async {
                match previous {
                    Some(previous) => tokio::task::spawn_blocking(move || {
                        previous.process_started_at == crate::core::process::process_started_at(previous.pid)
                    }).await.unwrap_or(false),
                    None => false,
                }
            }
        );
        if active_alive {
            return Err(AppError::InvalidState("O Minecraft já está aberto. Feche o jogo antes de iniciar outra instância.".into()));
        }
        if previous_alive {
            return Err(AppError::InvalidState("Um Minecraft da sessão anterior ainda está aberto. Feche esse jogo antes de iniciar outra instância.".into()));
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

    // Defaults (app_settings) só são usados na construção do launcher, bem
    // depois: a consulta sai já, em paralelo com todo o resto, em vez de
    // serializar no caminho crítico perto do spawn.
    let defaults_task = tokio::spawn({
        let db = db.clone();
        async move { load_launch_defaults(&db).await }
    });

    // Conta e perfil são consultas independentes (pool de 8 conexões):
    // antes eram dois awaits seriais antes de qualquer trabalho paralelo.
    let (account_row, profile_row) = tokio::try_join!(
        sqlx::query_as::<_, AccountRow>("SELECT * FROM accounts WHERE uuid = ? OR id = ? OR username = ?")
            .bind(&request.account_id)
            .bind(&request.account_id)
            .bind(&request.account_id)
            .fetch_optional(db.pool()),
        sqlx::query_as::<_, crate::db::models::ProfileRow>("SELECT * FROM profiles WHERE id = ?")
            .bind(&request.profile_id)
            .fetch_optional(db.pool())
    )?;
    let mut account: AccountRow = account_row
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

    let mut profile = profile_row
            .ok_or_else(|| {
                let msg = "No profile found. Please create a profile first.";
                emit_log(msg);
                AppError::NotFound(msg.into())
            })?;

    emit_log(&format!(
        "Account: {}, Version: {}, Profile: {}",
        account.username, profile.mc_version, profile.name
    ));

    let auth_refresh = spawn_auth_refresh(state, &db, &account);

    let data_dir = crate::core::download_root::data_root();
    // Metadados da versão em paralelo com isolate/fingerprint/integridade/
    // backup/auth (ver resolve_version_detail). AbortOnDrop: se a
    // integridade bloquear o lançamento, não sobra fetch/cache órfão.
    let metadata_started = std::time::Instant::now();
    let mut metadata_task = AbortOnDrop(Some(tokio::spawn(resolve_version_detail(
        db.clone(),
        state.http.clone(),
        data_dir.clone(),
        request.version_id.trim().trim_matches('\'').trim_matches('"').to_string(),
        profile.mc_version.trim().trim_matches('\'').trim_matches('"').to_string(),
        app.clone(),
    ))));
    crate::core::instance_paths::isolate(&mut profile, &data_dir).await?;
    let backup_profile_id = profile.id.clone();
    let mut backup_task = AbortOnDrop(Some(tokio::spawn(async move {
        let started = std::time::Instant::now();
        let result = crate::commands::world_backup::automatic(&backup_profile_id).await;
        (result, started.elapsed())
    })));
    let verification_started=std::time::Instant::now();
    let fingerprint_profile = profile.clone();
    // isolation_testing é leitura síncrona de arquivo: vai junto no mesmo
    // spawn_blocking do fingerprint em vez de bloquear o worker async depois.
    let (verified, isolation_testing) = tokio::task::spawn_blocking(move || {
        let isolation = crate::commands::instance_lab::isolation_testing(&fingerprint_profile.id);
        (crate::core::launcher::launch_state::is_valid(&fingerprint_profile), isolation)
    }).await.map_err(|error| AppError::Internal(error.to_string()))?;
    let isolation_testing = isolation_testing?;
    let fast_launch = !isolation_testing && verified;
    tracing::info!(target: "launch_timing", "[launch-timing] fingerprint verified={} fast_launch={} ms={}", verified, fast_launch, verification_started.elapsed().as_millis());

    if isolation_testing {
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
        if profile.force_full_verification {
            profile.force_full_verification = false;
            crate::db::schema::profiles::upsert(&db, &profile).await?;
        }
        emit_log(&format!("Integridade concluída em {:.1}s. Preparando Java e loader...", integrity_started.elapsed().as_secs_f32()));
    }

    phases.push(serde_json::json!({"name":"integrity","seconds":verification_started.elapsed().as_secs_f64()}));
    // prepare_java (essentials/options/skin agent no game_dir) só depende do
    // perfil já isolado e da integridade concluída — rodar antes do
    // fingerprint mudaria resourcepacks e invalidaria o Fast Launch. Daqui
    // em diante sobrepõe metadados/downloads/backup/auth; o await fica no
    // mesmo ponto de antes, antes de backup/hook/spawn. O create_dir_all do
    // game_dir que existia aqui era duplicado: o isolate já garante a pasta
    // e o próprio prepare_java cria a raiz.
    let game_dir = std::path::PathBuf::from(&profile.game_dir);
    let mut prepare_task = AbortOnDrop(Some(tokio::spawn({
        let game_dir = game_dir.clone();
        let mc_version = profile.mc_version.clone();
        async move { crate::core::luxmc_pack::prepare_java(&game_dir, &mc_version).await }
    })));
    let detail = std::sync::Arc::new(
        metadata_task.0.take().expect("metadata task").await
            .map_err(|error| AppError::Internal(error.to_string()))??,
    );
    emit_log(&format!(
        "Version detail fetched. Main class: {}",
        detail.main_class.as_deref().unwrap_or("unknown")
    ));

    emit_log("Verifying download...");
    // Wall total da task de metadados, incluindo o trecho sobreposto à
    // integridade; a espera residual é o que custou no caminho crítico.
    let metadata_ms = metadata_started.elapsed().as_millis();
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
    let assets_started = std::time::Instant::now();
    // fast_validate_version é síncrono e faz join de threads de stat: dentro
    // do join! ele bloqueava um worker async inteiro. Em spawn_blocking, os
    // dois validates rodam de verdade em paralelo e o worker fica livre para
    // backup/auth/prepare concluírem. O Arc evita clonar o VersionDetail.
    let (assets_ready, version_files_ready) = tokio::join!(
        downloader.fast_validate_assets(&detail),
        tokio::task::spawn_blocking({
            let detail = detail.clone();
            let http = state.http.clone();
            let data_dir = data_dir.clone();
            move || DownloadManager::new(http, data_dir).fast_validate_version(&detail)
        })
    );
    let version_files_ready = version_files_ready.unwrap_or(false);
    tracing::info!(target: "launch_timing", "[launch-timing] assets_ready={} version_files_ready={} ms={}", assets_ready, version_files_ready, assets_started.elapsed().as_millis());
    if assets_ready {
        if let Some(marker) = assets_marker {
            // Marker é só cache para o próximo lançamento (erro já era
            // ignorado): escreve em background, sem create_dir_all — se os
            // assets estão prontos, o diretório pai comprovadamente existe.
            tokio::spawn(async move {
                if !tokio::fs::try_exists(&marker).await.unwrap_or(false) {
                    let _ = tokio::fs::write(marker, b"ok").await;
                }
            });
        }
    }
    let version_ready = assets_ready && version_files_ready;
    if version_ready {
        emit_log("Arquivos do Minecraft e dependências estão no cache local; a instância pode ser preparada sem rede.");
    } else {
        downloader.download_version(&detail).await?;
    }
    emit_log("Download verified. Validating version...");
    emit_log("Version validated.");

    let launcher_defaults = defaults_task.await.unwrap_or_default();
    let mut launcher = GameLauncher::new(downloader, java)
        .with_session(session.clone())
        .with_defaults(launcher_defaults)
        .with_fast_verified(fast_launch && profile.pre_launch_hook.is_none());
    tracing::info!(target: "launch", "[launch-timing] metadata_ms={} minecraft_files_ms={}", metadata_ms, downloads_started.elapsed().as_millis());
    phases.push(serde_json::json!({"name":"minecraftFiles","seconds":downloads_started.elapsed().as_secs_f64()}));
    let runtime_started=std::time::Instant::now();
    if let Some(ref a) = app {
        launcher = launcher.with_app(a.clone());
    }

    prepare_task.0.take().expect("prepare task").await
        .map_err(|error| AppError::Internal(error.to_string()))??;


    let backup_wait_started = std::time::Instant::now();
    match backup_task.0.take().expect("backup task").await {
        Ok((Ok(created), elapsed)) => {
            if !created.is_empty() {
                emit_log(&format!("Backup automático: {} mundo(s) protegido(s) antes de jogar.", created.len()));
            }
            tracing::info!(target: "launch_timing", "[launch-timing] backup_total_ms={} backup_wait_ms={}", elapsed.as_millis(), backup_wait_started.elapsed().as_millis());
        }
        Ok((Err(err), _)) => {
            emit_log(&format!("Backup automático falhou ({err}); o lançamento continua sem um backup novo."));
            tracing::warn!(error = %err, "Automatic world backup failed before launch; launch continues");
        }
        Err(error) => {
            emit_log(&format!("Backup automático falhou ({error}); o lançamento continua sem um backup novo."));
            tracing::warn!(error = %error, "Automatic world backup task failed before launch; launch continues");
        }
    }
    phases.push(serde_json::json!({"name":"backup","seconds":backup_wait_started.elapsed().as_secs_f64()}));

    if let Some(hook) = profile.pre_launch_hook.as_deref() {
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
        // Sem scan serial aqui: com hook, fast_verified é false (ver
        // with_fast_verified acima), então o GameLauncher roda o
        // scan_before_launch pós-hook em paralelo com nativos/aparência e
        // continua bloqueando o spawn se houver malware. O scan duplicado
        // neste ponto só somava o tempo inteiro do Shield ao caminho crítico.
    }

    let mut use_offline_session = false;
    if let Some((handle, auth_started)) = auth_refresh {
        let wait_started = std::time::Instant::now();
        let token_still_valid = account.access_token.as_deref().is_some_and(|token| !token.is_empty())
            && account.expires_at.is_some_and(|expiry| expiry > chrono::Utc::now() + chrono::Duration::minutes(2));
        // O teto conta desde o spawn do refresh: a preparação inteira
        // (integridade/metadados/downloads/backup/hook) já foi tempo de
        // espera. Antes o relógio só começava aqui e um refresh travado
        // somava +4s/+30s seriais mesmo após minutos de preparação.
        let cap = auth_wait_remaining(auth_started, if token_still_valid {
            std::time::Duration::from_secs(4)
        } else {
            std::time::Duration::from_secs(30)
        });
        let outcome = if cap.is_zero() && handle.is_finished() {
            Ok(handle.await)
        } else {
            tokio::time::timeout(cap, handle).await
        };
        match outcome {
            Ok(Ok(AuthRefreshOutcome::Current(latest))) => {
                account = latest;
            }
            Ok(Ok(AuthRefreshOutcome::Refreshed(latest))) => {
                account = latest;
            }
            Ok(Ok(AuthRefreshOutcome::Failed(error))) => {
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
            Ok(Err(error)) => {
                emit_log(&format!("Aviso: falha ao renovar a sessão Microsoft: {}", error));
                if !token_still_valid {
                    use_offline_session = true;
                }
            }
            Err(_) => {
                if token_still_valid {
                    emit_log("Renovação da sessão Microsoft continua em segundo plano; abrindo com o token atual ainda válido.");
                } else {
                    use_offline_session = true;
                    emit_log("A sessão Microsoft expirou e a renovação demorou demais. Tentando abrir a instância em modo offline; recursos online do Minecraft não estarão disponíveis.");
                }
            }
        }
        tracing::info!(target: "launch", "[launch-timing] auth_refresh_wait_ms={}", wait_started.elapsed().as_millis());
        phases.push(serde_json::json!({"name":"authRefreshWait","seconds":wait_started.elapsed().as_secs_f64()}));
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

enum AuthRefreshOutcome {
    Current(AccountRow),
    Refreshed(AccountRow),
    Failed(String),
}

fn auth_refresh_needed(account: &AccountRow) -> bool {
    !account.refresh_token.is_empty()
        && account.expires_at.map_or(true, |expiry| expiry <= chrono::Utc::now() + chrono::Duration::minutes(10))
}

fn auth_wait_remaining(started: std::time::Instant, cap: std::time::Duration) -> std::time::Duration {
    cap.saturating_sub(started.elapsed())
}

fn spawn_auth_refresh(
    state: &AppState,
    db: &crate::db::Db,
    account: &AccountRow,
) -> Option<(tokio::task::JoinHandle<AuthRefreshOutcome>, std::time::Instant)> {
    if !auth_refresh_needed(account) {
        return None;
    }
    let auth = state.auth.clone();
    let db = db.clone();
    let mut account = account.clone();
    let started = std::time::Instant::now();
    Some((tokio::spawn(async move {
        let _guard = crate::core::auth::AUTH_REFRESH_LOCK.lock().await;
        if let Ok(Some(latest)) = crate::db::schema::accounts::get_by_id(&db, &account.id).await {
            account = latest;
        }
        if !auth_refresh_needed(&account) {
            return AuthRefreshOutcome::Current(account);
        }
        let previous_refresh = account.refresh_token.clone();
        let client_id = crate::commands::auth::get_configured_client_id().await;
        match auth.refresh_account_with_client_id(&previous_refresh, Some(&client_id)).await {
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
                tracing::info!(target: "launch", "[launch-timing] auth_refresh_total_ms={}", started.elapsed().as_millis());
                AuthRefreshOutcome::Refreshed(account)
            }
            Err(error) => AuthRefreshOutcome::Failed(error.to_string()),
        }
    }), started))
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
    if pid == 0 {
        return false;
    }
    // Checagem de existência não precisa do sysinfo (System::new + refresh
    // por chamada, no Play, no polling de status e no loop de parada):
    // /proc no Linux e OpenProcess+creation time no Windows respondem o
    // mesmo "existe?" com uma syscall. Identidade (PID reciclado) continua
    // sendo conferida separadamente via process_started_at onde importa.
    #[cfg(target_os = "linux")]
    {
        std::path::Path::new(&format!("/proc/{pid}")).exists()
    }
    #[cfg(windows)]
    {
        crate::core::process::process_started_at(pid).is_some()
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        tokio::task::spawn_blocking(move || {
            let spid = sysinfo::Pid::from_u32(pid);
            let mut sys = sysinfo::System::new();
            sys.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[spid]), true);
            sys.process(spid).is_some()
        })
        .await
        .unwrap_or(false)
    }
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
    fn version_candidates_are_deduplicated_in_priority_order() {
        assert_eq!(version_candidates("1.21.1", "1.21.1"), ["1.21.1"]);
        assert_eq!(version_candidates("1.21.1-fabric", "1.21.1"), ["1.21.1-fabric", "1.21.1"]);
        assert_eq!(version_candidates("26.3-snapshot", "26.2"), ["26.3-snapshot", "26.3", "26.2"]);
    }

    #[test]
    fn auth_wait_cap_counts_from_refresh_spawn() {
        let started = std::time::Instant::now() - std::time::Duration::from_secs(5);
        assert_eq!(auth_wait_remaining(started, std::time::Duration::from_secs(4)), std::time::Duration::ZERO);
        let remaining = auth_wait_remaining(started, std::time::Duration::from_secs(30));
        assert!(remaining <= std::time::Duration::from_secs(25) && remaining > std::time::Duration::from_secs(24));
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
