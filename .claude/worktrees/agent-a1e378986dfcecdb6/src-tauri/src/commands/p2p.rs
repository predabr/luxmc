use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use std::net::UdpSocket;
use tauri::Emitter;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

const DEFAULT_P2P_PORT: u16 = 25575;
const MAX_MESSAGE_SIZE: usize = 4096;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct P2PMessagePayload {
    pub sender: String,
    pub text: String,
    pub timestamp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct P2PConnectionInfo {
    pub ip: String,
    pub port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostLinkInfo {
    pub local_ip: String,
    pub public_ip: Option<String>,
    pub port: u16,
    pub share_link: String,
    pub direct_address: String,
    pub public_address: Option<String>,
    pub share_code: String,
    pub motd: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredLanWorld {
    pub motd: String,
    pub port: u16,
    pub host: String,
}

#[tauri::command]
pub async fn p2p_scan_lan_worlds() -> AppResult<Vec<DiscoveredLanWorld>> {
    use std::net::Ipv4Addr;

    let multicast_addr = Ipv4Addr::new(224, 0, 2, 60);
    let socket = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::DGRAM, Some(socket2::Protocol::UDP))?;
    socket.set_reuse_address(true)?;
    socket.bind(&std::net::SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 4445).into())?;
    socket.join_multicast_v4(&multicast_addr, &Ipv4Addr::UNSPECIFIED)?;
    for interface in crate::network::lan_advertiser::interfaces() { let _ = socket.join_multicast_v4(&multicast_addr, &interface); }
    socket.set_nonblocking(true)?;
    let socket = tokio::net::UdpSocket::from_std(socket.into())?;

    let mut worlds = Vec::new();
    let mut buf = [0u8; 1024];

    let end_time = tokio::time::Instant::now() + std::time::Duration::from_millis(2200);
    while tokio::time::Instant::now() < end_time {
        let remaining = end_time.saturating_duration_since(tokio::time::Instant::now());
        if let Ok(Ok((len, src))) = tokio::time::timeout(remaining, socket.recv_from(&mut buf)).await {
            let msg = String::from_utf8_lossy(&buf[..len]);
            if let (Some(motd_start), Some(motd_end)) = (msg.find("[MOTD]"), msg.find("[/MOTD]")) {
                let Some(motd) = msg.get(motd_start + 6..motd_end) else { continue; };
                let motd = motd.to_string();
                if let (Some(ad_start), Some(ad_end)) = (msg.find("[AD]"), msg.find("[/AD]")) {
                    let Some(port_str) = msg.get(ad_start + 4..ad_end) else { continue; };
                    if let Ok(port) = port_str.parse::<u16>() {
                        let host = src.ip().to_string();
                        if !worlds.iter().any(|w: &DiscoveredLanWorld| w.port == port && w.host == host) {
                            worlds.push(DiscoveredLanWorld { motd, port, host });
                        }
                    }
                }
            }
        } else {
            break;
        }
    }

    Ok(worlds)
}

#[tauri::command]
pub async fn p2p_get_host_link(port: Option<u16>) -> AppResult<HostLinkInfo> {
    let target_port = port.unwrap_or(25565);
    let local_ip = match UdpSocket::bind("0.0.0.0:0") {
        Ok(socket) => match socket.connect("8.8.8.8:80") {
            Ok(_) => match socket.local_addr() {
                Ok(addr) => addr.ip().to_string(),
                Err(_) => "127.0.0.1".to_string(),
            },
            Err(_) => "127.0.0.1".to_string(),
        },
        Err(_) => "127.0.0.1".to_string(),
    };

    let direct_address = format!("{}:{}", local_ip, target_port);

    let public_ip = match crate::state::shared_http()
        .get("https://api.ipify.org")
        .timeout(std::time::Duration::from_secs(2))
        .send()
        .await
    {
        Ok(resp) if resp.status().is_success() => {
            resp.text().await.ok().map(|s| s.trim().to_string())
        }
        _ => None,
    };

    let public_address = public_ip.as_ref().map(|pip| format!("{}:{}", pip, target_port));
    let share_addr = public_address.clone().unwrap_or_else(|| direct_address.clone());
    let share_link = format!("luxmc://join/{}", share_addr);

    let share_code = share_addr;

    Ok(HostLinkInfo {
        local_ip,
        public_ip,
        port: target_port,
        share_link,
        direct_address,
        public_address,
        share_code,
        motd: Some("Mundo do Amigo no Luxmc".into()),
    })
}

#[tauri::command]
pub fn p2p_get_local_info() -> AppResult<P2PConnectionInfo> {
    let ip = match UdpSocket::bind("0.0.0.0:0") {
        Ok(socket) => match socket.connect("8.8.8.8:80") {
            Ok(_) => match socket.local_addr() {
                Ok(addr) => addr.ip().to_string(),
                Err(_) => "127.0.0.1".to_string(),
            },
            Err(_) => "127.0.0.1".to_string(),
        },
        Err(_) => "127.0.0.1".to_string(),
    };

    Ok(P2PConnectionInfo {
        ip,
        port: DEFAULT_P2P_PORT,
    })
}

static LISTENER_INITIALIZED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

fn is_allowed_lan_peer(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(v4) => {
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || (v4.octets()[0] == 100 && (v4.octets()[1] & 0b1100_0000) == 0b0100_0000)
        }
        std::net::IpAddr::V6(v6) => {
            v6.is_loopback()
                || (v6.segments()[0] & 0xfe00) == 0xfc00
                || (v6.segments()[0] & 0xffc0) == 0xfe80
        }
    }
}

