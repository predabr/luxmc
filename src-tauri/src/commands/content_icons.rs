use serde::Serialize;
use std::{collections::HashMap, sync::LazyLock, time::{Duration, SystemTime, UNIX_EPOCH}};
use tokio::sync::Semaphore;
use crate::{db::models::ProfileRow, error::{AppError, AppResult}, state::AppState};

static WORK: LazyLock<Semaphore> = LazyLock::new(|| Semaphore::new(4));
static IMAGE_WORK: LazyLock<Semaphore> = LazyLock::new(|| Semaphore::new(2));
static IMAGE_HTTP: LazyLock<reqwest::Client> = LazyLock::new(|| reqwest::Client::builder()
    .user_agent(concat!("Luxmc/", env!("CARGO_PKG_VERSION")))
    .redirect(reqwest::redirect::Policy::none())
    .timeout(Duration::from_secs(8))
    .build().expect("thumbnail HTTP client"));

fn image_url(source: &str) -> Option<reqwest::Url> {
    let url = reqwest::Url::parse(source).ok()?;
    (url.scheme() == "https" && url.username().is_empty() && url.password().is_none()
        && url.port_or_known_default() == Some(443)
        && matches!(url.host_str(), Some("media.forgecdn.net" | "cdn.modrinth.com" | "cdn-raw.modrinth.com")))
        .then_some(url)
}

fn thumbnail(bytes: &[u8]) -> Option<String> {
    use base64::Engine;
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(2048);
    limits.max_image_height = Some(2048);
    limits.max_alloc = Some(32 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().ok()?.thumbnail(96, 96);
    let mut png = std::io::Cursor::new(Vec::new());
    image.write_to(&mut png, image::ImageFormat::Png).ok()?;
    Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png.into_inner())))
}

fn thumbnail_key(source: &str) -> String {
    use sha2::Digest;
    format!("thumbnail:v1:{:x}", sha2::Sha256::digest(source.as_bytes()))
}

async fn download_thumbnail(source: &str) -> Option<String> {
    let url = image_url(source)?;
    let _permit = IMAGE_WORK.acquire().await.ok()?;
    let mut response = IMAGE_HTTP.get(url).send().await.ok()?.error_for_status().ok()?;
    if response.content_length().is_some_and(|size| size > 2 * 1024 * 1024) { return None; }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if bytes.len() + chunk.len() > 2 * 1024 * 1024 { return None; }
        bytes.extend_from_slice(&chunk);
    }
    tokio::task::spawn_blocking(move || thumbnail(&bytes)).await.ok()?
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentIcon { name: String, icon: Option<String>, icon_key: String, resolved: bool }

