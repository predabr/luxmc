mod commands;
pub mod network;
pub mod core;
pub mod daemon;
pub mod server_worker;
pub mod db;
pub mod error;
mod state;
use state::AppState;
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use tauri::Manager;
use tauri_plugin_deep_link::DeepLinkExt;

static MEDIA_SERVER_PORT: AtomicU16 = AtomicU16::new(0);
static MEDIA_SERVER_TOKEN: std::sync::LazyLock<String> =
    std::sync::LazyLock::new(|| uuid::Uuid::new_v4().simple().to_string());
static CLOSE_TO_TRAY: AtomicBool = AtomicBool::new(true);
static TRAY_AVAILABLE: AtomicBool = AtomicBool::new(false);

pub fn set_close_to_tray(enabled: bool) { CLOSE_TO_TRAY.store(enabled, Ordering::Relaxed); }

fn show_launcher(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn setup_tray(app: &tauri::App, language: &str) -> tauri::Result<()> {
    use tauri::{menu::{Menu, MenuItem}, tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent}};
    let (open_label, exit_label) = match language { "en" => ("Open Luxmc", "Exit Luxmc"), "es" => ("Abrir Luxmc", "Salir de Luxmc"), _ => ("Abrir Luxmc", "Sair do Luxmc") };
    let open = MenuItem::with_id(app, "open", open_label, true, None::<&str>)?;
    let exit = MenuItem::with_id(app, "exit", exit_label, true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &exit])?;
    let mut builder = TrayIconBuilder::with_id("luxmc").tooltip("Luxmc").menu(&menu).show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() { "open" => show_launcher(app), "exit" => app.exit(0), _ => {} })
        .on_tray_icon_event(|tray, event| {
            if matches!(event, TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. }) { show_launcher(tray.app_handle()); }
        });
    if let Some(icon) = app.default_window_icon() { builder = builder.icon(icon.clone()); }
    builder.build(app)?;
    TRAY_AVAILABLE.store(true, Ordering::Relaxed);
    Ok(())
}

#[tauri::command]
fn media_server_port() -> Option<u16> {
    let port = MEDIA_SERVER_PORT.load(Ordering::Relaxed);
    (port != 0).then_some(port)
}

#[tauri::command]
fn media_server_token() -> String {
    MEDIA_SERVER_TOKEN.clone()
}

fn validate_local_webview_origin(msg: &str) -> Result<String, ()> {
    let mut allowed_origin: Option<String> = None;
    for line in msg.lines() {
        if let Some((name, value)) = line.split_once(':') {
            let name_trim = name.trim().to_ascii_lowercase();
            let val_trim = value.trim();
            if name_trim == "origin" || name_trim == "referer" {
                let parsed = url::Url::parse(val_trim).map_err(|_| ())?;
                let ok = matches!(
                    (parsed.scheme(), parsed.host_str()),
                    ("tauri", Some("localhost"))
                        | ("http" | "https", Some("tauri.localhost"))
                        | ("http", Some("localhost" | "127.0.0.1"))
                );
                if !ok {
                    return Err(());
                }
                if name_trim == "origin" || allowed_origin.is_none() {
                    let origin_str = match parsed.port() {
                        Some(p) => format!("{}://{}:{}", parsed.scheme(), parsed.host_str().unwrap_or("localhost"), p),
                        None => format!("{}://{}", parsed.scheme(), parsed.host_str().unwrap_or("localhost")),
                    };
                    allowed_origin = Some(origin_str);
                }
            }
        }
    }
    Ok(allowed_origin.unwrap_or_else(|| "http://127.0.0.1:1420".to_string()))
}

async fn handle_media_request(mut socket: tokio::net::TcpStream, msg: &str) {
    use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};

    let cors_origin = match validate_local_webview_origin(msg) {
        Ok(origin) => origin,
        Err(()) => {
            let header = "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
            let _ = socket.write_all(header.as_bytes()).await;
            return;
        }
    };

    let query_start = match msg.find("/media?") {
        Some(pos) => pos + 7,
        None => {
            let header = "HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
            let _ = socket.write_all(header.as_bytes()).await;
            return;
        }
    };

    let query_line = msg[query_start..].split_whitespace().next().unwrap_or("");
    let mut file_path_str = String::new();
    let mut token_str = String::new();
    for param in query_line.split('&') {
        if let Some(val) = param.strip_prefix("path=") {
            if let Ok(decoded) = urlencoding::decode(val) {
                file_path_str = decoded.into_owned();
            }
        } else if let Some(val) = param.strip_prefix("token=") {
            token_str = val.to_string();
        }
    }

    if token_str != MEDIA_SERVER_TOKEN.as_str() {
        let header = "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        let _ = socket.write_all(header.as_bytes()).await;
        return;
    }

    if file_path_str.is_empty() {
        let header = "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        let _ = socket.write_all(header.as_bytes()).await;
        return;
    }

    let ext = std::path::Path::new(&file_path_str)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let content_type = match ext.as_str() {
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "ogv" | "ogg" => "video/ogg",
        "mkv" => "video/x-matroska",
        "gif" => "image/gif",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        _ => {
            let _ = socket.write_all(b"HTTP/1.1 415 Unsupported Media Type\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
            return;
        },
    };

    let resolved = tokio::task::spawn_blocking(move || -> Result<std::path::PathBuf, &'static str> {
        let path = std::path::Path::new(&file_path_str);
        let canonical = path.canonicalize().map_err(|_| "not_found")?;
        if !canonical.is_file() {
            return Err("not_found");
        }
        let canon_lower = canonical.to_string_lossy().to_lowercase();
        let sensitive_markers = [
            "/.ssh", "\\.ssh",
            "/.gnupg", "\\.gnupg",
            "/.aws", "\\.aws",
            ".env", "id_rsa", "id_ed25519",
            "/etc/", "\\etc\\",
            "shadow", "passwd",
            "luxmc.db", "keyring", "token", "credentials"
        ];
        if sensitive_markers.iter().any(|m| canon_lower.contains(m)) {
            return Err("forbidden");
        }
        let mut allowed = false;
        if let Some(proj) = directories::ProjectDirs::from("io", "github", "Luxmc") {
            if let Ok(can) = proj.data_dir().canonicalize() {
                if canonical.starts_with(&can) { allowed = true; }
            }
            if let Ok(can) = proj.config_dir().canonicalize() {
                if canonical.starts_with(&can) { allowed = true; }
            }
            if let Ok(can) = proj.cache_dir().canonicalize() {
                if canonical.starts_with(&can) { allowed = true; }
            }
        }
        if !allowed {
            if let Some(user) = directories::UserDirs::new() {
                if let Ok(can) = user.home_dir().canonicalize() {
                    if canonical.starts_with(&can) { allowed = true; }
                }
            }
        }
        if !allowed {
            if let Ok(cwd) = std::env::current_dir().and_then(|c| c.canonicalize()) {
                if canonical.starts_with(&cwd) { allowed = true; }
            }
        }
        if !allowed {
            return Err("forbidden");
        }
        Ok(canonical)
    }).await;

    let canonical = match resolved {
        Ok(Ok(c)) => c,
        Ok(Err("forbidden")) => {
            let header = "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
            let _ = socket.write_all(header.as_bytes()).await;
            return;
        }
        _ => {
            let header = "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
            let _ = socket.write_all(header.as_bytes()).await;
            return;
        }
    };

    let total_len = match tokio::fs::metadata(&canonical).await {
        Ok(m) => m.len(),
        Err(_) => {
            let header = "HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
            let _ = socket.write_all(header.as_bytes()).await;
            return;
        }
    };

    let mut range = None;
    for line in msg.lines() {
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("range") {
                match crate::core::media_range::parse_range(value, total_len) {
                    Ok(parsed) => range = Some(parsed),
                    Err(()) => {
                        let header = format!("HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{total_len}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                        let _ = socket.write_all(header.as_bytes()).await;
                        return;
                    }
                }
            }
        }
    }

    let mut file = match tokio::fs::File::open(&canonical).await {
        Ok(f) => f,
        Err(_) => {
            let header = "HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
            let _ = socket.write_all(header.as_bytes()).await;
            return;
        }
    };

    if let Some((start, end)) = range {
        let chunk_len = end - start + 1;
        let header = format!(
            "HTTP/1.1 206 Partial Content\r\nContent-Type: {}\r\nContent-Range: bytes {}-{}/{}\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nAccess-Control-Allow-Origin: {}\r\nVary: Origin\r\nCache-Control: private, max-age=3600\r\nConnection: close\r\n\r\n",
            content_type, start, end, total_len, chunk_len, cors_origin
        );
        let _ = socket.write_all(header.as_bytes()).await;
        let _ = file.seek(std::io::SeekFrom::Start(start)).await;
        let mut to_read = chunk_len;
        let mut buf = [0u8; 65536];
        while to_read > 0 {
            let limit = buf.len().min(to_read as usize);
            let n = match file.read(&mut buf[..limit]).await {
                Ok(0) => break,
                Ok(n) => n,
                Err(_) => break,
            };
            if socket.write_all(&buf[..n]).await.is_err() {
                break;
            }
            to_read -= n as u64;
        }
    } else {
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nAccess-Control-Allow-Origin: {}\r\nVary: Origin\r\nCache-Control: private, max-age=3600\r\nConnection: close\r\n\r\n",
            content_type, total_len, cors_origin
        );
        let _ = socket.write_all(header.as_bytes()).await;
        let mut buf = [0u8; 65536];
        loop {
            let n = match file.read(&mut buf).await {
                Ok(0) => break,
                Ok(n) => n,
                Err(_) => break,
            };
            if socket.write_all(&buf[..n]).await.is_err() {
                break;
            }
        }
    }
    let _ = socket.flush().await;
}

