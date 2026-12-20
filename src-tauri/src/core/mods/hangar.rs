use std::collections::BTreeMap;

use serde::Deserialize;

use super::{ModAuthor, ModFile, ModProjectDetails, ModSearchResult, ModVersion};
use crate::error::{AppError, AppResult};

const HANGAR_API: &str = "https://hangar.papermc.io/api/v1";
const PLATFORMS: [&str; 3] = ["PAPER", "VELOCITY", "WATERFALL"];

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page<T> {
    result: Vec<T>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Project {
    #[serde(default)]
    id: i64,
    name: String,
    namespace: Namespace,
    stats: Stats,
    category: String,
    description: Option<String>,
    last_updated: Option<String>,
    created_at: Option<String>,
    settings: Option<Settings>,
    supported_platforms: BTreeMap<String, Vec<String>>,
    main_page_content: Option<String>,
    avatar_url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Namespace {
    owner: String,
    slug: String,
}

#[derive(Debug, Default, Deserialize)]
struct Stats {
    #[serde(default)]
    downloads: u64,
    #[serde(default)]
    stars: u64,
}

#[derive(Debug, Deserialize)]
struct Settings {
    #[serde(default)]
    links: Vec<LinkSection>,
    #[serde(default)]
    keywords: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct LinkSection {
    #[serde(default)]
    links: Vec<ProjectLink>,
}

#[derive(Debug, Deserialize)]
struct ProjectLink {
    name: String,
    url: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct HangarVersion {
    created_at: Option<String>,
    name: String,
    description: Option<String>,
    channel: Option<Channel>,
    downloads: BTreeMap<String, Download>,
    #[serde(default)]
    plugin_dependencies: BTreeMap<String, Vec<Dependency>>,
    #[serde(default)]
    platform_dependencies: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Clone, Deserialize)]
struct Channel {
    name: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Download {
    file_info: Option<FileInfo>,
    external_url: Option<String>,
    download_url: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FileInfo {
    name: String,
    size_bytes: u64,
    sha256_hash: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Dependency {
    name: String,
    project_id: Option<i64>,
    required: bool,
    external_url: Option<String>,
}

fn invalid(message: &str) -> AppError {
    AppError::InvalidInput(message.into())
}

pub fn valid_project_id(value: &str) -> bool {
    let mut parts = value.split('/');
    let owner = parts.next().unwrap_or_default();
    let slug = parts.next().unwrap_or_default();
    parts.next().is_none()
        && !owner.is_empty()
        && !slug.is_empty()
        && owner != "."
        && owner != ".."
        && slug != "."
        && slug != ".."
        && value.len() <= 160
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"/._-".contains(&byte))
}

fn project_path(project_id: &str) -> AppResult<String> {
    if !valid_project_id(project_id) {
        return Err(invalid("Projeto Hangar inválido."));
    }
    let (owner, slug) = project_id.split_once('/').unwrap();
    Ok(format!(
        "{}/{}",
        urlencoding::encode(owner),
        urlencoding::encode(slug)
    ))
}

async fn get_json<T: for<'de> Deserialize<'de>>(http: &reqwest::Client, url: &str) -> AppResult<T> {
    Ok(http
        .get(url)
        .header(reqwest::header::ACCEPT, "application/json")
        .timeout(std::time::Duration::from_secs(20))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?)
}

fn platform_id(platform: &str) -> String {
    platform.to_ascii_lowercase()
}

fn requested_platform(loader: Option<&str>) -> Option<&'static str> {
    match loader.map(|value| value.trim().to_ascii_lowercase()).as_deref() {
        Some("paper") => Some("PAPER"),
        Some("velocity") => Some("VELOCITY"),
        Some("waterfall") => Some("WATERFALL"),
        _ => None,
    }
}

fn project_categories(project: &Project) -> Vec<String> {
    let mut categories = vec![project.category.clone()];
    categories.extend(
        project
            .supported_platforms
            .keys()
            .map(|platform| platform_id(platform)),
    );
    if let Some(settings) = &project.settings {
        categories.extend(settings.keywords.iter().cloned());
    }
    categories.sort();
    categories.dedup();
    categories
}

fn project_versions(project: &Project, platform: Option<&str>) -> Vec<String> {
    let mut versions: Vec<String> = project
        .supported_platforms
        .iter()
        .filter(|(name, _)| platform.is_none_or(|wanted| name.as_str() == wanted))
        .flat_map(|(_, values)| values.iter().cloned())
        .collect();
    versions.sort();
    versions.dedup();
    versions
}

fn search_result(project: Project, platform: Option<&str>) -> ModSearchResult {
    let source_id = format!("{}/{}", project.namespace.owner, project.namespace.slug);
    let categories = project_categories(&project);
    let versions = project_versions(&project, platform);
    ModSearchResult {
        slug: project.namespace.slug.clone(),
        title: project.name,
        description: project.description.unwrap_or_default(),
        downloads: project.stats.downloads,
        icon_url: project.avatar_url,
        banner_url: None,
        author: Some(project.namespace.owner),
        categories,
        versions,
        source: "hangar".into(),
        source_id,
        followers: Some(project.stats.stars),
        updated_at: project.last_updated,
        client_side: Some("unsupported".into()),
        server_side: Some("required".into()),
    }
}

pub async fn search(
    http: &reqwest::Client,
    query: &str,
    mc_version: &str,
    loader: Option<&str>,
    category: Option<&str>,
    limit: u32,
    offset: u32,
    sort_by: Option<&str>,
) -> AppResult<Vec<ModSearchResult>> {
    let platform = requested_platform(loader);
    let sort = match sort_by.unwrap_or("downloads") {
        "updated" => "-updated",
        "newest" => "-newest",
        "relevance" if !query.trim().is_empty() => "",
        _ => "-downloads",
    };
    let mut url = format!(
        "{HANGAR_API}/projects?limit={}&offset={}",
        limit.clamp(1, 50),
        offset
    );
    if !query.trim().is_empty() {
        url.push_str(&format!("&q={}", urlencoding::encode(query.trim())));
    }
    if !sort.is_empty() {
        url.push_str(&format!("&sort={sort}"));
    }
    if let Some(platform) = platform {
        url.push_str(&format!("&platform={platform}"));
    }
    if let Some(category) = category.map(str::trim).filter(|value| {
        !value.is_empty()
            && value.len() <= 48
            && value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
    }) {
        url.push_str(&format!("&category={}", urlencoding::encode(category)));
    }
    let page: Page<Project> = get_json(http, &url).await?;
    let version = mc_version.trim();
    Ok(page
        .result
        .into_iter()
        .filter(|project| {
            version.is_empty()
                || version == "Qualquer Versão"
                || project_versions(project, platform)
                    .iter()
                    .any(|supported| supported == version)
        })
        .map(|project| search_result(project, platform))
        .collect())
}

fn link(project: &Project, names: &[&str]) -> Option<String> {
    project.settings.as_ref()?.links.iter().flat_map(|section| &section.links).find(|link| {
        names.iter().any(|name| link.name.eq_ignore_ascii_case(name))
            && url::Url::parse(&link.url).is_ok_and(|url| url.scheme() == "https")
    }).map(|link| link.url.clone())
}

pub async fn details(http: &reqwest::Client, project_id: &str) -> AppResult<ModProjectDetails> {
    let path = project_path(project_id)?;
    let project: Project = get_json(http, &format!("{HANGAR_API}/projects/{path}")).await?;
    let loaders = project
        .supported_platforms
        .keys()
        .map(|platform| platform_id(platform))
        .collect();
    Ok(ModProjectDetails {
        id: project_id.into(),
        slug: project.namespace.slug.clone(),
        title: project.name.clone(),
        description: project.description.clone().unwrap_or_default(),
        body: project
            .main_page_content
            .clone()
            .unwrap_or_else(|| project.description.clone().unwrap_or_default()),
        body_type: "markdown".into(),
        icon_url: project.avatar_url.clone(),
        downloads: project.stats.downloads,
        followers: Some(project.stats.stars),
        categories: project_categories(&project),
        loaders,
        game_versions: project_versions(&project, None),
        latest_version: None,
        updated_at: project.last_updated.clone(),
        created_at: project.created_at.clone(),
        source: "hangar".into(),
        source_url: Some(format!(
            "https://hangar.papermc.io/{}/{}",
            urlencoding::encode(&project.namespace.owner),
            urlencoding::encode(&project.namespace.slug)
        )),
        issues_url: link(&project, &["Issues", "Report bugs on GitHub"]),
        wiki_url: link(&project, &["Wiki", "Documentation", "Docs"]),
        discord_url: link(&project, &["Discord", "Support"]),
        donation_url: link(&project, &["Donate", "Sponsor", "Patreon"]),
        author: Some(ModAuthor {
            name: project.namespace.owner.clone(),
            avatar_url: None,
            role: Some("Owner".into()),
        }),
        gallery: Vec::new(),
    })
}

fn safe_filename(value: &str, fallback: &str) -> String {
    std::path::Path::new(value)
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| name.to_ascii_lowercase().ends_with(".jar"))
        .map(str::to_string)
        .unwrap_or_else(|| fallback.into())
}

fn external_filename(url: &str, fallback: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|url| {
            url.path_segments()
                .and_then(|mut segments| segments.next_back().map(str::to_string))
        })
        .map(|name| safe_filename(&name, fallback))
        .unwrap_or_else(|| fallback.into())
}

fn version_id(platform: &str, name: &str) -> String {
    format!("{}|{}", platform, name)
}

pub fn parse_version_id(value: &str) -> AppResult<(&str, &str)> {
    let (platform, name) = value
        .split_once('|')
        .ok_or_else(|| invalid("Versão Hangar inválida."))?;
    if !PLATFORMS.contains(&platform)
        || name.is_empty()
        || name.len() > 128
        || name.chars().any(char::is_control)
    {
        return Err(invalid("Versão Hangar inválida."));
    }
    Ok((platform, name))
}

fn map_version(version: &HangarVersion, platform: &str, download: &Download) -> Option<ModVersion> {
    let fallback = format!("{}-{}.jar", "plugin", version.name);
    let (url, filename, size, sha256) = if let Some(info) = &download.file_info {
        (
            download.download_url.clone()?,
            safe_filename(&info.name, &fallback),
            info.size_bytes,
            info.sha256_hash.clone().unwrap_or_default(),
        )
    } else {
        let url = download.external_url.clone()?;
        if !url.starts_with("https://") {
            return None;
        }
        (url.clone(), external_filename(&url, &fallback), 0, String::new())
    };
    Some(ModVersion {
        id: version_id(platform, &version.name),
        name: format!("{} · {}", version.name, platform_id(platform)),
        version_number: version.name.clone(),
        files: vec![ModFile {
            url,
            filename,
            size,
            sha1: String::new(),
            sha256,
        }],
        loaders: vec![platform_id(platform)],
        game_versions: version
            .platform_dependencies
            .get(platform)
            .cloned()
            .unwrap_or_default(),
        release_type: version.channel.as_ref().map(|channel| channel.name.clone()),
        published_at: version.created_at.clone(),
    })
}

async fn fetch_versions(
    http: &reqwest::Client,
    project_id: &str,
    limit: u32,
    offset: u32,
) -> AppResult<Vec<HangarVersion>> {
    let path = project_path(project_id)?;
    let page: Page<HangarVersion> = get_json(
        http,
        &format!(
            "{HANGAR_API}/projects/{path}/versions?limit={}&offset={offset}",
            limit.clamp(1, 50)
        ),
    )
    .await?;
    Ok(page.result)
}

pub async fn versions(
    http: &reqwest::Client,
    project_id: &str,
    mc_version: &str,
) -> AppResult<Vec<ModVersion>> {
    let raw = fetch_versions(http, project_id, 50, 0).await?;
    Ok(map_versions(raw, mc_version))
}

pub async fn versions_page(
    http: &reqwest::Client,
    project_id: &str,
    offset: u32,
) -> AppResult<(Vec<ModVersion>, Option<u32>)> {
    let raw = fetch_versions(http, project_id, 25, offset).await?;
    let next = (raw.len() == 25).then_some(offset + 25);
    Ok((map_versions(raw, ""), next))
}

fn map_versions(raw: Vec<HangarVersion>, mc_version: &str) -> Vec<ModVersion> {
    let mut versions = Vec::new();
    for version in &raw {
        for platform in PLATFORMS {
            let Some(download) = version.downloads.get(platform) else {
                continue;
            };
            if !mc_version.trim().is_empty()
                && platform == "PAPER"
                && !version
                    .platform_dependencies
                    .get(platform)
                    .is_some_and(|values| values.iter().any(|value| value == mc_version.trim()))
            {
                continue;
            }
            if let Some(mapped) = map_version(version, platform, download) {
                versions.push(mapped);
            }
        }
    }
    versions
}

pub async fn changelog(
    http: &reqwest::Client,
    project_id: &str,
    selected_version_id: &str,
) -> AppResult<String> {
    let (_, name) = parse_version_id(selected_version_id)?;
    let mut offset = 0;
    loop {
        let versions = fetch_versions(http, project_id, 25, offset).await?;
        if let Some(version) = versions.iter().find(|version| version.name == name) {
            return Ok(version.description.clone().unwrap_or_default());
        }
        if versions.len() < 25 || offset >= 500 {
            return Ok(String::new());
        }
        offset += 25;
    }
}

#[derive(Debug, Clone)]
pub struct InstallDependency {
    pub name: String,
    pub project_id: Option<i64>,
    pub external_url: Option<String>,
}

#[derive(Debug, Clone)]
pub struct InstallFile {
    pub url: String,
    pub filename: String,
    pub size: u64,
    pub sha256: String,
    pub game_versions: Vec<String>,
    pub dependencies: Vec<InstallDependency>,
}

pub async fn install_file(
    http: &reqwest::Client,
    project_id: &str,
    selected_version_id: &str,
) -> AppResult<InstallFile> {
    let (platform, name) = parse_version_id(selected_version_id)?;
    let mut offset = 0;
    loop {
        let versions = fetch_versions(http, project_id, 25, offset).await?;
        if let Some(version) = versions.iter().find(|version| version.name == name) {
            let download = version
                .downloads
                .get(platform)
                .ok_or_else(|| invalid("Esta versão não tem arquivo para a plataforma do servidor."))?;
            let mapped = map_version(version, platform, download)
                .ok_or_else(|| invalid("Arquivo Hangar indisponível ou inseguro."))?;
            let file = mapped.files.into_iter().next().unwrap();
            let dependencies = version
                .plugin_dependencies
                .get(platform)
                .into_iter()
                .flatten()
                .filter(|dependency| dependency.required)
                .map(|dependency| InstallDependency {
                    name: dependency.name.clone(),
                    project_id: dependency.project_id,
                    external_url: dependency.external_url.clone(),
                })
                .collect();
            return Ok(InstallFile {
                url: file.url,
                filename: file.filename,
                size: file.size,
                sha256: file.sha256,
                game_versions: mapped.game_versions,
                dependencies,
            });
        }
        if versions.len() < 25 || offset >= 500 {
            return Err(AppError::NotFound("Versão Hangar não encontrada.".into()));
        }
        offset += 25;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Project {
        serde_json::from_value(serde_json::json!({
            "name": "Essentials",
            "namespace": {"owner": "EssentialsX", "slug": "Essentials"},
            "stats": {"downloads": 116593, "stars": 354},
            "category": "admin_tools",
            "description": "Essential suite",
            "lastUpdated": "2026-05-31T15:48:54Z",
            "createdAt": "2022-12-24T16:00:15Z",
            "settings": {"links": [], "keywords": ["essentials"]},
            "supportedPlatforms": {"PAPER": ["1.21.4", "1.21.5"]},
            "mainPageContent": "# Essentials",
            "avatarUrl": "https://hangarcdn.papermc.io/avatars/project/23.webp"
        }))
        .unwrap()
    }

    #[test]
    fn project_maps_to_catalog_card() {
        let result = search_result(fixture(), Some("PAPER"));
        assert_eq!(result.source, "hangar");
        assert_eq!(result.source_id, "EssentialsX/Essentials");
        assert_eq!(result.followers, Some(354));
        assert!(result.categories.contains(&"paper".into()));
        assert_eq!(result.versions, vec!["1.21.4", "1.21.5"]);
    }

    #[test]
    fn version_maps_platform_file_and_hash() {
        let raw: HangarVersion = serde_json::from_value(serde_json::json!({
            "createdAt": "2026-05-31T15:48:54Z",
            "name": "2.22.0",
            "description": "Release",
            "channel": {"name": "Release"},
            "downloads": {"PAPER": {
                "fileInfo": {"name": "EssentialsX.jar", "sizeBytes": 123, "sha256Hash": "abc"},
                "externalUrl": null,
                "downloadUrl": "https://hangarcdn.papermc.io/plugins/EssentialsX.jar"
            }},
            "pluginDependencies": {"PAPER": []},
            "platformDependencies": {"PAPER": ["1.21.4"]}
        }))
        .unwrap();
        let versions = map_versions(vec![raw], "1.21.4");
        assert_eq!(versions.len(), 1);
        assert_eq!(versions[0].id, "PAPER|2.22.0");
        assert_eq!(versions[0].files[0].sha256, "abc");
        assert_eq!(versions[0].loaders, vec!["paper"]);
    }

    #[test]
    fn identifiers_are_strict() {
        assert!(valid_project_id("EssentialsX/Essentials"));
        assert!(!valid_project_id("../Essentials"));
        assert!(!valid_project_id("Essentials"));
        assert_eq!(parse_version_id("PAPER|2.22.0").unwrap(), ("PAPER", "2.22.0"));
        assert!(parse_version_id("FABRIC|1").is_err());
    }
}


pub async fn resolve_dependency(
    http: &reqwest::Client,
    dependency: &InstallDependency,
) -> AppResult<String> {
    let Some(project_id) = dependency.project_id else {
        return Err(AppError::InvalidInput(format!(
            "O plugin exige {} como dependência externa. Instale essa dependência manualmente antes de continuar; o servidor foi preservado.",
            dependency.name
        )));
    };
    let url = format!(
        "{HANGAR_API}/projects?limit=50&q={}",
        urlencoding::encode(&dependency.name)
    );
    let page: Page<Project> = get_json(http, &url).await?;
    page.result
        .into_iter()
        .find(|project| project.id == project_id)
        .map(|project| format!("{}/{}", project.namespace.owner, project.namespace.slug))
        .ok_or_else(|| {
            AppError::InvalidInput(format!(
                "Não foi possível resolver a dependência obrigatória {} no Hangar. O servidor foi preservado.",
                dependency.name
            ))
        })
}
