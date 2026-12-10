use std::sync::{Arc, LazyLock};
use std::sync::atomic::AtomicBool;
use crate::core::auth::AuthService;

static SHARED_HTTP: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .user_agent(concat!("Luxmc/", env!("CARGO_PKG_VERSION")))
        .pool_max_idle_per_host(48)
        .tcp_nodelay(true)
        .tcp_keepalive(std::time::Duration::from_secs(30))
        .http2_adaptive_window(true)
        .connect_timeout(std::time::Duration::from_secs(10))
        .read_timeout(std::time::Duration::from_secs(60))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
});

static SHARED_NO_REDIRECT_HTTP: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .user_agent(concat!("Luxmc/", env!("CARGO_PKG_VERSION")))
        .redirect(reqwest::redirect::Policy::none())
        .pool_max_idle_per_host(16)
        .tcp_nodelay(true)
        .tcp_keepalive(std::time::Duration::from_secs(30))
        .http2_adaptive_window(true)
        .connect_timeout(std::time::Duration::from_secs(15))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
});

pub fn shared_http() -> &'static reqwest::Client {
    &SHARED_HTTP
}

pub fn shared_no_redirect_http() -> &'static reqwest::Client {
    &SHARED_NO_REDIRECT_HTTP
}

pub struct AppState {
    pub http: reqwest::Client,
    pub auth: AuthService,
    pub import_cancel: Arc<AtomicBool>,
    pub import_job: AtomicBool,
    pub import_job_id: tokio::sync::Mutex<String>,
    pub import_lock: tokio::sync::Mutex<()>,
    pub launch_lock: tokio::sync::Mutex<()>,
}

impl Default for AppState {
    fn default() -> Self {
        let http = shared_http().clone();
        let auth = AuthService::new(http.clone());
        Self { http, auth, import_cancel: Arc::new(AtomicBool::new(false)), import_job: AtomicBool::new(false), import_job_id: tokio::sync::Mutex::new(String::new()), import_lock: tokio::sync::Mutex::new(()), launch_lock: tokio::sync::Mutex::new(()) }
    }
}