async fn serve_single_screen_frame(socket: &mut tokio::net::TcpStream, msg: &str, keep_alive: bool) -> bool {
    use tokio::io::AsyncWriteExt;

    let cors_origin = match validate_local_webview_origin(msg) {
        Ok(origin) => origin,
        Err(()) => {
            let _ = socket.write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
            return false;
        }
    };

    let query_start = match msg.find("/screen-frame?") {
        Some(pos) => pos + 14,
        None => {
            let _ = socket.write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
            return false;
        }
    };
    let query_line = msg[query_start..].split_whitespace().next().unwrap_or("");
    let mut source_id = String::new();
    let mut token_str = String::new();
    let mut w: u32 = 1920;
    let mut h: u32 = 1080;
    let mut fps: u32 = 60;
    let mut quality: u8 = 66;
    let mut last_seq: u64 = 0;
    for param in query_line.split('&') {
        if let Some(val) = param.strip_prefix("id=") {
            if let Ok(decoded) = urlencoding::decode(val) {
                source_id = decoded.into_owned();
            }
        } else if let Some(val) = param.strip_prefix("token=") {
            token_str = val.to_string();
        } else if let Some(val) = param.strip_prefix("w=") {
            if let Ok(parsed) = val.parse::<u32>() { w = parsed; }
        } else if let Some(val) = param.strip_prefix("h=") {
            if let Ok(parsed) = val.parse::<u32>() { h = parsed; }
        } else if let Some(val) = param.strip_prefix("fps=") {
            if let Ok(parsed) = val.parse::<u32>() { fps = parsed.clamp(4, 120); }
        } else if let Some(val) = param.strip_prefix("q=") {
            if let Ok(parsed) = val.parse::<u8>() { quality = parsed.clamp(40, 92); }
        } else if let Some(val) = param.strip_prefix("seq=") {
            if let Ok(parsed) = val.parse::<u64>() { last_seq = parsed; }
        }
    }
    if token_str != MEDIA_SERVER_TOKEN.as_str() {
        let _ = socket.write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
        return false;
    }
    if source_id.is_empty() {
        let _ = socket.write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
        return false;
    }

    let origin_for_capture = cors_origin.clone();
    match tokio::task::spawn_blocking(move || commands::screen_capture::capture_bmp_http_response_with_origin(&source_id, w, h, fps, quality, last_seq, keep_alive, &origin_for_capture)).await {
        Ok(Ok(packet)) => {
            if socket.write_all(&packet).await.is_err() {
                return false;
            }
            keep_alive
        }
        Ok(Err(ref err)) if err == "minimized" => {
            let conn_hdr = if keep_alive {
                "Connection: keep-alive\r\nKeep-Alive: timeout=15"
            } else {
                "Connection: close"
            };
            let resp = format!(
                "HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: {}\r\nVary: Origin\r\nContent-Length: 0\r\n{}\r\n\r\n",
                cors_origin, conn_hdr
            );
            if socket.write_all(resp.as_bytes()).await.is_err() {
                return false;
            }
            keep_alive
        }
        _ => {
            let conn_hdr = if keep_alive {
                "Connection: keep-alive\r\nKeep-Alive: timeout=15"
            } else {
                "Connection: close"
            };
            let resp = format!(
                "HTTP/1.1 404 Not Found\r\nAccess-Control-Allow-Origin: {}\r\nVary: Origin\r\nContent-Length: 0\r\n{}\r\n\r\n",
                cors_origin, conn_hdr
            );
            let _ = socket.write_all(resp.as_bytes()).await;
            false
        }
    }
}

async fn handle_screen_frame_request(mut socket: tokio::net::TcpStream, first_msg: &str) {
    use tokio::io::AsyncReadExt;
    let wants_close = first_msg
        .lines()
        .any(|line| line.to_ascii_lowercase().starts_with("connection:") && line.to_ascii_lowercase().contains("close"));
    if !serve_single_screen_frame(&mut socket, first_msg, !wants_close).await {
        return;
    }
    let mut buf = [0u8; 4096];
    while let Ok(Ok(n)) = tokio::time::timeout(std::time::Duration::from_secs(15), socket.read(&mut buf)).await {
        if n == 0 {
            break;
        }
        let next_msg = String::from_utf8_lossy(&buf[..n]);
        if !next_msg.starts_with("GET /screen-frame") {
            break;
        }
        let close_req = next_msg
            .lines()
            .any(|line| line.to_ascii_lowercase().starts_with("connection:") && line.to_ascii_lowercase().contains("close"));
        if !serve_single_screen_frame(&mut socket, &next_msg, !close_req).await {
            break;
        }
    }
}

