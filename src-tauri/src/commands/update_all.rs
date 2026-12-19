use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use tauri::{Emitter, State};

use crate::core::mods::ModUpdate;
use crate::db::models::ProfileRow;
use crate::error::{AppError, AppResult};
use crate::state::AppState;

use super::modpack_update::{ModpackUpdateInfo, ModpackVersionDiff};

const DIFF_NAME_LIMIT: usize = 50;
const SCAN_CONCURRENCY: usize = 2;

static UPDATE_ALL_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
static DIFF_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceIdentity {
    pub profile_id: String,
    pub name: String,
    pub icon: String,
    pub mc_version: String,
    pub loader: String,
}

impl From<&ProfileRow> for InstanceIdentity {
    fn from(row: &ProfileRow) -> Self {
        Self {
            profile_id: row.id.clone(),
            name: row.name.clone(),
            icon: row.icon.clone(),
            mc_version: row.mc_version.clone(),
            loader: row.loader.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceDiffSummary {
    pub added_count: usize,
    pub added: Vec<String>,
    pub removed_count: usize,
    pub removed: Vec<String>,
    pub updated_count: usize,
    pub updated: Vec<String>,
    pub configuration_count: usize,
    pub configuration: Vec<String>,
    pub risks: Vec<String>,
    pub dependencies: Vec<String>,
    pub target_minecraft: Option<String>,
    pub target_loader: Option<String>,
    pub worlds: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceModUpdate {
    pub project_id: String,
    pub project_name: String,
    pub source: String,
    pub current_version_id: String,
    pub latest_version_id: String,
    pub latest_version_number: String,
    pub content_type: String,
    pub world_name: Option<String>,
    pub file_name: Option<String>,
}

impl From<&ModUpdate> for InstanceModUpdate {
    fn from(update: &ModUpdate) -> Self {
        Self {
            project_id: update.project_id.clone(),
            project_name: update.project_name.clone(),
            source: update.source.clone(),
            current_version_id: update.current_version_id.clone(),
            latest_version_id: update.latest_version_id.clone(),
            latest_version_number: update.latest_version_number.clone(),
            content_type: update.content_type.clone(),
            world_name: update.world_name.clone(),
            file_name: update.file_name.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceUpdateScan {
    pub profile_id: String,
    pub name: String,
    pub icon: String,
    pub mc_version: String,
    pub loader: String,
    pub kind: String,
    pub has_update: bool,
    pub applicable: bool,
    pub modpack: Option<ModpackUpdateInfo>,
    pub diff: Option<InstanceDiffSummary>,
    pub diff_error: Option<String>,
    pub mod_updates: Vec<InstanceModUpdate>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstancesUpdateScanReport {
    pub instances: Vec<InstanceUpdateScan>,
    pub total_instances: usize,
    pub instances_with_updates: usize,
    pub applicable_instances: usize,
    pub modpack_updates: usize,
    pub mod_update_items: usize,
    pub instances_with_errors: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceUpdateExclusion {
    pub profile_id: String,
    pub project_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceExpectedModpackVersion {
    pub profile_id: String,
    pub version_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceUpdateFailure {
    pub project_id: Option<String>,
    pub name: String,
    pub error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceUpdateApplyResult {
    pub profile_id: String,
    pub name: String,
    pub kind: String,
    pub status: String,
    pub updated_count: usize,
    pub failed_count: usize,
    pub skipped_count: usize,
    pub failures: Vec<InstanceUpdateFailure>,
    pub backup_kind: String,
    pub backup_created: Option<bool>,
    pub backup_mod_count: Option<usize>,
    pub backup_covers_all: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstancesUpdateApplyReport {
    pub results: Vec<InstanceUpdateApplyResult>,
    pub total_instances: usize,
    pub updated_instances: usize,
    pub partial_instances: usize,
    pub failed_instances: usize,
    pub skipped_instances: usize,
    pub updated_items: usize,
    pub failed_items: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstancesUpdateProgress {
    pub profile_id: String,
    pub name: String,
    pub index: usize,
    pub total: usize,
    pub phase: String,
    pub current: usize,
    pub item_total: usize,
    pub item_name: Option<String>,
    pub percent: f64,
}

fn capped(values: &[String]) -> Vec<String> {
    values.iter().take(DIFF_NAME_LIMIT).cloned().collect()
}

pub fn summarize_diff(diff: &ModpackVersionDiff) -> InstanceDiffSummary {
    InstanceDiffSummary {
        added_count: diff.added.len(),
        added: capped(&diff.added),
        removed_count: diff.removed.len(),
        removed: capped(&diff.removed),
        updated_count: diff.updated.len(),
        updated: capped(&diff.updated),
        configuration_count: diff.configuration.len(),
        configuration: capped(&diff.configuration),
        risks: capped(&diff.risks),
        dependencies: capped(&diff.dependencies),
        target_minecraft: diff.target_minecraft.clone(),
        target_loader: diff.target_loader.clone(),
        worlds: diff.worlds,
    }
}

fn base_scan(identity: &InstanceIdentity, kind: &str) -> InstanceUpdateScan {
    InstanceUpdateScan {
        profile_id: identity.profile_id.clone(),
        name: identity.name.clone(),
        icon: identity.icon.clone(),
        mc_version: identity.mc_version.clone(),
        loader: identity.loader.clone(),
        kind: kind.to_string(),
        has_update: false,
        applicable: false,
        modpack: None,
        diff: None,
        diff_error: None,
        mod_updates: Vec::new(),
        error: None,
    }
}

pub fn modpack_scan_entry(
    identity: &InstanceIdentity,
    info: ModpackUpdateInfo,
    diff: Option<InstanceDiffSummary>,
    diff_error: Option<String>,
) -> InstanceUpdateScan {
    let applicable = info.has_update
        && matches!(info.source.as_str(), "modrinth" | "curseforge" | "ftb")
        && info.project_id.as_deref().is_some_and(|id| !id.is_empty())
        && info.version_id.as_deref().is_some_and(|id| !id.is_empty());
    let mut entry = base_scan(identity, "modpack");
    entry.has_update = info.has_update;
    entry.applicable = applicable;
    if info.has_update && !applicable {
        entry.error = Some(
            "A atualização do modpack não tem projeto ou versão aplicável; vincule a instância ao projeto antes de atualizar."
                .to_string(),
        );
    }
    entry.modpack = Some(info);
    entry.diff = diff;
    entry.diff_error = diff_error;
    entry
}

pub fn mods_scan_entry(identity: &InstanceIdentity, updates: &[ModUpdate]) -> InstanceUpdateScan {
    let mut entry = base_scan(identity, "mods");
    entry.mod_updates = updates.iter().map(InstanceModUpdate::from).collect();
    entry.has_update = !entry.mod_updates.is_empty();
    entry.applicable = entry.has_update;
    entry
}

pub fn error_scan_entry(identity: &InstanceIdentity, kind: &str, error: String) -> InstanceUpdateScan {
    let mut entry = base_scan(identity, kind);
    entry.error = Some(error);
    entry
}

pub fn build_scan_report(instances: Vec<InstanceUpdateScan>) -> InstancesUpdateScanReport {
    InstancesUpdateScanReport {
        total_instances: instances.len(),
        instances_with_updates: instances.iter().filter(|entry| entry.has_update).count(),
        applicable_instances: instances.iter().filter(|entry| entry.applicable).count(),
        modpack_updates: instances
            .iter()
            .filter(|entry| entry.kind == "modpack" && entry.has_update)
            .count(),
        mod_update_items: instances.iter().map(|entry| entry.mod_updates.len()).sum(),
        instances_with_errors: instances.iter().filter(|entry| entry.error.is_some()).count(),
        instances,
    }
}

pub fn build_apply_report(results: Vec<InstanceUpdateApplyResult>) -> InstancesUpdateApplyReport {
    let count_status = |status: &str| results.iter().filter(|result| result.status == status).count();
    InstancesUpdateApplyReport {
        total_instances: results.len(),
        updated_instances: count_status("updated"),
        partial_instances: count_status("partial"),
        failed_instances: count_status("failed"),
        skipped_instances: count_status("skipped"),
        updated_items: results.iter().map(|result| result.updated_count).sum(),
        failed_items: results.iter().map(|result| result.failed_count).sum(),
        results,
    }
}

pub fn select_targets(
    identities: Vec<InstanceIdentity>,
    requested: Option<&[String]>,
) -> Vec<(String, Option<InstanceIdentity>)> {
    let Some(requested) = requested else {
        return identities
            .into_iter()
            .map(|identity| (identity.profile_id.clone(), Some(identity)))
            .collect();
    };
    let by_id: HashMap<String, InstanceIdentity> = identities
        .into_iter()
        .map(|identity| (identity.profile_id.clone(), identity))
        .collect();
    let mut seen = HashSet::new();
    let mut targets = Vec::new();
    for profile_id in requested {
        if seen.insert(profile_id.clone()) {
            targets.push((profile_id.clone(), by_id.get(profile_id).cloned()));
        }
    }
    targets
}

pub fn partition_excluded(
    updates: Vec<ModUpdate>,
    excluded_project_ids: &HashSet<String>,
) -> (Vec<ModUpdate>, usize) {
    let mut kept = Vec::new();
    let mut skipped = 0usize;
    for update in updates {
        if excluded_project_ids.contains(&update.project_id) {
            skipped += 1;
        } else {
            kept.push(update);
        }
    }
    (kept, skipped)
}

pub fn apply_status(updated_count: usize, failed_count: usize) -> &'static str {
    match (updated_count, failed_count) {
        (0, 0) => "skipped",
        (_, 0) => "updated",
        (0, _) => "failed",
        _ => "partial",
    }
}

pub fn progress_percent(index: usize, total: usize, current: usize, item_total: usize) -> f64 {
    if total == 0 {
        return 100.0;
    }
    let item_fraction = if item_total == 0 {
        0.0
    } else {
        (current as f64 / item_total as f64).clamp(0.0, 1.0)
    };
    let percent = ((index as f64 + item_fraction) / total as f64 * 100.0).clamp(0.0, 100.0);
    (percent * 10.0).round() / 10.0
}

fn emit_progress(
    app: &Option<tauri::AppHandle>,
    identity: &InstanceIdentity,
    index: usize,
    total: usize,
    phase: &str,
    current: usize,
    item_total: usize,
    item_name: Option<String>,
) {
    if let Some(app) = app {
        let _ = app.emit(
            "instances-update-progress",
            InstancesUpdateProgress {
                profile_id: identity.profile_id.clone(),
                name: identity.name.clone(),
                index,
                total,
                phase: phase.to_string(),
                current,
                item_total,
                item_name,
                percent: progress_percent(index, total, current, item_total),
            },
        );
    }
}

async fn scan_one(state: &AppState, profile: &ProfileRow, include_diff: bool) -> InstanceUpdateScan {
    let identity = InstanceIdentity::from(profile);
    let info = match super::modpack_update::modpack_check_update_core(state, profile.id.clone()).await {
        Ok(info) => info,
        Err(error) => return error_scan_entry(&identity, "unknown", error.to_string()),
    };
    if info.source == "none" {
        return match super::mods::mods_check_updates_core(state, profile.id.clone()).await {
            Ok(updates) => mods_scan_entry(&identity, &updates),
            Err(error) => error_scan_entry(&identity, "mods", error.to_string()),
        };
    }
    let mut diff = None;
    let mut diff_error = None;
    if include_diff && info.has_update {
        if let Some(version_id) = info.version_id.clone() {
            let _diff_guard = DIFF_LOCK.lock().await;
            match super::modpack_update::modpack_version_diff_core(
                state,
                profile.id.clone(),
                version_id,
                info.source.clone(),
            )
            .await
            {
                Ok(plan) => diff = Some(summarize_diff(&plan)),
                Err(error) => diff_error = Some(error.to_string()),
            }
        }
    }
    modpack_scan_entry(&identity, info, diff, diff_error)
}

pub async fn instances_update_scan_core(
    state: &AppState,
    include_diff: bool,
) -> AppResult<InstancesUpdateScanReport> {
    use futures_util::StreamExt;
    let _guard = UPDATE_ALL_LOCK
        .try_lock()
        .map_err(|_| AppError::InvalidState("Uma varredura ou atualização de instâncias já está em andamento".into()))?;
    let profiles = super::profiles::profiles_list().await?;
    let mut indexed: Vec<(usize, InstanceUpdateScan)> =
        futures_util::stream::iter(profiles.into_iter().enumerate())
            .map(|(index, profile)| {
                let state = state;
                async move { (index, scan_one(state, &profile, include_diff).await) }
            })
            .buffer_unordered(SCAN_CONCURRENCY)
            .collect()
            .await;
    indexed.sort_by_key(|(index, _)| *index);
    Ok(build_scan_report(
        indexed.into_iter().map(|(_, entry)| entry).collect(),
    ))
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn instances_update_scan(
    state: State<'_, AppState>,
    includeDiff: Option<bool>,
) -> AppResult<InstancesUpdateScanReport> {
    instances_update_scan_core(&state, includeDiff.unwrap_or(true)).await
}

fn base_result(identity: &InstanceIdentity, kind: &str) -> InstanceUpdateApplyResult {
    InstanceUpdateApplyResult {
        profile_id: identity.profile_id.clone(),
        name: identity.name.clone(),
        kind: kind.to_string(),
        status: "skipped".to_string(),
        updated_count: 0,
        failed_count: 0,
        skipped_count: 0,
        failures: Vec::new(),
        backup_kind: "none".to_string(),
        backup_created: None,
        backup_mod_count: None,
        backup_covers_all: false,
        error: None,
    }
}

fn failed_result(identity: &InstanceIdentity, kind: &str, error: String) -> InstanceUpdateApplyResult {
    let mut result = base_result(identity, kind);
    result.status = "failed".to_string();
    result.error = Some(error);
    result
}

async fn apply_modpack(
    app: &Option<tauri::AppHandle>,
    state: &AppState,
    identity: &InstanceIdentity,
    info: ModpackUpdateInfo,
    expected_version_id: Option<&str>,
    index: usize,
    total: usize,
) -> InstanceUpdateApplyResult {
    if !info.has_update {
        return base_result(identity, "modpack");
    }
    if let Some(expected) = expected_version_id {
        if info.version_id.as_deref() != Some(expected) {
            let mut result = base_result(identity, "modpack");
            result.skipped_count = 1;
            result.error = Some(
                "A versão do modpack mudou desde a varredura; varra novamente e revise o plano antes de atualizar."
                    .to_string(),
            );
            return result;
        }
    }
    let (Some(project_id), Some(version_id)) = (info.project_id.clone(), info.version_id.clone()) else {
        return failed_result(
            identity,
            "modpack",
            "A atualização do modpack não tem projeto ou versão aplicável; vincule a instância ao projeto antes de atualizar.".into(),
        );
    };
    emit_progress(app, identity, index, total, "backup", 0, 1, None);
    emit_progress(app, identity, index, total, "updating", 0, 1, info.latest_version.clone());
    match super::modpack_update::modpack_update_atomic_core(
        app.clone(),
        state,
        identity.profile_id.clone(),
        version_id,
        info.source.clone(),
        project_id,
    )
    .await
    {
        Ok(()) => {
            let mut result = base_result(identity, "modpack");
            result.status = "updated".to_string();
            result.updated_count = 1;
            result.backup_kind = "modpackAtomic".to_string();
            result.backup_created = Some(true);
            result.backup_covers_all = true;
            result
        }
        Err(error) => failed_result(identity, "modpack", error.to_string()),
    }
}

async fn apply_mods(
    app: &Option<tauri::AppHandle>,
    state: &AppState,
    identity: &InstanceIdentity,
    excluded_project_ids: &HashSet<String>,
    index: usize,
    total: usize,
) -> InstanceUpdateApplyResult {
    let updates = match super::mods::mods_check_updates_core(state, identity.profile_id.clone()).await {
        Ok(updates) => updates,
        Err(error) => return failed_result(identity, "mods", error.to_string()),
    };
    let (kept, skipped_count) = partition_excluded(updates, excluded_project_ids);
    if kept.is_empty() {
        let mut result = base_result(identity, "mods");
        result.skipped_count = skipped_count;
        return result;
    }
    emit_progress(app, identity, index, total, "backup", 0, kept.len(), None);
    let snapshot = match super::mods::mods_rollback_snapshot(identity.profile_id.clone()).await {
        Ok(snapshot) => snapshot,
        Err(error) => {
            let mut result = failed_result(
                identity,
                "mods",
                format!("Backup prévio dos mods falhou; nenhuma atualização foi aplicada: {error}"),
            );
            result.skipped_count = skipped_count;
            result.backup_created = Some(false);
            return result;
        }
    };
    let mut result = base_result(identity, "mods");
    result.skipped_count = skipped_count;
    result.backup_kind = "modsSnapshot".to_string();
    result.backup_created = Some(true);
    result.backup_mod_count = Some(snapshot.mod_count);
    result.backup_covers_all = kept.iter().all(|update| update.content_type == "mod");
    let item_total = kept.len();
    for (position, update) in kept.into_iter().enumerate() {
        emit_progress(
            app,
            identity,
            index,
            total,
            "updating",
            position,
            item_total,
            Some(update.project_name.clone()),
        );
        match super::mods::mods_update_core(
            state,
            update.project_id.clone(),
            update.latest_version_id.clone(),
            identity.profile_id.clone(),
            Some(update.content_type.clone()),
            update.world_name.clone(),
        )
        .await
        {
            Ok(()) => result.updated_count += 1,
            Err(error) => {
                result.failed_count += 1;
                result.failures.push(InstanceUpdateFailure {
                    project_id: Some(update.project_id.clone()),
                    name: update.project_name.clone(),
                    error: error.to_string(),
                });
            }
        }
    }
    result.status = apply_status(result.updated_count, result.failed_count).to_string();
    result
}

async fn apply_one(
    app: &Option<tauri::AppHandle>,
    state: &AppState,
    identity: &InstanceIdentity,
    excluded_project_ids: &HashSet<String>,
    expected_version_id: Option<&str>,
    index: usize,
    total: usize,
) -> InstanceUpdateApplyResult {
    emit_progress(app, identity, index, total, "checking", 0, 0, None);
    let result = if crate::core::launcher::get_active_game_pid() != 0 {
        failed_result(
            identity,
            "unknown",
            "Feche o Minecraft antes de atualizar as instâncias".into(),
        )
    } else {
        match super::modpack_update::modpack_check_update_core(state, identity.profile_id.clone()).await {
            Err(error) => failed_result(identity, "unknown", error.to_string()),
            Ok(info) if info.source != "none" => {
                apply_modpack(app, state, identity, info, expected_version_id, index, total).await
            }
            Ok(_) => apply_mods(app, state, identity, excluded_project_ids, index, total).await,
        }
    };
    let phase = result.status.clone();
    emit_progress(
        app,
        identity,
        index,
        total,
        &phase,
        1,
        1,
        None,
    );
    result
}

pub async fn instances_update_apply_core(
    app: Option<tauri::AppHandle>,
    state: &AppState,
    profile_ids: Option<Vec<String>>,
    exclusions: Vec<InstanceUpdateExclusion>,
    expected_modpack_versions: Vec<InstanceExpectedModpackVersion>,
) -> AppResult<InstancesUpdateApplyReport> {
    let _guard = UPDATE_ALL_LOCK
        .try_lock()
        .map_err(|_| AppError::InvalidState("Uma varredura ou atualização de instâncias já está em andamento".into()))?;
    let profiles = super::profiles::profiles_list().await?;
    let identities: Vec<InstanceIdentity> = profiles.iter().map(InstanceIdentity::from).collect();
    let targets = select_targets(identities, profile_ids.as_deref());
    let mut excluded_by_profile: HashMap<String, HashSet<String>> = HashMap::new();
    for exclusion in exclusions {
        excluded_by_profile
            .entry(exclusion.profile_id)
            .or_default()
            .insert(exclusion.project_id);
    }
    let expected_by_profile: HashMap<String, String> = expected_modpack_versions
        .into_iter()
        .map(|expected| (expected.profile_id, expected.version_id))
        .collect();
    let total = targets.len();
    let mut results = Vec::with_capacity(total);
    for (index, (profile_id, identity)) in targets.into_iter().enumerate() {
        let result = match identity {
            Some(identity) => {
                let excluded = excluded_by_profile
                    .get(&identity.profile_id)
                    .cloned()
                    .unwrap_or_default();
                apply_one(&app, state, &identity, &excluded, expected_by_profile.get(&identity.profile_id).map(String::as_str), index, total).await
            }
            None => {
                let identity = InstanceIdentity {
                    profile_id: profile_id.clone(),
                    name: profile_id,
                    icon: String::new(),
                    mc_version: String::new(),
                    loader: String::new(),
                };
                failed_result(&identity, "unknown", "Instância não encontrada".into())
            }
        };
        results.push(result);
    }
    Ok(build_apply_report(results))
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn instances_update_apply(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    profileIds: Option<Vec<String>>,
    exclusions: Option<Vec<InstanceUpdateExclusion>>,
    expectedModpackVersions: Option<Vec<InstanceExpectedModpackVersion>>,
) -> AppResult<InstancesUpdateApplyReport> {
    instances_update_apply_core(
        Some(app),
        &state,
        profileIds,
        exclusions.unwrap_or_default(),
        expectedModpackVersions.unwrap_or_default(),
    )
    .await
}

#[cfg(test)]
mod update_all_tests {
    use super::*;

    fn identity(profile_id: &str) -> InstanceIdentity {
        InstanceIdentity {
            profile_id: profile_id.to_string(),
            name: profile_id.to_string(),
            icon: String::new(),
            mc_version: "1.21.1".to_string(),
            loader: "fabric".to_string(),
        }
    }

    fn mod_update(project_id: &str, content_type: &str) -> ModUpdate {
        ModUpdate {
            project_id: project_id.to_string(),
            project_name: project_id.to_string(),
            source: "modrinth".to_string(),
            current_version_id: "old".to_string(),
            latest_version_id: "new".to_string(),
            latest_version_number: "2.0".to_string(),
            download_url: "https://example.invalid/file.jar".to_string(),
            content_type: content_type.to_string(),
            world_name: None,
            file_name: Some(format!("{project_id}.jar")),
        }
    }

    fn pack_info(has_update: bool, project_id: Option<&str>, version_id: Option<&str>) -> ModpackUpdateInfo {
        ModpackUpdateInfo {
            has_update,
            current_version: Some("1.0".to_string()),
            current_version_id: Some("v1".to_string()),
            latest_version: Some("2.0".to_string()),
            changelog: None,
            source: "modrinth".to_string(),
            project_id: project_id.map(str::to_string),
            version_id: version_id.map(str::to_string),
        }
    }

    #[test]
    fn diff_summary_keeps_counts_and_caps_name_lists() {
        let names: Vec<String> = (0..80).map(|index| format!("mod-{index}.jar")).collect();
        let diff = ModpackVersionDiff {
            available: true,
            added: names.clone(),
            removed: vec!["gone.jar".to_string()],
            updated: names,
            risks: vec!["risk".to_string()],
            configuration: vec!["config/a.json".to_string()],
            dependencies: Vec::new(),
            target_minecraft: Some("1.21.1".to_string()),
            target_loader: Some("fabric".to_string()),
            worlds: 3,
        };
        let summary = summarize_diff(&diff);
        assert_eq!(summary.added_count, 80);
        assert_eq!(summary.added.len(), DIFF_NAME_LIMIT);
        assert_eq!(summary.updated_count, 80);
        assert_eq!(summary.removed, vec!["gone.jar".to_string()]);
        assert_eq!(summary.configuration_count, 1);
        assert_eq!(summary.worlds, 3);
    }

    #[test]
    fn scan_report_aggregates_pack_mods_and_errors_without_double_counting() {
        let pack = modpack_scan_entry(&identity("pack"), pack_info(true, Some("project"), Some("v2")), None, None);
        let plain = mods_scan_entry(&identity("plain"), &[mod_update("sodium", "mod"), mod_update("pack", "resourcepack")]);
        let current = mods_scan_entry(&identity("current"), &[]);
        let broken = error_scan_entry(&identity("broken"), "unknown", "offline".to_string());
        let report = build_scan_report(vec![pack, plain, current, broken]);
        assert_eq!(report.total_instances, 4);
        assert_eq!(report.instances_with_updates, 2);
        assert_eq!(report.applicable_instances, 2);
        assert_eq!(report.modpack_updates, 1);
        assert_eq!(report.mod_update_items, 2);
        assert_eq!(report.instances_with_errors, 1);
    }

    #[test]
    fn unlinked_pack_update_is_reported_but_not_applicable() {
        let entry = modpack_scan_entry(&identity("pack"), pack_info(true, None, Some("v2")), None, Some("diff offline".to_string()));
        assert!(entry.has_update);
        assert!(!entry.applicable);
        assert!(entry.error.is_some());
        assert_eq!(entry.diff_error.as_deref(), Some("diff offline"));
    }

    #[test]
    fn targets_keep_requested_order_dedupe_and_keep_unknown_ids() {
        let identities = vec![identity("a"), identity("b"), identity("c")];
        let requested = vec!["c".to_string(), "missing".to_string(), "c".to_string(), "a".to_string()];
        let targets = select_targets(identities.clone(), Some(&requested));
        assert_eq!(
            targets.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(),
            vec!["c", "missing", "a"]
        );
        assert!(targets[1].1.is_none());
        let all = select_targets(identities.clone(), None);
        assert_eq!(all.len(), 3);
        let none = select_targets(identities, Some(&[]));
        assert!(none.is_empty());
    }

    #[test]
    fn exclusions_skip_only_the_named_projects() {
        let updates = vec![mod_update("sodium", "mod"), mod_update("iris", "mod")];
        let excluded = HashSet::from(["sodium".to_string()]);
        let (kept, skipped) = partition_excluded(updates, &excluded);
        assert_eq!(skipped, 1);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].project_id, "iris");
    }

    #[test]
    fn apply_status_and_report_cover_partial_failure() {
        assert_eq!(apply_status(0, 0), "skipped");
        assert_eq!(apply_status(2, 0), "updated");
        assert_eq!(apply_status(0, 2), "failed");
        assert_eq!(apply_status(1, 1), "partial");
        let mut partial = base_result(&identity("plain"), "mods");
        partial.status = "partial".to_string();
        partial.updated_count = 1;
        partial.failed_count = 1;
        let failed = failed_result(&identity("pack"), "modpack", "offline".to_string());
        let skipped = base_result(&identity("current"), "mods");
        let report = build_apply_report(vec![partial, failed, skipped]);
        assert_eq!(report.total_instances, 3);
        assert_eq!(report.partial_instances, 1);
        assert_eq!(report.failed_instances, 1);
        assert_eq!(report.skipped_instances, 1);
        assert_eq!(report.updated_items, 1);
        assert_eq!(report.failed_items, 1);
    }

    #[test]
    fn progress_percent_is_bounded_across_instances_and_items() {
        assert_eq!(progress_percent(0, 0, 0, 0), 100.0);
        assert_eq!(progress_percent(0, 4, 0, 2), 0.0);
        assert_eq!(progress_percent(1, 4, 1, 2), 37.5);
        assert_eq!(progress_percent(3, 4, 9, 2), 100.0);
    }
}