pub fn cache_is_resolved(value: &str) -> bool {
    if let Some(time) = value.strip_prefix("missing:").and_then(|value| value.parse::<u64>().ok()) {
        return now().saturating_sub(time) < 600;
    }
    !value.is_empty()
}
fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() }
fn declared_shader_project(directory: &std::path::Path) -> Option<String> {
    use std::io::Read;
    let mut projects = std::collections::BTreeSet::new();
    for name in ["InformationEuphoriaPatches.md", "Credits.txt", "README.md", "readme.md", "readme.txt", "shaders/shaders.properties"] {
        let Ok(path) = crate::core::instance_paths::resolve_within(directory, name) else { continue; };
        if !std::fs::metadata(&path).is_ok_and(|metadata| metadata.is_file() && metadata.len() <= 128 * 1024) { continue; }
        let Ok(file) = std::fs::File::open(path) else { continue; };
        let mut text = String::new();
        if file.take(128 * 1024 + 1).read_to_string(&mut text).is_err() || text.len() > 128 * 1024 { continue; }
        for token in text.split_whitespace().flat_map(|value| value.split(['(', ')', '[', ']', '<', '>', '"'])) {
            let Ok(url) = reqwest::Url::parse(token.trim_end_matches([',', ';'])) else { continue; };
            if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some() || url.port_or_known_default() != Some(443) { continue; }
            if name == "InformationEuphoriaPatches.md" && matches!(url.host_str(), Some("euphoriapatches.com" | "www.euphoriapatches.com")) { return Some("euphoria-patches".into()); }
            if !matches!(url.host_str(), Some("modrinth.com" | "www.modrinth.com")) { continue; }
            let parts: Vec<_> = url.path_segments().into_iter().flatten().collect();
            if parts.len() >= 2 && parts[0] == "shader" && !parts[1].is_empty() && parts[1].len() <= 128 && parts[1].bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte,b'_' | b'-')) { projects.insert(parts[1].to_owned()); }
        }
    }
    if projects.len() == 1 { projects.into_iter().next() } else { None }
}
fn matching_shader_archive(directory: &std::path::Path) -> Option<std::path::PathBuf> {
    use std::io::Read;
    let base = directory.parent()?;
    let mut candidates: Vec<_> = std::fs::read_dir(base).ok()?.filter_map(Result::ok)
        .filter(|entry| entry.path().extension().is_some_and(|extension| extension.eq_ignore_ascii_case("zip")))
        .take(32).map(|entry| entry.path()).collect();
    candidates.sort();
    for candidate in candidates {
        if !std::fs::metadata(&candidate).is_ok_and(|metadata| metadata.is_file() && metadata.len() <= 64 * 1024 * 1024) { continue; }
        let Ok(file) = std::fs::File::open(&candidate) else { continue; };
        let Ok(mut archive) = zip::ZipArchive::new(file) else { continue; };
        if archive.len() > 10000 { continue; }
        let mut matched = 0;
        let mut different = false;
        for index in 0..archive.len() {
            let Ok(mut entry) = archive.by_index(index) else { continue; };
            let Some(relative) = entry.enclosed_name().map(|path| path.to_path_buf()) else { continue; };
            if !relative.starts_with("shaders") || !relative.extension().is_some_and(|extension| matches!(extension.to_str(), Some("glsl" | "fsh" | "vsh"))) || entry.size() > 1024 * 1024 { continue; }
            let Ok(path) = crate::core::instance_paths::resolve_within(directory, &relative.to_string_lossy()) else { different = true; break; };
            if !std::fs::metadata(&path).is_ok_and(|metadata| metadata.is_file() && metadata.len() == entry.size()) { different = true; break; }
            let Ok(local) = std::fs::read(path) else { different = true; break; };
            let mut zipped = Vec::new();
            if entry.by_ref().take(1024 * 1024 + 1).read_to_end(&mut zipped).is_err() || zipped != local { different = true; break; }
            matched += 1;
            if matched == 3 { break; }
        }
        if !different && matched == 3 { return Some(candidate); }
    }
    None
}
fn allowed(path: &str) -> bool {
    matches!(path, "mods" | "resourcepacks" | "shaderpacks") || {
        let parts: Vec<_> = path.split('/').collect();
        parts.len() == 3 && parts[0] == "saves" && !parts[1].is_empty() && parts[1] != "." && parts[1] != ".." && !parts[1].contains('\\') && parts[2] == "datapacks"
    }
}

#[tauri::command]
#[allow(non_snake_case)]
pub async fn instance_content_icons(state: tauri::State<'_, AppState>, profileId: String, subPath: String, fileNames: Vec<String>, lookup: Option<bool>, cacheImages: Option<bool>) -> AppResult<Vec<ContentIcon>> {
    instance_content_icons_core(&state, profileId, subPath, fileNames, lookup.unwrap_or(false), cacheImages.unwrap_or(false)).await
}

type CacheUpdates=Vec<(String,String,bool)>;

async fn save_icon_updates(pool:&sqlx::SqlitePool,updates:&mut CacheUpdates)->AppResult<()> {
    if updates.is_empty(){return Ok(());}
    let mut transaction=pool.begin().await?;
    for (key,value,replace) in updates.drain(..) {
        let query=if replace {"INSERT INTO mod_icons(key,icon_url) VALUES (?,?) ON CONFLICT(key) DO UPDATE SET icon_url=excluded.icon_url"} else {"INSERT INTO mod_icons(key,icon_url) VALUES (?,?) ON CONFLICT(key) DO NOTHING"};
        sqlx::query(query).bind(key).bind(value).execute(&mut *transaction).await?;
    }
    transaction.commit().await?;
    Ok(())
}

async fn fetch_cached_icons_batch(
    pool: &sqlx::SqlitePool,
    keys: &[String],
) -> AppResult<HashMap<String, String>> {
    let mut map = HashMap::new();
    if keys.is_empty() {
        return Ok(map);
    }
    for chunk in keys.chunks(200) {
        let mut builder = sqlx::QueryBuilder::new("SELECT key, icon_url FROM mod_icons WHERE key IN (");
        let mut separated = builder.separated(", ");
        for key in chunk {
            separated.push_bind(key);
        }
        separated.push_unseparated(")");
        let rows: Vec<(String, String)> = builder.build_query_as().fetch_all(pool).await?;
        for (key, icon_url) in rows {
            map.insert(key, icon_url);
        }
    }
    Ok(map)
}

struct ContentFileInput {
    name: String,
    path: std::path::PathBuf,
    is_dir: bool,
    len: u64,
    key: String,
}

