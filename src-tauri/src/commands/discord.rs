use crate::error::AppResult;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::sync::Mutex;

#[cfg(unix)]
use std::os::unix::net::UnixStream;

#[cfg(windows)]
use std::fs::OpenOptions;

const MINECRAFT_CLIENT_ID: &str = "450485984333660181";
const LUXMC_ICON_URL: &str =
    "https://luxmc-official-3.sldz.shop/assets/logo.png?v=4.1.8";
const LUXMC_VERSION: &str = env!("CARGO_PKG_VERSION");
const MINECRAFT_GRASS_ASSET: &str = "grass";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscordButton {
    pub label: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
pub struct DiscordActivityArgs {
    pub details: Option<String>,
    pub state: Option<String>,
    pub large_text: Option<String>,
    pub large_image: Option<String>,
    pub small_text: Option<String>,
    pub small_image: Option<String>,
    pub start_time: Option<i64>,
    pub in_game: Option<bool>,
    pub client_id: Option<String>,
    pub buttons: Option<Vec<DiscordButton>>,
}

enum IpcStream {
    #[cfg(unix)]
    Unix(UnixStream),
    #[cfg(windows)]
    Pipe(std::fs::File),
}

impl IpcStream {
    fn write_all(&mut self, buf: &[u8]) -> std::io::Result<()> {
        match self {
            #[cfg(unix)]
            IpcStream::Unix(s) => s.write_all(buf),
            #[cfg(windows)]
            IpcStream::Pipe(f) => f.write_all(buf),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            #[cfg(unix)]
            IpcStream::Unix(s) => s.flush(),
            #[cfg(windows)]
            IpcStream::Pipe(f) => f.flush(),
        }
    }

    fn read_exact(&mut self, buf: &mut [u8]) -> std::io::Result<()> {
        match self {
            #[cfg(unix)]
            IpcStream::Unix(s) => s.read_exact(buf),
            #[cfg(windows)]
            IpcStream::Pipe(f) => {
                use std::os::windows::io::AsRawHandle;
                #[link(name = "kernel32")]
                unsafe extern "system" { fn PeekNamedPipe(handle: *mut std::ffi::c_void, buffer: *mut std::ffi::c_void, size: u32, read: *mut u32, available: *mut u32, left: *mut u32) -> i32; }
                let deadline = std::time::Instant::now() + std::time::Duration::from_millis(300);
                loop {
                    let mut available = 0;
                    let ok = unsafe { PeekNamedPipe(f.as_raw_handle(), std::ptr::null_mut(), 0, std::ptr::null_mut(), &mut available, std::ptr::null_mut()) };
                    if ok == 0 { return Err(std::io::Error::last_os_error()); }
                    if available as usize >= buf.len() { return f.read_exact(buf); }
                    if std::time::Instant::now() >= deadline { return Err(std::io::Error::new(std::io::ErrorKind::TimedOut, "Discord IPC timeout")); }
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
            },
        }
    }

    #[cfg(unix)]
    fn set_read_timeout(&mut self, dur: Option<std::time::Duration>) -> std::io::Result<()> {
        match self {
            IpcStream::Unix(s) => s.set_read_timeout(dur),
        }
    }

    #[cfg(windows)]
    fn set_read_timeout(&mut self, _dur: Option<std::time::Duration>) -> std::io::Result<()> {
        Ok(())
    }
}

struct DiscordConn {
    stream: IpcStream,
    client_id: String,
}

static DISCORD_CONN: Mutex<Option<DiscordConn>> = Mutex::new(None);

fn activity_text(value: &str, maximum: usize) -> String {
    let mut text = String::new();
    for character in value.trim().chars() {
        let character = if character.is_control() { ' ' } else { character };
        if text.len() + character.len_utf8() > maximum { break; }
        text.push(character);
    }
    if text.len() < 2 { "Luxmc".into() } else { text }
}

fn activity_buttons(buttons: Vec<DiscordButton>) -> Vec<DiscordButton> {
    let mut seen_labels = std::collections::HashSet::new();
    let mut seen_urls = std::collections::HashSet::new();
    buttons.into_iter().filter_map(|button| {
        let url = url::Url::parse(&button.url).ok()?;
        if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some() || button.url.len() > 512 || button.label.trim().is_empty() { return None; }
        let label = activity_text(&button.label, 32);
        let label_key = label.to_lowercase();
        let url_key = button.url.trim().to_lowercase();
        if !seen_labels.insert(label_key) || !seen_urls.insert(url_key) {
            return None;
        }
        Some(DiscordButton { label, url: button.url })
    }).take(2).collect()
}

fn send_frame(stream: &mut IpcStream, opcode: u32, payload: &str) -> std::io::Result<()> {
    let len = payload.len() as u32;
    let mut header = [0u8; 8];
    header[0..4].copy_from_slice(&opcode.to_le_bytes());
    header[4..8].copy_from_slice(&len.to_le_bytes());
    stream.write_all(&header)?;
    stream.write_all(payload.as_bytes())?;
    stream.flush()
}

fn read_frame_header(stream: &mut IpcStream) -> std::io::Result<u32> {
    let mut header = [0u8; 8];
    stream.read_exact(&mut header)?;
    Ok(u32::from_le_bytes([header[4], header[5], header[6], header[7]]))
}

fn drain_response(stream: &mut IpcStream) -> bool {
    let Ok(len) = read_frame_header(stream) else { return false; };
    if len == 0 || len > 65536 { return false; }
    let mut bytes = vec![0; len as usize];
    if stream.read_exact(&mut bytes).is_err() { return false; }
    serde_json::from_slice::<serde_json::Value>(&bytes).is_ok_and(|reply| reply.get("evt").and_then(|value| value.as_str()) != Some("ERROR"))
}

#[cfg(unix)]
fn open_unix_stream() -> Option<IpcStream> {
    let runtime_dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".to_string());
    let tmp_dir = std::env::var("TMPDIR").unwrap_or_else(|_| "/tmp".to_string());
    let home_dir = std::env::var("HOME").unwrap_or_default();

    let mut candidates = vec![
        std::path::PathBuf::from(&runtime_dir),
        std::path::PathBuf::from(&tmp_dir),
        std::path::PathBuf::from(&runtime_dir).join("app/com.discordapp.Discord"),
        std::path::PathBuf::from(&runtime_dir).join("app/com.discordapp.DiscordCanary"),
        std::path::PathBuf::from(&runtime_dir).join("app/com.discordapp.DiscordPTB"),
        std::path::PathBuf::from(&runtime_dir).join("app/de.vencord.Vesktop"),
        std::path::PathBuf::from(&runtime_dir).join("app/dev.vencord.Vesktop"),
        std::path::PathBuf::from("/tmp"),
        std::path::PathBuf::from("/tmp/app/com.discordapp.Discord"),
        std::path::PathBuf::from(&home_dir).join(".var/app/com.discordapp.Discord/config"),
        std::path::PathBuf::from(&home_dir).join(".var/app/de.vencord.Vesktop/config"),
        std::path::PathBuf::from(&home_dir).join(".config/discord"),
    ];

    if let Ok(entries) = std::fs::read_dir("/run/user") {
        for entry in entries.flatten() {
            candidates.push(entry.path());
            candidates.push(entry.path().join("snap.discord"));
            candidates.push(entry.path().join("app/com.discordapp.Discord"));
            candidates.push(entry.path().join("app/de.vencord.Vesktop"));
        }
    }

    for base in &candidates {
        for prefix in &["discord-ipc-", "ipc-"] {
            for i in 0..10u32 {
                let path = base.join(format!("{}{}", prefix, i));
                if path.exists() {
                    if let Ok(stream) = UnixStream::connect(&path) {
                        return Some(IpcStream::Unix(stream));
                    }
                }
            }
        }
    }
    None
}

#[cfg(windows)]
fn open_windows_pipe() -> Option<IpcStream> {
    for i in 0..10u32 {
        let pipe_path = format!(r"\\.\pipe\discord-ipc-{}", i);
        if let Ok(file) = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&pipe_path)
        {
            return Some(IpcStream::Pipe(file));
        }
    }
    None
}

fn open_ipc_stream() -> Option<IpcStream> {
    #[cfg(unix)]
    {
        open_unix_stream()
    }
    #[cfg(windows)]
    {
        open_windows_pipe()
    }
    #[cfg(not(any(unix, windows)))]
    {
        None
    }
}

fn handshake(stream: &mut IpcStream, client_id: &str) -> bool {
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_millis(300)));
    let payload = serde_json::json!({ "v": 1, "client_id": client_id }).to_string();
    if send_frame(stream, 0, &payload).is_err() {
        return false;
    }
    drain_response(stream)
}

