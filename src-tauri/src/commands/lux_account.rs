use crate::core::auth::AuthAccount;
use crate::db::models::AccountRow;
use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tokio::io::AsyncWriteExt;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preferences {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent_theme: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub animations: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalAccount {
    pub id: String,
    pub username: String,
    pub social_id: String,
    pub preferences: Preferences,
    pub revision: i64,
}

#[derive(Deserialize)]
struct PortalResponse {
    account: PortalAccount,
    token: Option<String>,
}

pub(crate) fn portal_base() -> String {
    #[cfg(debug_assertions)]
    if let Ok(value) = std::env::var("LUXMC_TEST_PORTAL_URL") {
        if let Ok(url) = reqwest::Url::parse(&value) {
            if url.scheme() == "http" && matches!(url.host_str(), Some("127.0.0.1") | Some("localhost")) && url.username().is_empty() && url.password().is_none() {
                return value.trim_end_matches('/').to_string();
            }
        }
    }
    "https://luxmc-official-3.sldz.shop".into()
}

fn session_path(id: &str) -> AppResult<PathBuf> {
    let id = id.strip_prefix("luxmc:").ok_or_else(|| AppError::InvalidInput("Esta conta não está conectada ao Luxmc.".into()))?;
    let id = uuid::Uuid::parse_str(id).map_err(|_| AppError::InvalidInput("Conta inválida.".into()))?;
    let directory = directories::ProjectDirs::from("io", "github", "Luxmc").ok_or_else(|| AppError::InvalidState("Data directory unavailable".into()))?;
    Ok(directory.data_dir().join("lux-accounts").join(id.to_string()))
}

pub(crate) async fn token(id: &str) -> AppResult<String> {
    let value = tokio::fs::read_to_string(session_path(id)?).await.map_err(|_| AppError::InvalidState("Entre novamente com sua senha do Luxmc.".into()))?;
    if value.len() != 64 || !value.bytes().all(|b| b.is_ascii_hexdigit()) { return Err(AppError::InvalidState("Sessão inválida. Entre novamente.".into())); }
    Ok(value)
}

async fn request(action: &str, body: serde_json::Value, bearer: Option<&str>) -> AppResult<serde_json::Value> {
    let mut req = crate::state::shared_no_redirect_http()
        .post(format!("{}/api/account/{action}", portal_base()))
        .timeout(std::time::Duration::from_secs(20))
        .json(&body);
    if let Some(token) = bearer { req = req.bearer_auth(token); }
    let response = req.send().await?;
    let status = response.status();
    let value: serde_json::Value = response.json().await.map_err(|_| AppError::InvalidState("O portal de contas ainda não está disponível.".into()))?;
    if !status.is_success() { return Err(AppError::InvalidState(value.get("error").and_then(|v| v.as_str()).unwrap_or("Não foi possível conectar à conta.").into())); }
    Ok(value)
}

fn normalize_cape_png(bytes: Vec<u8>) -> AppResult<Vec<u8>> {
    let image = image::load_from_memory(&bytes)
        .map_err(|_| AppError::InvalidInput("PNG de capa inválido".into()))?;
    let (cw, ch) = (image.width(), image.height());
    let needs_norm = bytes.len() > 131072 || cw > 512 || cw != ch * 2 || !bytes.starts_with(b"\x89PNG\r\n\x1a\n");
    if !needs_norm {
        return Ok(bytes);
    }
    let rgba = image.to_rgba8();
    let target = if (cw == 22 && ch == 17) || (cw == 44 && ch == 34) {
        let scale = if cw == 22 { 1 } else { 2 };
        let mut canvas = image::RgbaImage::new(64 * scale, 32 * scale);
        image::imageops::overlay(&mut canvas, &rgba, 0, 0);
        canvas
    } else {
        let target_w = if cw >= 128 && bytes.len() <= 131072 { 128 } else { 64 };
        let target_h = target_w / 2;
        image::imageops::resize(&rgba, target_w, target_h, image::imageops::FilterType::Nearest)
    };
    let mut buf = Vec::new();
    target
        .write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
        .map_err(|_| AppError::InvalidInput("Falha ao normalizar capa para compartilhamento".into()))?;
    if buf.len() > 131072 {
        let small = image::imageops::resize(&target, 64, 32, image::imageops::FilterType::Nearest);
        buf.clear();
        small
            .write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
            .map_err(|_| AppError::InvalidInput("Falha ao compactar capa para compartilhamento".into()))?;
    }
    Ok(buf)
}

pub(super) async fn publish_appearance(id: &str, skin: &str, model: &str, cape: Option<&str>) -> AppResult<()> {
    let session = token(id).await?;
    let client = crate::state::shared_http();
    async fn png(client: &reqwest::Client, source: &str, cape: bool) -> AppResult<String> {
        use base64::Engine;
        let bytes = super::skins::load_asset_bytes(client, source).await.ok_or_else(|| AppError::InvalidInput("Não foi possível ler a textura para publicar".into()))?;
        let final_bytes = if cape {
            normalize_cape_png(bytes)?
        } else {
            let image = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png).map_err(|_| AppError::InvalidInput("PNG inválido".into()))?;
            if bytes.len() > 131072 || image.width() != 64 || ![32, 64].contains(&image.height()) {
                return Err(AppError::InvalidInput("Dimensões ou tamanho da textura não compatíveis com compartilhamento".into()));
            }
            bytes
        };
        Ok(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(final_bytes)))
    }
    let skin = png(&client, skin, false).await?;
    let cape = match cape { Some(value) => Some(png(&client, value, true).await?), None => None };
    request("appearance", serde_json::json!({"skin":skin,"cape":cape,"model":model}), Some(&session)).await?;
    Ok(())
}

