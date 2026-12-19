use serde::{Deserialize, Serialize};
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", tag = "action")]
pub enum SocialRequest {
    #[serde(rename = "register")]
    Register { username: String },
    #[serde(rename = "sync", rename_all = "camelCase")]
    Sync { status: String, instance_name: Option<String>, mc_version: Option<String>, loader: Option<String>, server_host: Option<String>, server_port: Option<u16>, #[serde(skip_serializing_if = "Option::is_none")] avatar_url: Option<String> },
    #[serde(rename = "search")]
    Search { query: String },
    #[serde(rename = "community")]
    Community { query: Option<String>, offset: Option<u32> },
    #[serde(rename = "owner_users")]
    OwnerUsers { query: Option<String>, offset: Option<u32> },
    #[serde(rename = "owner_tags", rename_all = "camelCase")]
    OwnerTags { target_id: String, tags: Vec<String> },
    #[serde(rename = "owner_plan", rename_all = "camelCase")]
    OwnerPlan {
        target_id: String,
        plan: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        days: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        hours: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        extend: Option<bool>,
    },
    #[serde(rename = "owner_delete", rename_all = "camelCase")]
    OwnerDelete { target_id: String, confirmation: String },
    #[serde(rename = "invite", rename_all = "camelCase")]
    Invite { target_id: String },
    #[serde(rename = "accept", rename_all = "camelCase")]
    Accept { target_id: String },
    #[serde(rename = "remove", rename_all = "camelCase")]
    Remove { target_id: String },
    #[serde(rename = "block", rename_all = "camelCase")]
    Block { target_id: String },
    #[serde(rename = "unblock", rename_all = "camelCase")]
    Unblock { target_id: String },
    #[serde(rename = "room_create")]
    RoomCreate { host: String, port: u16 },
    #[serde(rename = "room_join")]
    RoomJoin { code: String },
    #[serde(rename = "room_close")]
    RoomClose,
    #[serde(rename = "stream_ticket")]
    StreamTicket,
    #[serde(rename = "profile_get", rename_all = "camelCase")]
    ProfileGet { #[serde(default, skip_serializing_if="Option::is_none")] favourites_limit: Option<u8>, target_id: Option<String>, #[serde(default, skip_serializing_if="Option::is_none")] collections_limit: Option<u8> },
    #[serde(rename = "profile_save")]
    ProfileSave { #[serde(default, rename = "packArtwork", skip_serializing_if="Option::is_none")] pack_artwork: Option<Vec<serde_json::Value>>, #[serde(default, rename = "profileStyle", skip_serializing_if="Option::is_none")] profile_style: Option<serde_json::Value>, description: String, banner: String, portrait: String, packs: Vec<String>, #[serde(default, rename = "displayName", skip_serializing_if="Option::is_none")] display_name: Option<String>, #[serde(default, skip_serializing_if="Option::is_none")] status: Option<String>, #[serde(default, skip_serializing_if="Option::is_none")] collections:Option<Vec<serde_json::Value>>, #[serde(default, rename = "collectionsLimit", skip_serializing_if="Option::is_none")] collections_limit: Option<u8> },
    #[serde(rename = "voice_invite", rename_all = "camelCase")]
    VoiceInvite { target_id: String, room_id: String },
    #[serde(rename = "voice_signal", rename_all = "camelCase")]
    VoiceSignal { target_id: String, room_id: String, kind: String, payload: serde_json::Value },
    #[serde(rename = "voice_poll", rename_all = "camelCase")]
    VoicePoll { #[serde(default, skip_serializing_if="Option::is_none")] room_id: Option<String> },
    #[serde(rename = "voice_leave", rename_all = "camelCase")]
    VoiceLeave { room_id: String },
    #[serde(rename = "voice_ice")]
    VoiceIce,
    #[serde(rename = "voice_relay", rename_all = "camelCase")]
    VoiceRelay {
        room_id: String,
        seq: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        audio: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        screen: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        screen_stop: Option<bool>,
    },
}

static IDENTITY_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
static IDENTITY_CACHE: std::sync::LazyLock<dashmap::DashMap<String, String>> =
    std::sync::LazyLock::new(dashmap::DashMap::new);

const SOCIAL_KEYRING_SERVICE: &str = "io.github.Luxmc";

fn keyring_user(account_id: &str) -> String {
    use sha2::Digest;
    format!("social-identity-{:x}", sha2::Sha256::digest(account_id.as_bytes()))
}

fn keyring_identity(account_id: &str) -> Option<String> {
    let user = keyring_user(account_id);
    let entry = keyring::Entry::new(SOCIAL_KEYRING_SERVICE, &user)
        .or_else(|_| keyring::Entry::new_with_target(&format!("{SOCIAL_KEYRING_SERVICE}-{user}"), SOCIAL_KEYRING_SERVICE, &user))
        .ok()?;
    match entry.get_password() {
        Ok(token) if token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit()) => Some(token),
        _ => None,
    }
}

fn store_keyring_identity(account_id: &str, token: &str) {
    let user = keyring_user(account_id);
    if let Ok(entry) = keyring::Entry::new(SOCIAL_KEYRING_SERVICE, &user)
        .or_else(|_| keyring::Entry::new_with_target(&format!("{SOCIAL_KEYRING_SERVICE}-{user}"), SOCIAL_KEYRING_SERVICE, &user)) {
        let _ = entry.set_password(token);
    }
}

async fn load_identity(pool: &sqlx::SqlitePool, account_id: &str) -> AppResult<Option<String>> {
    Ok(sqlx::query_scalar("SELECT token FROM social_identities WHERE account_id = ?")
        .bind(account_id).fetch_optional(pool).await?)
}

async fn save_identity(pool: &sqlx::SqlitePool, account_id: &str, token: &str) -> AppResult<()> {
    sqlx::query("INSERT INTO social_identities(account_id, token) VALUES (?, ?) ON CONFLICT(account_id) DO UPDATE SET token = excluded.token")
        .bind(account_id).bind(token).execute(pool).await?;
    Ok(())
}

pub(crate) async fn identity(account_id: &str) -> AppResult<String> {
    use sha2::Digest;
    use tokio::io::AsyncWriteExt;
    if let Some(cached) = IDENTITY_CACHE.get(account_id) {
        return Ok(cached.value().clone());
    }
    let _guard = IDENTITY_LOCK.lock().await;
    if let Some(cached) = IDENTITY_CACHE.get(account_id) {
        return Ok(cached.value().clone());
    }
    let base = directories::ProjectDirs::from("io", "github", "Luxmc")
        .ok_or_else(|| AppError::InvalidState("Data directory unavailable".into()))?;
    let directory = base.data_dir().join("social");
    tokio::fs::create_dir_all(&directory).await?;
    let name = format!("{:x}", sha2::Sha256::digest(account_id.as_bytes()));
    let path = directory.join(name);
    let db = crate::db::shared_db().await?;
    match tokio::fs::read_to_string(&path).await {
        Ok(token) if token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit()) => {
            if load_identity(db.pool(), account_id).await?.as_deref() != Some(token.as_str()) {
                save_identity(db.pool(), account_id, &token).await?;
            }
            IDENTITY_CACHE.insert(account_id.to_owned(), token.clone());
            return Ok(token);
        }
        Ok(_) => return Err(AppError::InvalidState("Invalid social identity".into())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    let token = match load_identity(db.pool(), account_id).await? {
        Some(token) if token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit()) => token,
        Some(_) => return Err(AppError::InvalidState("Invalid saved social identity".into())),
        None => {
            let owned_acc = account_id.to_owned();
            let from_keyring = tokio::task::spawn_blocking(move || keyring_identity(&owned_acc))
                .await
                .ok()
                .flatten();
            match from_keyring {
                Some(token) => token,
                None => format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple()),
            }
        }
    };
    save_identity(db.pool(), account_id, &token).await?;
    let owned_acc = account_id.to_owned();
    let owned_tok = token.clone();
    let _ = tokio::task::spawn_blocking(move || store_keyring_identity(&owned_acc, &owned_tok)).await;
    let mut options = tokio::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(0o600);
    let mut file = options.open(path).await?;
    file.write_all(token.as_bytes()).await?;
    file.flush().await?;
    IDENTITY_CACHE.insert(account_id.to_owned(), token.clone());
    Ok(token)
}

#[cfg(test)]
mod identity_tests {
    use super::*;

    #[tokio::test]
    async fn database_backup_retains_the_same_identity_for_each_account() {
        let pool = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::query(include_str!("../../migrations/20260109000000_social_identities.sql")).execute(&pool).await.unwrap();
        assert!(load_identity(&pool, "first").await.unwrap().is_none());
        let first = "a".repeat(64);
        let second = "b".repeat(64);
        save_identity(&pool, "first", &first).await.unwrap();
        save_identity(&pool, "second", &second).await.unwrap();
        assert_eq!(load_identity(&pool, "first").await.unwrap(), Some(first));
        assert_eq!(load_identity(&pool, "second").await.unwrap(), Some(second));
        assert!(save_identity(&pool, "first", "broken").await.is_err());
        assert_eq!(load_identity(&pool, "first").await.unwrap(), Some("a".repeat(64)));
        save_identity(&pool, "first", &"c".repeat(64)).await.unwrap();
        assert_eq!(load_identity(&pool, "first").await.unwrap(), Some("c".repeat(64)));
    }
}

pub(crate) async fn linked_portal_account(account_id: &str) -> Option<String> {
    if account_id.starts_with("luxmc:") { return None; }
    let db = crate::db::shared_db().await.ok()?;
    let username = sqlx::query_scalar::<_, String>("SELECT username FROM accounts WHERE id = ?").bind(account_id).fetch_optional(db.pool()).await.ok()??;
    sqlx::query_scalar::<_, String>("SELECT id FROM accounts WHERE id LIKE 'luxmc:%' AND lower(username) = lower(?) ORDER BY updated_at DESC LIMIT 1")
        .bind(username).fetch_optional(db.pool()).await.ok()?
}

pub(crate) async fn site_token(account_id: &str) -> AppResult<String> {
    if let Some(linked) = linked_portal_account(account_id).await {
        if let Ok(token) = super::lux_account::token(&linked).await { return Ok(token); }
    }
    if account_id.starts_with("luxmc:") { return super::lux_account::token(account_id).await; }
    identity(account_id).await
}

pub(crate) async fn registered_account(account_id: &str) -> bool {
    account_id.starts_with("luxmc:") || linked_portal_account(account_id).await.is_some()
}

pub async fn social_request_core(account_id: String, request: SocialRequest) -> AppResult<serde_json::Value> {
    if account_id.is_empty() || account_id.len() > 128 { return Err(AppError::InvalidInput("Invalid account".into())); }
    let registered = registered_account(&account_id).await;
    let token = site_token(&account_id).await?;
    let mut body = serde_json::to_value(request)?;
    if registered { body["registeredAccount"] = serde_json::Value::Bool(true); }
    let action = body.get("action").and_then(|value| value.as_str()).unwrap_or_default();
    let response = crate::state::shared_no_redirect_http()
        .post(format!("{}/api/social/{action}", super::lux_account::portal_base()))
        .timeout(std::time::Duration::from_secs(15))
        .bearer_auth(token)
        .json(&body)
        .send()
        .await?;
    let status = response.status();
    let value: serde_json::Value = response.json().await
        .map_err(|_| AppError::InvalidState("O serviço social ainda não está disponível no portal.".into()))?;
    if !status.is_success() {
        return Err(AppError::InvalidState(value.get("error").and_then(|v| v.as_str()).unwrap_or("Social request failed").to_owned()));
    }
    Ok(value)
}

#[tauri::command]
pub async fn social_request(account_id: String, request: SocialRequest, presence_session: Option<String>) -> AppResult<serde_json::Value> {
    if let Some(session_id) = presence_session {
        return super::social_presence::sync(account_id, session_id, request).await;
    }
    social_request_core(account_id, request).await
}
