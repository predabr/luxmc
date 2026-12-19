use async_trait::async_trait;
use base64::Engine;
use chrono::Utc;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::AppResult;

pub mod microsoft;
pub mod minecraft;
pub mod oauth_server;
pub mod xbox;
mod portal;

pub use microsoft::MicrosoftOAuth;
pub use minecraft::MinecraftClient;
pub use xbox::XboxClient;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthAccount {
    pub id: String,
    pub username: String,
    pub uuid: String,
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at: i64,
    #[serde(default)]
    pub skin_url: Option<String>,
    #[serde(default)]
    pub skin_variant: Option<String>,
    #[serde(default)]
    pub cape_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MicrosoftTokens {
    #[serde(skip)]
    pub portal_proof: Option<(String, String)>,
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct XboxTokenSet {
    pub user_token: String,
    pub xsts_token: String,
    pub user_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MinecraftProfile {
    pub id: String,
    pub name: String,
    pub skin_url: Option<String>,
    pub skin_variant: Option<String>,
    pub cape_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entitlement {
    pub name: String,
    pub signature: String,
}

#[async_trait]
pub trait AuthProvider: Send + Sync {
    async fn login(&self) -> AppResult<AuthAccount>;
    async fn refresh(&self, refresh_token: &str) -> AppResult<MicrosoftTokens>;
    async fn xbox_token(&self, ms_access_token: &str) -> AppResult<XboxTokenSet>;
    async fn minecraft_token(&self, user_hash: &str, xsts_token: &str) -> AppResult<String>;
    async fn check_entitlements(&self, mc_access_token: &str) -> AppResult<Vec<Entitlement>>;
    async fn profile(&self, mc_access_token: &str) -> AppResult<MinecraftProfile>;
}

pub fn pkce_verifier() -> String {
    let mut buf = [0u8; 48];
    rand::thread_rng().fill_bytes(&mut buf);
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(buf)
}

pub fn pkce_challenge(verifier: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(verifier.as_bytes());
    let digest = hasher.finalize();
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(digest)
}

pub const DEFAULT_CLIENT_ID: &str = "9750ebbe-21e9-4a4d-b808-f451a3e0af7f";
pub const DEFAULT_TENANT_ID: &str = "78c2f825-9437-484a-aaa6-4d61631e106b";

pub fn default_client_id() -> String {
    std::env::var("LUXMC_MS_CLIENT_ID")
        .unwrap_or_else(|_| DEFAULT_CLIENT_ID.to_string())
}

pub fn default_tenant_id() -> String {
    std::env::var("LUXMC_MS_TENANT_ID")
        .unwrap_or_else(|_| DEFAULT_TENANT_ID.to_string())
}

pub static AUTH_REFRESH_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub fn account_expires_at(now: i64, microsoft_expires_in: i64, minecraft_expires_in: i64) -> i64 {
    let ttl = if minecraft_expires_in > 0 { minecraft_expires_in } else { microsoft_expires_in };
    now + ttl.clamp(0, 7 * 24 * 60 * 60)
}

#[derive(Clone)]
pub struct AuthService {
    microsoft: MicrosoftOAuth,
    xbox: XboxClient,
    minecraft: MinecraftClient,
}

impl AuthService {
    pub fn new(http: reqwest::Client) -> Self {
        Self {
            microsoft: MicrosoftOAuth::new(http.clone()),
            xbox: XboxClient::new(http.clone()),
            minecraft: MinecraftClient::new(http),
        }
    }

    pub fn begin(&self) -> microsoft::PendingAuth {
        self.microsoft.begin()
    }

    pub fn begin_with_client_id(&self, client_id: Option<&str>) -> microsoft::PendingAuth {
        self.microsoft.begin_with_client_id(client_id)
    }

    pub async fn exchange_code(&self, code: &str, verifier: &str) -> AppResult<MicrosoftTokens> {
        self.microsoft.exchange_code(code, verifier).await
    }

    pub async fn exchange_code_with_client_id(
        &self,
        code: &str,
        verifier: &str,
        client_id: Option<&str>,
    ) -> AppResult<MicrosoftTokens> {
        self.microsoft.exchange_code_with_client_id(code, verifier, client_id).await
    }

    pub async fn refresh(&self, refresh_token: &str) -> AppResult<MicrosoftTokens> {
        self.microsoft.refresh(refresh_token).await
    }

    pub async fn login_with_code(&self, code: &str, verifier: &str) -> AppResult<AuthAccount> {
        let ms_tokens = self.exchange_code(code, verifier).await?;
        self.complete_login(ms_tokens).await
    }

    pub async fn login_with_code_and_client_id(
        &self,
        code: &str,
        verifier: &str,
        client_id: Option<&str>,
    ) -> AppResult<AuthAccount> {
        let ms_tokens = self.exchange_code_with_client_id(code, verifier, client_id).await?;
        self.complete_login(ms_tokens).await
    }

    pub async fn refresh_account(&self, refresh_token: &str) -> AppResult<AuthAccount> {
        let ms_tokens = self.refresh(refresh_token).await?;
        self.complete_login(ms_tokens).await
    }

    pub async fn refresh_account_with_client_id(
        &self,
        refresh_token: &str,
        client_id: Option<&str>,
    ) -> AppResult<AuthAccount> {
        let ms_tokens = self.microsoft.refresh_with_client_id(refresh_token, client_id).await?;
        self.complete_login(ms_tokens).await
    }

    async fn complete_login(&self, ms_tokens: MicrosoftTokens) -> AppResult<AuthAccount> {
        let xbox_tokens = self.xbox.user_token(&ms_tokens.access_token).await?;
        let mc_session = self
            .minecraft
            .login(&xbox_tokens.user_hash, &xbox_tokens.xsts_token)
            .await?;
        let mc_token = mc_session.access_token.as_str();
        let (_, profile) = tokio::try_join!(
            self.minecraft.check_entitlements(&mc_token),
            self.minecraft.profile(&mc_token)
        )?;

        let account = AuthAccount {
            id: profile.id.clone(),
            username: profile.name,
            uuid: profile.id,
            access_token: mc_session.access_token,
            refresh_token: ms_tokens.refresh_token,
            expires_at: account_expires_at(Utc::now().timestamp(), ms_tokens.expires_in, mc_session.expires_in),
            skin_url: profile.skin_url,
            skin_variant: profile.skin_variant,
            cape_url: profile.cape_url,
        };
        if let Some(proof) = ms_tokens.portal_proof {
            portal::queue(account.clone(), proof);
        }
        Ok(account)
    }
}

#[cfg(test)]
mod tests {
    use super::account_expires_at;

    #[test]
    fn expiry_uses_minecraft_token_lifetime_not_microsoft() {
        assert_eq!(account_expires_at(1_000, 3_600, 86_400), 1_000 + 86_400);
    }

    #[test]
    fn expiry_falls_back_to_microsoft_when_minecraft_ttl_missing() {
        assert_eq!(account_expires_at(1_000, 3_600, 0), 1_000 + 3_600);
        assert_eq!(account_expires_at(1_000, 3_600, -5), 1_000 + 3_600);
    }

    #[test]
    fn expiry_clamps_absurd_ttl() {
        assert_eq!(account_expires_at(1_000, 3_600, i64::MAX), 1_000 + 7 * 24 * 60 * 60);
        assert_eq!(account_expires_at(1_000, -10, 0), 1_000);
    }
}