#[cfg(target_os = "linux")]
async fn handle_screen_mjpeg_request(mut socket: tokio::net::TcpStream, msg: &str) {
    use tokio::io::AsyncWriteExt;

    let cors_origin = validate_local_webview_origin(msg).unwrap_or_else(|_| "*".to_string());
    let query_start = match msg.find("/screen-mjpeg?") {
        Some(pos) => pos + 14,
        None => {
            let _ = socket
                .write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .await;
            return;
        }
    };
    let query_line = msg[query_start..].split_whitespace().next().unwrap_or("");
    let mut source_id = String::new();
    let mut token_str = String::new();
    let mut w: u32 = 1280;
    let mut h: u32 = 720;
    let mut fps: u32 = 60;
    let mut _quality: u8 = 66;
    for param in query_line.split('&') {
        if let Some(val) = param.strip_prefix("id=") {
            if let Ok(decoded) = urlencoding::decode(val) {
                source_id = decoded.into_owned();
            }
        } else if let Some(val) = param.strip_prefix("token=") {
            token_str = val.to_string();
        } else if let Some(val) = param.strip_prefix("w=") {
            if let Ok(parsed) = val.parse::<u32>() { w = parsed; }
        } else if let Some(val) = param.strip_prefix("h=") {
            if let Ok(parsed) = val.parse::<u32>() { h = parsed; }
        } else if let Some(val) = param.strip_prefix("fps=") {
            if let Ok(parsed) = val.parse::<u32>() { fps = parsed.clamp(4, 120); }
        } else if let Some(val) = param.strip_prefix("q=") {
            if let Ok(parsed) = val.parse::<u8>() { _quality = parsed.clamp(40, 92); }
        }
    }
    if token_str != MEDIA_SERVER_TOKEN.as_str() || source_id.is_empty() {
        let _ = socket
            .write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .await;
        return;
    }

    let header = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: multipart/x-mixed-replace; boundary=luxmcframe\r\nAccess-Control-Allow-Origin: {cors_origin}\r\nCache-Control: no-store, no-cache\r\nConnection: close\r\n\r\n"
    );
    if socket.write_all(header.as_bytes()).await.is_err() {
        return;
    }

    let mut last_seq = 0u64;
    let preview_min_gap = std::time::Duration::from_micros(1_000_000 / fps.clamp(4, 60) as u64);
    let mut last_sent = std::time::Instant::now() - preview_min_gap;
    loop {
        let src_clone = source_id.clone();
        let next = tokio::task::spawn_blocking(move || {
            commands::screen_capture::linux::wait_next_frame_preview(&src_clone, w, h, fps, last_seq)
        })
        .await;
        let Ok(Ok((bytes, mime, _engine, _fast, seq, _bfps))) = next else {
            break;
        };
        if seq == last_seq {
            continue;
        }
        last_seq = seq;
        // Keep local <img> preview smooth at up to 60 FPS so WebKitGTK paint never fights 120 FPS capture
        if last_sent.elapsed() < preview_min_gap {
            continue;
        }
        last_sent = std::time::Instant::now();
        let part_hdr = format!(
            "--luxmcframe\r\nContent-Type: {mime}\r\nContent-Length: {}\r\n\r\n",
            bytes.len()
        );
        if socket.write_all(part_hdr.as_bytes()).await.is_err()
            || socket.write_all(&bytes).await.is_err()
            || socket.write_all(b"\r\n").await.is_err()
        {
            break;
        }
    }
}

#[cfg(target_os = "linux")]
async fn handle_screen_stream_request(mut socket: tokio::net::TcpStream, msg: &str) {
    use tokio::io::AsyncWriteExt;

    let cors_origin = match validate_local_webview_origin(msg) {
        Ok(origin) => origin,
        Err(()) => {
            let _ = socket
                .write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .await;
            return;
        }
    };
    let query_start = match msg.find("/screen-stream?") {
        Some(pos) => pos + 15,
        None => {
            let _ = socket
                .write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .await;
            return;
        }
    };
    let query_line = msg[query_start..].split_whitespace().next().unwrap_or("");
    let mut source_id = String::new();
    let mut token_str = String::new();
    let mut w: u32 = 1280;
    let mut h: u32 = 720;
    let mut fps: u32 = 60;
    let mut quality: u8 = 66;
    for param in query_line.split('&') {
        if let Some(val) = param.strip_prefix("id=") {
            if let Ok(decoded) = urlencoding::decode(val) {
                source_id = decoded.into_owned();
            }
        } else if let Some(val) = param.strip_prefix("token=") {
            token_str = val.to_string();
        } else if let Some(val) = param.strip_prefix("w=") {
            if let Ok(parsed) = val.parse::<u32>() { w = parsed; }
        } else if let Some(val) = param.strip_prefix("h=") {
            if let Ok(parsed) = val.parse::<u32>() { h = parsed; }
        } else if let Some(val) = param.strip_prefix("fps=") {
            if let Ok(parsed) = val.parse::<u32>() { fps = parsed.clamp(4, 120); }
        } else if let Some(val) = param.strip_prefix("q=") {
            if let Ok(parsed) = val.parse::<u8>() { quality = parsed.clamp(40, 92); }
        }
    }
    if token_str != MEDIA_SERVER_TOKEN.as_str() || source_id.is_empty() {
        let _ = socket
            .write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .await;
        return;
    }

    let header = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nTransfer-Encoding: chunked\r\nAccess-Control-Allow-Origin: {cors_origin}\r\nVary: Origin\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n"
    );
    if socket.write_all(header.as_bytes()).await.is_err() {
        return;
    }

    // Persistent binary push stream (zero per-frame HTTP request/header/libsoup overhead!):
    // Frame packet = [u32 payload_len_le, u32 seq_le, u16 backend_fps_le, u16 engine_code_le] + payload
    let mut last_seq = 0u64;
    loop {
        let src_clone = source_id.clone();
        let next = tokio::task::spawn_blocking(move || {
            commands::screen_capture::linux::wait_next_frame(&src_clone, w, h, fps, quality, last_seq)
        })
        .await;
        let Ok(Ok((bytes, _mime, engine, _fast, seq, backend_fps))) = next else {
            break;
        };
        if seq == last_seq {
            continue;
        }
        last_seq = seq;
        let engine_code: u16 = match engine {
            "hyprland-toplevel" => 1,
            "wayland-shm" => 2,
            "x11-ffmpeg" => 3,
            "grim" => 4,
            _ => 0,
        };
        let mut frame_hdr = [0u8; 12];
        frame_hdr[0..4].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
        frame_hdr[4..8].copy_from_slice(&(seq as u32).to_le_bytes());
        frame_hdr[8..10].copy_from_slice(&backend_fps.to_le_bytes());
        frame_hdr[10..12].copy_from_slice(&engine_code.to_le_bytes());
        let chunk_len = 12 + bytes.len();
        let prefix = format!("{chunk_len:x}\r\n");
        if socket.write_all(prefix.as_bytes()).await.is_err()
            || socket.write_all(&frame_hdr).await.is_err()
            || socket.write_all(&bytes).await.is_err()
            || socket.write_all(b"\r\n").await.is_err()
        {
            break;
        }
    }
    let _ = socket.write_all(b"0\r\n\r\n").await;
}

