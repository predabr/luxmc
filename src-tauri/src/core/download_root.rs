use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DriveInfo {
    pub path: String,
    pub label: String,
    pub free_bytes: u64,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadRootInfo {
    pub path: String,
    pub configured: bool,
}

#[derive(Debug, Serialize, Deserialize)]
struct RootPreference {
    path: String,
}

const SUBDIRECTORIES: [&str; 8] = [
    "versions", "libraries", "assets", "java", "instances", "mods", "cache", "downloads",
];

fn default_root() -> AppResult<PathBuf> {
    directories::ProjectDirs::from("io", "github", "Luxmc")
        .map(|dirs| dirs.data_dir().to_path_buf())
        .ok_or_else(|| AppError::InvalidState("Dados do launcher indisponíveis".into()))
}

fn normalize_windows_path(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy();
    let normalized = text.strip_prefix(r"\\?\").unwrap_or(&text);
    PathBuf::from(normalized.to_owned())
}

fn preference_path() -> AppResult<PathBuf> {
    Ok(default_root()?.join("download-root.json"))
}

pub fn configured_root() -> Option<PathBuf> {
    let raw = std::fs::read_to_string(preference_path().ok()?).ok()?;
    let preference: RootPreference = serde_json::from_str(&raw).ok()?;
    let candidate = normalize_windows_path(PathBuf::from(preference.path));
    candidate.is_dir().then_some(candidate)
}

pub fn data_root() -> PathBuf {
    configured_root().unwrap_or_else(|| default_root().unwrap_or_else(|_| PathBuf::from(".")))
}

pub fn root_info() -> DownloadRootInfo {
    DownloadRootInfo {
        path: data_root().to_string_lossy().into_owned(),
        configured: configured_root().is_some(),
    }
}

pub fn set_root(path: &str) -> AppResult<PathBuf> {
    let candidate = PathBuf::from(path);
    if !candidate.is_dir() {
        return Err(AppError::InvalidInput("Escolha uma pasta existente".into()));
    }
    let canonical = normalize_windows_path(candidate.canonicalize()?);
    for sub in SUBDIRECTORIES {
        std::fs::create_dir_all(canonical.join(sub))?;
    }
    let config = default_root()?;
    std::fs::create_dir_all(&config)?;
    let target = preference_path()?;
    let temporary = config.join(format!("download-root-{}.json.tmp", uuid::Uuid::new_v4()));
    std::fs::write(
        &temporary,
        serde_json::to_vec(&RootPreference {
            path: canonical.to_string_lossy().into_owned(),
        })?,
    )?;
    if target.exists() {
        std::fs::remove_file(&target)?;
    }
    std::fs::rename(&temporary, &target)?;
    Ok(canonical)
}

pub fn reset_root() -> AppResult<PathBuf> {
    let target = preference_path()?;
    if target.exists() {
        std::fs::remove_file(&target)?;
    }
    default_root()
}

pub fn list_drives() -> Vec<DriveInfo> {
    let disks = sysinfo::Disks::new_with_refreshed_list();
    let mut drives: Vec<DriveInfo> = disks
        .iter()
        .filter(|disk| disk.total_space() > 0)
        .map(|disk| DriveInfo {
            path: disk.mount_point().to_string_lossy().into_owned(),
            label: {
                let name = disk.name().to_string_lossy().into_owned();
                if name.is_empty() { "Disco local".into() } else { name }
            },
            free_bytes: disk.available_space(),
            total_bytes: disk.total_space(),
        })
        .collect();
    drives.sort_by(|left, right| left.path.cmp(&right.path));
    drives.dedup_by(|left, right| left.path == right.path);
    drives
}

pub fn drive_for(path: &Path) -> Option<String> {
    let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let target = normalize_windows_path(canonical).to_string_lossy().to_lowercase();
    list_drives()
        .into_iter()
        .filter(|drive| !drive.path.is_empty() && target.starts_with(&drive.path.to_lowercase()))
        .max_by_key(|drive| drive.path.len())
        .map(|drive| drive.path)
}

pub fn contains(path: &Path) -> bool {
    let root = data_root();
    path.starts_with(root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_drives_never_panics() {
        let _ = list_drives();
    }

    #[test]
    fn rejects_missing_directory() {
        let missing = std::env::temp_dir().join(format!("luxmc-missing-root-{}", uuid::Uuid::new_v4()));
        assert!(set_root(missing.to_string_lossy().as_ref()).is_err());
    }

    #[test]
    fn strips_only_the_verbatim_prefix() {
        assert_eq!(
            normalize_windows_path(PathBuf::from(r"\\?\D:\Luxmc")),
            PathBuf::from(r"D:\Luxmc")
        );
        assert_eq!(
            normalize_windows_path(PathBuf::from(r"C:\Luxmc")),
            PathBuf::from(r"C:\Luxmc")
        );
    }
}
