use super::{LoaderVersion, PreparedLoader};
use crate::error::{AppError, AppResult};
use serde::Deserialize;
use std::io::Read;
use std::path::Path;

const NEOFORGE_MAVEN: &str = "https://maven.neoforged.net/releases";
const NEOFORGE_METADATA: &str =
    "https://maven.neoforged.net/releases/net/neoforged/neoforge/maven-metadata.xml";
const NEOFORGE_LEGACY_METADATA: &str =
    "https://maven.neoforged.net/releases/net/neoforged/forge/maven-metadata.xml";
static METADATA_CACHE: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<String, (std::time::Instant, String)>>,
> = std::sync::LazyLock::new(Default::default);

#[derive(Debug, Clone, Deserialize)]
pub struct NeoForgeArtifact {
    pub path: Option<String>,
    pub url: Option<String>,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NeoForgeDownloads {
    pub artifact: Option<NeoForgeArtifact>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NeoForgeLibrary {
    pub name: String,
    pub downloads: Option<NeoForgeDownloads>,
    pub url: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NeoForgeArguments {
    #[serde(default)]
    pub jvm: Vec<serde_json::Value>,
    #[serde(default)]
    pub game: Vec<serde_json::Value>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NeoForgeVersionJson {
    pub id: String,
    #[serde(rename = "mainClass")]
    pub main_class: String,
    #[serde(default)]
    pub arguments: Option<NeoForgeArguments>,
    #[serde(default)]
    pub libraries: Vec<NeoForgeLibrary>,
}

fn versions_from_metadata(metadata: &str, prefix: &str) -> Vec<LoaderVersion> {
    let mut versions = metadata
        .split("<version>")
        .skip(1)
        .filter_map(|entry| entry.split("</version>").next())
        .map(str::trim)
        .filter(|version| version.starts_with(prefix))
        .map(|version| LoaderVersion {
            id: version.to_string(),
            stable: !version.contains("beta")
                && !version.contains("alpha")
                && !version.contains("rc"),
        })
        .collect::<Vec<_>>();
    versions.reverse();
    versions
}

pub async fn fetch_versions(
    http: &reqwest::Client,
    mc_version: &str,
) -> AppResult<Vec<LoaderVersion>> {
    let metadata_url = if mc_version == "1.20.1" {
        NEOFORGE_LEGACY_METADATA
    } else {
        NEOFORGE_METADATA
    };
    fetch_versions_from(http, mc_version, metadata_url).await
}

async fn fetch_versions_from(
    http: &reqwest::Client,
    mc_version: &str,
    metadata_url: &str,
) -> AppResult<Vec<LoaderVersion>> {
    let ttl = std::time::Duration::from_secs(1800);
    let prefix = metadata_prefix(mc_version, metadata_url);

    let stale_text = METADATA_CACHE
        .lock()
        .ok()
        .and_then(|cache| cache.get(metadata_url).cloned());
    let cached_text = stale_text
        .clone()
        .filter(|(at, _)| at.elapsed() < ttl)
        .map(|(_, text)| text);

    let resp_text = match cached_text {
        Some(text) => text,
        None => {
            let text = match http
                .get(metadata_url)
                .timeout(std::time::Duration::from_secs(12))
                .header("Accept", "text/xml, application/xml, */*")
                .send()
                .await
                .and_then(reqwest::Response::error_for_status)
            {
                Ok(response) => match response.text().await {
                    Ok(text) => text,
                    Err(error) => match stale_text {
                        Some((_, stale)) => return Ok(versions_from_metadata(&stale, &prefix)),
                        None => return Err(error.into()),
                    },
                },
                Err(error) => match stale_text {
                    Some((_, stale)) => return Ok(versions_from_metadata(&stale, &prefix)),
                    None => return Err(error.into()),
                },
            };
            if !text.contains("<metadata")
                || !(text.contains("</metadata>")
                    || text.contains("<metadata/>")
                    || text.contains("<metadata />"))
            {
                return Err(AppError::InvalidState(
                    "O serviço do NeoForge retornou metadados inválidos. Tente novamente.".into(),
                ));
            }
            if let Ok(mut cache) = METADATA_CACHE.lock() {
                cache.retain(|_, (at, _)| at.elapsed() < ttl);
                if cache.len() >= 64 {
                    cache.clear();
                }
                cache.insert(
                    metadata_url.to_owned(),
                    (std::time::Instant::now(), text.clone()),
                );
            }
            text
        }
    };

    Ok(versions_from_metadata(&resp_text, &prefix))
}

fn game_versions_from_metadata(metadata: &str) -> Vec<String> {
    let mut versions: Vec<String> = Vec::new();
    let push = |candidate: String, versions: &mut Vec<String>| {
        if !versions.iter().any(|version| version == &candidate) {
            versions.push(candidate);
        }
    };
    for entry in metadata.split("<version>").skip(1) {
        let Some(raw) = entry.split("</version>").next().map(str::trim) else { continue };
        if let Some((game_version, suffix)) = raw.split_once('-') {
            if suffix.chars().next().is_some_and(|ch| ch.is_ascii_digit())
                && game_version.contains('.')
                && game_version.chars().next().is_some_and(|ch| ch.is_ascii_digit())
            {
                push(game_version.to_owned(), &mut versions);
                continue;
            }
        }
        let mut parts = raw.split('-').next().unwrap_or(raw).split('.');
        let (Some(major), Some(minor)) = (parts.next(), parts.next()) else { continue };
        if !major.chars().all(|ch| ch.is_ascii_digit()) || !minor.chars().all(|ch| ch.is_ascii_digit()) {
            continue;
        }
        if minor == "0" {
            push(format!("1.{major}"), &mut versions);
        } else {
            push(format!("1.{major}.{minor}"), &mut versions);
        }
        push(format!("{major}.{minor}"), &mut versions);
    }
    versions
}

async fn fetch_metadata_text(http: &reqwest::Client, metadata_url: &str) -> AppResult<String> {
    let ttl = std::time::Duration::from_secs(1800);
    if let Some(text) = METADATA_CACHE.lock().ok().and_then(|cache| cache.get(metadata_url).cloned())
        .filter(|(at, _)| at.elapsed() < ttl).map(|(_, text)| text) {
        return Ok(text);
    }
    let text = http.get(metadata_url).timeout(std::time::Duration::from_secs(12))
        .header("Accept", "text/xml, application/xml, */*")
        .send().await?.error_for_status()?.text().await?;
    if !text.contains("<metadata") || !(text.contains("</metadata>") || text.contains("<metadata/>") || text.contains("<metadata />")) {
        return Err(AppError::InvalidState("O serviço do NeoForge retornou metadados inválidos. Tente novamente.".into()));
    }
    if let Ok(mut cache) = METADATA_CACHE.lock() {
        cache.retain(|_, (at, _)| at.elapsed() < ttl);
        if cache.len() >= 64 { cache.clear(); }
        cache.insert(metadata_url.to_owned(), (std::time::Instant::now(), text.clone()));
    }
    Ok(text)
}

pub(super) async fn supported_game_versions(http: &reqwest::Client) -> AppResult<Vec<String>> {
    let mut versions = game_versions_from_metadata(&fetch_metadata_text(http, NEOFORGE_METADATA).await?);
    if let Ok(legacy) = fetch_metadata_text(http, NEOFORGE_LEGACY_METADATA).await {
        for version in game_versions_from_metadata(&legacy) {
            if !versions.contains(&version) {
                versions.push(version);
            }
        }
    }
    if versions.is_empty() {
        return Err(AppError::InvalidState("O provedor não informou as versões compatíveis. Tente novamente.".into()));
    }
    Ok(versions)
}

fn metadata_prefix(mc_version: &str, metadata_url: &str) -> String {
    if mc_version == "1.20.1" && metadata_url == NEOFORGE_LEGACY_METADATA {
        return "1.20.1-".to_string();
    }
    let parts: Vec<&str> = mc_version.split('.').collect();
    if parts.len() >= 2 && parts[0] == "1" {
        let minor = parts[1];
        let patch = parts.get(2).copied().unwrap_or("0");
        format!("{minor}.{patch}.")
    } else {
        format!("{mc_version}.")
    }
}

fn artifact_coordinates(mc_version: &str) -> (&'static str, &'static str) {
    if mc_version == "1.20.1" {
        ("net/neoforged/forge", "forge")
    } else {
        ("net/neoforged/neoforge", "neoforge")
    }
}

fn installer_artifact_paths(mc_version: &str, version: &str) -> (String, String) {
    let (artifact_path, artifact_name) = artifact_coordinates(mc_version);
    let relative = format!("{artifact_path}/{version}/{artifact_name}-{version}-installer.jar");
    let url = format!("{NEOFORGE_MAVEN}/{relative}");
    (relative, url)
}

fn normalize_loader_version(mc_version: &str, requested: Option<&str>) -> Option<String> {
    let mut clean = requested?.trim();
    if clean.is_empty() {
        return None;
    }
    if clean.to_ascii_lowercase().starts_with("neoforge-") {
        clean = &clean[9..];
    } else if clean.to_ascii_lowercase().starts_with("neo-forge-") {
        clean = &clean[10..];
    }
    if mc_version == "1.20.1" {
        Some(if clean.starts_with("1.20.1-") {
            clean.to_owned()
        } else {
            format!("1.20.1-{clean}")
        })
    } else if clean.starts_with(mc_version)
        && clean.len() > mc_version.len() + 1
        && clean.as_bytes()[mc_version.len()] == b'-'
    {
        Some(clean[mc_version.len() + 1..].to_owned())
    } else {
        Some(clean.to_owned())
    }
}

fn installed_version_id(mc_version: &str, chosen_version: &str) -> String {
    if mc_version == "1.20.1" {
        format!("1.20.1-forge-{}", chosen_version.strip_prefix("1.20.1-").unwrap_or(chosen_version))
    } else {
        format!("neoforge-{chosen_version}")
    }
}

fn safe_version_id(id: &str) -> bool {
    !id.is_empty()
        && !id.contains("..")
        && !id.contains('/')
        && !id.contains('\\')
        && id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
}

fn extract_version_json_from_path(path: &Path) -> AppResult<String> {
    let file = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(std::io::BufReader::new(file))
        .map_err(|e| AppError::Internal(format!("Failed to open NeoForge installer zip: {e}")))?;
    let mut version_file = archive
        .by_name("version.json")
        .map_err(|e| AppError::Internal(format!("NeoForge installer missing version.json: {e}")))?;
    let mut s = String::new();
    version_file
        .read_to_string(&mut s)
        .map_err(|e| AppError::Internal(format!("Failed to read NeoForge version.json: {e}")))?;
    Ok(s)
}

pub async fn prepare_neoforge(
    http: &reqwest::Client,
    libraries_dir: &Path,
    mc_version: &str,
    loader_version: Option<&str>,
) -> AppResult<PreparedLoader> {
    let chosen_version = match normalize_loader_version(mc_version, loader_version) {
        Some(version) => version,
        None => {
            let fetch_http = http.clone();
            let fetch_mc = mc_version.to_string();
            super::latest_loader_version(
                libraries_dir,
                format!("neoforge:{mc_version}"),
                async move { get_latest_loader_version(&fetch_http, &fetch_mc).await },
            ).await?
        }
    };
    if !safe_version_id(&chosen_version) {
        return Err(AppError::InvalidInput(
            "NeoForge loader version contains invalid characters".into(),
        ));
    }
    let (installer_rel, installer_url) = installer_artifact_paths(mc_version, &chosen_version);
    let (artifact_path, artifact_name) = artifact_coordinates(mc_version);
    let installer_dest = libraries_dir.join(&installer_rel);

    let data_dir = libraries_dir.parent().unwrap_or(libraries_dir);
    let candidate_id = installed_version_id(mc_version, &chosen_version);
    let candidate_json = data_dir.join("versions").join(&candidate_id).join(format!("{candidate_id}.json"));
    let cached_version_json = if candidate_json.is_file() && installer_dest.with_extension("installed").is_file() {
        tokio::fs::read_to_string(&candidate_json).await.ok().filter(|text| {
            serde_json::from_str::<NeoForgeVersionJson>(text)
                .is_ok_and(|version| version.id == candidate_id && safe_version_id(&version.id))
        })
    } else {
        None
    };
    let version_json_str = match cached_version_json {
        Some(cached) => cached,
        None => {
        super::ensure_maven_jar(http, &installer_dest, &installer_url).await?;

        let data_dir = libraries_dir.parent().unwrap_or(libraries_dir);
        let embedded_version_json = {
            let installer_path = installer_dest.clone();
            tokio::task::spawn_blocking(move || extract_version_json_from_path(&installer_path))
                .await
                .map_err(|error| AppError::Internal(error.to_string()))??
        };
        let embedded_version: NeoForgeVersionJson = serde_json::from_str(&embedded_version_json)
            .map_err(|e| {
                AppError::Internal(format!(
                    "Failed to parse NeoForge installer version.json: {e}"
                ))
            })?;
        if !safe_version_id(&embedded_version.id) {
            return Err(AppError::InvalidInput(
                "NeoForge installer returned an unsafe version id".into(),
            ));
        }
        let installed_json_path = data_dir
            .join("versions")
            .join(&embedded_version.id)
            .join(format!("{}.json", embedded_version.id));

        if !installed_json_path.exists() || !installer_dest.with_extension("installed").exists() {
            let profiles_file = data_dir.join("launcher_profiles.json");
            if !profiles_file.exists() {
                let _ = tokio::fs::write(&profiles_file, b"{\"profiles\":{}}").await;
            }

            super::installer::run(http, &installer_dest, data_dir, mc_version).await?;
        }

        if installed_json_path.exists() {
            tokio::fs::read_to_string(&installed_json_path).await?
        } else {
            embedded_version_json
        }
        }
    };

    let version_data: NeoForgeVersionJson = serde_json::from_str(&version_json_str)
        .map_err(|e| AppError::Internal(format!("Failed to parse NeoForge version.json: {e}")))?;

    use futures_util::{StreamExt, TryStreamExt};
    let mut classpath_entries = Vec::new();
    let mut downloads = Vec::new();

    for lib in &version_data.libraries {
        let (rel_path_str, download_url) = if let Some(ref d) = lib.downloads {
            if let Some(ref art) = d.artifact {
                let path = art.path.clone().unwrap_or_else(|| {
                    crate::core::launcher::lib_path_from_name(&std::path::PathBuf::new(), &lib.name)
                        .to_string_lossy()
                        .replace('\\', "/")
                });
                let url = art.url.clone().unwrap_or_else(|| {
                    format!("{}/{}", NEOFORGE_MAVEN, path.trim_start_matches('/'))
                });
                (path, url)
            } else {
                let p = crate::core::launcher::lib_path_from_name(
                    &std::path::PathBuf::new(),
                    &lib.name,
                )
                .to_string_lossy()
                .replace('\\', "/");
                let u = format!("{}/{}", NEOFORGE_MAVEN, p.trim_start_matches('/'));
                (p, u)
            }
        } else {
            let p =
                crate::core::launcher::lib_path_from_name(&std::path::PathBuf::new(), &lib.name)
                    .to_string_lossy()
                    .replace('\\', "/");
            let u = format!("{}/{}", NEOFORGE_MAVEN, p.trim_start_matches('/'));
            (p, u)
        };

        let relative = Path::new(&rel_path_str);
        if relative
            .components()
            .any(|part| !matches!(part, std::path::Component::Normal(_)))
        {
            return Err(AppError::InvalidInput("Unsafe loader library path".into()));
        }
        let dest = libraries_dir.join(relative);
        let artifact = lib
            .downloads
            .as_ref()
            .and_then(|downloads| downloads.artifact.as_ref());
        let size = artifact.and_then(|entry| entry.size).unwrap_or(0);
        let sha1 = artifact
            .and_then(|entry| entry.sha1.as_deref())
            .unwrap_or_default();
        if !classpath_entries.contains(&dest) {
            downloads.push((dest.clone(), download_url, size, sha1.to_string()));
            classpath_entries.push(dest);
        }
    }

    futures_util::stream::iter(downloads)
        .map(|(dest, urls, size, sha1)| {
            let http = http.clone();
            async move {
                crate::core::downloader::ensure_artifact(&http, &dest, &urls, size, &sha1).await
            }
        })
        .buffer_unordered(crate::core::downloader::max_concurrent_downloads().min(24))
        .try_collect::<Vec<_>>()
        .await?;

    let client_rel = format!(
        "{}/{}/{}-{}-client.jar",
        artifact_path, chosen_version, artifact_name, chosen_version
    );
    let client_dest = libraries_dir.join(&client_rel);
    let universal_rel = format!(
        "{}/{}/{}-{}-universal.jar",
        artifact_path, chosen_version, artifact_name, chosen_version
    );
    let universal_dest = libraries_dir.join(&universal_rel);

    let is_modern_neoforge = {
        let parts: Vec<&str> = chosen_version.split('.').collect();
        if let Some(first) = parts.first().and_then(|s| s.parse::<u32>().ok()) {
            first >= 20
        } else {
            true
        }
    };

    if !is_modern_neoforge {
        if client_dest.exists() {
            if !classpath_entries.contains(&client_dest) {
                classpath_entries.push(client_dest.clone());
            }
            classpath_entries.retain(|p| {
                let s = p.to_string_lossy().replace('\\', "/");
                !s.contains(&format!("{}/", artifact_path)) || s.ends_with("-client.jar")
            });
        } else if universal_dest.exists() {
            if !classpath_entries.contains(&universal_dest) {
                classpath_entries.push(universal_dest.clone());
            }
            classpath_entries.retain(|p| {
                let s = p.to_string_lossy().replace('\\', "/");
                !s.contains(&format!("{}/", artifact_path)) || s.ends_with("-universal.jar")
            });
        }
    } else {
        classpath_entries.retain(|p| {
            let s = p.to_string_lossy().replace('\\', "/");
            !s.contains(&format!("{}/", artifact_path))
        });
    }

    let cp_sep = if cfg!(windows) { ";" } else { ":" };
    let lib_dir_str = libraries_dir.to_string_lossy().replace('\\', "/");

    let mut jvm_args = Vec::new();
    if let Some(ref args) = version_data.arguments {
        for arg in &args.jvm {
            match &arg {
                serde_json::Value::String(s) => {
                    let replaced = s
                        .replace("${library_directory}", &lib_dir_str)
                        .replace("${classpath_separator}", cp_sep)
                        .replace("${version_name}", &version_data.id);
                    if crate::core::launcher::jvm_arg_allowed_on_current_os(&replaced) {
                        jvm_args.push(replaced);
                    }
                }
                serde_json::Value::Object(obj) => {
                    if let Some(serde_json::Value::Array(rules)) = obj.get("rules") {
                        if !crate::core::launcher::evaluate_rules(rules) {
                            continue;
                        }
                    }
                    if let Some(serde_json::Value::Array(values)) = obj.get("value") {
                        for v in values {
                            if let Some(s) = v.as_str() {
                                let replaced = s
                                    .replace("${library_directory}", &lib_dir_str)
                                    .replace("${classpath_separator}", cp_sep)
                                    .replace("${version_name}", &version_data.id);
                                if crate::core::launcher::jvm_arg_allowed_on_current_os(&replaced) {
                                    jvm_args.push(replaced);
                                }
                            }
                        }
                    } else if let Some(serde_json::Value::String(s)) = obj.get("value") {
                        let replaced = s
                            .replace("${library_directory}", &lib_dir_str)
                            .replace("${classpath_separator}", cp_sep)
                            .replace("${version_name}", &version_data.id);
                        if crate::core::launcher::jvm_arg_allowed_on_current_os(&replaced) {
                            jvm_args.push(replaced);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    if jvm_args.is_empty() {
        jvm_args.push("-Dneoforge.enabled=true".to_string());
    }

    jvm_args.retain(|a| !a.starts_with("-Dneoforge.earlydisplay="));
    jvm_args.push("-Dneoforge.earlydisplay=false".to_string());
    jvm_args.retain(|a| !a.starts_with("-Dfml.earlyprogresswindow="));
    jvm_args.push("-Dfml.earlyprogresswindow=false".to_string());
    if !jvm_args
        .iter()
        .any(|a| a.starts_with("-Dorg.lwjgl.glfw.checkThread0="))
    {
        jvm_args.push("-Dorg.lwjgl.glfw.checkThread0=false".to_string());
    }

    if mc_version == "1.20.1" {
        let legacy_version = chosen_version
            .strip_prefix("1.20.1-")
            .unwrap_or(&chosen_version);
        if !jvm_args
            .iter()
            .any(|a| a.contains("fml.forgeVersion") || a.contains("fml.neoForgeVersion"))
        {
            jvm_args.push(format!("-Dfml.forgeVersion={legacy_version}"));
        }
    } else if !jvm_args
        .iter()
        .any(|a| a.contains("fml.neoForgeVersion") || a.contains("neoForgeVersion"))
    {
        jvm_args.push(format!("-Dfml.neoForgeVersion={}", chosen_version));
    }
    if !jvm_args
        .iter()
        .any(|a| a.contains("fml.mcVersion") || a.contains("mcVersion"))
    {
        jvm_args.push(format!("-Dfml.mcVersion={}", mc_version));
    }
    if !jvm_args.iter().any(|a| a.contains("fml.neoFormVersion")) {
        jvm_args.push(format!("-Dfml.neoFormVersion={}", mc_version));
    }

    let mut found_ignore_list = false;
    for arg in &mut jvm_args {
        if arg.starts_with("-DignoreList=") {
            found_ignore_list = true;
            if !arg.contains(&format!("{}.jar", mc_version)) {
                arg.push_str(&format!(",{}.jar,{}", mc_version, mc_version));
            }
        }
    }
    if !found_ignore_list {
        jvm_args.push(format!(
            "-DignoreList=client-extra,{}.jar,{}",
            mc_version, mc_version
        ));
    }

    if !jvm_args.iter().any(|a| a.contains("java.base/java.lang")) {
        jvm_args.push("--add-opens=java.base/java.lang=ALL-UNNAMED".to_string());
    }
    if !jvm_args.iter().any(|a| a.contains("java.base/java.util")) {
        jvm_args.push("--add-opens=java.base/java.util=ALL-UNNAMED".to_string());
    }

    let mut game_args = Vec::new();
    if let Some(ref args) = version_data.arguments {
        for arg in &args.game {
            match arg {
                serde_json::Value::String(s) => {
                    game_args.push(s.clone());
                }
                serde_json::Value::Object(obj) => {
                    if let Some(serde_json::Value::Array(rules)) = obj.get("rules") {
                        if !crate::core::launcher::evaluate_rules(rules) {
                            continue;
                        }
                    }
                    if let Some(serde_json::Value::Array(values)) = obj.get("value") {
                        for v in values {
                            if let Some(s) = v.as_str() {
                                game_args.push(s.to_string());
                            }
                        }
                    } else if let Some(serde_json::Value::String(s)) = obj.get("value") {
                        game_args.push(s.to_string());
                    }
                }
                _ => {}
            }
        }
    }

    Ok(PreparedLoader {
        native_archives: Vec::new(),
        main_class: version_data.main_class,
        classpath_entries,
        jvm_args,
        game_args,
    })
}

async fn get_latest_loader_version(http: &reqwest::Client, mc_version: &str) -> AppResult<String> {
    let versions = fetch_versions(http, mc_version).await?;
    if let Some(chosen) = versions
        .iter()
        .find(|version| version.stable)
        .or_else(|| versions.first())
    {
        return Ok(chosen.id.clone());
    }

    Err(AppError::NotFound(format!(
        "NeoForge indisponível para Minecraft {mc_version}"
    )))
}

#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn metadata_outages_and_html_errors_are_distinct_from_an_unsupported_version() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        for (status, body, valid, count) in [
            ("503 Unavailable", "unavailable", false, 0),
            ("200 OK", "<html>Temporary error</html>", false, 0),
            (
                "200 OK",
                "<metadata><version>21.4.158</version></metadata>",
                true,
                0,
            ),
            (
                "200 OK",
                "<metadata><version>21.1.100</version></metadata>",
                true,
                1,
            ),
        ] {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let server = tokio::spawn(async move {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = [0; 2048];
                socket.read(&mut request).await.unwrap();
                socket.write_all(format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await.unwrap();
            });
            let result = super::fetch_versions_from(
                &reqwest::Client::new(),
                "1.21.1",
                &format!("http://{address}/metadata"),
            )
            .await;
            assert_eq!(result.is_ok(), valid);
            if valid {
                assert_eq!(result.unwrap().len(), count);
            }
            server.await.unwrap();
        }
    }

    #[test]
    fn supported_game_versions_cover_legacy_and_current_numbering() {
        let xml = "<metadata><versions><version>20.4.237</version><version>21.0.167</version><version>21.1.100</version><version>21.1.101-beta</version><version>26.1.5</version></versions></metadata>";
        assert_eq!(
            super::game_versions_from_metadata(xml),
            ["1.20.4", "20.4", "1.21", "21.0", "1.21.1", "21.1", "1.26.1", "26.1"]
        );
        let legacy = "<metadata><version>1.20.1-47.1.106</version></metadata>";
        assert_eq!(super::game_versions_from_metadata(legacy), ["1.20.1"]);
    }

    #[test]
    fn reads_compact_maven_metadata() {
        let xml = "<metadata><versions><version>21.4.157</version><version>21.4.158</version><version>21.4.159-beta</version></versions></metadata>";
        let versions = super::versions_from_metadata(xml, "21.4.");
        assert_eq!(
            versions
                .iter()
                .map(|version| version.id.as_str())
                .collect::<Vec<_>>(),
            ["21.4.159-beta", "21.4.158", "21.4.157"]
        );
        assert!(!versions[0].stable);
        assert!(versions[1].stable);
    }

    #[test]
    fn legacy_1_20_1_uses_forge_catalog_coordinates_and_keeps_full_version_ids() {
        assert_eq!(
            super::metadata_prefix("1.20.1", super::NEOFORGE_LEGACY_METADATA),
            "1.20.1-"
        );
        assert_eq!(
            super::metadata_prefix("1.20.1", super::NEOFORGE_METADATA),
            "20.1."
        );
        let metadata = "<metadata><version>1.20.1-47.1.105</version><version>1.20.1-47.1.106</version><version>1.20.2-48.1.0</version></metadata>";
        let versions = super::versions_from_metadata(metadata, "1.20.1-");
        assert_eq!(
            versions
                .iter()
                .map(|version| version.id.as_str())
                .collect::<Vec<_>>(),
            ["1.20.1-47.1.106", "1.20.1-47.1.105"]
        );
        assert_eq!(
            super::installer_artifact_paths("1.20.1", "1.20.1-47.1.106"),
            (
                "net/neoforged/forge/1.20.1-47.1.106/forge-1.20.1-47.1.106-installer.jar".into(),
                "https://maven.neoforged.net/releases/net/neoforged/forge/1.20.1-47.1.106/forge-1.20.1-47.1.106-installer.jar".into()
            )
        );
        assert_eq!(
            super::normalize_loader_version("1.20.1", Some("47.1.106")).as_deref(),
            Some("1.20.1-47.1.106")
        );
        assert_eq!(
            super::normalize_loader_version("1.20.1", Some("1.20.1-47.1.106")).as_deref(),
            Some("1.20.1-47.1.106")
        );
        assert!(super::safe_version_id("1.20.1-forge-47.1.106"));
        assert!(!super::safe_version_id("../../outside"));
    }

    #[tokio::test]
    async fn installed_neoforge_prepares_without_the_installer_jar() {
        let temporary = tempfile::tempdir().unwrap();
        let libraries = temporary.path().join("libraries");
        let installer_dir = libraries.join("net/neoforged/neoforge/21.1.200");
        std::fs::create_dir_all(&installer_dir).unwrap();
        std::fs::write(installer_dir.join("neoforge-21.1.200-installer.installed"), b"installed").unwrap();
        let version_dir = temporary.path().join("versions/neoforge-21.1.200");
        std::fs::create_dir_all(&version_dir).unwrap();
        std::fs::write(
            version_dir.join("neoforge-21.1.200.json"),
            serde_json::to_vec(&serde_json::json!({
                "id": "neoforge-21.1.200",
                "mainClass": "cpw.mods.bootstraplauncher.BootstrapLauncher",
                "libraries": []
            })).unwrap(),
        ).unwrap();
        let http = reqwest::Client::builder().timeout(std::time::Duration::from_millis(50)).build().unwrap();
        let prepared = super::prepare_neoforge(&http, &libraries, "1.21.1", Some("21.1.200")).await
            .expect("installed profile must not need the installer jar or the network");
        assert_eq!(prepared.main_class, "cpw.mods.bootstraplauncher.BootstrapLauncher");
        assert_eq!(super::installed_version_id("1.20.1", "1.20.1-47.1.106"), "1.20.1-forge-47.1.106");
        assert_eq!(super::installed_version_id("1.21.1", "21.1.200"), "neoforge-21.1.200");
    }

    #[test]
    fn installer_version_json_is_read_by_seeking_not_loading_the_whole_jar() {
        use std::io::Write;
        let root = tempfile::tempdir().unwrap();
        let installer = root.path().join("installer.jar");
        let mut writer = zip::ZipWriter::new(std::fs::File::create(&installer).unwrap());
        let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        writer.start_file("payload.bin", stored).unwrap();
        writer.write_all(&vec![7u8; 8 * 1024 * 1024]).unwrap();
        writer.start_file("version.json", stored).unwrap();
        writer.write_all(br#"{"id":"neoforge-fixture","mainClass":"fixture.Main","libraries":[]}"#).unwrap();
        writer.finish().unwrap();
        let started = std::time::Instant::now();
        let json = super::extract_version_json_from_path(&installer).unwrap();
        println!("installer_bytes={} seek_extract_ms={:.2}", std::fs::metadata(&installer).unwrap().len(), started.elapsed().as_secs_f64() * 1000.0);
        assert!(json.contains("neoforge-fixture"));
    }
}
