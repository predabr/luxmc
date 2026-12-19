use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::AppResult;

const MODRINTH_API_V3: &str = "https://api.modrinth.com/v3";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicServer {
    pub project_id: String,
    pub slug: String,
    pub name: String,
    pub summary: String,
    pub author: Option<String>,
    pub icon_url: Option<String>,
    pub categories: Vec<String>,
    pub display_categories: Vec<String>,
    pub downloads: u64,
    pub follows: u64,
    pub game_versions: Vec<String>,
    pub address: String,
    pub region: Option<String>,
    pub country: Option<String>,
    pub languages: Vec<String>,
    pub content_kind: String,
    pub modpack_project_id: Option<String>,
    pub modpack_version_id: Option<String>,
    pub modpack_name: Option<String>,
    pub recommended_game_version: Option<String>,
    pub players_online: Option<u64>,
    pub players_max: Option<u64>,
    pub latency_ms: Option<u64>,
    pub verified_plays_2w: Option<u64>,
    pub ping_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicServerPage {
    pub items: Vec<PublicServer>,
    pub total_hits: u64,
}

fn text(value: Option<&Value>) -> Option<String> {
    value.and_then(Value::as_str).map(str::to_string).filter(|entry| !entry.is_empty())
}

fn texts(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|entries| entries.iter().filter_map(|entry| entry.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

fn dedup(values: Vec<String>) -> Vec<String> {
    let mut seen = Vec::new();
    for value in values {
        if !seen.contains(&value) {
            seen.push(value);
        }
    }
    seen
}

pub fn map_search_response(response: &Value) -> PublicServerPage {
    let items = response
        .get("hits")
        .and_then(Value::as_array)
        .map(|hits| hits.iter().filter_map(map_hit).collect())
        .unwrap_or_default();
    PublicServerPage {
        items,
        total_hits: response.get("total_hits").and_then(Value::as_u64).unwrap_or(0),
    }
}

fn map_hit(hit: &Value) -> Option<PublicServer> {
    let java = hit.get("minecraft_java_server")?;
    let address = text(java.get("address"))?;
    let content = java.get("content");
    let content_kind = text(content.and_then(|entry| entry.get("kind"))).unwrap_or_else(|| "vanilla".into());
    let supported = texts(content.and_then(|entry| entry.get("supported_game_versions")));
    let game_versions = if supported.is_empty() { texts(hit.get("game_versions")) } else { supported };
    let server = hit.get("minecraft_server");
    let ping = java.get("ping");
    let ping_data = ping.and_then(|entry| entry.get("data")).filter(|entry| !entry.is_null());
    let latency_ms = ping_data.and_then(|data| data.get("latency")).and_then(|latency| {
        let secs = latency.get("secs").and_then(Value::as_u64)?;
        let nanos = latency.get("nanos").and_then(Value::as_u64).unwrap_or(0);
        Some(secs.saturating_mul(1000).saturating_add(nanos / 1_000_000))
    });
    Some(PublicServer {
        project_id: text(hit.get("project_id")).unwrap_or_default(),
        slug: text(hit.get("slug")).unwrap_or_default(),
        name: text(hit.get("name")).unwrap_or_default(),
        summary: text(hit.get("summary")).unwrap_or_default(),
        author: text(hit.get("author")),
        icon_url: text(hit.get("icon_url")),
        categories: dedup(texts(hit.get("categories"))),
        display_categories: dedup(texts(hit.get("display_categories"))),
        downloads: hit.get("downloads").and_then(Value::as_u64).unwrap_or(0),
        follows: hit.get("follows").and_then(Value::as_u64).unwrap_or(0),
        game_versions,
        address,
        region: text(server.and_then(|entry| entry.get("region"))),
        country: text(server.and_then(|entry| entry.get("country"))),
        languages: texts(server.and_then(|entry| entry.get("languages"))),
        modpack_project_id: text(content.and_then(|entry| entry.get("project_id"))),
        modpack_version_id: text(content.and_then(|entry| entry.get("version_id"))),
        modpack_name: text(content.and_then(|entry| entry.get("project_name"))),
        recommended_game_version: text(content.and_then(|entry| entry.get("recommended_game_version"))),
        content_kind,
        players_online: ping_data.and_then(|data| data.get("players_online")).and_then(Value::as_u64),
        players_max: ping_data.and_then(|data| data.get("players_max")).and_then(Value::as_u64),
        latency_ms,
        verified_plays_2w: java.get("verified_plays_2w").and_then(Value::as_u64),
        ping_at: text(ping.and_then(|entry| entry.get("when"))),
    })
}

fn valid_facet_value(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '.' | '_'))
}

pub fn build_facets(_game_version: Option<&str>, server_type: Option<&str>, categories: &[String]) -> String {
    let mut groups = vec![r#"["project_types:minecraft_java_server"]"#.to_string()];
    match server_type {
        Some("vanilla") => groups.push(r#"["loaders!=mrpack"]"#.to_string()),
        Some("modded") => groups.push(r#"["loaders:mrpack"]"#.to_string()),
        _ => {}
    }
    for category in categories {
        let category = category.trim().to_lowercase();
        if valid_facet_value(&category) {
            groups.push(format!(r#"["categories:{}"]"#, category));
        }
    }
    format!("[{}]", groups.join(","))
}

pub async fn search_public_servers(
    http: &reqwest::Client,
    query: &str,
    game_version: Option<&str>,
    server_type: Option<&str>,
    categories: &[String],
    limit: u32,
    offset: u32,
    sort_by: Option<&str>,
) -> AppResult<PublicServerPage> {
    let index = match sort_by.unwrap_or("relevance") {
        "downloads" => "downloads",
        "follows" => "follows",
        "newest" => "newest",
        "updated" => "updated",
        _ => "relevance",
    };
    let facets = build_facets(game_version, server_type, categories);
    let fetch = |page_limit: u32, page_offset: u32| {
        let url = format!(
            "{}/search?query={}&limit={}&offset={}&index={}&facets={}",
            MODRINTH_API_V3,
            urlencoding::encode(query.trim()),
            page_limit.clamp(1, 100),
            page_offset,
            index,
            urlencoding::encode(&facets)
        );
        let http = http.clone();
        async move {
            let response: Value = http.get(&url).send().await?.error_for_status()?.json().await?;
            Ok::<PublicServerPage, crate::error::AppError>(map_search_response(&response))
        }
    };
    let version = game_version.map(str::trim).filter(|value| valid_facet_value(value));
    let Some(version) = version else {
        return fetch(limit, offset).await;
    };
    let wanted = offset.saturating_add(limit) as usize;
    let mut matched: Vec<PublicServer> = Vec::new();
    let mut scanned = 0u32;
    let mut exhausted = false;
    while matched.len() < wanted && scanned < 1000 {
        let page = fetch(100, scanned).await?;
        let received = page.items.len() as u32;
        scanned = scanned.saturating_add(received);
        matched.extend(page.items.into_iter().filter(|server| supports_version(server, version)));
        if received < 100 || scanned as u64 >= page.total_hits {
            exhausted = true;
            break;
        }
    }
    let total_hits = if exhausted {
        matched.len() as u64
    } else {
        (matched.len() as u64).saturating_add(limit as u64)
    };
    let items = matched.into_iter().skip(offset as usize).take(limit as usize).collect();
    Ok(PublicServerPage { items, total_hits })
}

pub fn supports_version(server: &PublicServer, version: &str) -> bool {
    server.game_versions.iter().any(|entry| entry == version)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn maps_vanilla_and_modpack_hits_with_real_fields() {
        let page = map_search_response(&json!({
            "total_hits": 2,
            "hits": [
                {
                    "project_id": "vanilla1", "slug": "donut", "name": "DonutSMP",
                    "summary": "Grind and fight.", "author": "donut",
                    "icon_url": "https://cdn.example/icon.webp",
                    "categories": ["competitive", "pvp", "smp"],
                    "display_categories": ["pvp", "pvp"],
                    "downloads": 10, "follows": 5,
                    "minecraft_server": {"region": "us_east", "country": null, "languages": ["en"]},
                    "minecraft_java_server": {
                        "address": "donutsmp.net",
                        "content": {"kind": "vanilla", "supported_game_versions": ["1.21.11", "1.21.1"], "recommended_game_version": "1.21.11"},
                        "ping": {"when": "2026-12-19T03:32:31Z", "data": {"latency": {"secs": 0, "nanos": 27_414_039}, "players_online": 20567, "players_max": 60000}},
                        "verified_plays_2w": 6640
                    }
                },
                {
                    "project_id": "pack1", "slug": "aero", "name": "Aero SMP",
                    "summary": "Create server.", "categories": ["neoforge", "smp"],
                    "game_versions": ["1.21.1"],
                    "minecraft_server": {"region": "europe", "languages": ["en"]},
                    "minecraft_java_server": {
                        "address": "play.aerosmp.com",
                        "content": {"kind": "modpack", "version_id": "v1", "project_id": "pack1", "project_name": "Aero SMP"},
                        "ping": {"when": "2026-12-19T03:43:44Z", "data": null},
                        "verified_plays_2w": 3832
                    }
                },
                {"project_id": "broken", "name": "No address", "minecraft_java_server": {"address": ""}}
            ]
        }));
        assert_eq!(page.total_hits, 2);
        assert_eq!(page.items.len(), 2);
        let vanilla = &page.items[0];
        assert_eq!(vanilla.content_kind, "vanilla");
        assert_eq!(vanilla.address, "donutsmp.net");
        assert_eq!(vanilla.game_versions, vec!["1.21.11", "1.21.1"]);
        assert_eq!(vanilla.recommended_game_version.as_deref(), Some("1.21.11"));
        assert_eq!(vanilla.players_online, Some(20567));
        assert_eq!(vanilla.latency_ms, Some(27));
        assert_eq!(vanilla.region.as_deref(), Some("us_east"));
        assert_eq!(vanilla.display_categories, vec!["pvp"]);
        let pack = &page.items[1];
        assert_eq!(pack.content_kind, "modpack");
        assert_eq!(pack.modpack_version_id.as_deref(), Some("v1"));
        assert_eq!(pack.game_versions, vec!["1.21.1"]);
        assert_eq!(pack.players_online, None);
        assert_eq!(pack.latency_ms, None);
    }

    #[test]
    fn builds_only_supported_facets() {
        let facets = build_facets(Some("1.21.1"), Some("vanilla"), &["PvP".into(), "bad\"]".into()]);
        assert_eq!(
            facets,
            r#"[["project_types:minecraft_java_server"],["loaders!=mrpack"],["categories:pvp"]]"#
        );
        assert!(build_facets(None, Some("modded"), &[]).contains("loaders:mrpack"));
    }
}
