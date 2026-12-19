#[cfg(target_os = "linux")]
use zbus::Connection;

pub const GAMEMODE_PRELOAD_PATHS: &[&str] = &[
    "/usr/lib/libgamemodeauto.so.0",
    "/usr/lib64/libgamemodeauto.so.0",
    "/usr/lib/x86_64-linux-gnu/libgamemodeauto.so.0",
    "/usr/lib/aarch64-linux-gnu/libgamemodeauto.so.0",
];

pub fn find_gamemode_preload() -> Option<&'static str> {
    #[cfg(target_os = "linux")]
    {
        GAMEMODE_PRELOAD_PATHS
            .iter()
            .copied()
            .find(|path| std::path::Path::new(path).exists())
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

pub fn is_gamemode_available() -> bool {
    #[cfg(target_os = "linux")]
    {
        static AVAILABLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *AVAILABLE.get_or_init(|| which::which("gamemoderun").is_ok() || find_gamemode_preload().is_some())
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

pub async fn request_gamemode_for_pid(pid: u32) -> bool {
    #[cfg(target_os = "linux")]
    {
        if let Ok(connection) = Connection::session().await {
            let proxy_res = zbus::Proxy::new(
                &connection,
                "com.feralinteractive.GameMode",
                "/com/feralinteractive/GameMode",
                "com.feralinteractive.GameMode",
            )
            .await;

            if let Ok(proxy) = proxy_res {
                let call_res: Result<i32, _> = proxy.call("RegisterGame", &(pid as i32)).await;
                if let Ok(code) = call_res {
                    return code == 0;
                }
            }
        }
        false
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = pid;
        false
    }
}

pub async fn release_gamemode_for_pid(pid: u32) -> bool {
    #[cfg(target_os = "linux")]
    {
        if let Ok(connection) = Connection::session().await {
            let proxy_res = zbus::Proxy::new(
                &connection,
                "com.feralinteractive.GameMode",
                "/com/feralinteractive/GameMode",
                "com.feralinteractive.GameMode",
            )
            .await;

            if let Ok(proxy) = proxy_res {
                let call_res: Result<i32, _> = proxy.call("UnregisterGame", &(pid as i32)).await;
                if let Ok(code) = call_res {
                    return code == 0;
                }
            }
        }
        false
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = pid;
        false
    }
}
