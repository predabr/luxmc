use super::{LoaderVersion, PreparedLoader};
use crate::error::AppResult;

const QUILT_META: &str = "https://meta.quiltmc.org/v3";
static GAME_VERSIONS: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<String, (std::time::Instant, Vec<String>)>>> = std::sync::LazyLock::new(Default::default);
static LOADER_VERSIONS: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<(String, String), (std::time::Instant, Vec<LoaderVersion>)>>> = std::sync::LazyLock::new(Default::default);

pub(super) async fn supported_game_versions(http: &reqwest::Client) -> AppResult<Vec<String>> {
    supported_game_versions_from(http, QUILT_META).await
}

async fn supported_game_versions_from(http: &reqwest::Client, meta: &str) -> AppResult<Vec<String>> {
    let ttl = std::time::Duration::from_secs(1800);
    if let Some((at, versions)) = GAME_VERSIONS.lock().ok().and_then(|cache| cache.get(meta).cloned()) {
        if at.elapsed() < ttl {
            return Ok(versions);
        }
    }
    let entries: Vec<serde_json::Value> = http
        .get(format!("{meta}/versions/game"))
        .timeout(std::time::Duration::from_secs(12))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let versions: Vec<String> = entries
        .iter()
        .filter_map(|entry| entry.get("version").and_then(|value| value.as_str()))
        .filter(|version| !version.is_empty())
        .map(str::to_owned)
        .collect();
    if versions.is_empty() {
        return Err(crate::error::AppError::InvalidState("O provedor não informou as versões compatíveis. Tente novamente.".into()));
    }
    if let Ok(mut cache) = GAME_VERSIONS.lock() {
        cache.retain(|_, (at, _)| at.elapsed() < ttl);
        if cache.len() >= 64 {
            cache.clear();
        }
        cache.insert(meta.to_owned(), (std::time::Instant::now(), versions.clone()));
    }
    Ok(versions)
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct QuiltLibrary {
    pub name: String,
    pub url: Option<String>,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct QuiltArguments {
    #[serde(default)]
    pub jvm: Vec<serde_json::Value>,
    #[serde(default)]
    pub game: Vec<serde_json::Value>,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct QuiltProfile {
    pub id: String,
    #[serde(rename = "mainClass")]
    pub main_class: String,
    #[serde(default)]
    pub arguments: Option<QuiltArguments>,
    pub libraries: Vec<QuiltLibrary>,
}

fn versions_from_response(response: &[serde_json::Value]) -> Vec<LoaderVersion> {
    response.iter()
        .filter_map(|entry| {
            let version = entry.get("loader")?.get("version")?.as_str()?.to_string();
            let stable = !version.contains("beta") && !version.contains("alpha") && !version.contains("rc");
            Some(LoaderVersion { id: version, stable })
        })
        .collect()
}

pub async fn fetch_versions(
    http: &reqwest::Client,
    mc_version: &str,
) -> AppResult<Vec<LoaderVersion>> {
    fetch_versions_from(http, mc_version, QUILT_META).await
}

async fn fetch_versions_from(
    http: &reqwest::Client,
    mc_version: &str,
    meta: &str,
) -> AppResult<Vec<LoaderVersion>> {
    let ttl = std::time::Duration::from_secs(1800);
    let cache_key = (meta.to_owned(), mc_version.to_owned());
    let stale = LOADER_VERSIONS.lock().ok().and_then(|cache| cache.get(&cache_key).cloned());
    if let Some((at, versions)) = &stale {
        if at.elapsed() < ttl {
            return Ok(versions.clone());
        }
    }
    match supported_game_versions_from(http, meta).await {
        Ok(supported) if !supported.iter().any(|version| version == mc_version) => return Ok(Vec::new()),
        Ok(_) => {}
        Err(error) => return stale.map(|(_, versions)| versions).ok_or(error),
    }
    let url = format!("{meta}/versions/loader/{mc_version}");
    let resp: Vec<serde_json::Value> = match http
        .get(&url)
        .timeout(std::time::Duration::from_secs(12))
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
    {
        Ok(response) => match response.json().await {
            Ok(resp) => resp,
            Err(error) => return stale.map(|(_, versions)| versions).ok_or_else(|| error.into()),
        },
        Err(error) => return stale.map(|(_, versions)| versions).ok_or_else(|| error.into()),
    };

    let versions = versions_from_response(&resp);
    if !versions.is_empty() {
        if let Ok(mut cache) = LOADER_VERSIONS.lock() {
            cache.retain(|_, (at, _)| at.elapsed() < ttl);
            if cache.len() >= 256 {
                cache.clear();
            }
            cache.insert(cache_key, (std::time::Instant::now(), versions.clone()));
        }
    }

    Ok(versions)
}

pub async fn prepare_quilt(
    http: &reqwest::Client,
    libraries_dir: &std::path::Path,
    mc_version: &str,
    loader_version: Option<&str>,
) -> AppResult<PreparedLoader> {
    let chosen_version = match loader_version.map(str::trim).filter(|version| !version.is_empty()) {
        Some(version) => version.to_string(),
        None => {
            let fetch_http = http.clone();
            let fetch_mc = mc_version.to_string();
            super::latest_loader_version(
                libraries_dir,
                format!("quilt:{mc_version}"),
                async move { get_latest_loader_version(&fetch_http, &fetch_mc).await },
            ).await?
        }
    };

    let profile_url = format!(
        "{}/versions/loader/{}/{}/profile/json",
        QUILT_META, mc_version, chosen_version
    );

    let cache_key = format!("{:016x}.json", xxhash_rust::xxh3::xxh3_64(profile_url.as_bytes()));
    let cache_dir = libraries_dir.join(".luxmc-quilt");
    let cache_path = cache_dir.join(cache_key);
    let cached = tokio::fs::read(&cache_path)
        .await
        .ok()
        .and_then(|bytes| serde_json::from_slice::<QuiltProfile>(&bytes).ok());
    let profile = match cached.filter(|profile| !profile.main_class.is_empty() && !profile.libraries.is_empty()) {
        Some(profile) => profile,
        None => {
            let bytes = http.get(&profile_url).timeout(std::time::Duration::from_secs(15)).send().await?.error_for_status()?.bytes().await?;
            let profile: QuiltProfile = serde_json::from_slice(&bytes)?;
            if !profile.main_class.is_empty() && !profile.libraries.is_empty() {
                let _ = tokio::fs::create_dir_all(&cache_dir).await;
                let temporary = cache_path.with_extension(format!("{}.part", uuid::Uuid::new_v4()));
                if tokio::fs::write(&temporary, &bytes).await.is_ok() {
                    if tokio::fs::rename(&temporary, &cache_path).await.is_err() {
                        let _ = tokio::fs::remove_file(&temporary).await;
                    }
                }
            }
            profile
        }
    };

    use futures_util::{StreamExt, TryStreamExt};
    let mut seen = std::collections::HashSet::new();
    let libraries = profile.libraries.into_iter().filter(|lib| seen.insert(lib.name.clone())).collect::<Vec<_>>();
    let mut prepared = futures_util::stream::iter(libraries).enumerate().map(|(index, lib)| {
        let http = http.clone();
        let libraries_dir = libraries_dir.to_path_buf();
        async move {
        let rel_path = crate::core::launcher::lib_path_from_name(&std::path::PathBuf::new(), &lib.name);
        if rel_path.components().any(|part| !matches!(part, std::path::Component::Normal(_))) {
            return Err(crate::error::AppError::InvalidInput("Caminho Maven inválido".into()));
        }
        let dest = libraries_dir.join(&rel_path);
        let base_url = lib.url.as_deref().unwrap_or("https://maven.quiltmc.org/repository/release/");
        let relative = rel_path.to_string_lossy().replace('\\', "/");
        let url = format!("{}/{}", base_url.trim_end_matches('/'), relative);
        if super::ensure_maven_jar(&http, &dest, &url).await.is_err() {
            let central = format!("https://repo1.maven.org/maven2/{relative}");
            super::ensure_maven_jar(&http, &dest, &central).await?;
        }
        Ok::<_, crate::error::AppError>((index, dest))
    }}).buffer_unordered(crate::core::downloader::max_concurrent_downloads().min(24)).try_collect::<Vec<_>>().await?;
    prepared.sort_by_key(|(index, _)| *index);
    let classpath_entries = prepared.into_iter().map(|(_, dest)| dest).collect::<Vec<_>>();

    let mut jvm_args = Vec::new();
    if let Some(args) = profile.arguments {
        for arg in args.jvm {
            match &arg {
                serde_json::Value::String(s) => {
                    if crate::core::launcher::jvm_arg_allowed_on_current_os(s) {
                        jvm_args.push(s.to_string());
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
                                if crate::core::launcher::jvm_arg_allowed_on_current_os(s) {
                                    jvm_args.push(s.to_string());
                                }
                            }
                        }
                    } else if let Some(serde_json::Value::String(s)) = obj.get("value") {
                        if crate::core::launcher::jvm_arg_allowed_on_current_os(s) {
                            jvm_args.push(s.to_string());
                        }
                    }
                }
                _ => {}
            }
        }
    }

    Ok(PreparedLoader {
        native_archives: Vec::new(),
        main_class: profile.main_class,
        classpath_entries,
        jvm_args,
        game_args: Vec::new(),
    })
}

async fn get_latest_loader_version(http: &reqwest::Client, mc_version: &str) -> AppResult<String> {
    let versions = fetch_versions(http, mc_version).await?;
    let chosen = versions
        .iter()
        .find(|v| v.stable)
        .or_else(|| versions.first())
        .map(|v| v.id.clone())
        .ok_or_else(|| crate::error::AppError::NotFound(format!("Quilt indisponível para Minecraft {mc_version}")))?;
    Ok(chosen)
}

#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn fixed_quilt_version_uses_local_profile_and_libraries_without_network() {
        use super::*;
        let root = std::env::temp_dir().join(format!("luxmc-quilt-cache-{}", uuid::Uuid::new_v4()));
        let cache_dir = root.join(".luxmc-quilt");
        tokio::fs::create_dir_all(&cache_dir).await.unwrap();
        let profile_url = format!("{QUILT_META}/versions/loader/1.21.1/0.28.1/profile/json");
        let cache_key = format!("{:016x}.json", xxhash_rust::xxh3::xxh3_64(profile_url.as_bytes()));
        tokio::fs::write(cache_dir.join(cache_key), serde_json::to_vec(&serde_json::json!({
            "id": "fixture", "mainClass": "org.quiltmc.loader.impl.launch.knot.KnotClient",
            "libraries": [{"name": "fixture:test:1", "url": "https://invalid.invalid/"}]
        })).unwrap()).await.unwrap();
        let library = root.join("fixture/test/1/test-1.jar");
        tokio::fs::create_dir_all(library.parent().unwrap()).await.unwrap();
        zip::ZipWriter::new(std::fs::File::create(&library).unwrap()).finish().unwrap();
        let client = reqwest::Client::builder().timeout(std::time::Duration::from_millis(50)).build().unwrap();
        let prepared = prepare_quilt(&client, &root, "1.21.1", Some("0.28.1")).await.unwrap();
        assert_eq!(prepared.main_class, "org.quiltmc.loader.impl.launch.knot.KnotClient");
        assert_eq!(prepared.classpath_entries, vec![library]);
        let absolute = root.canonicalize().unwrap();
        assert!(absolute.starts_with(std::env::temp_dir().canonicalize().unwrap()));
        std::fs::remove_dir_all(absolute).unwrap();
    }

    #[test]
    fn reads_nested_loader_version() {
        let response = serde_json::json!([
            {"loader": {"version": "0.28.1"}},
            {"loader": {"version": "0.29.0-beta.1"}}
        ]);
        let versions = super::versions_from_response(response.as_array().unwrap());
        assert_eq!(versions[0].id, "0.28.1");
        assert!(versions[0].stable);
        assert!(!versions[1].stable);
    }

    #[tokio::test]
    async fn supported_game_versions_and_loader_versions_use_ttl_cache() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let meta = format!("http://{}/v3", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let started = std::time::Instant::now();
            let mut paths = Vec::new();
            while paths.len() < 2 && started.elapsed() < std::time::Duration::from_secs(5) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        stream.set_nonblocking(false).unwrap();
                        stream.set_read_timeout(Some(std::time::Duration::from_secs(2))).unwrap();
                        let mut data = Vec::new();
                        while !data.windows(4).any(|part| part == b"\r\n\r\n") {
                            let mut buffer = [0; 1024];
                            let size = stream.read(&mut buffer).unwrap();
                            assert!(size > 0 && data.len() + size <= 8192);
                            data.extend_from_slice(&buffer[..size]);
                        }
                        let request = String::from_utf8_lossy(&data);
                        let path = request.lines().next().unwrap().split_whitespace().nth(1).unwrap().to_owned();
                        let body = match path.as_str() {
                            "/v3/versions/game" => r#"[{"version":"1.21.1","stable":true}]"#,
                            "/v3/versions/loader/1.21.1" => r#"[{"loader":{"version":"0.28.1"}},{"loader":{"version":"0.29.0-beta.1"}}]"#,
                            _ => panic!("Unexpected request: {path}"),
                        };
                        write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body).unwrap();
                        paths.push(path);
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(std::time::Duration::from_millis(5)),
                    Err(error) => panic!("{error}"),
                }
            }
            paths
        });
        let http = reqwest::Client::builder().no_proxy().timeout(std::time::Duration::from_secs(2)).build().unwrap();
        assert_eq!(super::supported_game_versions_from(&http, &meta).await.unwrap(), vec!["1.21.1"]);
        assert!(super::fetch_versions_from(&http, "1.8.9", &meta).await.unwrap().is_empty());
        let first = super::fetch_versions_from(&http, "1.21.1", &meta).await.unwrap();
        let second = super::fetch_versions_from(&http, "1.21.1", &meta).await.unwrap();
        assert_eq!(first.len(), 2);
        assert_eq!(first[0].id, "0.28.1");
        assert!(first[0].stable);
        assert_eq!(second.len(), 2);
        assert_eq!(server.join().unwrap(), vec!["/v3/versions/game", "/v3/versions/loader/1.21.1"]);
    }
}