#[cfg(not(target_os = "linux"))]
async fn handle_screen_stream_request(mut socket: tokio::net::TcpStream, _msg: &str) {
    use tokio::io::AsyncWriteExt;
    let _ = socket
        .write_all(b"HTTP/1.1 501 Not Implemented\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
        .await;
}

#[cfg(not(target_os = "linux"))]
async fn handle_screen_mjpeg_request(mut socket: tokio::net::TcpStream, _msg: &str) {
    use tokio::io::AsyncWriteExt;
    let _ = socket
        .write_all(b"HTTP/1.1 501 Not Implemented\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
        .await;
}

#[cfg(target_os = "linux")]
async fn handle_screen_audio_request(mut socket: tokio::net::TcpStream, msg: &str) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let cors_origin = match validate_local_webview_origin(msg) {
        Ok(origin) => origin,
        Err(()) => {
            let _ = socket
                .write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .await;
            return;
        }
    };

    let query_start = match msg.find("/screen-audio?") {
        Some(pos) => pos + 14,
        None => {
            let _ = socket
                .write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .await;
            return;
        }
    };
    let query_line = msg[query_start..].split_whitespace().next().unwrap_or("");
    let mut source_id = String::new();
    let mut token_str = String::new();
    for param in query_line.split('&') {
        if let Some(val) = param.strip_prefix("id=") {
            if let Ok(decoded) = urlencoding::decode(val) {
                source_id = decoded.into_owned();
            }
        } else if let Some(val) = param.strip_prefix("token=") {
            token_str = val.to_string();
        }
    }
    if token_str != MEDIA_SERVER_TOKEN.as_str() {
        let _ = socket
            .write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .await;
        return;
    }

    let resolved = tokio::task::spawn_blocking(move || {
        commands::screen_capture::linux::resolve_screen_audio_command(&source_id)
    })
    .await;

    let Ok(Ok((mut args, mode, fallback_monitor))) = resolved else {
        let resp = format!(
            "HTTP/1.1 503 Service Unavailable\r\nAccess-Control-Allow-Origin: {cors_origin}\r\nVary: Origin\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
        let _ = socket.write_all(resp.as_bytes()).await;
        return;
    };

    let headers = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nTransfer-Encoding: chunked\r\nAccess-Control-Allow-Origin: {cors_origin}\r\nAccess-Control-Expose-Headers: X-Audio-Rate, X-Audio-Channels, X-Audio-Mode\r\nVary: Origin\r\nCache-Control: no-store\r\nX-Audio-Rate: 48000\r\nX-Audio-Channels: 2\r\nX-Audio-Mode: {mode}\r\nConnection: close\r\n\r\n"
    );
    if socket.write_all(headers.as_bytes()).await.is_err() {
        return;
    }

    let mut used_fallback = false;
    loop {
        let Ok(mut child) = tokio::process::Command::new("parec")
            .args(&args)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true)
            .spawn()
        else {
            break;
        };
        let Some(mut stdout) = child.stdout.take() else {
            break;
        };
        // 3840 bytes = exact 20ms of 48kHz stereo 16-bit PCM (48000 * 2ch * 2bytes / 50)
        let mut buf = [0u8; 3840];
        let mut socket_broken = false;
        loop {
            match stdout.read(&mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    let prefix = format!("{n:x}\r\n");
                    if socket.write_all(prefix.as_bytes()).await.is_err()
                        || socket.write_all(&buf[..n]).await.is_err()
                        || socket.write_all(b"\r\n").await.is_err()
                    {
                        socket_broken = true;
                        break;
                    }
                }
            }
        }
        let _ = child.kill().await;
        let _ = child.wait().await;
        if socket_broken || used_fallback || mode != "app" {
            break;
        }
        if let Some(ref monitor) = fallback_monitor {
            used_fallback = true;
            args = vec![
                format!("--device={monitor}"),
                "--format=s16le".into(),
                "--rate=48000".into(),
                "--channels=2".into(),
                "--latency-msec=20".into(),
                "--raw".into(),
            ];
        } else {
            break;
        }
    }
    let _ = socket.write_all(b"0\r\n\r\n").await;
}

#[cfg(not(target_os = "linux"))]
async fn handle_screen_audio_request(mut socket: tokio::net::TcpStream, msg: &str) {
    use tokio::io::AsyncWriteExt;
    let cors_origin = validate_local_webview_origin(msg).unwrap_or_else(|_| "http://127.0.0.1".into());
    let resp = format!(
        "HTTP/1.1 501 Not Implemented\r\nAccess-Control-Allow-Origin: {cors_origin}\r\nVary: Origin\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    );
    let _ = socket.write_all(resp.as_bytes()).await;
}

async fn handle_cape_request(mut socket: tokio::net::TcpStream) {
    use tokio::io::AsyncWriteExt;
    let mut cape_bytes = crate::core::launcher::get_active_cape_bytes().await;
    if cape_bytes.is_empty() {
        if let Ok(db) = crate::db::shared_db().await {
            use sqlx::Row;
            if let Ok(Some(row)) = sqlx::query("SELECT cape_url FROM accounts WHERE cape_url IS NOT NULL AND cape_url != '' ORDER BY updated_at DESC LIMIT 1")
                .fetch_optional(db.pool())
                .await
            {
                if let Ok(Some(raw_cape)) = row.try_get::<Option<String>, _>("cape_url") {
                    if raw_cape.starts_with("data:image/") {
                        if let Some(pos) = raw_cape.find(',') {
                            use base64::Engine;
                            if let Ok(decoded) = base64::engine::general_purpose::STANDARD.decode(&raw_cape[pos + 1..]) {
                                cape_bytes = decoded;
                            }
                        }
                    } else if let Some(local_path) = crate::core::launcher::resolve_local_or_asset_path(&raw_cape) {
                        if let Ok(bytes) = tokio::fs::read(local_path).await {
                            cape_bytes = bytes;
                        }
                    }
                }
            }
        }
    }

    if !cape_bytes.is_empty() {
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n",
            cape_bytes.len()
        );
        let _ = socket.write_all(header.as_bytes()).await;
        let _ = socket.write_all(&cape_bytes).await;
    } else {
        let header = "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        let _ = socket.write_all(header.as_bytes()).await;
    }
    let _ = socket.flush().await;
}

#[cfg(target_os = "linux")]
fn ensure_linux_desktop_integration() {
    let Some(base_dirs) = directories::BaseDirs::new() else { return; };
    let data_dir = base_dirs.data_dir();

    let icons_512_dir = data_dir.join("icons/hicolor/512x512/apps");
    let icons_128_dir = data_dir.join("icons/hicolor/128x128/apps");
    let icons_64_dir = data_dir.join("icons/hicolor/64x64/apps");
    let icons_32_dir = data_dir.join("icons/hicolor/32x32/apps");
    let pixmaps_dir = data_dir.join("pixmaps");
    let apps_dir = data_dir.join("applications");

    let _ = std::fs::create_dir_all(&icons_512_dir);
    let _ = std::fs::create_dir_all(&icons_128_dir);
    let _ = std::fs::create_dir_all(&icons_64_dir);
    let _ = std::fs::create_dir_all(&icons_32_dir);
    let _ = std::fs::create_dir_all(&pixmaps_dir);
    let _ = std::fs::create_dir_all(&apps_dir);

    let icon_512_bytes = include_bytes!("../icons/icon.png");
    let icon_128_bytes = include_bytes!("../icons/128x128.png");
    let icon_64_bytes = include_bytes!("../icons/64x64.png");
    let icon_32_bytes = include_bytes!("../icons/32x32.png");

    let _ = std::fs::write(icons_512_dir.join("luxmc.png"), icon_512_bytes);
    let _ = std::fs::write(icons_128_dir.join("luxmc.png"), icon_128_bytes);
    let _ = std::fs::write(icons_64_dir.join("luxmc.png"), icon_64_bytes);
    let _ = std::fs::write(icons_32_dir.join("luxmc.png"), icon_32_bytes);
    let _ = std::fs::write(pixmaps_dir.join("luxmc.png"), icon_512_bytes);

    let exe_path = if let Ok(appimage) = std::env::var("APPIMAGE") {
        appimage
    } else if let Ok(p) = std::env::current_exe() {
        p.to_string_lossy().to_string()
    } else {
        "luxmc".to_string()
    };

    let desktop_content = format!(
        "[Desktop Entry]\n\
        Name=Luxmc\n\
        GenericName=Minecraft Launcher\n\
        Comment=Linux-first Minecraft launcher\n\
        Exec=\"{}\" %u\n\
        Icon=luxmc\n\
        Terminal=false\n\
        Type=Application\n\
        Categories=Game;ActionGame;AdventureGame;\n\
        MimeType=x-scheme-handler/luxmc;\n\
        StartupWMClass=luxmc\n\
        StartupNotify=true\n\
        Keywords=minecraft;launcher;luxmc;modpack;optifine;fabric;forge;neoforge;\n",
        exe_path
    );

    let _ = std::fs::remove_file(apps_dir.join("io.github.luxmc.Luxmc.desktop"));
    let _ = std::fs::remove_file(apps_dir.join("luxmc-handler.desktop"));
    let _ = std::fs::remove_file(apps_dir.join("luxmc-debug-handler.desktop"));

    if let Some(desktop) = ["luxmc.desktop", "Luxmc.desktop"].into_iter().find(|name| {
        ["/usr/share/applications", "/usr/local/share/applications"].iter().any(|base| std::path::Path::new(base).join(name).is_file())
    }) {
        let _ = std::fs::remove_file(apps_dir.join("luxmc.desktop"));
        let _ = std::process::Command::new("update-desktop-database").arg(&apps_dir).output();
        let _ = std::process::Command::new("xdg-mime").args(["default", desktop, "x-scheme-handler/luxmc"]).output();
        return;
    }

    let _ = std::fs::write(apps_dir.join("luxmc.desktop"), &desktop_content);

    let _ = std::process::Command::new("update-desktop-database").arg(&apps_dir).output();
    let _ = std::process::Command::new("xdg-mime").args(["default", "luxmc.desktop", "x-scheme-handler/luxmc"]).output();
    let _ = std::process::Command::new("gtk-update-icon-cache").args(["-f", "-t", &data_dir.join("icons/hicolor").to_string_lossy()]).output();
}