fn ensure_connection(guard: &mut Option<DiscordConn>, target_id: &str) {
    let needs_reconnect = guard
        .as_ref()
        .map(|c| c.client_id != target_id)
        .unwrap_or(true);

    if needs_reconnect {
        *guard = None;
        if let Some(mut stream) = open_ipc_stream() {
            if handshake(&mut stream, target_id) {
                *guard = Some(DiscordConn {
                    stream,
                    client_id: target_id.to_string(),
                });
            }
        }
    }
}

#[tauri::command]
#[allow(non_snake_case, unused_variables)]
pub async fn discord_set_activity(
    details: Option<String>,
    state: Option<String>,
    largeText: Option<String>,
    largeImage: Option<String>,
    smallText: Option<String>,
    smallImage: Option<String>,
    startTime: Option<i64>,
    inGame: Option<bool>,
    clientId: Option<String>,
    buttons: Option<Vec<DiscordButton>>,
) -> AppResult<bool> {
    tokio::task::spawn_blocking(move || -> AppResult<bool> {
        let is_game = inGame.unwrap_or(false);

        let custom_env_id = std::env::var("LUXMC_DISCORD_CLIENT_ID")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let target_id = clientId
            .or(custom_env_id)
            .filter(|value| (17..=20).contains(&value.len()) && value.bytes().all(|byte| byte.is_ascii_digit()))
            .unwrap_or_else(|| MINECRAFT_CLIENT_ID.to_string());

        let mut guard = DISCORD_CONN.lock().unwrap_or_else(|e| e.into_inner());
        ensure_connection(&mut guard, &target_id);

        let conn = match guard.as_mut() {
            Some(c) => c,
            None => return Ok(false),
        };

        let _ = conn.stream.set_read_timeout(Some(std::time::Duration::from_millis(200)));

        let now = startTime.unwrap_or_else(|| chrono::Utc::now().timestamp());

        let det = details.unwrap_or_else(|| {
            if is_game {
                "Jogando Minecraft".to_string()
            } else {
                "No Menu Principal".to_string()
            }
        });

        let st = state.unwrap_or_else(|| {
            if is_game {
                "Luxmc Launcher".to_string()
            } else {
                format!("Luxmc v{}", LUXMC_VERSION)
            }
        });

        let img = match largeImage.as_deref() {
            Some("default") | Some("luxmc") | Some("") | None => LUXMC_ICON_URL.to_string(),
            Some(val) => {
                if val.starts_with("http://") || val.starts_with("https://") {
                    val.to_string()
                } else if val == "grass" {
                    "grass".to_string()
                } else {
                    LUXMC_ICON_URL.to_string()
                }
            }
        };

        let txt = largeText.unwrap_or_else(|| {
            if is_game {
                "Minecraft via Luxmc".to_string()
            } else {
                format!("Luxmc Launcher v{}", LUXMC_VERSION)
            }
        });

        let s_img = match smallImage.as_deref() {
            Some("") | None => {
                if is_game {
                    Some(MINECRAFT_GRASS_ASSET.to_string())
                } else {
                    None
                }
            }
            Some(val) => {
                if val.starts_with("http://") || val.starts_with("https://") || val == "grass" {
                    Some(val.to_string())
                } else if is_game {
                    Some(MINECRAFT_GRASS_ASSET.to_string())
                } else {
                    None
                }
            }
        };

        let s_txt = smallText.unwrap_or_else(|| {
            if is_game {
                "Minecraft".to_string()
            } else {
                format!("Luxmc v{}", LUXMC_VERSION)
            }
        });

        let mut assets_obj = serde_json::json!({
            "large_image": img,
            "large_text": activity_text(&txt, 128)
        });
        if let Some(small_key) = s_img {
            assets_obj["small_image"] = serde_json::json!(small_key);
            assets_obj["small_text"] = serde_json::json!(activity_text(&s_txt, 128));
        }

        let mut activity_obj = serde_json::json!({
            "details": activity_text(&det, 128),
            "state": activity_text(&st, 128),
            "timestamps": { "start": now },
            "assets": assets_obj
        });

        if let Some(btns) = buttons {
            if !btns.is_empty() {
                let buttons = activity_buttons(btns);
                if !buttons.is_empty() { activity_obj["buttons"] = serde_json::json!(buttons); }
            }
        } else {
            activity_obj["buttons"] = serde_json::json!([
                { "label": "Baixar Luxmc", "url": "https://luxmc-official-3.sldz.shop" },
                { "label": "Discord Oficial", "url": "https://discord.gg/8EJyMWg59e" }
            ]);
        }

        let payload = serde_json::json!({
            "cmd": "SET_ACTIVITY",
            "args": {
                "pid": std::process::id(),
                "activity": activity_obj
            },
            "nonce": format!("{}", chrono::Utc::now().timestamp_millis())
        })
        .to_string();

        if send_frame(&mut conn.stream, 1, &payload).is_ok() {
            let accepted = drain_response(&mut conn.stream);
            if !accepted { *guard = None; }
            Ok(accepted)
        } else {
            *guard = None;
            if let Some(mut stream) = open_ipc_stream() {
                if handshake(&mut stream, &target_id) {
                    if send_frame(&mut stream, 1, &payload).is_ok() && drain_response(&mut stream) {
                        *guard = Some(DiscordConn {
                            stream,
                            client_id: target_id,
                        });
                        return Ok(true);
                    }
                }
            }
            Ok(false)
        }
    })
    .await
    .map_err(|error| crate::error::AppError::Internal(error.to_string()))?
}