pub(super) async fn publish_social_appearance(account_id: &str, skin: &str, model: &str, cape: Option<&str>) -> AppResult<()> {
    use base64::Engine;
    let bearer = super::social::site_token(account_id).await?;
    let client = crate::state::shared_http();
    let skin_bytes = super::skins::load_asset_bytes(&client, skin).await
        .ok_or_else(|| AppError::InvalidInput("Não foi possível ler a skin".into()))?;
    let skin_data = format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(&skin_bytes));
    let cape_data = match cape {
        Some(value) => match super::skins::load_asset_bytes(&client, value).await {
            Some(bytes) => {
                let normalized = normalize_cape_png(bytes)?;
                Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(&normalized)))
            }
            None => None,
        },
        None => None,
    };
    let response = crate::state::shared_no_redirect_http()
        .post(format!("{}/api/social/appearance_save", portal_base()))
        .timeout(std::time::Duration::from_secs(15))
        .bearer_auth(bearer)
        .json(&serde_json::json!({ "skin": skin_data, "cape": cape_data, "model": model }))
        .send()
        .await?;
    if !response.status().is_success() {
        return Err(AppError::InvalidState("Falha ao publicar skin social".into()));
    }
    Ok(())
}

#[tauri::command]
pub async fn lux_account_login(username: String, password: String) -> AppResult<AuthAccount> {
    if username.len() < 3 || username.len() > 16 || !username.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') || password.len() < 8 || password.len() > 512 {
        return Err(AppError::InvalidInput("Confira o nickname e a senha da sua conta Luxmc.".into()));
    }
    let response: PortalResponse = serde_json::from_value(request("login", serde_json::json!({"username":username,"password":password,"client":"launcher"}), None).await?)?;
    let id = format!("luxmc:{}", response.account.id);
    let session = response.token.ok_or_else(|| AppError::InvalidState("Sessão não recebida.".into()))?;
    if session.len() != 64 || !session.bytes().all(|b| b.is_ascii_hexdigit()) { return Err(AppError::InvalidState("Sessão inválida.".into())); }
    let path = session_path(&id)?;
    tokio::fs::create_dir_all(path.parent().unwrap()).await?;
    let temporary = path.with_extension(uuid::Uuid::new_v4().simple().to_string());
    let mut options = tokio::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(0o600);
    let mut file = options.open(&temporary).await?;
    file.write_all(session.as_bytes()).await?;
    file.flush().await?;
    drop(file);
    tokio::fs::rename(temporary, path).await?;
    let now = chrono::Utc::now();
    let skin = format!("https://minotar.net/skin/{}", response.account.username);
    let mut row = AccountRow {
        id: id.clone(), uuid: response.account.id.clone(), username: response.account.username.clone(), refresh_token: String::new(), access_token: Some(String::new()),
        expires_at: None, created_at: now, updated_at: now, skin_url: Some(skin.clone()), skin_variant: Some("classic".into()), cape_url: None,
    };
    let db = crate::db::shared_db().await?;
    if let Some(existing) = crate::db::schema::accounts::get_by_id(&db, &id).await? {
        row.skin_url = existing.skin_url.or(row.skin_url);
        row.skin_variant = existing.skin_variant.or(row.skin_variant);
        row.cape_url = existing.cape_url;
        row.created_at = existing.created_at;
    }
    crate::db::schema::accounts::upsert(&db, &row).await?;
    super::auth::set_active_account_id(&id).await?;
    Ok(AuthAccount { id, uuid: response.account.id, username: response.account.username, access_token: String::new(), refresh_token: String::new(), expires_at: 0, skin_url: row.skin_url, skin_variant: row.skin_variant, cape_url: row.cape_url })
}

#[tauri::command]
pub async fn lux_account_sync(account_id: String, preferences: Option<Preferences>, revision: Option<i64>) -> AppResult<PortalAccount> {
    let token = super::social::site_token(&account_id).await?;
    let body = if let Some(prefs) = preferences { serde_json::json!({"preferences":prefs,"revision":revision}) } else { serde_json::json!({}) };
    let response: PortalResponse = serde_json::from_value(request("sync", body, Some(&token)).await?)?;
    Ok(response.account)
}

#[tauri::command]
pub async fn lux_account_logout(account_id: String) -> AppResult<()> {
    if let Ok(session) = token(&account_id).await {
        let _ = request("logout", serde_json::json!({}), Some(&session)).await;
    }
    if let Ok(path) = session_path(&account_id) {
        let _ = tokio::fs::remove_file(path).await;
    }
    Ok(())
}