#[cfg(target_os = "linux")]
fn configure_webview_permissions_and_media(window: &tauri::WebviewWindow) {
    let _ = window.with_webview(|_| {
        #[repr(C)]
        struct GList {
            data: *mut std::ffi::c_void,
            next: *mut GList,
            prev: *mut GList,
        }

        extern "C" {
            fn gtk_window_list_toplevels() -> *mut GList;
            fn gtk_container_get_type() -> usize;
            fn gtk_container_get_children(container: *mut std::ffi::c_void) -> *mut GList;
            fn g_list_free(list: *mut GList);
            fn g_type_check_instance_is_a(
                instance: *mut std::ffi::c_void,
                iface_type: usize,
            ) -> i32;
            fn g_object_class_find_property(
                oclass: *mut std::ffi::c_void,
                property_name: *const std::ffi::c_char,
            ) -> *mut std::ffi::c_void;
            fn g_object_set(
                object: *mut std::ffi::c_void,
                first_property_name: *const std::ffi::c_char,
                ...
            );
            fn g_object_get_data(
                object: *mut std::ffi::c_void,
                key: *const std::ffi::c_char,
            ) -> *mut std::ffi::c_void;
            fn g_object_set_data(
                object: *mut std::ffi::c_void,
                key: *const std::ffi::c_char,
                data: *mut std::ffi::c_void,
            );
            fn g_signal_connect_data(
                instance: *mut std::ffi::c_void,
                detailed_signal: *const std::ffi::c_char,
                c_handler: *const std::ffi::c_void,
                data: *mut std::ffi::c_void,
                destroy_data: *mut std::ffi::c_void,
                connect_flags: i32,
            ) -> usize;
            fn webkit_web_view_get_type() -> usize;
            fn webkit_web_view_get_settings(
                web_view: *mut std::ffi::c_void,
            ) -> *mut std::ffi::c_void;
            fn webkit_settings_set_hardware_acceleration_policy(
                settings: *mut std::ffi::c_void,
                policy: i32,
            );
            fn webkit_user_media_permission_request_get_type() -> usize;
            fn webkit_device_info_permission_request_get_type() -> usize;
            fn webkit_permission_request_allow(request: *mut std::ffi::c_void);
        }

        extern "C" fn on_webkit_permission_request(
            _view: *mut std::ffi::c_void,
            request: *mut std::ffi::c_void,
            _data: *mut std::ffi::c_void,
        ) -> i32 {
            if request.is_null() {
                return 0;
            }
            unsafe {
                let is_media = g_type_check_instance_is_a(
                    request,
                    webkit_user_media_permission_request_get_type(),
                ) != 0
                    || g_type_check_instance_is_a(
                        request,
                        webkit_device_info_permission_request_get_type(),
                    ) != 0;
                if is_media {
                    webkit_permission_request_allow(request);
                    return 1;
                }
            }
            0
        }

        unsafe fn visit_widget(widget: *mut std::ffi::c_void) {
            if widget.is_null() {
                return;
            }
            if g_type_check_instance_is_a(widget, webkit_web_view_get_type()) != 0 {
                let settings = webkit_web_view_get_settings(widget);
                if !settings.is_null() {
                    let oclass = *(settings as *const *mut std::ffi::c_void);
                    if !oclass.is_null() {
                        for prop in [
                            b"enable-media-stream\0".as_ptr(),
                            b"enable-webrtc\0".as_ptr(),
                            b"enable-webaudio\0".as_ptr(),
                            b"enable-media\0".as_ptr(),
                            b"enable-media-capabilities\0".as_ptr(),
                            b"enable-webgl\0".as_ptr(),
                            b"enable-smooth-scrolling\0".as_ptr(),
                            b"enable-accelerated-2d-canvas\0".as_ptr(),
                        ] {
                            if !g_object_class_find_property(
                                oclass,
                                prop as *const std::ffi::c_char,
                            )
                            .is_null()
                            {
                                g_object_set(
                                    settings,
                                    prop as *const std::ffi::c_char,
                                    1i32,
                                    std::ptr::null::<std::ffi::c_void>(),
                                );
                            }
                        }
                        for prop in [
                            b"media-playback-requires-user-gesture\0".as_ptr(),
                        ] {
                            if !g_object_class_find_property(
                                oclass,
                                prop as *const std::ffi::c_char,
                            )
                            .is_null()
                            {
                                g_object_set(
                                    settings,
                                    prop as *const std::ffi::c_char,
                                    0i32,
                                    std::ptr::null::<std::ffi::c_void>(),
                                );
                            }
                        }
                    }
                    webkit_settings_set_hardware_acceleration_policy(settings, 1);
                }
                let key = b"luxmc-perm-hooked\0".as_ptr() as *const std::ffi::c_char;
                if g_object_get_data(widget, key).is_null() {
                    g_object_set_data(widget, key, 1usize as *mut std::ffi::c_void);
                    g_signal_connect_data(
                        widget,
                        b"permission-request\0".as_ptr() as *const std::ffi::c_char,
                        on_webkit_permission_request as *const std::ffi::c_void,
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                        0,
                    );
                }
            }
            if g_type_check_instance_is_a(widget, gtk_container_get_type()) != 0 {
                let children = gtk_container_get_children(widget);
                let mut cur = children;
                while !cur.is_null() {
                    visit_widget((*cur).data);
                    cur = (*cur).next;
                }
                if !children.is_null() {
                    g_list_free(children);
                }
            }
        }

        unsafe {
            let toplevels = gtk_window_list_toplevels();
            let mut cur = toplevels;
            while !cur.is_null() {
                visit_widget((*cur).data);
                cur = (*cur).next;
            }
            if !toplevels.is_null() {
                g_list_free(toplevels);
            }
        }
    });
}

