use tauri::{Manager, State};
use crate::core::doctor::{analyze_crash_text, diagnose_instance, CrashDiagnosis};
use crate::error::{AppError, AppResult};
use crate::state::AppState;

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceReadiness {
    pub ready: bool,
    pub required_java: u32,
    pub allocated_ram_mb: i64,
    pub recommended_ram_mb: i64,
    pub gpu_vendor: String,
    pub gpu_driver: String,
    pub blockers: Vec<String>,
    pub warnings: Vec<String>,
    pub repairable: bool,
    pub preparation_required: bool,
    pub conflicts: crate::core::doctor::PreLaunchCheckResult,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepairAllOutcome {
    pub repaired_mods: u32,
    pub warnings: Vec<String>,
}

fn recommended_ram_mb(mod_count: i64, total_ram_mb: i64) -> i64 {
    let requested = if mod_count >= 100 {
        6144
    } else if mod_count >= 30 {
        4096
    } else {
        2048
    };
    requested.min((total_ram_mb - 3072).max(1024))
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn doctor_instance_readiness(profileId: String) -> AppResult<InstanceReadiness> {
    let readiness_started = std::time::Instant::now();
    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, crate::db::models::ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&profileId)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Instância {profileId} não encontrada")))?;
    let repair_started = std::time::Instant::now();
    crate::commands::instances::repair_instance_duplicates(&row).await?;
    let repair_ms = repair_started.elapsed().as_millis();
    let checks_started = std::time::Instant::now();
    let (health, conflicts) = tokio::try_join!(
        crate::commands::instances::instance_health_check_light(profileId.clone()),
        doctor_check_instance_conflicts(profileId)
    )?;
    tracing::info!(target: "launch_timing", "[launch-timing] readiness repair_ms={} checks_ms={} total_ms={}", repair_ms, checks_started.elapsed().as_millis(), readiness_started.elapsed().as_millis());
    let required_java = crate::core::minecraft::detect_java_major_from_version_id(&row.mc_version);
    let total_ram_mb = crate::core::optimizer::get_total_memory_mb();
    let recommended_ram_mb = recommended_ram_mb(row.mod_count, total_ram_mb);
    let allocated_ram_mb = row.ram_mb.unwrap_or(recommended_ram_mb);
    let gpu = crate::core::optimizer::detect_gpu();
    let mut blockers = Vec::new();
    let mut warnings = Vec::new();
    let mut repairable = true;
    if !health.client_jar {
        blockers.push("Os arquivos principais do Minecraft estão ausentes.".into());
    }
    if !health.natives {
        blockers.push("As bibliotecas nativas da versão não estão prontas.".into());
    }
    if !health.mods_ok {
        warnings.push(
            health
                .issues
                .iter()
                .find(|issue| issue.starts_with("Falha ao sincronizar"))
                .cloned()
                .unwrap_or_else(|| {
                    "A lista de mods está fora de sincronia com os arquivos da instância.".into()
                }),
        );
    }
    if conflicts.has_conflicts {
        blockers.push("Há conflitos ou duplicatas de mods que impedem a inicialização segura.".into());
        repairable = false;
    }
    if !matches!(row.loader.to_ascii_lowercase().as_str(), "vanilla" | "fabric" | "legacyfabric" | "babric" | "forge" | "neoforge" | "quilt" | "optifine") {
        blockers.push("O loader configurado para a instância não é suportado.".into());
        repairable = false;
    }
    if allocated_ram_mb < recommended_ram_mb {
        warnings.push(format!("Esta instância tem {} MB; recomenda-se pelo menos {} MB.", allocated_ram_mb, recommended_ram_mb));
    }
    if allocated_ram_mb > (total_ram_mb - 1536).max(1024) {
        warnings.push("A RAM configurada deixa pouca memória para o sistema operacional.".into());
    }
    if gpu.vendor == "Desconhecido" {
        warnings.push("Não foi possível identificar a GPU; o Luxmc usará a configuração segura padrão.".into());
    }
    #[cfg(target_os = "linux")]
    if gpu.vendor == "NVIDIA" && std::env::var_os("WAYLAND_DISPLAY").is_some() {
        warnings.push("NVIDIA em Wayland detectada; use o modo de compatibilidade XWayland se ocorrer falha gráfica.".into());
    }
    Ok(InstanceReadiness {
        ready: blockers.is_empty(),
        repairable: repairable && !blockers.is_empty(),
        preparation_required: repairable && (!health.client_jar || !health.natives),
        required_java,
        allocated_ram_mb,
        recommended_ram_mb,
        gpu_vendor: gpu.vendor,
        gpu_driver: gpu.driver,
        blockers,
        warnings,
        conflicts,
    })
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn doctor_repair_all(
    app: tauri::AppHandle,
    profileId: String,
) -> AppResult<RepairAllOutcome> {
    tokio::spawn(async move {
    let state = app.state::<AppState>();
    crate::commands::instance_tools::instance_repair_core(
        Some(app.clone()),
        &state.http,
        profileId.clone(),
    )
    .await?;
    let repaired_mods = crate::commands::instances::instance_repair_modpack_core(
        Some(app.clone()),
        &state,
        profileId,
    )
    .await?;
    Ok(RepairAllOutcome { repaired_mods, warnings: Vec::new() })
    }).await.map_err(|error| AppError::Internal(error.to_string()))?
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn crash_doctor_diagnose(
    _state: State<'_, AppState>,
    profileId: String,
    logContent: Option<String>,
) -> AppResult<CrashDiagnosis> {
    crash_doctor_diagnose_core(profileId, logContent).await
}

pub async fn crash_doctor_diagnose_core(
    profile_id: String,
    log_content: Option<String>,
) -> AppResult<CrashDiagnosis> {
    if let Some(text) = log_content.filter(|t| !t.trim().is_empty()) {
        let diagnosis = tokio::task::spawn_blocking(move || analyze_crash_text(&text))
            .await
            .map_err(|error| AppError::Internal(error.to_string()))?;
        if diagnosis.has_error {
            return Ok(diagnosis);
        }
    }

    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, crate::db::models::ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&profile_id)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Instância {profile_id} não encontrada")))?;

    let game_dir = std::path::PathBuf::from(&row.game_dir);
    tokio::task::spawn_blocking(move || diagnose_instance(&game_dir))
        .await
        .map_err(|error| AppError::Internal(error.to_string()))
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn doctor_check_instance_conflicts(
    profileId: String,
) -> AppResult<crate::core::doctor::PreLaunchCheckResult> {
    let db = crate::db::shared_db().await?;
    let row = sqlx::query_as::<_, crate::db::models::ProfileRow>("SELECT * FROM profiles WHERE id = ?")
        .bind(&profileId)
        .fetch_optional(db.pool())
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Instância {profileId} não encontrada")))?;

    let mods_dir = std::path::PathBuf::from(&row.game_dir).join("mods");
    if !mods_dir.exists() {
        return Ok(crate::core::doctor::PreLaunchCheckResult {
            has_conflicts: false,
            conflicts: Vec::new(),
            duplicates: Vec::new(),
        });
    }

    let mut jar_names = Vec::new();
    let mut jar_paths = Vec::new();
    if let Ok(mut entries) = tokio::fs::read_dir(&mods_dir).await {
        while let Ok(Some(entry)) = entries.next_entry().await {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.ends_with(".jar") || name.ends_with(".disabled") {
                jar_paths.push(entry.path());
                jar_names.push(name);
            }
        }
    }

    tokio::task::spawn_blocking(move || {
        crate::core::doctor::check_mod_conflicts_with_paths(&jar_names, &jar_paths)
    })
    .await
    .map_err(|error| AppError::Internal(error.to_string()))
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CrashReport {
    pub file_name: String,
    pub content: String,
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn crash_report_build(
    profileId: Option<String>,
    diagnosis: Option<CrashDiagnosis>,
) -> AppResult<CrashReport> {
    crash_report_build_core(profileId, diagnosis).await
}

pub async fn crash_report_build_core(
    profile_id: Option<String>,
    diagnosis: Option<CrashDiagnosis>,
) -> AppResult<CrashReport> {
    let generated_at = chrono::Utc::now();
    let mut context = crate::core::doctor::CrashReportContext {
        launcher_version: env!("CARGO_PKG_VERSION").to_string(),
        generated_at: generated_at.to_rfc3339(),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        ..Default::default()
    };
    let mut private_paths: Vec<String> = ["HOME", "USERPROFILE"]
        .iter()
        .filter_map(|key| std::env::var(key).ok())
        .filter(|value| !value.trim().is_empty())
        .collect();
    let mut game_dir: Option<std::path::PathBuf> = None;

    if let Some(profile_id) = profile_id.filter(|id| !id.trim().is_empty()) {
        if let Ok(db) = crate::db::shared_db().await {
            let row = sqlx::query_as::<_, crate::db::models::ProfileRow>(
                "SELECT * FROM profiles WHERE id = ?",
            )
            .bind(&profile_id)
            .fetch_optional(db.pool())
            .await
            .ok()
            .flatten();
            if let Some(row) = row {
                context.mc_version = Some(row.mc_version.clone());
                context.loader = Some(row.loader.clone());
                context.loader_version = row.loader_version.clone();
                context.ram_mb = row.ram_mb;
                private_paths.push(row.game_dir.clone());
                game_dir = Some(std::path::PathBuf::from(&row.game_dir));
            }
        }
    }

    let content = tokio::task::spawn_blocking(move || {
        let mut diagnosis = diagnosis;
        let mut log: Option<(String, String)> = None;
        if let Some(dir) = &game_dir {
            if diagnosis.is_none() {
                diagnosis = Some(crate::core::doctor::diagnose_instance(dir));
            }
            log = crate::core::doctor::latest_crash_log(dir);
            if let Ok(entries) = std::fs::read_dir(dir.join("mods")) {
                context.mod_names = entries
                    .flatten()
                    .map(|entry| entry.file_name().to_string_lossy().into_owned())
                    .filter(|name| {
                        let lower = name.to_ascii_lowercase();
                        lower.ends_with(".jar") || lower.ends_with(".jar.disabled")
                    })
                    .collect();
            }
        }
        let diagnosis = diagnosis.unwrap_or_default();
        let paths: Vec<&str> = private_paths.iter().map(String::as_str).collect();
        crate::core::doctor::build_crash_report(
            &diagnosis,
            &context,
            log.as_ref().map(|(name, text)| (name.as_str(), text.as_str())),
            &paths,
        )
    })
    .await
    .map_err(|error| AppError::Internal(error.to_string()))?;

    Ok(CrashReport {
        file_name: format!(
            "luxmc-crash-report-{}.txt",
            generated_at.format("%Y%m%d-%H%M%S")
        ),
        content,
    })
}