pub async fn p2p_start_listener_core(app: Option<tauri::AppHandle>) -> AppResult<bool> {
    if LISTENER_INITIALIZED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return Ok(true);
    }

    let addr = format!("0.0.0.0:{}", DEFAULT_P2P_PORT);
    let listener = match TcpListener::bind(&addr).await {
        Ok(l) => l,
        Err(e) => {
            tracing::warn!("Could not bind P2P listener on {}: {}", addr, e);
            LISTENER_INITIALIZED.store(false, std::sync::atomic::Ordering::SeqCst);
            return Ok(false);
        }
    };

    tracing::info!("Luxmc P2P listener active on {}", addr);

    tokio::spawn(async move {
        let connections = std::sync::Arc::new(tokio::sync::Semaphore::new(16));
        while let Ok((stream, peer)) = listener.accept().await {
            if !is_allowed_lan_peer(peer.ip()) {
                continue;
            }
            let Ok(permit) = connections.clone().try_acquire_owned() else { continue; };
            tracing::debug!(peer = %peer, "P2P connection accepted");
            let app_clone = app.clone();
            tokio::spawn(async move {
                let _permit = permit;
                let mut reader = BufReader::new(stream.take((MAX_MESSAGE_SIZE + 1) as u64));
                let mut line = String::new();
                match tokio::time::timeout(std::time::Duration::from_secs(5), reader.read_line(&mut line)).await {
                    Ok(Ok(0)) => {}
                    Ok(Ok(_)) => {
                        if line.len() > MAX_MESSAGE_SIZE {
                            tracing::warn!("P2P message too large: {} bytes", line.len());
                            return;
                        }
                        if let Ok(payload) = serde_json::from_str::<P2PMessagePayload>(&line) {
                            if payload.sender.len() > 64
                                || payload.text.len() > 2048
                                || payload.timestamp.len() > 32
                                || payload.sender.chars().any(char::is_control)
                            {
                                tracing::warn!("P2P payload fields invalid");
                                return;
                            }
                            if let Some(ref a) = app_clone {
                                let _ = a.emit("p2p-chat-message", payload);
                            }
                        }
                    }
                    _ => {}
                }
            });
        }
    });

    Ok(true)
}

#[tauri::command]
pub async fn p2p_start_listener(app: tauri::AppHandle) -> AppResult<bool> {
    p2p_start_listener_core(Some(app)).await
}

#[tauri::command]
pub async fn p2p_send_message(
    target_address: String,
    sender: String,
    text: String,
) -> AppResult<bool> {
    let trimmed = target_address.trim();
    let addr = if trimmed.contains(':') {
        trimmed.to_string()
    } else {
        format!("{}:{}", trimmed, DEFAULT_P2P_PORT)
    };
    let resolved = tokio::net::lookup_host(&addr)
        .await
        .map_err(|e| AppError::InvalidInput(format!("Endereço P2P inválido ({addr}): {e}")))?
        .find(|sock| is_allowed_lan_peer(sock.ip()) && sock.port() >= 1024)
        .ok_or_else(|| AppError::InvalidInput("Mensagens diretas só são permitidas para endereços da rede local/LAN.".into()))?;

    let payload = P2PMessagePayload {
        sender,
        text,
        timestamp: chrono::Local::now().format("%H:%M").to_string(),
    };

    let serialized =
        serde_json::to_string(&payload).map_err(|e| AppError::Internal(e.to_string()))? + "\n";

    let connect_future = TcpStream::connect(resolved);
    let mut stream = tokio::time::timeout(std::time::Duration::from_secs(3), connect_future)
        .await
        .map_err(|_| AppError::Internal(format!("Tempo limite esgotado ao conectar a {}", addr)))?
        .map_err(|e| AppError::Internal(format!("Não foi possível conectar a {}: {}", addr, e)))?;

    stream
        .write_all(serialized.as_bytes())
        .await
        .map_err(|e| AppError::Internal(format!("Falha ao enviar mensagem: {}", e)))?;

    stream
        .flush()
        .await
        .map_err(|e| AppError::Internal(format!("Falha ao descarregar buffer: {}", e)))?;

    Ok(true)
}