#[cfg(windows)]
fn clear_stale_webview2_mic_denial() {
    let Ok(local_app) = std::env::var("LOCALAPPDATA") else { return; };
    let prefs_path = std::path::PathBuf::from(local_app)
        .join("io.github.luxmc.Luxmc")
        .join("EBWebView")
        .join("Default")
        .join("Preferences");
    let Ok(raw) = std::fs::read_to_string(&prefs_path) else { return; };
    let Ok(mut json) = serde_json::from_str::<serde_json::Value>(&raw) else { return; };
    let mut changed = false;
    if let Some(exceptions) = json
        .pointer_mut("/profile/content_settings/exceptions")
        .and_then(|v| v.as_object_mut())
    {
        for key in ["media_stream_mic", "media_stream_camera"] {
            if exceptions.remove(key).is_some() {
                changed = true;
            }
        }
    }
    if changed {
        if let Ok(updated) = serde_json::to_string(&json) {
            let _ = std::fs::write(&prefs_path, updated);
        }
    }
}

#[cfg(windows)]
fn configure_webview_permissions_and_media(window: &tauri::WebviewWindow) {
    clear_stale_webview2_mic_denial();
    let _ = window.with_webview(|webview| unsafe {
        use webview2_com::Microsoft::Web::WebView2::Win32::{
            COREWEBVIEW2_PERMISSION_KIND_CAMERA, COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ,
            COREWEBVIEW2_PERMISSION_KIND_MICROPHONE, COREWEBVIEW2_PERMISSION_STATE_ALLOW,
        };
        use webview2_com::PermissionRequestedEventHandler;
        let setup = || -> windows::core::Result<()> {
            let core = webview.controller().CoreWebView2()?;
            let handler = PermissionRequestedEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    let mut kind = Default::default();
                    if args.PermissionKind(&mut kind).is_ok()
                        && (kind == COREWEBVIEW2_PERMISSION_KIND_MICROPHONE
                            || kind == COREWEBVIEW2_PERMISSION_KIND_CAMERA
                            || kind == COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ)
                    {
                        let _ = args.SetState(COREWEBVIEW2_PERMISSION_STATE_ALLOW);
                    }
                }
                Ok(())
            }));
            let mut token = 0;
            core.add_PermissionRequested(&handler, &mut token)?;
            Ok(())
        };
        if let Err(error) = setup() {
            tracing::warn!(%error, "WebView2 permission handler unavailable");
        }
    });
}

