use serde::{Deserialize, Serialize};

use crate::error::AppResult;

pub mod atlauncher;
pub mod curseforge;
pub mod ftb;
pub mod hangar;
pub mod pack_download;
pub mod public_servers;
pub mod resumable;
pub mod technic;

const MODRINTH_API: &str = "https://api.modrinth.com/v2";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModSearchResult {
    pub slug: String,
    pub title: String,
    pub description: String,
    pub downloads: u64,
    pub icon_url: Option<String>,
    pub banner_url: Option<String>,
    pub author: Option<String>,
    pub categories: Vec<String>,
    pub versions: Vec<String>,
    pub source: String,
    pub source_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub followers: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_side: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_side: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModVersion {
    pub id: String,
    pub name: String,
    pub version_number: String,
    pub files: Vec<ModFile>,
    #[serde(default)]
    pub loaders: Vec<String>,
    #[serde(default)]
    pub game_versions: Vec<String>,
    #[serde(default)]
    pub release_type: Option<String>,
    #[serde(default)]
    pub published_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModFile {
    pub url: String,
    pub filename: String,
    pub size: u64,
    pub sha1: String,
    #[serde(default)]
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModDependency {
    pub project_id: String,
    pub version_id: Option<String>,
    pub dependency_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModUpdate {
    pub project_id: String,
    pub project_name: String,
    pub source: String,
    pub current_version_id: String,
    pub latest_version_id: String,
    pub latest_version_number: String,
    pub download_url: String,
    pub content_type: String,
    pub world_name: Option<String>,
    #[serde(default)]
    pub file_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModGalleryImage {
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbnail_url: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModAuthor {
    pub name: String,
    pub avatar_url: Option<String>,
    pub role: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModProjectDetails {
    pub id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub body: String,
    pub body_type: String,
    pub icon_url: Option<String>,
    pub downloads: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub followers: Option<u64>,
    pub categories: Vec<String>,
    pub loaders: Vec<String>,
    pub game_versions: Vec<String>,
    pub latest_version: Option<String>,
    pub updated_at: Option<String>,
    pub created_at: Option<String>,
    pub source: String,
    pub source_url: Option<String>,
    pub issues_url: Option<String>,
    pub wiki_url: Option<String>,
    pub discord_url: Option<String>,
    pub donation_url: Option<String>,
    pub author: Option<ModAuthor>,
    pub gallery: Vec<ModGalleryImage>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModVersionDetail {
    pub id: String,
    pub project_id: String,
    pub game_versions: Vec<String>,
    pub loaders: Vec<String>,
    pub name: String,
    pub version_number: String,
    pub files: Vec<ModFile>,
    pub dependencies: Vec<ModDependency>,
}

pub struct ModrinthClient {
    http: reqwest::Client,
}

impl ModrinthClient {
    pub fn new(http: reqwest::Client) -> Self {
        Self { http }
    }

    pub async fn search_mods(
        &self,
        query: &str,
        mc_version: &str,
        content_type: &str,
        loader: Option<&str>,
        category: Option<&str>,
        limit: u32,
        offset: u32,
        sort_by: Option<&str>,
    ) -> AppResult<Vec<ModSearchResult>> {
        if matches!(content_type.to_lowercase().as_str(), "world" | "worlds") { return Ok(Vec::new()); }
        let project_type = match content_type.to_lowercase().as_str() {
            "modpack" => "modpack",
            "resource pack" | "resourcepack" => "resourcepack",
            "shader" => "shader",
            "data pack" | "datapack" => "datapack",
            _ => "mod",
        };

        let mut facet_groups: Vec<String> = Vec::new();
        if project_type == "datapack" {
            facet_groups.push(r#"["categories:datapack"]"#.to_string());
        } else {
            facet_groups.push(format!(r#"["project_type:{}"]"#, project_type));
        }

        if let Some(l) = loader {
            let l_clean = match l.trim().to_lowercase().as_str() { "legacyfabric" | "babric" => "fabric".to_owned(), value => value.to_owned() };
            if matches!(project_type, "mod" | "modpack") && !l_clean.is_empty() && l_clean != "all" && l_clean != "qualquer" && l_clean != "qualquer loader" {
                facet_groups.push(format!(r#"["categories:{}"]"#, l_clean));
            } else if project_type == "mod" {
                facet_groups.push(r#"["categories:fabric","categories:forge","categories:neoforge","categories:quilt"]"#.to_string());
            }
        } else if project_type == "mod" {
            facet_groups.push(r#"["categories:fabric","categories:forge","categories:neoforge","categories:quilt"]"#.to_string());
        }

        if let Some(c) = category {
            let c_clean = c.trim().to_lowercase();
            if !c_clean.is_empty() && c_clean != "all" && c_clean != "qualquer" && c_clean != "todas as categorias" {
                facet_groups.push(format!(r#"["categories:{}"]"#, c_clean));
            }
        }

        if !mc_version.is_empty() && mc_version != "Qualquer Versão" && mc_version != "all" {
            facet_groups.push(format!(r#"["versions:{}"]"#, mc_version));
        }

        let facets = format!("[{}]", facet_groups.join(","));
        let sort_index = match sort_by.unwrap_or("downloads") {
            "relevance" => "relevance",
            "updated" => "updated",
            "newest" => "newest",
            _ => "downloads",
        };

        let url = format!(
            "{}/search?query={}&limit={}&offset={}&index={}&facets={}",
            MODRINTH_API,
            urlencoding::encode(query.trim()),
            limit,
            offset,
            sort_index,
            urlencoding::encode(&facets)
        );

        let resp: serde_json::Value = self
            .http
            .get(&url)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        let hits = resp
            .get("hits")
            .and_then(|h| h.as_array())
            .cloned()
            .unwrap_or_default();
        let mut results = Vec::new();
        for hit in hits {
            let banner_url = hit
                .get("featured_gallery")
                .and_then(|s| s.as_str())
                .map(|s| s.to_string())
                .or_else(|| {
                    hit.get("gallery")
                        .and_then(|g| g.as_array())
                        .and_then(|arr| arr.first())
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string())
                });

            let author = hit
                .get("author")
                .and_then(|s| s.as_str())
                .map(|s| s.to_string());

            results.push(ModSearchResult {
                slug: hit
                    .get("slug")
                    .and_then(|s| s.as_str())
                    .unwrap_or("")
                    .to_string(),
                title: hit
                    .get("title")
                    .and_then(|s| s.as_str())
                    .unwrap_or("")
                    .to_string(),
                description: hit
                    .get("description")
                    .and_then(|s| s.as_str())
                    .unwrap_or("")
                    .to_string(),
                downloads: hit.get("downloads").and_then(|d| d.as_u64()).unwrap_or(0),
                icon_url: hit
                    .get("icon_url")
                    .and_then(|s| s.as_str())
                    .map(|s| s.to_string()),
                banner_url,
                author,
                categories: hit
                    .get("categories")
                    .and_then(|c| c.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_str().map(|s| s.to_string()))
                            .collect()
                    })
                    .unwrap_or_default(),
                versions: hit
                    .get("versions")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_str().map(|s| s.to_string()))
                            .collect()
                    })
                    .unwrap_or_default(),
                source: "modrinth".into(),
                source_id: hit
                    .get("project_id")
                    .and_then(|s| s.as_str())
                    .unwrap_or("")
                    .to_string(),
                followers: hit.get("follows").and_then(|f| f.as_u64()),
                updated_at: hit
                    .get("date_modified")
                    .and_then(|s| s.as_str())
                    .map(|s| s.to_string()),
                client_side: hit
                    .get("client_side")
                    .and_then(|s| s.as_str())
                    .map(|s| s.to_string()),
                server_side: hit
                    .get("server_side")
                    .and_then(|s| s.as_str())
                    .map(|s| s.to_string()),
            });
        }
        Ok(results)
    }

    pub async fn search_typed(
        &self,
        query: &str,
        mc_version: &str,
        content_type: &str,
        limit: u32,
    ) -> AppResult<Vec<ModSearchResult>> {
        self.search_mods(query, mc_version, content_type, None, None, limit, 0, None).await
    }

    pub async fn get_mod_versions(
        &self,
        project_id: &str,
        mc_version: &str,
    ) -> AppResult<Vec<ModVersion>> {
        self.get_mod_versions_filtered(project_id, mc_version, None).await
    }

    pub async fn get_mod_versions_filtered(
        &self,
        project_id: &str,
        mc_version: &str,
        loader: Option<&str>,
    ) -> AppResult<Vec<ModVersion>> {
        let clean_ver = mc_version.trim();
        let has_ver = !clean_ver.is_empty()
            && clean_ver != "Qualquer Versão"
            && !clean_ver.eq_ignore_ascii_case("all");

        let mut candidate_urls = Vec::new();
        let gv_json = format!("[\"{}\"]", clean_ver);
        let loader_clean = loader.map(|l| match l.trim().to_lowercase().as_str() { "legacyfabric" | "babric" => "fabric".to_owned(), value => value.to_owned() }).filter(|l| !l.is_empty());
        let loader_json = loader_clean.as_ref().map(|l| format!("[\"{}\"]", l));

        if has_ver {
            if let Some(ref lj) = loader_json {
                let encoded_gv = urlencoding::encode(&gv_json);
                let encoded_loader = urlencoding::encode(lj);
                candidate_urls.push(format!(
                    "{}/project/{}/version?game_versions={}&loaders={}",
                    MODRINTH_API, project_id, encoded_gv, encoded_loader
                ));
            }
        }
        if has_ver {
            let encoded_gv = urlencoding::encode(&gv_json);
            candidate_urls.push(format!(
                "{}/project/{}/version?game_versions={}",
                MODRINTH_API, project_id, encoded_gv
            ));
        }
        candidate_urls.push(format!("{}/project/{}/version", MODRINTH_API, project_id));

        let matches_filters = |entry: &serde_json::Value| -> bool {
            if has_ver {
                match entry.get("game_versions").and_then(|v| v.as_array()) {
                    Some(versions) if !versions
                        .iter()
                        .any(|v| v.as_str() == Some(clean_ver)) => return false,
                    None => {}
                    _ => {}
                }
            }
            if let Some(loader) = loader_clean.as_ref() {
                match entry.get("loaders").and_then(|v| v.as_array()) {
                    Some(loaders) if !loaders
                        .iter()
                        .any(|l| l.as_str() == Some(loader.as_str())) => return false,
                    None => {}
                    _ => {}
                }
            }
            true
        };

        let mut resp_json: Option<Vec<serde_json::Value>> = None;
        for url in candidate_urls {
            for attempt in 0..3 {
                if attempt > 0 {
                    tokio::time::sleep(std::time::Duration::from_millis(300 * attempt as u64)).await;
                }
                if let Ok(resp) = self.http.get(&url).query(&[("include_changelog", "false")]).timeout(std::time::Duration::from_secs(20)).send().await {
                    if resp.status().is_success() {
                        if let Ok(json) = resp.json::<Vec<serde_json::Value>>().await {
                            let filtered: Vec<serde_json::Value> =
                                json.into_iter().filter(|entry| matches_filters(entry)).collect();
                            if !filtered.is_empty() {
                                resp_json = Some(filtered);
                                break;
                            }
                        }
                    } else if resp.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
                        tokio::time::sleep(std::time::Duration::from_millis(1000 * (attempt + 1) as u64)).await;
                    }
                }
            }
            if resp_json.is_some() {
                break;
            }
        }

        let mut resp = resp_json.unwrap_or_default();
        resp.sort_by(|a, b| b["date_published"].as_str().cmp(&a["date_published"].as_str()));

        let mut versions = Vec::new();
        for v in resp {
            let files: Vec<ModFile> = v
                .get("files")
                .and_then(|f| f.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|f| {
                            Some(ModFile {
                                url: f.get("url").and_then(|u| u.as_str())?.to_string(),
                                filename: f.get("filename").and_then(|u| u.as_str())?.to_string(),
                                size: f.get("size").and_then(|s| s.as_u64()).unwrap_or(0),
                                sha1: f
                                    .get("hashes")
                                    .and_then(|h| h.get("sha1"))
                                    .and_then(|h| h.as_str())
                                    .unwrap_or("")
                                    .to_string(),
                                sha256: f
                                    .get("hashes")
                                    .and_then(|h| h.get("sha256"))
                                    .and_then(|h| h.as_str())
                                    .unwrap_or("")
                                    .to_string(),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();

            versions.push(ModVersion {
                game_versions: v.get("game_versions").and_then(|value| value.as_array()).map(|values| values.iter().filter_map(|value| value.as_str().map(str::to_owned)).collect()).unwrap_or_default(),
                release_type: v.get("version_type").and_then(|value| value.as_str()).map(str::to_owned),
                published_at: v.get("date_published").and_then(|value| value.as_str()).map(str::to_owned),
                loaders: v.get("loaders").and_then(|value| value.as_array()).map(|values| values.iter().filter_map(|value| value.as_str().map(str::to_owned)).collect()).unwrap_or_default(),
                id: v
                    .get("id")
                    .and_then(|i| i.as_str())
                    .unwrap_or("")
                    .to_string(),
                name: v
                    .get("name")
                    .and_then(|n| n.as_str())
                    .unwrap_or("")
                    .to_string(),
                version_number: v
                    .get("version_number")
                    .and_then(|n| n.as_str())
                    .unwrap_or("")
                    .to_string(),
                files,
            });
        }
        Ok(versions)
    }

    pub async fn get_latest_version(
        &self,
        project_id: &str,
        mc_version: &str,
        loaders: &[&str],
    ) -> AppResult<Option<(String, String, String)>> {
        let loader_list: String = loaders
            .iter()
            .map(|l| format!("\"{}\"", l))
            .collect::<Vec<_>>()
            .join(",");
        let url = format!(
            "{}/project/{}/version?game_versions=[\"{}\"]&loaders=[{}]",
            MODRINTH_API, project_id, mc_version, loader_list
        );
        let resp: Vec<serde_json::Value> = self
            .http
            .get(&url)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        let v = resp
            .first()
            .ok_or_else(|| crate::error::AppError::NotFound("no versions found".into()))?;

        let version_id = v
            .get("id")
            .and_then(|i| i.as_str())
            .unwrap_or("")
            .to_string();
        let version_number = v
            .get("version_number")
            .and_then(|n| n.as_str())
            .unwrap_or("")
            .to_string();
        let download_url = v
            .get("files")
            .and_then(|f| f.as_array())
            .and_then(|arr| arr.first())
            .and_then(|f| f.get("url"))
            .and_then(|u| u.as_str())
            .unwrap_or("")
            .to_string();

        Ok(Some((version_id, version_number, download_url)))
    }

    pub async fn get_version_detail(
        &self,
        project_id: &str,
        version_id: &str,
        mc_version: &str,
    ) -> AppResult<ModVersionDetail> {
        let mut v: serde_json::Value = self.http.get(format!("{MODRINTH_API}/version/{version_id}"))
            .timeout(std::time::Duration::from_secs(20)).send().await?.error_for_status()?.json().await?;
        if let Some(files) = v.get_mut("files").and_then(|value| value.as_array_mut()) { files.sort_by_key(|file| file.get("primary").and_then(|value| value.as_bool()) != Some(true)); }
        let id = v.get("id").and_then(|value| value.as_str()).unwrap_or("");
        let actual_project = v.get("project_id").and_then(|value| value.as_str()).unwrap_or("");
        let matches_project = if project_id.is_empty() || actual_project == project_id { true } else {
            let project: serde_json::Value = self.http.get(format!("{MODRINTH_API}/project/{project_id}"))
                .timeout(std::time::Duration::from_secs(20)).send().await?.error_for_status()?.json().await?;
            project.get("id").and_then(|value| value.as_str()) == Some(actual_project)
        };
        let strings = |key: &str| -> Vec<String> { v.get(key).and_then(|value| value.as_array()).map(|values| values.iter().filter_map(|value| value.as_str()).map(str::to_owned).collect()).unwrap_or_default() };
        let game_versions = strings("game_versions");
        if id != version_id || !matches_project || (!mc_version.is_empty() && !game_versions.iter().any(|value| value == mc_version)) {
            return Err(crate::error::AppError::InvalidInput("A versão selecionada não pertence ao projeto ou não é compatível com o Minecraft da instância.".into()));
        }
            let files: Vec<ModFile> = v
                .get("files")
                .and_then(|f| f.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|f| {
                            Some(ModFile {
                                url: f.get("url").and_then(|u| u.as_str())?.to_string(),
                                filename: f.get("filename").and_then(|u| u.as_str())?.to_string(),
                                size: f.get("size").and_then(|s| s.as_u64()).unwrap_or(0),
                                sha1: f
                                    .get("hashes")
                                    .and_then(|h| h.get("sha1"))
                                    .and_then(|h| h.as_str())
                                    .unwrap_or("")
                                    .to_string(),
                                sha256: f
                                    .get("hashes")
                                    .and_then(|h| h.get("sha256"))
                                    .and_then(|h| h.as_str())
                                    .unwrap_or("")
                                    .to_string(),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();

            let dependencies: Vec<ModDependency> = v
                .get("dependencies")
                .and_then(|d| d.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|d| {
                            Some(ModDependency {
                                project_id: d
                                    .get("project_id")
                                    .and_then(|p| p.as_str()).unwrap_or("")
                                    .to_string(),
                                version_id: d.get("version_id").and_then(|value| value.as_str()).map(str::to_owned),
                                dependency_type: d
                                    .get("dependency_type")
                                    .and_then(|t| t.as_str())?
                                    .to_string(),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();

            Ok(ModVersionDetail {
                id: id.to_string(),
                project_id: actual_project.to_owned(),
                game_versions,
                loaders: strings("loaders"),
                name: v
                    .get("name")
                    .and_then(|n| n.as_str())
                    .unwrap_or("")
                    .to_string(),
                version_number: v
                    .get("version_number")
                    .and_then(|n| n.as_str())
                    .unwrap_or("")
                    .to_string(),
                files,
                dependencies,
            })
    }

    pub async fn get_project_details(&self, id_or_slug: &str) -> AppResult<ModProjectDetails> {
        let url = format!("{}/project/{}", MODRINTH_API, urlencoding::encode(id_or_slug));
        let resp: serde_json::Value = self
            .http
            .get(&url)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        let id = resp.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let slug = resp.get("slug").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let title = resp.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let description = resp.get("description").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let body = resp.get("body").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let icon_url = resp.get("raw_icon_url").and_then(|value| value.as_str()).filter(|value| !value.is_empty())
            .or_else(|| resp.get("icon_url").and_then(|value| value.as_str())).map(str::to_owned);
        let downloads = resp.get("downloads").and_then(|v| v.as_u64()).unwrap_or(0);
        let updated_at = resp.get("updated").and_then(|v| v.as_str()).map(|s| s.to_string());
        let created_at = resp.get("published").and_then(|v| v.as_str()).map(|s| s.to_string());
        let source_url = resp.get("source_url").and_then(|v| v.as_str()).map(|s| s.to_string());
        let issues_url = resp.get("issues_url").and_then(|v| v.as_str()).map(|s| s.to_string());
        let wiki_url = resp.get("wiki_url").and_then(|v| v.as_str()).map(|s| s.to_string());
        let discord_url = resp.get("discord_url").and_then(|v| v.as_str()).map(|s| s.to_string());
        let donation_url = resp
            .get("donation_urls")
            .and_then(|arr| arr.as_array())
            .and_then(|a| a.first())
            .and_then(|d| d.get("url"))
            .and_then(|u| u.as_str())
            .map(|s| s.to_string());

        let categories: Vec<String> = resp
            .get("categories")
            .and_then(|c| c.as_array())
            .map(|arr| arr.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect())
            .unwrap_or_default();

        let loaders: Vec<String> = resp
            .get("loaders")
            .and_then(|c| c.as_array())
            .map(|arr| arr.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect())
            .unwrap_or_default();

        let game_versions: Vec<String> = resp
            .get("game_versions")
            .and_then(|c| c.as_array())
            .map(|arr| arr.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect())
            .unwrap_or_default();

        let gallery: Vec<ModGalleryImage> = resp
            .get("gallery")
            .and_then(|g| g.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|img| {
                        let thumbnail = img.get("url").and_then(|value| value.as_str()).filter(|value| !value.is_empty());
                        let url = img.get("raw_url").and_then(|value| value.as_str()).filter(|value| !value.is_empty())
                            .or(thumbnail)?.to_string();
                        let thumbnail_url = thumbnail.filter(|value| *value != url).map(str::to_string);
                        let title = img.get("title").and_then(|t| t.as_str()).map(|s| s.to_string());
                        let description = img
                            .get("description")
                            .and_then(|d| d.as_str())
                            .map(|s| s.to_string());
                        Some(ModGalleryImage {
                            url,
                            thumbnail_url,
                            title,
                            description,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        let mut author = None;
        let members_url = format!("{}/project/{}/members", MODRINTH_API, urlencoding::encode(&id));
        if let Ok(m_resp) = self.http.get(&members_url).send().await {
            if let Ok(m_arr) = m_resp.json::<Vec<serde_json::Value>>().await {
                if let Some(first_member) = m_arr.first() {
                    let role = first_member
                        .get("role")
                        .and_then(|r| r.as_str())
                        .map(|s| s.to_string());
                    if let Some(user_obj) = first_member.get("user") {
                        let name = user_obj
                            .get("username")
                            .and_then(|u| u.as_str())
                            .unwrap_or("Modder")
                            .to_string();
                        let avatar_url = user_obj
                            .get("avatar_url")
                            .and_then(|a| a.as_str())
                            .map(|s| s.to_string());
                        author = Some(ModAuthor {
                            name,
                            avatar_url,
                            role,
                        });
                    }
                }
            }
        }

        let latest_version = game_versions.last().cloned();

        Ok(ModProjectDetails {
            id,
            slug,
            title,
            description,
            body,
            body_type: "markdown".to_string(),
            icon_url,
            downloads,
            followers: resp.get("follows").and_then(|v| v.as_u64()),
            categories,
            loaders,
            game_versions,
            latest_version,
            updated_at,
            created_at,
            source: "modrinth".to_string(),
            source_url,
            issues_url,
            discord_url,
            wiki_url,
            donation_url,
            author,
            gallery,
        })
    }
}

pub fn calculate_xxh3_bytes(data: &[u8]) -> u64 {
    xxhash_rust::xxh3::xxh3_64(data)
}

pub fn calculate_xxh3_file_hash<P: AsRef<std::path::Path>>(path: P) -> Option<u64> {
    let file = std::fs::File::open(path).ok()?;
    let mmap = unsafe { memmap2::MmapOptions::new().map(&file).ok()? };
    Some(xxhash_rust::xxh3::xxh3_64(&mmap[..]))
}


#[cfg(test)]
mod catalog_type_tests {
    #[test]
    fn gallery_image_keeps_thumbnail_separate_from_full_url() {
        let image = super::ModGalleryImage {
            url: "https://cdn.modrinth.com/data/pack/images/scene.png".into(),
            thumbnail_url: Some("https://cdn.modrinth.com/data/pack/images/scene_350.webp".into()),
            title: None,
            description: None,
        };
        let json = serde_json::to_value(&image).unwrap();
        assert_eq!(json["url"], "https://cdn.modrinth.com/data/pack/images/scene.png");
        assert_eq!(json["thumbnailUrl"], "https://cdn.modrinth.com/data/pack/images/scene_350.webp");
    }

    #[tokio::test]
    async fn worlds_never_fall_back_to_modrinth_mods() {
        let client = super::ModrinthClient::new(reqwest::Client::new());
        for kind in ["world", "World", "worlds"] {
            assert!(client.search_mods("", "", kind, None, None, 36, 0, None).await.unwrap().is_empty());
        }
    }
}

pub mod validation;