struct WorkOutcome {
    index: usize,
    key: String,
    icon: Option<String>,
    resolved: bool,
    cache_resolved: bool,
    known_project: Option<(String, String)>,
    hash: Option<String>,
    fingerprint: Option<u32>,
}

fn sha1_file(path: &std::path::Path) -> std::io::Result<String> {
    use sha1::{Digest, Sha1};
    use std::io::Read;
    let mut file = std::fs::File::open(path)?;
    let mut digest = Sha1::new();
    let mut buffer = [0u8; 65536];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
    }
    Ok(format!("{:x}", digest.finalize()))
}

pub async fn instance_content_icons_core(state: &AppState, profile_id: String, sub_path: String, names: Vec<String>, lookup: bool, cache_images: bool) -> AppResult<Vec<ContentIcon>> {
    if names.len() > 32 || !allowed(&sub_path) { return Err(AppError::InvalidInput("Invalid content thumbnail request".into())); }
    for name in &names {
        if name.is_empty() || name.contains(['/', '\\']) || name == "." || name == ".." {
            return Err(AppError::InvalidInput("Invalid content filename".into()));
        }
    }
    let db = crate::db::shared_db().await?;
    let (row, records) = tokio::try_join!(
        async {
            sqlx::query_as::<_, ProfileRow>("SELECT * FROM profiles WHERE id = ?")
                .bind(&profile_id)
                .fetch_optional(db.pool())
                .await
                .map_err(AppError::from)?
                .ok_or_else(|| AppError::NotFound("Instance not found".into()))
        },
        async {
            if sub_path == "mods" {
                crate::db::schema::mods::list_by_profile(&db, &profile_id).await
            } else {
                Ok(Vec::new())
            }
        }
    )?;
    let base = crate::core::instance_paths::resolve_within(std::path::Path::new(&row.game_dir), &sub_path)?;
    let mut targets = Vec::with_capacity(names.len());
    for name in names {
        let path = crate::core::instance_paths::resolve_within(&base, &name)?;
        targets.push((name, path));
    }
    let inputs = tokio::task::spawn_blocking(move || {
        let mut items = Vec::with_capacity(targets.len());
        for (name, path) in targets {
            let Ok(metadata) = std::fs::metadata(&path) else {
                continue;
            };
            let key = super::mods::content_icon_key(&path, &metadata);
            items.push(ContentFileInput {
                name,
                path,
                is_dir: metadata.is_dir(),
                len: metadata.len(),
                key,
            });
        }
        items
    })
    .await
    .map_err(|error| AppError::Internal(error.to_string()))?;

    let mut candidate_keys = Vec::with_capacity(inputs.len() * 4);
    let mut seen_keys = std::collections::HashSet::with_capacity(inputs.len() * 4);
    let mut matched_records = Vec::with_capacity(inputs.len());
    for item in &inputs {
        let trimmed = item.name.trim_end_matches(".disabled");
        let record = records.iter().find(|record| record.file_name.trim_end_matches(".disabled") == trimmed);
        matched_records.push(record);
        if seen_keys.insert(item.key.clone()) {
            candidate_keys.push(item.key.clone());
        }
        for old_key in [item.key.replacen("content:v4:", "content:v3:", 1), item.key.replacen("content:v4:", "content:v2:", 1)] {
            if seen_keys.insert(old_key.clone()) {
                candidate_keys.push(old_key);
            }
        }
        if let Some(record) = record {
            if seen_keys.insert(record.project_id.clone()) {
                candidate_keys.push(record.project_id.clone());
            }
        }
        if sub_path != "mods" && !item.is_dir {
            let legacy_key = item.key.replacen("content:v4:", "content:", 1);
            if seen_keys.insert(legacy_key.clone()) {
                candidate_keys.push(legacy_key);
            }
        }
    }
    let cached_map = fetch_cached_icons_batch(db.pool(), &candidate_keys).await?;

    let mut known = HashMap::<(String, String), Vec<usize>>::new();
    let mut results = Vec::with_capacity(inputs.len());
    let mut cache_updates = CacheUpdates::new();
    let mut hashes = HashMap::<String, Vec<usize>>::new();
    let mut fingerprints = HashMap::<usize, u32>::new();
    let mut uncached_items = Vec::new();

    for (item, record) in inputs.into_iter().zip(matched_records.into_iter()) {
        let mut cached = cached_map.get(&item.key).cloned();
        if cached.is_none() {
            for old_key in [item.key.replacen("content:v4:", "content:v3:", 1), item.key.replacen("content:v4:", "content:v2:", 1)] {
                cached = cached_map
                    .get(&old_key)
                    .filter(|value| value.starts_with("https://") || value.starts_with("data:image/"))
                    .cloned();
                if cached.is_some() { break; }
            }
        }
        if cached.is_none() {
            if let Some(record) = record {
                cached = cached_map
                    .get(&record.project_id)
                    .filter(|value| value.starts_with("https://"))
                    .cloned();
            }
        }
        if cached.is_none() && sub_path != "mods" && !item.is_dir {
            let legacy_key = item.key.replacen("content:v4:", "content:", 1);
            if let Some(url) = cached_map
                .get(&legacy_key)
                .filter(|value| value.starts_with("https://"))
                .cloned()
            {
                cache_updates.push((item.key.clone(), url.clone(), true));
                cached = Some(url);
            }
        }
        if let Some(value) = cached.filter(|value| cache_is_resolved(value) && !(sub_path == "shaderpacks" && item.is_dir && value.starts_with("missing:"))) {
            cache_updates.push((item.key.clone(), value.clone(), false));
            results.push(ContentIcon { name: item.name, icon: (!value.starts_with("missing:")).then_some(value), icon_key: item.key, resolved: true });
            continue;
        }
        if let Some(record) = record.filter(|record| matches!(record.source.as_str(), "curseforge" | "modrinth" | "modrinth_fallback")) {
            if lookup {
                known.entry((record.source.clone(), record.project_id.clone())).or_default().push(results.len());
            }
        }
        let result_index = results.len();
        results.push(ContentIcon { name: item.name.clone(), icon: None, icon_key: item.key.clone(), resolved: false });
        uncached_items.push((result_index, item));
    }

    if !uncached_items.is_empty() {
        use futures_util::{StreamExt, stream};
        let mut chunks: Vec<Vec<(usize, ContentFileInput)>> = Vec::new();
        for (idx, item) in uncached_items {
            if chunks.last().is_none_or(|chunk| chunk.len() >= 8) {
                chunks.push(Vec::with_capacity(8));
            }
            chunks.last_mut().unwrap().push((idx, item));
        }
        let sub_path_ref = &sub_path;
        let chunk_outcomes = stream::iter(chunks)
            .map(|chunk| {
                let sub_path_owned = sub_path_ref.clone();
                async move {
                    let _permit = WORK.acquire().await.map_err(|error| AppError::Internal(error.to_string()))?;
                    tokio::task::spawn_blocking(move || -> AppResult<Vec<WorkOutcome>> {
                        let mut outcomes = Vec::with_capacity(chunk.len());
                        for (index, item) in chunk {
                            let icon = super::mods::extract_mod_icon_from_jar(&item.path);
                            let shader_directory = sub_path_owned == "shaderpacks" && item.is_dir;
                            let resolved = icon.is_some() || (item.is_dir && !shader_directory);
                            if resolved {
                                outcomes.push(WorkOutcome {
                                    index,
                                    key: item.key,
                                    icon,
                                    resolved: true,
                                    cache_resolved: true,
                                    known_project: None,
                                    hash: None,
                                    fingerprint: None,
                                });
                            } else if lookup && item.len <= 256 * 1024 * 1024 {
                                let hash_target = if shader_directory {
                                    if let Some(project) = declared_shader_project(&item.path) {
                                        outcomes.push(WorkOutcome {
                                            index,
                                            key: item.key,
                                            icon,
                                            resolved: false,
                                            cache_resolved: false,
                                            known_project: Some(("modrinth".into(), project)),
                                            hash: None,
                                            fingerprint: None,
                                        });
                                        continue;
                                    }
                                    match matching_shader_archive(&item.path) {
                                        Some(archive) => archive,
                                        None => {
                                            outcomes.push(WorkOutcome {
                                                index,
                                                key: item.key,
                                                icon,
                                                resolved: true,
                                                cache_resolved: false,
                                                known_project: None,
                                                hash: None,
                                                fingerprint: None,
                                            });
                                            continue;
                                        }
                                    }
                                } else {
                                    item.path
                                };
                                let hash = sha1_file(&hash_target)?;
                                let fingerprint = if sub_path_owned == "mods" && !item.is_dir {
                                    crate::core::mods::curseforge::curseforge_fingerprint_file(&hash_target).ok()
                                } else { None };
                                outcomes.push(WorkOutcome {
                                    index,
                                    key: item.key,
                                    icon,
                                    resolved: false,
                                    cache_resolved: false,
                                    known_project: None,
                                    hash: Some(hash),
                                    fingerprint,
                                });
                            } else {
                                outcomes.push(WorkOutcome {
                                    index,
                                    key: item.key,
                                    icon,
                                    resolved,
                                    cache_resolved: false,
                                    known_project: None,
                                    hash: None,
                                    fingerprint: None,
                                });
                            }
                        }
                        Ok(outcomes)
                    })
                    .await
                    .map_err(|error| AppError::Internal(error.to_string()))?
                }
            })
            .buffer_unordered(3)
            .collect::<Vec<_>>()
            .await;

        let timestamp = now();
        for batch in chunk_outcomes {
            for outcome in batch? {
                if outcome.cache_resolved {
                    let value = outcome.icon.clone().unwrap_or_else(|| format!("missing:{timestamp}"));
                    cache_updates.push((outcome.key, value, true));
                }
                if let Some((source, project)) = outcome.known_project {
                    known.entry((source, project)).or_default().push(outcome.index);
                }
                if let Some(hash) = outcome.hash {
                    hashes.entry(hash).or_default().push(outcome.index);
                }
                if let Some(fingerprint) = outcome.fingerprint {
                    fingerprints.insert(outcome.index, fingerprint);
                }
                if outcome.icon.is_some() || results[outcome.index].icon.is_none() {
                    results[outcome.index].icon = outcome.icon;
                }
                results[outcome.index].resolved = outcome.resolved;
            }
        }
    }

    save_icon_updates(db.pool(), &mut cache_updates).await?;
    for indices in known.values_mut() {
        indices.retain(|index| results[*index].icon.is_none());
    }
    known.retain(|_, indices| !indices.is_empty());
    if !known.is_empty() {
        let cf_ids: Vec<_> = known.keys().filter(|(source, _)| source == "curseforge").filter_map(|(_, id)| id.parse::<u64>().ok()).collect();
        let mr_ids: Vec<_> = known.keys().filter(|(source, _)| source != "curseforge").map(|(_, id)| id.clone()).collect();
        let (cf, mr) = tokio::join!(async {
            if cf_ids.is_empty() { return HashMap::new(); }
            tokio::time::timeout(Duration::from_secs(10), crate::core::mods::curseforge::get_mod_logos_batch(&state.http, &cf_ids)).await.unwrap_or_default()
        }, async {
            if mr_ids.is_empty() { return Vec::new(); }
            match state.http.get("https://api.modrinth.com/v2/projects").query(&[("ids", serde_json::to_string(&mr_ids).unwrap_or_default())]).timeout(Duration::from_secs(10)).send().await {
                Ok(response) if response.status().is_success() => response.json::<Vec<serde_json::Value>>().await.unwrap_or_default(),
                _ => Vec::new()
            }
        });
        for ((source, project), indices) in known {
            let url = if source == "curseforge" {
                project.parse::<u64>().ok().and_then(|id| cf.get(&id)).cloned()
            } else {
                mr.iter().find(|entry| entry["id"].as_str() == Some(&project) || entry["slug"].as_str() == Some(&project)).and_then(|entry| entry["icon_url"].as_str()).map(str::to_owned)
            };
            if let Some(url) = url.filter(|url| url.starts_with("https://")) {
                for index in indices {
                    let entry = &mut results[index];
                    if entry.icon.is_none() {
                        entry.icon = Some(url.clone()); entry.resolved = true;
                        cache_updates.push((entry.icon_key.clone(), url.clone(), true));
                    }
                }
            } else if source == "curseforge" {
                for index in indices {
                    if results[index].icon.is_some() { continue; }
                    if let Some(record) = records.iter().find(|record| record.project_id == project && record.file_name.trim_end_matches(".disabled") == results[index].name.trim_end_matches(".disabled") && record.sha1.len() == 40 && record.sha1.bytes().all(|byte| byte.is_ascii_hexdigit())) {
                        hashes.entry(record.sha1.to_ascii_lowercase()).or_default().push(index);
                    }
                }
            }
        }
    }
    if lookup && sub_path == "mods" && !hashes.is_empty() {
        let exact: Vec<_> = records.iter().filter(|row| row.source == "curseforge" && hashes.contains_key(&row.sha1)).filter_map(|row| row.project_id.parse::<u64>().ok().map(|id| (id, row.sha1.clone()))).collect();
        let ids: Vec<_> = exact.iter().map(|(id, _)| *id).collect();
        if !ids.is_empty() {
            if let Ok(logos) = tokio::time::timeout(Duration::from_secs(10), crate::core::mods::curseforge::get_mod_logos_batch(&state.http, &ids)).await {
                for (id, hash) in exact {
                    if let Some(url) = logos.get(&id).filter(|url| url.starts_with("https://")) {
                        if let Some(indices) = hashes.remove(&hash) {
                            for index in indices {
                                let entry = &mut results[index];
                                if entry.icon.is_none() {
                                    entry.icon = Some(url.clone()); entry.resolved = true;
                                    cache_updates.push((entry.icon_key.clone(), url.clone(), true));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let mut modrinth_answered = false;
    if !hashes.is_empty() {
        let response = state.http.post("https://api.modrinth.com/v2/version_files").timeout(Duration::from_secs(10)).json(&serde_json::json!({"hashes": hashes.keys().collect::<Vec<_>>(), "algorithm": "sha1"})).send().await;
        if let Ok(response) = response {
            if response.status().is_success() {
                if let Ok(versions) = response.json::<HashMap<String, serde_json::Value>>().await {
                    let ids: Vec<_> = versions.values().filter_map(|version| version["project_id"].as_str()).collect();
                    let projects = if ids.is_empty() { Some(Vec::new()) } else {
                        match state.http.get("https://api.modrinth.com/v2/projects").query(&[("ids", serde_json::to_string(&ids).unwrap_or_default())]).timeout(Duration::from_secs(10)).send().await {
                            Ok(response) if response.status().is_success() => response.json::<Vec<serde_json::Value>>().await.ok(),
                            _ => None
                        }
                    };
                    if let Some(projects) = projects {
                        modrinth_answered = true;
                        for (hash, indices) in &hashes {
                            let project = versions.get(hash).and_then(|version| version["project_id"].as_str());
                            let icon = projects.iter().find(|entry| entry["id"].as_str() == project).and_then(|entry| entry["icon_url"].as_str()).filter(|url| url.starts_with("https://")).map(String::from);
                            if let Some(icon) = icon {
                                for index in indices {
                                    let entry = &mut results[*index];
                                    if entry.icon.is_none() {
                                        entry.icon = Some(icon.clone());
                                        entry.resolved = true;
                                        cache_updates.push((entry.icon_key.clone(), icon.clone(), true));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let mut curseforge_answered = false;
    if lookup && sub_path == "mods" {
        let pending: Vec<(usize, u32)> = fingerprints.iter()
            .filter(|(index, _)| results[**index].icon.is_none() && !results[**index].resolved)
            .map(|(index, fingerprint)| (*index, *fingerprint))
            .collect();
        if !pending.is_empty() {
            let values: Vec<u32> = pending.iter().map(|(_, fingerprint)| *fingerprint).collect();
            if let Ok(Some(matches)) = tokio::time::timeout(Duration::from_secs(10), crate::core::mods::curseforge::get_mod_ids_by_fingerprints(&state.http, &values)).await {
                curseforge_answered = true;
                let ids: Vec<u64> = matches.values().copied().collect();
                if !ids.is_empty() {
                    if let Ok(logos) = tokio::time::timeout(Duration::from_secs(10), crate::core::mods::curseforge::get_mod_logos_batch(&state.http, &ids)).await {
                        for (index, fingerprint) in &pending {
                            if let Some(url) = matches.get(fingerprint).and_then(|id| logos.get(id)).filter(|url| url.starts_with("https://")) {
                                let entry = &mut results[*index];
                                entry.icon = Some(url.clone());
                                entry.resolved = true;
                                cache_updates.push((entry.icon_key.clone(), url.clone(), true));
                            }
                        }
                    } else {
                        curseforge_answered = false;
                    }
                }
            }
        } else {
            curseforge_answered = true;
        }
    }
    if modrinth_answered && (sub_path != "mods" || curseforge_answered) {
        for indices in hashes.values() {
            for index in indices {
                let entry = &mut results[*index];
                if entry.icon.is_none() && !entry.resolved {
                    entry.resolved = true;
                    cache_updates.push((entry.icon_key.clone(), format!("missing:{}", now()), true));
                }
            }
        }
    }
    save_icon_updates(db.pool(), &mut cache_updates).await?;
    if cache_images {
        use futures_util::{StreamExt, stream};
        let sources = results
            .iter()
            .enumerate()
            .filter_map(|(index, entry)| {
                entry
                    .icon
                    .as_ref()
                    .filter(|source| source.starts_with("https://"))
                    .map(|source| (index, source.clone(), thumbnail_key(source)))
            })
            .collect::<Vec<_>>();
        let thumb_keys: Vec<String> = sources.iter().map(|(_, _, key)| key.clone()).collect();
        let cached_thumbs = fetch_cached_icons_batch(db.pool(), &thumb_keys).await.unwrap_or_default();
        let mut to_download = Vec::new();
        for (index, source, thumb_key) in sources {
            if let Some(image) = cached_thumbs.get(&thumb_key) {
                let entry = &mut results[index];
                cache_updates.push((entry.icon_key.clone(), image.clone(), true));
                entry.icon = Some(image.clone());
            } else {
                to_download.push((index, source, thumb_key));
            }
        }
        let downloaded = stream::iter(to_download)
            .map(|(index, source, thumb_key)| async move {
                (index, thumb_key, download_thumbnail(&source).await)
            })
            .buffer_unordered(2)
            .collect::<Vec<_>>()
            .await;
        for (index, thumb_key, image) in downloaded {
            if let Some(image) = image {
                let entry = &mut results[index];
                cache_updates.push((thumb_key, image.clone(), true));
                cache_updates.push((entry.icon_key.clone(), image.clone(), true));
                entry.icon = Some(image);
            }
        }
    }
    let _ = save_icon_updates(db.pool(), &mut cache_updates).await;
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn batched_icons_preserve_existing_values_and_commit_resolved_updates() {
        let pool=sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::query("CREATE TABLE mod_icons(key TEXT PRIMARY KEY,icon_url TEXT NOT NULL)").execute(&pool).await.unwrap();
        let mut initial=vec![("kept".into(),"newer".into(),true),("changed".into(),"old".into(),true)];
        save_icon_updates(&pool,&mut initial).await.unwrap();
        let mut updates=vec![("kept".into(),"stale".into(),false),("changed".into(),"resolved".into(),true),("added".into(),"icon".into(),true)];
        save_icon_updates(&pool,&mut updates).await.unwrap();
        assert!(updates.is_empty());
        let rows=sqlx::query_as::<_,(String,String)>("SELECT key,icon_url FROM mod_icons ORDER BY key").fetch_all(&pool).await.unwrap();
        assert_eq!(rows,vec![("added".into(),"icon".into()),("changed".into(),"resolved".into()),("kept".into(),"newer".into())]);
        pool.close().await;
    }

    #[tokio::test]
    #[ignore = "Measures synchronous file-backed icon cache writes on the current machine"]
    async fn benchmark_batched_icon_cache() {
        let directory=tempfile::tempdir().unwrap();
        let options=sqlx::sqlite::SqliteConnectOptions::new().filename(directory.path().join("cache.db")).create_if_missing(true).journal_mode(sqlx::sqlite::SqliteJournalMode::Delete).synchronous(sqlx::sqlite::SqliteSynchronous::Full);
        let pool=sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect_with(options).await.unwrap();
        sqlx::query("CREATE TABLE mod_icons(key TEXT PRIMARY KEY,icon_url TEXT NOT NULL)").execute(&pool).await.unwrap();
        let mut measurements=Vec::new();
        for repetition in 0..5 {
            let started=std::time::Instant::now();
            for index in 0..32 {sqlx::query("INSERT OR REPLACE INTO mod_icons(key,icon_url) VALUES (?,?)").bind(format!("serial-{index}")).bind(format!("{repetition}-{}","x".repeat(4096))).execute(&pool).await.unwrap();}
            let serial=started.elapsed().as_secs_f64()*1000.;
            let mut updates=(0..32).map(|index|(format!("batch-{index}"),format!("{repetition}-{}","x".repeat(4096)),true)).collect();
            let started=std::time::Instant::now();save_icon_updates(&pool,&mut updates).await.unwrap();
            measurements.push(serde_json::json!({"serialMs":serial,"batchedMs":started.elapsed().as_secs_f64()*1000.}));
        }
        eprintln!("ICON_CACHE_BENCHMARK {}",serde_json::json!({"rows":32,"samples":measurements}));
        assert_eq!(sqlx::query_scalar::<_,i64>("SELECT COUNT(*) FROM mod_icons").fetch_one(&pool).await.unwrap(),64);
        pool.close().await;
    }
    #[test]
    fn extracted_shader_metadata_identifies_patched_variants_without_guessing_the_folder_name() {
        let root = tempfile::tempdir().unwrap();
        let information = root.path().join("InformationEuphoriaPatches.md");
        std::fs::write(&information,"[Documentation](https://www.euphoriapatches.com/properties/)").unwrap();
        assert_eq!(declared_shader_project(root.path()).as_deref(),Some("euphoria-patches"));
        std::fs::write(&information,"https://www.euphoriapatches.com.evil.test/").unwrap();
        assert!(declared_shader_project(root.path()).is_none());
        std::fs::write(root.path().join("README.md"),"[Download](https://modrinth.com/shader/author-pack)").unwrap();
        assert_eq!(declared_shader_project(root.path()).as_deref(),Some("author-pack"));
        std::fs::write(root.path().join("README.md"),"https://modrinth.com/shader/author-pack https://modrinth.com/shader/other-pack").unwrap();
        assert!(declared_shader_project(root.path()).is_none());
    }
    #[test]
    #[ignore]
    fn real_installed_shader_directories_use_declared_project_metadata() {
        let root = std::path::PathBuf::from(std::env::var("LUXMC_READONLY_SHADER_ROOT").expect("Select a shaderpacks directory for read-only validation"));
        let mut count = 0;
        for entry in std::fs::read_dir(root).unwrap().filter_map(Result::ok) {
            if !entry.file_type().unwrap().is_dir() { continue; }
            let project = declared_shader_project(&entry.path()).expect("Installed shader has no declared project");
            println!("{}: {project}",entry.file_name().to_string_lossy()); count += 1;
        }
        assert!(count > 0);
    }
    #[test]
    fn extracted_shader_variants_match_actual_code_instead_of_names() {
        use std::io::Write;
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("My performance preset");
        std::fs::create_dir_all(folder.join("shaders")).unwrap();
        let source = root.path().join("Author shader.zip");
        let mut archive = zip::ZipWriter::new(std::fs::File::create(&source).unwrap());
        for name in ["a.glsl", "b.fsh", "c.vsh"] {
            let content = format!("shader program {name}");
            archive.start_file(format!("shaders/{name}"),zip::write::SimpleFileOptions::default()).unwrap();
            archive.write_all(content.as_bytes()).unwrap();
            std::fs::write(folder.join("shaders").join(name),content).unwrap();
        }
        archive.finish().unwrap();
        assert_eq!(matching_shader_archive(&folder),Some(source));
        std::fs::write(folder.join("shaders/a.glsl"),"another shader").unwrap();
        assert!(matching_shader_archive(&folder).is_none());
    }
    #[test]
    fn thumbnail_sources_and_decoding_are_bounded() {
        assert!(image_url("https://media.forgecdn.net/avatars/test.jpeg").is_some());
        assert!(image_url("https://cdn.modrinth.com/data/test/icon.png").is_some());
        for source in ["http://media.forgecdn.net/a", "https://media.forgecdn.net.evil.test/a", "https://127.0.0.1/a", "https://user@media.forgecdn.net/a", "https://media.forgecdn.net:8443/a"] {
            assert!(image_url(source).is_none());
        }
        assert!(thumbnail(b"not an image").is_none());
        let mut png = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(256, 128).write_to(&mut png, image::ImageFormat::Png).unwrap();
        let encoded = thumbnail(png.get_ref()).unwrap();
        use base64::Engine;
        let bytes = base64::engine::general_purpose::STANDARD.decode(encoded.split_once(',').unwrap().1).unwrap();
        let image = image::load_from_memory(&bytes).unwrap();
        assert_eq!((image.width(), image.height()), (96, 48));
    }
    #[test]
    fn content_paths_and_negative_cache_are_bounded() {
        assert!(allowed("mods")); assert!(allowed("saves/My world/datapacks"));
        assert!(!allowed("saves/../datapacks")); assert!(!allowed("config"));
        assert!(cache_is_resolved(&format!("missing:{}", now())));
        assert!(!cache_is_resolved("missing:0")); assert!(!cache_is_resolved(""));
    }

    #[tokio::test]
    async fn fetch_cached_icons_batch_chunks_and_resolves_keys() {
        let pool = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::query("CREATE TABLE mod_icons(key TEXT PRIMARY KEY, icon_url TEXT NOT NULL)").execute(&pool).await.unwrap();
        assert!(fetch_cached_icons_batch(&pool, &[]).await.unwrap().is_empty());
        let mut updates: CacheUpdates = (0..250)
            .map(|i| (format!("key:{i}"), format!("https://cdn.modrinth.com/{i}.png"), true))
            .collect();
        save_icon_updates(&pool, &mut updates).await.unwrap();
        let mut query_keys: Vec<String> = (0..250).map(|i| format!("key:{i}")).collect();
        query_keys.push("missing-key".into());
        let resolved = fetch_cached_icons_batch(&pool, &query_keys).await.unwrap();
        assert_eq!(resolved.len(), 250);
        assert_eq!(resolved.get("key:0").map(String::as_str), Some("https://cdn.modrinth.com/0.png"));
        assert_eq!(resolved.get("key:249").map(String::as_str), Some("https://cdn.modrinth.com/249.png"));
        assert!(!resolved.contains_key("missing-key"));
        pool.close().await;
    }
}