#[cfg(not(any(target_os = "linux", windows)))]
fn configure_webview_permissions_and_media(_window: &tauri::WebviewWindow) {}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub async fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn,launch=info,launch_timing=info,launch-timing=info")),
        )
        .with_target(false)
        .with_ansi(false)
        .with_writer(crate::core::launch_log::LaunchTimingTee::new())
        .init();

    if crate::core::mods::curseforge::api_key().is_some() {
        tracing::info!("CurseForge API: enabled");
    } else {
        tracing::warn!("CurseForge API: disabled (no API key found)");
    }

    if let Err(e) = db::shared_db().await {
        tracing::error!(error = %e, "failed to initialise database");
    }

    let initial_settings = commands::settings::settings_get().await.unwrap_or_default();
    set_close_to_tray(initial_settings.get("closeToTray").and_then(serde_json::Value::as_bool).unwrap_or(true));
    let tray_language = initial_settings.get("language").and_then(serde_json::Value::as_str).unwrap_or("pt-BR").to_string();
    let application = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_deep_link::init())
        .manage(commands::deep_links::PendingLinks::default())
        .setup(move |app| {
            tauri::async_runtime::spawn(commands::site_session::serve());
            if let Err(error) = setup_tray(app, &tray_language) { tracing::warn!(%error, "System tray unavailable"); }
            #[cfg(target_os = "linux")]
            {
                extern "C" {
                    fn g_set_prgname(prgname: *const std::ffi::c_char);
                    fn g_set_application_name(application_name: *const std::ffi::c_char);
                }
                unsafe {
                    g_set_prgname(b"luxmc\0".as_ptr() as *const _);
                    g_set_application_name(b"Luxmc\0".as_ptr() as *const _);
                }
                std::thread::spawn(ensure_linux_desktop_integration);
            }

            let handle = app.handle().clone();
            app.deep_link().on_open_url(move |event| {
                commands::deep_links::enqueue(&handle, event.urls().into_iter().map(|url| url.to_string()).collect());
            });
            if let Some(urls) = app.deep_link().get_current()? {
                commands::deep_links::enqueue(app.handle(), urls.into_iter().map(|url| url.to_string()).collect());
            }
            #[cfg(target_os = "windows")]
            if let Err(error) = app.deep_link().register_all() {
                tracing::warn!(%error, "Não foi possível registrar luxmc://");
            }
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.maximize();
                if let Some(icon) = app.default_window_icon() {
                    let _ = window.set_icon(icon.clone());
                }
                configure_webview_permissions_and_media(&window);
            }

            let handle_overlay = app.handle().clone();
            let media_listener = std::net::TcpListener::bind(("127.0.0.1", 49152))
                .or_else(|error| {
                    tracing::warn!(%error, "Porta 49152 ocupada; escolhendo uma porta livre para mídia");
                    std::net::TcpListener::bind(("127.0.0.1", 0))
                });
            match media_listener {
                Ok(listener) => {
                    listener.set_nonblocking(true)?;
                    let port = listener.local_addr()?.port();
                    MEDIA_SERVER_PORT.store(port, Ordering::Relaxed);
                    tauri::async_runtime::spawn(async move {
                        let listener = match tokio::net::TcpListener::from_std(listener) {
                            Ok(listener) => listener,
                            Err(error) => {
                                MEDIA_SERVER_PORT.store(0, Ordering::Relaxed);
                                tracing::error!(%error, "Falha ao iniciar o servidor de mídia");
                                return;
                            }
                        };
                        let connections = std::sync::Arc::new(tokio::sync::Semaphore::new(32));
                        while let Ok((mut socket, _)) = listener.accept().await {
                            let _ = socket.set_nodelay(true);
                            let Ok(permit) = connections.clone().try_acquire_owned() else { continue; };
                            let overlay_ref = handle_overlay.clone();
                            tokio::spawn(async move {
                                let _permit = permit;
                                use tokio::io::AsyncReadExt;
                                let mut buf = [0u8; 4096];
                                if let Ok(Ok(n)) = tokio::time::timeout(std::time::Duration::from_secs(5), socket.read(&mut buf)).await {
                                    let msg = String::from_utf8_lossy(&buf[..n]);
                                    if msg.starts_with("GET /media") {
                                        let _ = tokio::time::timeout(std::time::Duration::from_secs(120), handle_media_request(socket, &msg)).await;
                                    } else if msg.starts_with("GET /screen-frame") {
                                        handle_screen_frame_request(socket, &msg).await;
                                    } else if msg.starts_with("GET /screen-mjpeg") {
                                        handle_screen_mjpeg_request(socket, &msg).await;
                                    } else if msg.starts_with("GET /screen-stream") {
                                        handle_screen_stream_request(socket, &msg).await;
                                    } else if msg.starts_with("GET /screen-audio") {
                                        handle_screen_audio_request(socket, &msg).await;
                                    } else if msg.starts_with("GET ")
                                        && (msg.contains("/cape") || msg.contains("/optifine") || msg.contains("luxmc_cape") || msg.contains("/capes/"))
                                    {
                                        handle_cape_request(socket).await;
                                    } else if msg.trim() == "TOGGLE" && crate::core::launcher::get_active_game_pid() > 0 {
                                        crate::commands::system::trigger_overlay_toggle(&overlay_ref);
                                    }
                                }
                            });
                        }
                    });
                }
                Err(error) => {
                    tracing::error!(%error, "Nenhuma porta local disponível para o servidor de mídia");
                }
            }


            Ok(())
        })
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .manage(AppState::default())
        .on_window_event(|window, event| {
            if window.label() == "main" && ((CLOSE_TO_TRAY.load(Ordering::Relaxed) && TRAY_AVAILABLE.load(Ordering::Relaxed)) || crate::core::launcher::get_active_game_pid() > 0) {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    if window.hide().is_ok() { api.prevent_close(); crate::core::native_rust::trim_memory_native(); }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            network::virtual_lan::virtual_lan_install,
            network::virtual_lan::virtual_lan_connect,
            network::virtual_lan::virtual_lan_status,
            network::virtual_lan::virtual_lan_stop,
            network::virtual_world::virtual_lan_worlds,
            network::virtual_world::virtual_lan_prepare_world,
            network::virtual_world::virtual_lan_world_port,
            network::p2p_tunnel::host_world,
            network::p2p_tunnel::join_world,
            network::p2p_tunnel::stop_session,
            network::p2p_tunnel::tunnel_status,
            network::p2p_tunnel::tunnel_save_server,
            network::p2p_tunnel::tunnel_kick_member,
            network::p2p_tunnel::tunnel_set_locked,
            network::p2p_tunnel::tunnel_refresh_invitation,
            commands::mesh::mesh_status,
            commands::mesh::mesh_ping,
            commands::audio::audio_output_devices,
            commands::audio::audio_set_output_device,
            commands::deep_links::deep_links_take,
            commands::deep_links::open_portal,
            commands::skins::minecraft_uuid,
            commands::social::social_request,
            commands::social_presence::social_presence_start,
            commands::social_presence::social_presence_stop,
            commands::news::minecraft_news,
            commands::system::ping,
            commands::system::app_restart,
            commands::system::app_data_directory,
            commands::system::app_open_data_directory,
            commands::system::app_info,
            commands::system::app_system_locale,
            commands::system::app_init,
            commands::system::get_system_specs,
            commands::system::network_throughput_sample,
            commands::system::system_resource_sample,
            commands::system::client_overlay_close,
            commands::system::util_image_data_url,
            media_server_port,
            media_server_token,
            commands::env::env_check,
            commands::settings::settings_get,
            commands::settings::settings_set,
            commands::settings::settings_set_concurrent_downloads,
            commands::telemetry::telemetry_report,
            commands::auth::auth_begin,
            commands::auth::auth_complete,
            commands::auth::auth_login,
            commands::auth::auth_refresh,
            commands::auth::auth_accounts,
            commands::auth::auth_switch_account,
            commands::auth::auth_remove,
            commands::auth::auth_dev_login,
            commands::auth::auth_offline_login,
            commands::auth::auth_rename_offline,
            commands::lux_account::lux_account_login,
            commands::lux_account::lux_account_sync,
            commands::lux_account::lux_account_logout,
            commands::membership::membership_request,
            commands::auth::auth_get_client_id,
            commands::auth::auth_get_tenant_id,
            commands::auth::auth_set_client_id,
            commands::auth::auth_change_skin,
            commands::auth::auth_save_appearance,
            commands::auth::auth_restore_microsoft,
            commands::auth::auth_resolve_texture,
            commands::auth::auth_read_local_texture,
            commands::auth::auth_read_local_image,
            commands::wallpaper::wallpaper_prepare_video,
            commands::wallpaper::wallpaper_import,
            commands::wallpaper::wallpaper_prepare_poster,
            commands::instance_lab::instance_capsule_create,
            commands::instance_lab::instance_capsules_list,
            commands::instance_lab::instance_capsule_restore,
            commands::instance_lab::instance_isolation_status,
            commands::instance_lab::instance_isolation_start,
            commands::instance_lab::instance_isolation_report,
            commands::instance_lab::instance_isolation_restore,
            commands::instance_lab::instance_benchmarks_list,
            commands::instance_lab::instance_benchmark_import,
            commands::auth::auth_set_account_cape,
            commands::profiles::profiles_list,
            commands::profiles::profiles_get,
            commands::profiles::profiles_create,
            commands::profiles::profiles_update,
            commands::profiles::profiles_delete,
            commands::instances::instances_list,
            commands::instances::instances_duplicate,
            commands::instances::instances_open_folder,
            commands::instances::instances_screenshots,
            commands::instances::screenshot_delete,
            commands::instances::screenshots_open_folder,
            commands::versions::versions_list,
            commands::versions::versions_detail,
            commands::versions::versions_download,
            commands::versions::versions_check_installed,
            commands::versions::versions_cache_list,
            commands::launch::launch_game,
            commands::launch::game_launch_status,
            commands::launch::active_game_metrics,
            commands::launch::launch_session_status,
            commands::launch::cancel_launch,
            commands::launch::stop_game,
            commands::loaders::loaders_versions,
            commands::mods::mods_search,
            commands::mods::catalog_servers_search,
            commands::mods::mods_open_catalog,
            commands::mods::mods_search_typed,
            commands::mods::mods_versions,
            commands::mods::mods_version_history,
            commands::mods::mods_project_details,
            commands::mods::mods_changelog,
            commands::experience::owner_tools,
            commands::mods::mods_list,
            commands::mods::mods_install,
            commands::mods::mods_plugin_servers,
            commands::mods::mods_install_with_deps,
            commands::mods::mods_remove,
            commands::mods::mods_check_updates,
            commands::mods::mods_update,
            commands::mods::mods_find_duplicates,
            commands::mods::mods_resolve_duplicates,
            commands::mods::mods_rollback_snapshot,
            commands::mods::mods_rollback_status,
            commands::mods::mods_rollback_restore,
            commands::mods::mods_download_to_temp,
            commands::mods::curseforge_status,
            commands::mods::curseforge_get_key,
            commands::mods::curseforge_set_key,
            commands::mods::curseforge_remove_key,
            commands::mods::curseforge_validate_key,
            commands::mods::mods_resolve_names,
            commands::mods::mods_resolve_icons,
            commands::instances::instance_import_modpack,
            commands::instances::instance_import_ftb,
            commands::instances::instance_import_atlauncher,
            commands::instances::instance_import_technic,
            commands::instances::instance_repair_modpack,
            commands::instances::instance_cancel_import,
            commands::instances::instance_begin_import,
            commands::instances::instance_end_import,
            commands::instances::instance_import_mrpack,
            commands::instances::instance_health_check,
            commands::instances::instance_file_tree,
            commands::instances::instance_sync_mod_count,
            commands::content_icons::instance_content_icons,
            commands::instances::instance_file_read,
            commands::instances::instance_file_write,
            commands::instances::instance_file_delete,
            commands::instances::instance_export,
            commands::instances::instance_set_notes,
            commands::instances::instance_set_favorite,
            commands::instances::instance_worlds_list,
            commands::instances::instance_world_delete,
            commands::instances::instance_world_import,
            commands::instances::instance_mod_toggle,
            commands::instances::instance_mod_delete,
            commands::instances::instance_mod_add,
            commands::instances::instance_mod_add_bytes,
            commands::instances::instance_mods_open_folder,
            commands::instances::instance_pack_add,
            commands::instances::instance_pack_delete,
            commands::instances::instance_pack_open_folder,
            commands::instances::instance_install_quick_pack,
            commands::launch_logs::launch_logs_list,
            commands::launch_logs::launch_logs_get,
            commands::launch_logs::launch_logs_search,
            commands::launch_logs::launch_logs_clear,
            commands::launch_log_session::launch_log_open,
            commands::launch_log_session::launch_log_append,
            commands::launch_log_session::launch_log_append_batch,
            commands::launch_log_session::launch_log_close,
            commands::instance_tools::jvm_args_validate,
            commands::instance_tools::java_runtime_status,
            commands::doctor::crash_doctor_diagnose,
            commands::doctor::crash_report_build,
            commands::doctor::doctor_instance_readiness,
            commands::doctor::doctor_repair_all,
            commands::instance_tools::crash_summary,
            commands::instance_tools::share_log_mclogs,
            commands::instance_tools::instance_export_zip,
            commands::instance_tools::instance_export_share_code,
            commands::instance_tools::instance_import_share_code,
            commands::instance_tools::instance_backup_saves,
            commands::instance_tools::instance_restore_saves,
            commands::instance_tools::instance_repair,
            commands::instance_tools::instance_disk_usage,
            commands::instance_tools::version_repair,
            commands::storage::storage_list_drives,
            commands::storage::storage_download_root,
            commands::storage::storage_set_download_root,
            commands::storage::storage_reset_download_root,
            commands::storage::storage_breakdown,
            commands::storage::storage_full_report,
            commands::storage::storage_clear_logs,
            commands::storage::storage_clear_cache,
            commands::storage::storage_optimize,
            commands::storage::storage_open_path,
            commands::storage::storage_delete_instance,
            commands::changelog::changelog_get,
            commands::instance_icons::storage_total,
            commands::instance_icons::directory_exists,
            commands::instance_icons::ensure_directory,
            commands::instance_icons::read_text_file,
            commands::instance_icons::write_text_file,
            commands::instance_icons::delete_file_or_dir,
            commands::servers::server_ping,
            commands::local_servers::local_server_list,
            commands::local_servers::local_server_manage,
            commands::local_servers::local_server_create,
            commands::local_servers::local_server_update,
            commands::local_servers::local_server_start,
            commands::local_servers::local_server_stop,
            commands::local_servers::local_server_telemetry,
            commands::local_servers::local_server_console,
            commands::local_servers::local_server_open_folder,
            commands::local_servers::local_server_share,
            commands::local_servers::local_server_share_existing,
            commands::servers::server_add,
            commands::servers::server_list,
            commands::servers::server_remove,
            commands::servers::server_favorites_list,
            commands::servers::server_favorite,
            commands::p2p::p2p_get_local_info,
            commands::p2p::p2p_get_host_link,
            commands::p2p::p2p_start_listener,
            commands::p2p::p2p_send_message,
            commands::discord::discord_set_activity,
            commands::discord::discord_clear_activity,
            commands::optimizer::optimizer_get_flags,
            commands::optimizer::optimizer_get_perf_pack,
            commands::optimizer::optimizer_install_perf_pack,
            commands::optimizer::optimizer_detect_gpu,
            commands::optimizer::optimizer_trim_memory,
            commands::optimizer::optimizer_native_cpu_profile,
            commands::instances::instance_world_snapshot_create,
            commands::instances::instance_world_snapshots_list,
            commands::instances::instance_world_snapshot_restore,
            commands::instances::instance_world_snapshot_delete,
            commands::instances::instance_world_inspect_region,
            commands::instances::upnp_open_port,
            commands::instances::upnp_close_port,
            commands::importer::importer_detect_launchers,
            commands::importer::importer_inspect_directory,
            commands::importer::importer_execute_import,
            commands::death_tracker::death_tracker_get_last_death,
            commands::shield::instance_shield_scan,
            commands::plugins::plugins_clear_cover,
            commands::plugins::plugins_cover,
            commands::plugins::plugins_create,
            commands::plugins::plugins_publish,
            commands::plugins::plugins_set_cover,
            commands::plugins::plugins_install,
            commands::plugins::plugins_install_local,
            commands::plugins::plugins_list,
            commands::plugins::plugins_open_folder,
            commands::plugins::plugins_registry,
            commands::plugins::plugins_rescan,
            commands::plugins::plugins_script,
            commands::plugins::plugins_set_enabled,
            commands::plugins::plugins_source,
            commands::plugins::plugins_update_source,
            commands::plugins::plugins_uninstall,

            commands::options_editor::instance_options_get,
            commands::options_editor::instance_options_set,
            commands::options_editor::instance_config_read,
            commands::options_editor::instance_config_list,
            commands::options_editor::instance_config_write,
            commands::updater::app_perform_update,
            commands::updater::app_update_environment,
            commands::skins::skins_list,
            commands::namemc::namemc_open_picker,
            commands::namemc::namemc_open_cape_picker,
            commands::namemc::namemc_close_picker,
            commands::namemc::namemc_import_skin,
            commands::namemc::namemc_import_cape,
            commands::skins::skins_save,
            commands::skins::skins_delete,
            commands::skins::skins_import_file,
            commands::skins::capes_list,
            commands::skins::capes_save,
            commands::skins::capes_delete,
            commands::skins::gaming_stats_get,
            commands::skins::gaming_stats_save,
            commands::teamwork_preview::teamwork_preview,
            commands::java::java_scan,
            commands::java::java_install,
            commands::java::java_uninstall,
            commands::dep_checker::mods_check_missing_deps,
            commands::dep_checker::mods_install_missing_deps,
            commands::modpack_update::modpack_check_update,
            commands::modpack_update::modpack_version_diff,
            commands::modpack_update::modpack_update_atomic,
            commands::doctor::doctor_check_instance_conflicts,
            commands::modpack_export::instance_export_modpack,
            commands::keybinds::keybinds_list,
            commands::keybinds::keybinds_update,
            commands::experience::modpack_validate,
            commands::experience::instance_compatibility,
            commands::experience::verify_pack_download,
            commands::experience::discard_pack_download,
            commands::world_backup::world_backup_delete,
            commands::world_backup::world_restore,
            commands::experience::performance_history,
            commands::studio::dependency_graph,
            commands::studio::pc_recommendations,
            commands::studio::launcher_resource_sample,
            commands::studio::instance_pack_reference,
            commands::studio::instance_link_pack,
            commands::studio::pack_reference_version,
            commands::studio::room_prepare_instance,
            network::p2p_tunnel::coordination::tunnel_room_recipe,
            network::p2p_tunnel::coordination::tunnel_set_preparation,
            commands::experience::support_report,
            commands::experience::support_report_export,
            commands::experience::theme_export,
            commands::experience::theme_import,
            commands::world_backup::instance_backup_world,
            commands::world_backup::instance_list_world_backups,
            commands::world_backup::world_backup_settings_get,
            commands::world_backup::world_backup_settings_set,
            commands::world_backup::instance_backup_all_worlds,
            commands::update_all::instances_update_scan,
            commands::update_all::instances_update_apply,
            commands::p2p::p2p_scan_lan_worlds,
            commands::screen_capture::screen_capture_sources,
            commands::screen_capture::screen_capture_hide_indicator,
        ])
        .build(tauri::generate_context!())
        .expect("error while running tauri application");
    static STOPPING_SERVERS: AtomicBool = AtomicBool::new(false);
    application.run(|handle, event| {
        if let tauri::RunEvent::ExitRequested { api, code, .. } = event {
            if commands::local_servers::has_active() {
                api.prevent_exit();
                if !STOPPING_SERVERS.swap(true, Ordering::AcqRel) {
                    let handle = handle.clone();
                    tauri::async_runtime::spawn(async move {
                        match commands::local_servers::shutdown().await {
                            Ok(()) => handle.exit(code.unwrap_or(0)),
                            Err(error) => { tracing::error!(%error, "Local server shutdown incomplete"); STOPPING_SERVERS.store(false, Ordering::Release); }
                        }
                    });
                }
            }
        }
    });
}