#[tauri::command]
pub async fn discord_clear_activity() -> AppResult<()> {
    tokio::task::spawn_blocking(move || -> AppResult<()> {
        let mut guard = DISCORD_CONN.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(ref mut conn) = *guard {
            let payload = serde_json::json!({
                "cmd": "SET_ACTIVITY",
                "args": { "pid": std::process::id(), "activity": null },
                "nonce": "clear"
            })
            .to_string();
            let _ = send_frame(&mut conn.stream, 1, &payload);
        }
        *guard = None;
        Ok(())
    })
    .await
    .map_err(|error| crate::error::AppError::Internal(error.to_string()))?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn presence_text_is_bounded_without_splitting_unicode_and_buttons_are_validated() {
        let text = activity_text(&"🎮".repeat(100), 128);
        assert_eq!(text.len(), 128);
        assert_eq!(text.chars().count(), 32);
        assert_eq!(activity_text("Playing\nMinecraft",128), "Playing Minecraft");
        let buttons = activity_buttons(vec![
            DiscordButton {label:"Invalid".into(),url:"https://user:secret@example.com".into()},
            DiscordButton {label:"Download".into(),url:"https://luxmc-official-3.sldz.shop".into()},
            DiscordButton {label:"Project".into(),url:"https://modrinth.com".into()},
            DiscordButton {label:"Extra".into(),url:"https://example.com".into()},
        ]);
        assert_eq!(buttons.len(),2);
        assert_eq!(buttons[0].label,"Download");
    }
}
