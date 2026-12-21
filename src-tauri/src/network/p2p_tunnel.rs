use crate::error::{AppError, AppResult};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use iroh::{endpoint::presets, Endpoint, EndpointAddr};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    sync::{Arc, LazyLock, atomic::{AtomicU16, AtomicUsize, Ordering}},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{
    net::{TcpListener, TcpStream},
    sync::Mutex,
    task::{JoinHandle, JoinSet},
};

mod worlds;
mod appearance;
pub mod coordination;
pub use worlds::RoomWorld;

pub fn room_appearance_path() -> Option<std::path::PathBuf> { appearance::path() }

const ALPN: &[u8] = b"luxmc/minecraft-tunnel/2";
const FREE_LAN_CAPACITY: usize = 3;
const ROOM_CAPACITY: usize = 10;
const PRO_ROOM_CAPACITY: usize = 20;
const PLUS_LAN_CAPACITY: usize = 5;
const PRO_LAN_CAPACITY: usize = 10;
const ROOM_SNAPSHOT_LIMIT: usize = u16::MAX as usize;
const GAME_STREAM_WINDOW: u32 = 1024 * 1024;
const GAME_CONNECTION_WINDOW: u32 = 4 * 1024 * 1024;
const GAME_SEND_WINDOW: u64 = 2 * 1024 * 1024;
const GAME_PUMP_BUFFER: usize = 64 * 1024;
const LOCAL_TCP_BUFFER: usize = 128 * 1024;
static ACTIVE_CAPACITY: AtomicUsize = AtomicUsize::new(ROOM_CAPACITY);
static CLIENT_KEY: LazyLock<iroh::SecretKey> = LazyLock::new(iroh::SecretKey::generate);
const PREFIX: &str = "luxmc-world:";
static SESSION: LazyLock<Mutex<Option<TunnelSession>>> = LazyLock::new(|| Mutex::new(None));
static CONNECTING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static CONNECT_EPOCH: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static CANCEL_CONNECT: LazyLock<tokio::sync::Notify> = LazyLock::new(tokio::sync::Notify::new);

struct ConnectingGuard;
impl Drop for ConnectingGuard {
    fn drop(&mut self) {
        CONNECTING.store(false, Ordering::Release);
    }
}

pub fn private_lan_session_path() -> Option<std::path::PathBuf> {
    if cfg!(test) { return Some(std::env::temp_dir().join(format!("luxmc-unit-network-{}", std::process::id())).join("private-lan.properties")); }
    directories::ProjectDirs::from("io", "github", "Luxmc").map(|dirs| dirs.data_dir().join("private-lan.properties"))
}

pub(super) async fn write_private_lan_session(port: u16) {
    let Some(path) = private_lan_session_path() else { return; };
    let text = format!("expires={}\nport={port}\nmaxPlayers={}\n", (now() + 4) * 1000, ACTIVE_CAPACITY.load(Ordering::Acquire));
    if let Some(directory) = path.parent() { let _ = tokio::fs::create_dir_all(directory).await; }
    let temporary = path.with_extension("properties.tmp");
    if tokio::fs::write(&temporary, text).await.is_ok() { let _ = tokio::fs::rename(temporary, path).await; }
}

fn private_lan_heartbeat(target: Arc<AtomicU16>) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(1));
        loop {
            interval.tick().await;
            write_private_lan_session(target.load(Ordering::Acquire)).await;
        }
    })
}

fn failure(error: impl std::fmt::Display) -> AppError {
    AppError::InvalidState(format!("Túnel: {error}"))
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[derive(Serialize, Deserialize)]
struct Invitation {
    version: u8,
    addr: EndpointAddr,
    secret: [u8; 32],
    expires: u64,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomIdentity { pub username: String, pub uuid: String, pub avatar_url: Option<String>, #[serde(default)] pub display_name: Option<String> }
impl Default for RoomIdentity {
    fn default() -> Self { Self { username: "Jogador".into(), uuid: String::new(), avatar_url: None, display_name: None } }
}
fn valid_avatar(value: &str) -> bool {
    if value.len() > 2048 { return false; }
    if let Some(encoded) = value.strip_prefix("data:image/png;base64,") {
        let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(encoded) else { return false; };
        if bytes.len() < 24 || &bytes[..8] != b"\x89PNG\r\n\x1a\n" { return false; }
        let width = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
        let height = u32::from_be_bytes(bytes[20..24].try_into().unwrap());
        return (1..=64).contains(&width) && (1..=64).contains(&height);
    }
    url::Url::parse(value).is_ok_and(|url| url.scheme() == "https" && url.host_str().is_some() && url.username().is_empty() && url.password().is_none())
}
impl RoomIdentity {
    fn validate(self) -> AppResult<Self> {
        if self.username.trim().is_empty() || self.username.chars().count() > 32 || self.username.chars().any(char::is_control) || self.uuid.len() > 64 { return Err(failure("Identidade da conta inválida")); }
        if self.display_name.as_ref().is_some_and(|name| name.chars().count() > 32 || name.chars().any(char::is_control)) { return Err(failure("Nome público inválido")); }
        let avatar_url = self.avatar_url.filter(|url| valid_avatar(url));
        Ok(Self { username: self.username.trim().into(), avatar_url, ..self })
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TunnelMember { pub id: String, pub username: String, pub uuid: String, pub avatar_url: Option<String>, #[serde(default)] pub display_name: Option<String>, pub joined_at: u64, pub is_host: bool, #[serde(default)] pub preparation: Option<coordination::Preparation> }

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostedServer { pub name: String, pub mc_version: String, pub local_server_id: String, #[serde(default,skip_serializing_if="Option::is_none")] pub resource_pack: Option<super::resource_packs::PackDescriptor> }

impl HostedServer {
    fn valid(&self) -> bool { !self.name.trim().is_empty() && self.name.chars().count() <= 64 && !self.name.chars().any(char::is_control) && self.mc_version.len() <= 96 && !self.mc_version.chars().any(char::is_control) && self.local_server_id.len() <= 128 && self.resource_pack.as_ref().is_none_or(|pack|pack.valid()) }
}
impl TunnelMember {
    fn new(id: String, identity: RoomIdentity, is_host: bool) -> Self { Self { id, username: identity.username, uuid: identity.uuid, avatar_url: identity.avatar_url, display_name: identity.display_name, joined_at: now(), is_host, preparation: None } }
}

#[derive(Default)]
pub(super) struct RoomRegistry {
    hosted_server: Option<HostedServer>,
    max_players: usize,
    members: BTreeMap<String, TunnelMember>,
    connections: BTreeMap<String, iroh::endpoint::Connection>,
    member_secrets: BTreeMap<String, [u8; 32]>,
    removed: HashSet<String>,
    locked: bool,
    secret: [u8; 32],
    expires: u64,
    pub(super) host: Option<TunnelMember>,
    room_code: String,
    pub(super) world_ready: bool,
    pub(super) worlds: BTreeMap<String, RoomWorld>,
    appearances: BTreeMap<String, appearance::Appearance>,
}
impl RoomRegistry {
    fn capacity(&self) -> usize {
        match self.max_players {
            PRO_ROOM_CAPACITY => PRO_ROOM_CAPACITY,
            PRO_LAN_CAPACITY => PRO_LAN_CAPACITY,
            PLUS_LAN_CAPACITY => PLUS_LAN_CAPACITY,
            FREE_LAN_CAPACITY => FREE_LAN_CAPACITY,
            _ => ROOM_CAPACITY,
        }
    }
    fn snapshot(&self) -> RoomSnapshot {
        RoomSnapshot { hosted_server: self.hosted_server.clone(), room_code: self.room_code.clone(), members: self.host.iter().cloned().chain(self.members.values().cloned()).collect(), max_players: self.capacity(), room_locked: self.locked, world_ready: self.world_ready, worlds: self.worlds.values().cloned().collect() }
    }
    fn admission(&self, id: &str) -> Result<(), u8> {
        if self.removed.contains(id) { Err(4) }
        else if self.locked { Err(3) }
        else if self.members.len() >= self.capacity() - 1 || self.members.contains_key(id) { Err(2) }
        else { Ok(()) }
    }
    fn remove(&mut self, id: &str) { self.members.remove(id); self.connections.remove(id); self.member_secrets.remove(id); self.worlds.remove(id); self.appearances.remove(id); }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RoomSnapshot { #[serde(default)] hosted_server: Option<HostedServer>, room_code: String, members: Vec<TunnelMember>, max_players: usize, room_locked: bool, #[serde(default = "world_ready_default")] world_ready: bool, #[serde(default)] worlds: Vec<RoomWorld> }

fn world_ready_default() -> bool { true }

async fn read_room_snapshot(connection: &iroh::endpoint::Connection, secret: [u8; 32]) -> AppResult<RoomSnapshot> {
    let (mut send, mut recv) = connection.open_bi().await.map_err(failure)?;
    let mut request = [3u8; 33];
    request[1..].copy_from_slice(&secret);
    send.write_all(&request).await.map_err(failure)?;
    let _ = send.finish();
    let mut length = [0u8; 2];
    recv.read_exact(&mut length).await.map_err(failure)?;
    let length = u16::from_be_bytes(length) as usize;
    if length == 0 || length > ROOM_SNAPSHOT_LIMIT { return Err(failure("Resposta da sala inválida")); }
    let mut bytes = vec![0; length];
    recv.read_exact(&mut bytes).await.map_err(failure)?;
    let mut snapshot: RoomSnapshot = serde_json::from_slice(&bytes)?;
    if snapshot.members.len() > snapshot.max_players || ![FREE_LAN_CAPACITY, PLUS_LAN_CAPACITY, PRO_LAN_CAPACITY, ROOM_CAPACITY, PRO_ROOM_CAPACITY].contains(&snapshot.max_players) || snapshot.room_code.len() > 32 || snapshot.hosted_server.as_ref().is_some_and(|server| !server.valid()) { return Err(failure("Participantes da sala inválidos")); }
    for member in &mut snapshot.members {
        if member.id.len() > 128 || member.preparation.as_ref().is_some_and(|value| !value.valid()) { return Err(failure("Participante inválido")); }
        let identity = RoomIdentity { username: member.username.clone(), uuid: member.uuid.clone(), avatar_url: member.avatar_url.clone(), display_name: member.display_name.clone() }.validate()?;
        member.username = identity.username; member.avatar_url = identity.avatar_url; member.display_name = identity.display_name;
    }
    if snapshot.worlds.len() > snapshot.max_players || snapshot.worlds.iter().any(|world| !snapshot.members.iter().any(|member| member.id == world.owner_id) || world.motd.chars().count() > 160 || world.motd.chars().any(char::is_control) || world.compatibility.as_ref().is_some_and(|c| c.mc_version.len()>64 || c.loader.len()>32 || c.mod_fingerprint.len()!=64 || !c.mod_fingerprint.chars().all(|v|v.is_ascii_hexdigit()) || c.mod_count>10000)) { return Err(failure("Mundos da sala inválidos")); }
    for world in &mut snapshot.worlds { world.local_address = None; }
    if let Some(pack)=snapshot.hosted_server.as_ref().and_then(|server|server.resource_pack.clone()) { super::resource_packs::remote(connection.clone(),secret,pack).await?; }
    Ok(snapshot)
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TunnelStatus {
    pub hosted_server: Option<HostedServer>,
    pub mode: String,
    pub invitation: Option<String>,
    pub local_address: Option<String>,
    pub expires_at: u64,
    pub ping_ms: Option<u64>,
    pub transport: String,
    pub room_code: Option<String>,
    pub members: Vec<TunnelMember>,
    pub max_players: usize,
    pub room_locked: bool,
    pub world_ready: bool,
    pub worlds: Vec<RoomWorld>,
}

pub struct TunnelSession {
    secret: [u8;32],
    endpoint: Endpoint,
    task: JoinHandle<()>,
    lan_broadcast: Option<JoinHandle<()>>,
    connection: Option<iroh::endpoint::Connection>,
    status: TunnelStatus,
    room: Option<Arc<Mutex<RoomRegistry>>>,
    public_code: Option<String>,
    client_room: Option<Arc<Mutex<RoomSnapshot>>>,
    room_poll: Option<JoinHandle<()>>,
    world_watch: Option<JoinHandle<()>>,
    world_routes: JoinHandle<()>,
    reverse_routes: Option<JoinHandle<()>>,
    world_addresses: Arc<Mutex<BTreeMap<String, String>>>,
    private_lan_heartbeat: JoinHandle<()>,
    appearance_watch: JoinHandle<()>,
    #[cfg(test)]
    target_port: Option<Arc<AtomicU16>>,
    #[cfg(test)]
    local_registry: Option<Arc<Mutex<RoomRegistry>>>,
}
impl Drop for TunnelSession {
    fn drop(&mut self) {
        self.task.abort();
        self.world_routes.abort();
        self.private_lan_heartbeat.abort();
        self.appearance_watch.abort();
        if let Some(task) = &self.reverse_routes { task.abort(); }
        if let Some(task) = &self.world_watch { task.abort(); }
        if let Some(task) = &self.room_poll { task.abort(); }
        if let Some(task) = &self.lan_broadcast {
            task.abort();
        }
        if let Some(c) = &self.connection {
            c.close(0u8.into(), b"session stopped");
        }
    }
}
impl TunnelSession {
    async fn stop(mut self) {
        self.task.abort();
        self.world_routes.abort();
        self.private_lan_heartbeat.abort();
        self.appearance_watch.abort();
        if let Some(task) = &self.reverse_routes { task.abort(); }
        if let Some(task) = &self.world_watch { task.abort(); }
        if let Some(task) = &self.room_poll { task.abort(); }
        if let Some(task) = &self.lan_broadcast {
            task.abort();
        }
        let _ = (&mut self.task).await;
        self.endpoint.close().await;
    }
}

fn build_transport_config() -> iroh::endpoint::QuicTransportConfig {
    let mut transport = iroh::endpoint::QuicTransportConfig::builder()
        .keep_alive_interval(Duration::from_millis(1000))
        .initial_rtt(Duration::from_millis(60))
        .max_concurrent_bidi_streams(128u32.into())
        .stream_receive_window(GAME_STREAM_WINDOW.into())
        .receive_window(GAME_CONNECTION_WINDOW.into())
        .send_window(GAME_SEND_WINDOW)
        .datagram_receive_buffer_size(Some(512 * 1024))
        .congestion_controller_factory(std::sync::Arc::new(noq_proto::congestion::Bbr3Config::default()))
        .send_fairness(true);
    if let Ok(idle) = Duration::from_secs(120).try_into() {
        transport = transport.max_idle_timeout(Some(idle));
    }
    transport.build()
}

/// Best-effort background UPnP/IGD UDP port mapping so peers on home routers establish
/// direct low-latency P2P QUIC (~15-40ms) instead of falling back to distant public relays.
fn spawn_upnp_udp_mapping(port: u16) {
    if port == 0 || cfg!(test) {
        return;
    }
    std::thread::spawn(move || {
        let Ok(gateway) = igd_next::search_gateway(igd_next::SearchOptions {
            timeout: Some(Duration::from_secs(3)),
            ..Default::default()
        }) else {
            return;
        };
        let local_ip = super::lan_advertiser::interfaces()
            .into_iter()
            .find(|ip| !ip.is_loopback());
        let Some(ip) = local_ip else { return; };
        let local_addr = std::net::SocketAddr::new(std::net::IpAddr::V4(ip), port);
        let _ = gateway.add_port(
            igd_next::PortMappingProtocol::UDP,
            port,
            local_addr,
            3600,
            "Luxmc P2P LAN",
        );
    });
}

async fn endpoint() -> AppResult<Endpoint> {
    endpoint_with_key(None).await
}

async fn endpoint_with_key(secret_key: Option<iroh::SecretKey>) -> AppResult<Endpoint> {
    let mut builder = Endpoint::builder(presets::N0)
        .transport_config(build_transport_config())
        .alpns(vec![ALPN.to_vec()]);
    if let Some(secret_key) = secret_key {
        builder = builder.secret_key(secret_key);
    }
    let ep = builder.bind().await.map_err(failure)?;
    for sock in ep.bound_sockets() {
        if sock.is_ipv4() {
            spawn_upnp_udp_mapping(sock.port());
            break;
        }
    }
    Ok(ep)
}

async fn pump_stream<R, W>(mut reader: R, mut writer: W) -> std::io::Result<()>
where
    R: tokio::io::AsyncRead + Unpin,
    W: tokio::io::AsyncWrite + Unpin,
{
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut buf = vec![0u8; GAME_PUMP_BUFFER];
    loop {
        let n = reader.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        writer.write_all(&buf[..n]).await?;
    }
    let _ = writer.shutdown().await;
    Ok(())
}

async fn bridge(
    tcp: TcpStream,
    send: iroh::endpoint::SendStream,
    recv: iroh::endpoint::RecvStream,
) -> AppResult<()> {
    tcp.set_nodelay(true)?;
    let sock = socket2::SockRef::from(&tcp);
    let _ = sock.set_recv_buffer_size(LOCAL_TCP_BUFFER);
    let _ = sock.set_send_buffer_size(LOCAL_TCP_BUFFER);
    let _ = sock.set_keepalive(true);
    let _ = send.set_priority(10);
    let (tcp_read, tcp_write) = tcp.into_split();
    let mut up = tokio::spawn(pump_stream(tcp_read, send));
    let mut down = tokio::spawn(pump_stream(recv, tcp_write));
    tokio::select! {
        res = &mut up => {
            down.abort();
            let _ = res.map_err(failure)?;
        }
        res = &mut down => {
            up.abort();
            let _ = res.map_err(failure)?;
        }
    }
    Ok(())
}

fn start_lan_broadcast(local_port: u16, room: Arc<Mutex<RoomSnapshot>>) -> JoinHandle<()> {
    tokio::spawn(async move {
        let advertiser = super::lan_advertiser::Advertiser::new();
        let mut interval = tokio::time::interval(Duration::from_millis(750));
        loop {
            interval.tick().await;
            let snapshot = room.lock().await.clone();
            if !snapshot.world_ready && snapshot.worlds.is_empty() { continue; }
            let title = snapshot.worlds.iter().find(|world| !world.owner_username.is_empty()).map(|world| format!("{} · {}", world.owner_username, world.motd));
            advertiser.announce(local_port, title.as_deref().unwrap_or("Mundo de amigo")).await;
        }
    })
}

#[cfg(test)]
fn lan_advertisement(local_port: u16) -> String {
    format!("[MOTD]§b[Luxmc] §fMundo de Amigo[/MOTD][AD]{local_port}[/AD]")
}

pub async fn start_host(port: u16) -> AppResult<TunnelSession> {
    if port == 0 {
        return Err(AppError::InvalidInput("Porta inválida".into()));
    }
    start_host_with(port, endpoint().await?).await
}

async fn start_host_with(port: u16, endpoint: Endpoint) -> AppResult<TunnelSession> {
    start_host_as(port, endpoint, RoomIdentity::default()).await
}

async fn start_host_as(port: u16, endpoint: Endpoint, identity: RoomIdentity) -> AppResult<TunnelSession> {
    let identity = identity.validate()?;
    let own_appearance = appearance::local(&identity).await;
    let host_member = TunnelMember::new(endpoint.id().to_string(), identity, true);
    let room = Arc::new(Mutex::new(RoomRegistry::default()));
    let registry = room.clone();
    if let Some(value) = own_appearance.clone() { room.lock().await.appearances.insert(host_member.id.clone(), value); }
    if port != 0 { tokio::time::timeout(
        Duration::from_secs(3),
        super::lan_discovery::connect_local_game(port),
    )
    .await
    .map_err(failure)??; }
    let target_port = Arc::new(AtomicU16::new(port));
    room.lock().await.world_ready = port != 0;
    let world_watch = (port == 0).then(|| super::lan_discovery::monitor(target_port.clone(), room.clone()));
    let forwarding_port = target_port.clone();
    let _ = tokio::time::timeout(Duration::from_secs(8), endpoint.online()).await;
    let mut secret = [0u8; 32];
    secret[..16].copy_from_slice(uuid::Uuid::new_v4().as_bytes());
    secret[16..].copy_from_slice(uuid::Uuid::new_v4().as_bytes());
    let expires = now() + 86400;
    { let mut room = room.lock().await; room.secret = secret; room.expires = expires; }
    let invitation_payload = format!(
        "{PREFIX}{}",
        URL_SAFE_NO_PAD.encode(serde_json::to_vec(&Invitation {
            version: 2,
            addr: endpoint.addr(),
            secret,
            expires
        })?)
    );
    let room_code = format!("LUX-{:04X}", rand::random::<u16>());
    { let mut room = room.lock().await; room.host = Some(host_member.clone()); room.room_code = room_code.clone(); }
    let invitation = format!("{room_code}|{invitation_payload}");
    let ep = endpoint.clone();
    let task = tokio::spawn(async move {
        let mut clients = JoinSet::new();
        loop {
            tokio::select! {
                Some(_) = clients.join_next(), if !clients.is_empty() => {},
                incoming = ep.accept() => {
                    let Some(incoming) = incoming else { break };
                    if clients.len() >= 24 { incoming.refuse(); continue; }
                    let registry = registry.clone();
                    let forwarding_port = forwarding_port.clone();
                    clients.spawn(async move {
                        let Ok(Ok(conn)) = tokio::time::timeout(Duration::from_secs(10), incoming).await else { return };
                        let id = conn.remote_id().to_string();
                        let mut admitted = false;
                        let admission = async {
                            let (mut send, mut recv) = conn.accept_bi().await.map_err(failure)?;
                            let mut handshake = [0u8; 33];
                            recv.read_exact(&mut handshake).await.map_err(failure)?;
                            let control = registry.lock().await;
                            let accepted_secret = control.secret;
                            let difference = handshake[1..].iter().zip(accepted_secret).fold(0u8, |acc, (a,b)| acc | (*a ^ b));
                            let rejection = if handshake[0] != 2 { Some(7) } else if difference != 0 { Some(6) } else if now() >= control.expires { Some(5) } else { None };
                            if let Some(code) = rejection {
                                drop(control);
                                send.write_all(&[code]).await.map_err(failure)?;
                                let _ = send.finish();
                                let _ = tokio::time::timeout(Duration::from_secs(1), send.stopped()).await;
                                return Err(failure("Entrada recusada"));
                            }
                            drop(control);
                            let mut length = [0u8; 2];
                            recv.read_exact(&mut length).await.map_err(failure)?;
                            let length = u16::from_be_bytes(length) as usize;
                            if length == 0 || length > 4096 { return Err(failure("Identidade inválida")); }
                            let mut bytes = vec![0; length];
                            recv.read_exact(&mut bytes).await.map_err(failure)?;
                            let identity: RoomIdentity = serde_json::from_slice(&bytes)?;
                            let identity = identity.validate()?;
                            let mut room = registry.lock().await;
                            if let Err(code) = room.admission(&id) {
                                drop(room);
                                let _ = send.write_all(&[code]).await;
                                let _ = send.finish();
                                return Err(failure("Entrada recusada"));
                            }
                            room.members.insert(id.clone(), TunnelMember::new(id.clone(), identity, false));
                            room.connections.insert(id.clone(), conn.clone());
                            room.member_secrets.insert(id.clone(), accepted_secret);
                            admitted = true;
                            drop(room);
                            send.write_all(&[1]).await.map_err(failure)?;
                            let _ = send.finish();
                            Ok::<_, AppError>(accepted_secret)
                        };
                        let accepted_secret = match tokio::time::timeout(Duration::from_secs(15), admission).await {
                            Ok(Ok(secret)) => secret,
                            _ => {
                                if admitted { registry.lock().await.remove(&id); }
                                conn.close(1u8.into(), b"admission denied");
                                return;
                            }
                        };
                        let mut streams = JoinSet::new();
                        loop {
                            tokio::select! {
                                _ = conn.closed() => break,
                                Some(_) = streams.join_next(), if !streams.is_empty() => {},
                                stream = conn.accept_bi() => {
                                    let Ok((mut send, mut recv)) = stream else { break };
                                    if streams.len() >= 64 { conn.close(1u8.into(), b"stream limit"); break; }
                                    let registry = registry.clone();
                                    let forwarding_port = forwarding_port.clone();
                                    let sender_id = id.clone();
                                    streams.spawn(async move {
                                        let mut handshake = [0u8; 33];
                                        let Ok(Ok(_)) = tokio::time::timeout(Duration::from_secs(15), recv.read_exact(&mut handshake)).await else { return };
                                        let difference = handshake[1..].iter().zip(accepted_secret).fold(0u8, |acc, (a,b)| acc | (*a ^ b));
                                        if difference != 0 { return; }
                                        if handshake[0] == 10 { if registry.lock().await.members.contains_key(&sender_id) { let _=tokio::time::timeout(Duration::from_secs(600),super::resource_packs::transfer(send,recv)).await; } return; }
                                        if handshake[0] == 9 { appearance::control(&sender_id, send, recv, registry).await; return; }
                                        if matches!(handshake[0], 7 | 8) { coordination::control(handshake[0], &sender_id, send, recv, registry).await; return; }
                                        if matches!(handshake[0], 4 | 5) { worlds::control(handshake[0], &sender_id, send, recv, registry).await; return; }
                                        if handshake[0] == 3 {
                                            let snapshot = registry.lock().await.snapshot();
                                            let Ok(bytes) = serde_json::to_vec(&snapshot) else { return };
                                            if bytes.len() > ROOM_SNAPSHOT_LIMIT { return; }
                                            if send.write_all(&(bytes.len() as u16).to_be_bytes()).await.is_err() { return; }
                                            let _ = send.write_all(&bytes).await;
                                            let _ = send.finish();
                                            return;
                                        }
                                        if handshake[0] != 1 { return; }
                                        let port = forwarding_port.load(Ordering::Acquire);
                                        if port == 0 { let _ = send.write_all(&[0]).await; let _ = send.finish(); return; }
                                        let Ok(Ok(tcp)) = tokio::time::timeout(Duration::from_secs(15), super::lan_discovery::connect_local_game(port)).await else { let _ = send.write_all(&[0]).await; let _ = send.finish(); return };
                                        if send.write_all(&[1]).await.is_err() { return; }
                                        let _ = bridge(tcp, send, recv).await;
                                    });
                                }
                            }
                        }
                        streams.abort_all();
                        registry.lock().await.remove(&id);
                    });
                }
            }
        }
        clients.abort_all();
        ep.close().await;
    });
    let world_addresses = Arc::new(Mutex::new(BTreeMap::new()));
    let world_routes = worlds::manage(host_member.id.clone(), Some(room.clone()), None, None, secret, world_addresses.clone());
    let appearance_watch = appearance::watch(Some(room.clone()), None, secret, own_appearance);
    Ok(TunnelSession {
        appearance_watch,
        secret,
        endpoint,
        task,
        lan_broadcast: None,
        connection: None,
        status: TunnelStatus {
            hosted_server: None,
            mode: "host".into(),
            invitation: Some(invitation),
            local_address: None,
            expires_at: expires,
            ping_ms: None,
            transport: "QUIC automático".into(),
            room_code: Some(room_code),
            members: vec![host_member], max_players: ROOM_CAPACITY, room_locked: false,
            world_ready: port != 0,
            worlds: Vec::new(),
        },
        room: Some(room),
        public_code: None, client_room: None, room_poll: None,
        world_watch,
        world_routes, reverse_routes: None, world_addresses,
        private_lan_heartbeat: private_lan_heartbeat(target_port.clone()),
        #[cfg(test)]
        target_port: Some(target_port),
        #[cfg(test)]
        local_registry: None,
    })
}

fn parse_invitation(input: &str) -> AppResult<Invitation> {
    if input.len() > 4096 {
        return Err(AppError::InvalidInput("Convite muito longo".into()));
    }
    let link;
    let input = input.trim();
    let input = if input.to_ascii_lowercase().starts_with("luxmc://") {
        let url = url::Url::parse(input).map_err(failure)?;
        if url.host_str() != Some("join") || url.path() != "/world" { return Err(failure("Link de sala inválido")); }
        link = url.query_pairs().find(|(key, _)| key == "invitation").map(|(_, value)| value.into_owned()).ok_or_else(|| failure("O link não contém o convite completo"))?;
        link.as_str()
    } else { input };
    let input = input.rsplit_once('|').map(|(_, value)| value).unwrap_or(input);
    let data =
        URL_SAFE_NO_PAD
            .decode(input.strip_prefix(PREFIX).ok_or_else(|| {
                AppError::InvalidInput("Cole o convite completo luxmc-world:".into())
            })?)
            .map_err(failure)?;
    let invitation: Invitation = serde_json::from_slice(&data)?;
    if invitation.version != 2 { return Err(failure("Atualize o Luxmc nos dois computadores para usar esta sala")); }
    if invitation.expires == 0 {
        return Err(AppError::InvalidInput(
            "Convite inválido ou expirado".into(),
        ));
    }
    Ok(invitation)
}

pub async fn start_client(input: &str) -> AppResult<TunnelSession> {
    let invite = parse_invitation(input)?;
    start_client_with(invite, endpoint().await?).await
}

async fn start_client_with(invite: Invitation, endpoint: Endpoint) -> AppResult<TunnelSession> {
    start_client_as(invite, endpoint, RoomIdentity::default()).await
}

async fn start_client_as(invite: Invitation, endpoint: Endpoint, identity: RoomIdentity) -> AppResult<TunnelSession> {
    let identity = identity.validate()?;
    let own_appearance = appearance::local(&identity).await;
    let self_member = TunnelMember::new(endpoint.id().to_string(), identity.clone(), false);
    let setup = async {
        let conn = endpoint.connect(invite.addr, ALPN).await.map_err(failure)?;
        let (mut send, mut recv) = conn.open_bi().await.map_err(failure)?;
        let mut handshake = [2u8; 33];
        handshake[1..].copy_from_slice(&invite.secret);
        send.write_all(&handshake).await.map_err(failure)?;
        let metadata = serde_json::to_vec(&identity)?;
        send.write_all(&(metadata.len() as u16).to_be_bytes()).await.map_err(failure)?;
        send.write_all(&metadata).await.map_err(failure)?;
        let _ = send.finish();
        let mut accepted = [0];
        recv.read_exact(&mut accepted).await.map_err(failure)?;
        if accepted != [1] {
            return Err(failure(match accepted[0] { 2 => "Sala lotada: o limite de participantes desta sala foi atingido", 3 => "O hospedeiro fechou a sala para novas entradas", 4 => "Você foi removido desta sala", 5 => "Este convite expirou. Peça ao hospedeiro um convite renovado", 6 => "Este convite foi substituído. Peça ao hospedeiro o link atual da sala", 7 => "Atualize o Luxmc nos dois computadores para usar esta sala", _ => "Convite recusado" }));
        }
        Ok::<_, AppError>(conn)
    };
    let conn = match tokio::time::timeout(Duration::from_secs(25), setup).await {
        Ok(Ok(conn)) => conn,
        Ok(Err(error)) => {
            endpoint.close().await;
            return Err(error);
        }
        Err(_) => {
            endpoint.close().await;
            return Err(failure("O hospedeiro não respondeu em 25 segundos. Verifique a conexão dos dois participantes e tente reconectar."));
        }
    };
    let listener = TcpListener::bind(("0.0.0.0", 0)).await?;
    let local_port = listener.local_addr()?.port();
    let address = format!("127.0.0.1:{local_port}");
    let own_room = Arc::new(Mutex::new(RoomRegistry::default()));
    own_room.lock().await.host = Some(self_member.clone());
    let target_port = Arc::new(AtomicU16::new(0));
    let world_watch = super::lan_discovery::monitor(target_port.clone(), own_room.clone());
    let client_room = Arc::new(Mutex::new(RoomSnapshot { hosted_server: None, room_code: String::new(), members: vec![self_member.clone()], max_players: ROOM_CAPACITY, room_locked: false, world_ready: false, worlds: Vec::new() }));
    let polling_room = client_room.clone();
    let polling_connection = conn.clone();
    let secret = invite.secret;
    let publishing_room = own_room.clone();
    let room_poll = tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(6));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                _ = polling_connection.closed() => break,
                _ = interval.tick() => {
                    let _ = tokio::time::timeout(Duration::from_secs(2), coordination::publish(&polling_connection, secret)).await;
                    let world = publishing_room.lock().await.worlds.values().next().cloned();
                    let _ = tokio::time::timeout(Duration::from_secs(2), worlds::publish(&polling_connection, secret, world)).await;
                    if let Ok(Ok(snapshot)) = tokio::time::timeout(Duration::from_secs(2), read_room_snapshot(&polling_connection, secret)).await { *polling_room.lock().await = snapshot; }
                }
            }
        }
    });
    let lan_broadcast = start_lan_broadcast(local_port, client_room.clone());
    let world_addresses = Arc::new(Mutex::new(BTreeMap::new()));
    let world_routes = worlds::manage(self_member.id, None, Some(client_room.clone()), Some(conn.clone()), secret, world_addresses.clone());
    let reverse_routes = worlds::reverse(conn.clone(), target_port.clone(), secret);
    let appearance_watch = appearance::watch(None, Some(conn.clone()), secret, own_appearance);
    let connection = conn.clone();
    let ep = endpoint.clone();
    let task = tokio::spawn(async move {
        let mut streams = JoinSet::new();
        loop {
            tokio::select! {
                _ = connection.closed() => break,
                Some(_) = streams.join_next(), if !streams.is_empty() => {},
                accepted = listener.accept() => {
                    let Ok((tcp, peer)) = accepted else { break };
                    if !super::lan_advertiser::local_client(peer.ip()) { continue; }
                    if streams.len() >= 64 { continue; }
                    let c = connection.clone();
                    streams.spawn(async move {
                        let open = async {
                            let (mut send, mut recv) = c.open_bi().await.map_err(failure)?;
                            let mut handshake = [1u8; 33]; handshake[1..].copy_from_slice(&invite.secret);
                            send.write_all(&handshake).await.map_err(failure)?;
                            let mut ack = [0]; recv.read_exact(&mut ack).await.map_err(failure)?;
                            if ack != [1] { return Err(failure("Conexão recusada")); }
                            Ok::<_, AppError>((send, recv))
                        };
                        if let Ok(Ok((send, recv))) = tokio::time::timeout(Duration::from_secs(20), open).await { let _ = bridge(tcp, send, recv).await; }
                    });
                }
            }
        }
        streams.abort_all();
        ep.close().await;
    });
    Ok(TunnelSession {
        appearance_watch,
        secret,
        endpoint,
        task,
        lan_broadcast: Some(lan_broadcast),
        connection: Some(conn),
        status: TunnelStatus {
            hosted_server: None,
            mode: "client".into(),
            invitation: None,
            local_address: Some(address),
            expires_at: invite.expires,
            ping_ms: None,
            transport: "QUIC automático".into(),
            room_code: None,
            members: Vec::new(), max_players: ROOM_CAPACITY, room_locked: false,
            world_ready: false,
            worlds: Vec::new(),
        },
        room: None,
        public_code: None, client_room: Some(client_room), room_poll: Some(room_poll),
        world_watch: Some(world_watch),
        world_routes, reverse_routes: Some(reverse_routes), world_addresses,
        private_lan_heartbeat: private_lan_heartbeat(target_port.clone()),
        #[cfg(test)]
        target_port: Some(target_port),
        #[cfg(test)]
        local_registry: Some(own_room),
    })
}

#[tauri::command]
pub async fn host_world(port: Option<u16>, identity: Option<RoomIdentity>, account_id: Option<String>) -> AppResult<TunnelStatus> {
    host_world_with_server(port, identity, account_id, None).await
}

pub(crate) async fn host_owned_server(port: u16, id: String, name: String, mc_version: String, identity: Option<RoomIdentity>, account_id: Option<String>) -> AppResult<TunnelStatus> {
    crate::commands::local_servers::require_pro(account_id.as_deref()).await?;
    let resource_pack = super::resource_packs::hosted(id.split(':').next().unwrap_or(&id)).await;
    let server = HostedServer { name, mc_version, local_server_id: id, resource_pack };
    if port == 0 || !server.valid() { return Err(failure("Servidor local inválido")); }
    host_world_with_server(Some(port), identity, account_id, Some(server)).await
}

fn lan_capacity(status: &serde_json::Value, now: i64) -> usize {
    if status.pointer("/membership/expiresAt").and_then(|value| value.as_i64()).is_none_or(|until| until <= now) { return FREE_LAN_CAPACITY; }
    match status.pointer("/membership/plan").and_then(|value| value.as_str()) {
        Some("plus") => PLUS_LAN_CAPACITY,
        Some("pro") => PRO_LAN_CAPACITY,
        _ => FREE_LAN_CAPACITY,
    }
}

async fn host_world_with_server(port: Option<u16>, identity: Option<RoomIdentity>, account_id: Option<String>, server: Option<HostedServer>) -> AppResult<TunnelStatus> {
    let capacity = if server.is_some() { PRO_ROOM_CAPACITY } else if let Some(account_id) = account_id {
        let status = crate::commands::membership::membership_request(account_id, crate::commands::membership::MembershipRequest::Status).await.map_err(|_| failure("Não foi possível confirmar o limite LAN da sua conta. Confira a conexão e tente novamente."))?;
        lan_capacity(&status, chrono::Utc::now().timestamp())
    } else { FREE_LAN_CAPACITY };
    {
        let state = SESSION.lock().await;
        if state.is_some() || CONNECTING.swap(true, Ordering::AcqRel) {
            return Err(failure("Encerre a sessão atual primeiro"));
        }
    }
    let _connecting = ConnectingGuard;
    let epoch = CONNECT_EPOCH.load(Ordering::Acquire);
    coordination::reset().await;
    let setup = async {
        let mut session = start_host_as(port.unwrap_or(0), endpoint().await?, identity.unwrap_or_default()).await?;
        if let Some(server) = server {
            attach_server(&mut session, server, port.unwrap_or(0)).await;
        }
        if let Some(room) = &session.room { room.lock().await.max_players = capacity; }
        session.status.max_players = capacity;
        ACTIVE_CAPACITY.store(capacity, Ordering::Release);
        if let Ok(code) = crate::core::share_codes::publish("room", session.status.invitation.as_deref().unwrap_or("")).await {
            session.public_code = Some(code.clone());
            session.status.room_code = Some(code.clone());
            if let Some(room) = &session.room { room.lock().await.room_code = code; }
        }
        Ok::<TunnelSession, AppError>(session)
    };
    let session = tokio::select! {
        biased;
        _ = CANCEL_CONNECT.notified() => return Err(failure("Conexão da sala cancelada.")),
        res = setup => res?,
    };
    if CONNECT_EPOCH.load(Ordering::Acquire) != epoch {
        session.stop().await;
        return Err(failure("Conexão da sala cancelada."));
    }
    let mut status = session.status.clone();
    if let Some(code) = &session.public_code { status.invitation = Some(code.clone()); }
    *SESSION.lock().await = Some(session);
    Ok(status)
}

async fn attach_server(session: &mut TunnelSession, server: HostedServer, port: u16) {
    session.status.local_address = Some(format!("127.0.0.1:{port}"));
    session.status.hosted_server = Some(server.clone());
    if let Some(registry) = &session.room {
        let mut room = registry.lock().await;
        room.hosted_server = Some(server.clone());
        if let Some(host) = room.host.clone() {
            let world = RoomWorld { owner_id: host.id.clone(), owner_username: host.username, motd: server.name, local_address: None, compatibility: None };
            room.worlds.insert(host.id.clone(), world.clone());
            let registry = registry.clone();
            session.world_watch = Some(tokio::spawn(async move {
                let mut interval = tokio::time::interval(Duration::from_secs(2));
                loop {
                    interval.tick().await;
                    let available = tokio::time::timeout(Duration::from_secs(1), super::lan_discovery::connect_local_game(port)).await.is_ok_and(|result| result.is_ok());
                    let mut room = registry.lock().await;
                    room.world_ready = available;
                    if available { room.worlds.insert(host.id.clone(), world.clone()); } else { room.worlds.remove(&host.id); }
                }
            }));
        }
    }
}

pub(crate) async fn stop_owned_server(id: &str) -> AppResult<()> {
    let mut state = SESSION.lock().await;
    if state.as_ref().and_then(|session| session.status.hosted_server.as_ref()).is_some_and(|server| server.local_server_id == id) {
        coordination::reset().await;
        if let Some(session) = state.take() { session.stop().await; }
        if let Some(path) = private_lan_session_path() { let _ = tokio::fs::remove_file(path).await; }
        if let Some(path) = room_appearance_path() { let _ = tokio::fs::remove_file(path).await; }
    }
    Ok(())
}
#[tauri::command]
pub async fn join_world(invitation: String, identity: Option<RoomIdentity>) -> AppResult<TunnelStatus> {
    {
        let state = SESSION.lock().await;
        if state.is_some() || CONNECTING.swap(true, Ordering::AcqRel) {
            return Err(failure("Encerre a sessão atual primeiro"));
        }
    }
    let _connecting = ConnectingGuard;
    let epoch = CONNECT_EPOCH.load(Ordering::Acquire);
    coordination::reset().await;
    let setup = async {
        let input = invitation.trim();
        let linked = url::Url::parse(input).ok().filter(|url| url.scheme() == "luxmc" && url.host_str() == Some("join") && url.path() == "/world").and_then(|url| url.query_pairs().find(|(key,_)| key == "invitation").map(|(_,value)| value.into_owned()));
        let code = linked.as_deref().unwrap_or(input).to_uppercase();
        let resolved_invite = if crate::core::share_codes::is_short_code(&code) { crate::core::share_codes::resolve(&code, "room").await? } else { invitation };
        let ep = endpoint_with_key(Some(CLIENT_KEY.clone())).await?;
        start_client_as(parse_invitation(&resolved_invite)?, ep, identity.unwrap_or_default()).await
    };
    let session = tokio::select! {
        biased;
        _ = CANCEL_CONNECT.notified() => return Err(failure("Conexão da sala cancelada.")),
        res = setup => res?,
    };
    if CONNECT_EPOCH.load(Ordering::Acquire) != epoch {
        session.stop().await;
        return Err(failure("Conexão da sala cancelada."));
    }
    let status = session.status.clone();
    *SESSION.lock().await = Some(session);
    Ok(status)
}
fn saved_server_bytes(existing: Option<&[u8]>, address: &str) -> AppResult<Vec<u8>> {
    use fastnbt::Value;
    use std::collections::HashMap;
    let mut root: HashMap<String, Value> = match existing { Some(bytes) => fastnbt::from_bytes(bytes).map_err(failure)?, None => HashMap::new() };
    let servers = root.entry("servers".into()).or_insert_with(|| Value::List(Vec::new()));
    let Value::List(servers) = servers else { return Err(failure("A lista de servidores do Minecraft está inválida e foi preservada")); };
    let name = "Luxmc · Mundo de amigo";
    let mut entry = None;
    for server in servers.iter_mut() {
        if let Value::Compound(fields) = server { if fields.get("name") == Some(&Value::String(name.into())) { entry = Some(fields); break; } }
    }
    if let Some(entry) = entry { entry.insert("ip".into(), Value::String(address.into())); }
    else { servers.push(Value::Compound(HashMap::from([("name".into(), Value::String(name.into())), ("ip".into(), Value::String(address.into()))]))); }
    fastnbt::to_bytes(&root).map_err(failure)
}

#[tauri::command]
pub async fn tunnel_save_server(profile_id: String) -> AppResult<String> {
    let address = {
        let state = SESSION.lock().await;
        state.as_ref().filter(|session| session.status.mode == "client").and_then(|session| session.status.local_address.clone()).ok_or_else(|| failure("Entre na sala antes de adicionar o mundo ao Minecraft"))?
    };
    let profile = crate::commands::profiles::profiles_get(profile_id).await?;
    let directory = std::path::PathBuf::from(profile.game_dir);
    tokio::fs::create_dir_all(&directory).await?;
    let directory = tokio::fs::canonicalize(directory).await?;
    let path = directory.join("servers.dat");
    let existing = match tokio::fs::metadata(&path).await {
        Ok(metadata) => {
            if metadata.len() > 2 * 1024 * 1024 || !tokio::fs::canonicalize(&path).await?.starts_with(&directory) { return Err(failure("A lista de servidores existente foi preservada")); }
            Some(tokio::fs::read(&path).await?)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(error.into()),
    };
    let bytes = saved_server_bytes(existing.as_deref(), &address)?;
    if existing.as_deref() == Some(bytes.as_slice()) { return Ok(address); }
    if let Some(previous) = &existing { tokio::fs::write(directory.join("servers.dat.luxmc.bak"), previous).await?; }
    let temporary = directory.join(format!("servers.dat.luxmc-{}.tmp", uuid::Uuid::new_v4()));
    tokio::fs::write(&temporary, bytes).await?;
    if let Err(error) = tokio::fs::rename(&temporary, &path).await { let _ = tokio::fs::remove_file(temporary).await; return Err(error.into()); }
    Ok(address)
}

#[tauri::command]
pub async fn stop_session() -> AppResult<()> {
    CONNECT_EPOCH.fetch_add(1, Ordering::AcqRel);
    CONNECTING.store(false, Ordering::Release);
    CANCEL_CONNECT.notify_waiters();
    super::resource_packs::clear_remote().await;
    coordination::reset().await;
    if let Some(session) = SESSION.lock().await.take() {
        session.stop().await;
    }
    if let Some(path) = private_lan_session_path() { let _ = tokio::fs::remove_file(path).await; }
    if let Some(path) = room_appearance_path() { let _ = tokio::fs::remove_file(path).await; }
    Ok(())
}
fn summarize_paths(paths: &[(bool, u64)]) -> Option<(&'static str, u64)> {
    let ping = paths.iter().map(|(_, rtt)| *rtt).max()?;
    Some((if paths.iter().any(|(relay, _)| *relay) { "Relay criptografado" } else { "Direto P2P" }, ping))
}

#[tauri::command]
pub async fn tunnel_status() -> AppResult<Option<TunnelStatus>> {
    let mut state = SESSION.lock().await;
    if state
        .as_ref()
        .is_some_and(|session| session.task.is_finished())
    {
        if let Some(session) = state.take() {
            session.stop().await;
        }
    }
    let room_state = if let Some(session) = state.as_ref() {
        if let Some(room) = &session.room { let room = room.lock().await; let paths: Vec<(bool, u64)> = room.connections.values().filter_map(|connection| connection.paths().iter().find(|path| path.is_selected()).map(|path| (path.is_relay(), path.rtt().as_millis() as u64))).collect(); Some((room.snapshot().members, room.locked, room.world_ready, room.worlds.values().cloned().collect::<Vec<_>>(), paths)) } else { None }
    } else { None };
    let client_state = if let Some(session) = state.as_ref() {
        if let Some(room) = &session.client_room { Some(room.lock().await.clone()) } else { None }
    } else { None };
    let addresses = if let Some(session) = state.as_ref() { session.world_addresses.lock().await.clone() } else { BTreeMap::new() };
    Ok(state.as_ref().map(|session| {
        let mut s = session.status.clone();
        if let Some(room) = &client_state { s.hosted_server = room.hosted_server.clone(); }
        if let Some(code) = &session.public_code { s.invitation = Some(code.clone()); }
        if let Some(room) = &client_state { s.members = room.members.clone(); s.room_code = (!room.room_code.is_empty()).then(|| room.room_code.clone()); s.max_players = room.max_players; ACTIVE_CAPACITY.store(room.max_players, Ordering::Release); s.room_locked = room.room_locked; s.world_ready = room.world_ready; }
        if let Some((members, locked, ready, worlds, paths)) = &room_state { s.members=members.clone(); s.room_locked = *locked; s.world_ready = *ready; s.worlds = worlds.clone(); if let Some((transport, ping)) = summarize_paths(paths) { s.transport = transport.into(); s.ping_ms = Some(ping); } }
        if let Some(room) = &client_state { s.worlds = room.worlds.clone(); }
        for world in &mut s.worlds { world.local_address = addresses.get(&world.owner_id).cloned().or_else(|| s.members.iter().any(|member| member.id == world.owner_id && member.is_host).then(|| s.local_address.clone()).flatten()); }
        if let Some(connection) = &session.connection {
            if let Some(path) = connection.paths().iter().find(|p| p.is_selected()) {
                s.transport = if path.is_relay() {
                    "Relay criptografado"
                } else {
                    "Direto P2P"
                }
                .into();
            }
        }
        if let Some(ping) = session.connection.as_ref().and_then(|c| c.paths().iter().find(|p| p.is_selected()).map(|p| p.rtt().as_millis() as u64)) {
            s.ping_ms = Some(ping);
        }
        for member in &mut s.members {coordination::normalize(&mut member.preparation,&s.worlds);}
        s
    }))
}

#[tauri::command]
pub async fn tunnel_kick_member(member_id: String) -> AppResult<()> {
    let state = SESSION.lock().await;
    let room = state.as_ref().and_then(|session| session.room.as_ref()).ok_or_else(|| failure("Somente o hospedeiro pode remover participantes"))?;
    let mut room = room.lock().await;
    let conn = room.connections.remove(&member_id).ok_or_else(|| failure("Participante não está mais conectado"))?;
    room.members.remove(&member_id);
    room.member_secrets.remove(&member_id);
    room.worlds.remove(&member_id);
    room.appearances.remove(&member_id);
    room.removed.insert(member_id);
    conn.close(2u8.into(), b"removed by host");
    Ok(())
}

#[tauri::command]
pub async fn tunnel_set_locked(locked: bool) -> AppResult<()> {
    let state = SESSION.lock().await;
    let room = state.as_ref().and_then(|session| session.room.as_ref()).ok_or_else(|| failure("Somente o hospedeiro pode controlar a sala"))?;
    room.lock().await.locked = locked;
    Ok(())
}

#[tauri::command]
pub async fn tunnel_refresh_invitation() -> AppResult<TunnelStatus> {
    let mut state = SESSION.lock().await;
    let session = state.as_mut().filter(|session| session.room.is_some()).ok_or_else(|| failure("Somente o hospedeiro pode renovar o convite"))?;
    let mut secret = [0u8; 32];
    secret[..16].copy_from_slice(uuid::Uuid::new_v4().as_bytes());
    secret[16..].copy_from_slice(uuid::Uuid::new_v4().as_bytes());
    let expires = now() + 86400;
    let payload = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&Invitation { version: 2, addr: session.endpoint.addr(), secret, expires })?);
    let raw = format!("{}{PREFIX}{payload}", session.status.room_code.as_deref().map(|code| format!("{code}|")).unwrap_or_default());
    let public = if session.public_code.is_some() { Some(crate::core::share_codes::publish("room", &raw).await?) } else { None };
    let mut room = session.room.as_ref().unwrap().lock().await;
    if let Some(code) = &public { room.room_code = code.clone(); session.status.room_code = Some(code.clone()); session.public_code = Some(code.clone()); }
    room.secret = secret;
    room.expires = expires;
    session.status.expires_at = expires;
    session.status.invitation = Some(format!("{}|{PREFIX}{payload}", session.status.room_code.as_deref().unwrap_or("LUX")));
    let mut status = session.status.clone();
    if let Some(code) = &session.public_code { status.invitation = Some(code.clone()); }
    status.members.extend(room.members.values().cloned());
    status.room_locked = room.locked;
    Ok(status)
}

#[cfg(test)]
pub(crate) async fn verify_dedicated_public_relay(port:u16)->AppResult<serde_json::Value> {
    let host_endpoint=Endpoint::builder(presets::N0).clear_ip_transports().alpns(vec![ALPN.to_vec()]).bind().await.map_err(failure)?;
    let mut host=start_host_with(port,host_endpoint).await?;
    attach_server(&mut host,HostedServer{name:"Luxmc isolated P2P server".into(),mc_version:"1.21.1".into(),local_server_id:uuid::Uuid::new_v4().to_string(),resource_pack:None},port).await;
    let invitation=parse_invitation(host.status.invitation.as_ref().unwrap())?;
    let secret=invitation.secret;
    let client_endpoint=Endpoint::builder(presets::N0).clear_ip_transports().bind().await.map_err(failure)?;
    let client=match start_client_with(invitation,client_endpoint).await {Ok(client)=>client,Err(error)=>{host.stop().await;return Err(error)}};
    let result=async {
        let snapshot=read_room_snapshot(client.connection.as_ref().unwrap(),secret).await?;
        if snapshot.hosted_server.is_none() || !snapshot.world_ready {return Err(failure("Servidor dedicado não publicado na sala"));}
        let address=client.status.local_address.as_ref().ok_or_else(||failure("Endereço do convidado ausente"))?;
        let guest_port=address.rsplit(':').next().and_then(|port|port.parse::<u16>().ok()).ok_or_else(||failure("Porta do convidado inválida"))?;
        let response=tokio::time::timeout(Duration::from_secs(20),crate::core::server::ping_async(&reqwest::Client::new(),"127.0.0.1",guest_port)).await.map_err(failure)??;
        if !response.online {return Err(failure("Minecraft não respondeu pelo relay"));}
        let relay=client.connection.as_ref().unwrap().paths().iter().any(|path|path.is_selected() && path.is_relay());
        if !relay {return Err(failure("O teste exigia relay público sem transporte IP direto"));}
        Ok(serde_json::json!({"minecraftResponding":true,"dedicatedMetadata":true,"publicRelay":true,"directIpDisabled":true,"worldReady":snapshot.world_ready}))
    }.await;
    client.stop().await;
    host.stop().await;
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::UdpSocket;

    static LAN_PORT_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

    #[tokio::test]
    async fn dedicated_resource_pack_is_delivered_to_a_separate_guest_process_over_quic() {
        let temporary=tempfile::tempdir().unwrap();let path=temporary.path().join("pack.zip");tokio::fs::write(&path,b"encrypted-resource-pack-fixture").await.unwrap();
        let id=uuid::Uuid::new_v4().to_string();let pack=super::super::resource_packs::host_transfer_fixture(&id,path).await.unwrap();
        let listener=TcpListener::bind("127.0.0.1:0").await.unwrap();let port=listener.local_addr().unwrap().port();
        let mut host=start_host(port).await.unwrap();
        attach_server(&mut host,HostedServer{name:"Pack fixture".into(),mc_version:"1.21.1".into(),local_server_id:id.clone(),resource_pack:Some(pack.clone())},port).await;
        let invitation=host.status.invitation.clone().unwrap();let url=pack.url();
        let child=tokio::task::spawn_blocking(move || {
            crate::core::process::std_command(std::env::current_exe().unwrap()).args(["--exact","network::p2p_tunnel::tests::resource_pack_guest_fixture","--ignored","--nocapture"])
                .env("LUXMC_PACK_INVITE",invitation).env("LUXMC_PACK_URL",url).output().unwrap()
        });
        let result=tokio::time::timeout(Duration::from_secs(90),child).await.unwrap().unwrap();
        host.stop().await;super::super::resource_packs::clear_host(&id).await;
        assert!(result.status.success(),"guest failed: {} {}",String::from_utf8_lossy(&result.stdout),String::from_utf8_lossy(&result.stderr));
    }

    #[tokio::test]
    #[ignore = "Auxiliary guest used only by the parent process integration test"]
    async fn resource_pack_guest_fixture() {
        let Ok(invitation)=std::env::var("LUXMC_PACK_INVITE") else {return;};
        let client=start_client(&invitation).await.unwrap();
        let expected=std::env::var("LUXMC_PACK_URL").unwrap();
        tokio::time::timeout(Duration::from_secs(35),async {
            loop {
                if client.client_room.as_ref().unwrap().lock().await.hosted_server.as_ref().and_then(|server|server.resource_pack.as_ref()).is_some() {break;}
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        }).await.unwrap();
        let response=reqwest::Client::new().get(expected).send().await.unwrap().error_for_status().unwrap().bytes().await.unwrap();
        assert_eq!(response.as_ref(),b"encrypted-resource-pack-fixture");client.stop().await;
    }

    #[tokio::test]
    async fn dedicated_server_metadata_and_game_bytes_reach_guests_without_a_lan_world() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let echo = tokio::spawn(async move {
            let mut jobs = JoinSet::new();
            loop { let (mut stream, _) = listener.accept().await.unwrap(); jobs.spawn(async move { let (mut read, mut write) = stream.split(); let _ = tokio::io::copy(&mut read, &mut write).await; }); }
        });
        let mut host = start_host(port).await.unwrap();
        let id = uuid::Uuid::new_v4().to_string();
        attach_server(&mut host, HostedServer { name: "Dedicated fixture".into(), mc_version: "1.21.1".into(), local_server_id: id.clone(), resource_pack:None }, port).await;
        let invitation = host.status.invitation.as_ref().unwrap().clone();
        let secret = parse_invitation(&invitation).unwrap().secret;
        let client = start_client(&invitation).await.unwrap();
        let snapshot = read_room_snapshot(client.connection.as_ref().unwrap(), secret).await.unwrap();
        let server = snapshot.hosted_server.unwrap();
        assert_eq!(server.local_server_id, id);
        assert_eq!(server.mc_version, "1.21.1");
        assert!(snapshot.world_ready);
        assert_eq!(snapshot.worlds.len(), 1);
        let mut tcp = TcpStream::connect(client.status.local_address.as_ref().unwrap()).await.unwrap();
        tcp.write_all(b"dedicated minecraft connection").await.unwrap();
        let mut result = [0; 30];
        tokio::time::timeout(Duration::from_secs(10), tcp.read_exact(&mut result)).await.unwrap().unwrap();
        assert_eq!(&result, b"dedicated minecraft connection");
        echo.abort();
        tokio::time::timeout(Duration::from_secs(8), async { loop { let snapshot = read_room_snapshot(client.connection.as_ref().unwrap(), secret).await.unwrap(); if !snapshot.world_ready { assert!(snapshot.worlds.is_empty()); break; } tokio::time::sleep(Duration::from_millis(100)).await; } }).await.unwrap();
        client.stop().await;
        host.stop().await;
    }

    #[tokio::test]
    async fn lan_discovery_on_physical_interface_connects_to_encrypted_proxy() {
        let _lan_port_guard = LAN_PORT_LOCK.lock().await;
        let interfaces = super::super::lan_advertiser::interfaces();
        let physical = interfaces.iter().any(|ip| !ip.is_loopback());
        let socket = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::DGRAM, Some(socket2::Protocol::UDP)).unwrap();
        socket.set_reuse_address(true).unwrap();
        socket.bind(&std::net::SocketAddrV4::new(std::net::Ipv4Addr::UNSPECIFIED, 4445).into()).unwrap();
        for interface in interfaces { let _ = socket.join_multicast_v4(&std::net::Ipv4Addr::new(224,0,2,60), &interface); }
        socket.set_nonblocking(true).unwrap();
        let receiver = UdpSocket::from_std(socket.into()).unwrap();
        let listener = TcpListener::bind(("127.0.0.1",0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let echo = tokio::spawn(async move {
            let mut tasks = JoinSet::new();
            loop { let (mut stream,_) = listener.accept().await.unwrap(); tasks.spawn(async move { let (mut read,mut write) = stream.split(); let _ = tokio::io::copy(&mut read,&mut write).await; }); }
        });
        let host = start_host(port).await.unwrap();
        let invitation = parse_invitation(host.status.invitation.as_ref().unwrap()).unwrap();
        let client = start_client_with(invitation,endpoint().await.unwrap()).await.unwrap();
        let proxy = client.status.local_address.as_ref().unwrap().parse::<std::net::SocketAddr>().unwrap();
        let source = tokio::time::timeout(Duration::from_secs(10), async {
            let mut bytes = [0;1024];
            loop {
                let (count,source) = receiver.recv_from(&mut bytes).await.unwrap();
                let packet = String::from_utf8_lossy(&bytes[..count]);
                if packet.contains(&format!("[AD]{}[/AD]",proxy.port())) && (!physical || !source.ip().is_loopback()) { break source.ip(); }
            }
        }).await.unwrap();
        let mut stream = TcpStream::connect((source,proxy.port())).await.unwrap();
        stream.write_all(b"minecraft lan list").await.unwrap();
        let mut response = [0;18];
        tokio::time::timeout(Duration::from_secs(10),stream.read_exact(&mut response)).await.unwrap().unwrap();
        assert_eq!(&response,b"minecraft lan list");
        tokio::time::sleep(Duration::from_secs(2)).await;
        client.stop().await; host.stop().await; echo.abort();
    }

    #[tokio::test]
    async fn guest_world_reaches_creator_and_other_guests_and_is_withdrawn() {
        async fn echo() -> (u16, JoinHandle<()>) {
            let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
            let port = listener.local_addr().unwrap().port();
            (port, tokio::spawn(async move {
                let mut streams = JoinSet::new();
                loop {
                    let (mut tcp, _) = listener.accept().await.unwrap();
                    streams.spawn(async move { let (mut read, mut write) = tcp.split(); let _ = tokio::io::copy(&mut read, &mut write).await; });
                }
            }))
        }
        async fn proxy(session: &TunnelSession, id: &str) -> String {
            tokio::time::timeout(Duration::from_secs(15), async {
                loop {
                    if let Some(address) = session.world_addresses.lock().await.get(id).cloned() { return address; }
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            }).await.unwrap()
        }
        async fn transfer(address: &str, data: &[u8]) {
            let mut tcp = TcpStream::connect(address).await.unwrap();
            tcp.write_all(data).await.unwrap();
            let mut received = vec![0; data.len()];
            tokio::time::timeout(Duration::from_secs(8), tcp.read_exact(&mut received)).await.unwrap().unwrap();
            assert_eq!(received, data);
        }
        let mut host = start_host_as(0, endpoint().await.unwrap(), RoomIdentity::default()).await.unwrap();
        host.world_watch.take().unwrap().abort();
        let invitation = host.status.invitation.as_ref().unwrap();
        let mut owner = start_client_with(parse_invitation(invitation).unwrap(), endpoint().await.unwrap()).await.unwrap();
        let rotated_secret = [99; 32];
        host.room.as_ref().unwrap().lock().await.secret = rotated_secret;
        let refreshed = Invitation { version: 2, addr: host.endpoint.addr(), secret: rotated_secret, expires: now() + 3600 };
        let mut visitor = start_client_with(refreshed, endpoint().await.unwrap()).await.unwrap();
        owner.world_watch.take().unwrap().abort(); visitor.world_watch.take().unwrap().abort();
        let id = owner.endpoint.id().to_string();
        let (first_port, first_echo) = echo().await;
        owner.target_port.as_ref().unwrap().store(first_port, Ordering::Release);
        owner.local_registry.as_ref().unwrap().lock().await.worlds.insert(id.clone(), RoomWorld { owner_id: id.clone(), owner_username: "Alex".into(), motd: "Guest world".into(), local_address: None, compatibility: Some(crate::commands::experience::Compatibility {mc_version:"1.21.1".into(),loader:"fabric".into(),mod_fingerprint:"a".repeat(64),mod_count:3}) });
        let host_proxy = proxy(&host, &id).await;
        let visitor_proxy = proxy(&visitor, &id).await;
        let metadata = host.room.as_ref().unwrap().lock().await.worlds.get(&id).unwrap().compatibility.clone().unwrap();
        assert_eq!(metadata.mc_version,"1.21.1"); assert_eq!(metadata.mod_count,3);
        assert!(!owner.world_addresses.lock().await.contains_key(&id));
        transfer(&host_proxy, b"creator joins guest").await;
        transfer(&visitor_proxy, b"guest joins another guest").await;
        let (second_port, second_echo) = echo().await;
        owner.target_port.as_ref().unwrap().store(second_port, Ordering::Release);
        first_echo.abort();
        transfer(&host_proxy, b"changed LAN port without rejoining").await;
        transfer(&visitor_proxy, b"same room second world").await;
        owner.target_port.as_ref().unwrap().store(0, Ordering::Release);
        owner.local_registry.as_ref().unwrap().lock().await.worlds.clear();
        tokio::time::timeout(Duration::from_secs(10), async {
            while !host.world_addresses.lock().await.is_empty() || !visitor.world_addresses.lock().await.is_empty() { tokio::time::sleep(Duration::from_millis(100)).await; }
        }).await.unwrap();
        assert!(TcpStream::connect(&host_proxy).await.is_err());
        second_echo.abort(); visitor.stop().await; owner.stop().await; host.stop().await;
    }

    #[tokio::test]
    async fn automatic_room_follows_world_changes_without_rejoining() {
        let _lan_port_guard = LAN_PORT_LOCK.lock().await;
        struct TestPorts;
        impl TestPorts {
            fn set(&self, ports: Vec<u16>) { super::super::lan_discovery::set_test_ports(ports); }
        }
        impl Drop for TestPorts {
            fn drop(&mut self) { super::super::lan_discovery::set_test_ports(Vec::new()); }
        }
        let test_ports = TestPorts;
        async fn world() -> (u16, JoinHandle<()>) {
            let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
            let port = listener.local_addr().unwrap().port();
            let server = tokio::spawn(async move {
                let mut jobs = JoinSet::new();
                loop {
                    let (mut socket, _) = listener.accept().await.unwrap();
                    jobs.spawn(async move { let (mut r, mut w) = socket.split(); let _ = tokio::io::copy(&mut r, &mut w).await; });
                }
            });
            (port, server)
        }
        async fn wait_world(host: &TunnelSession, port: u16) {
            tokio::time::timeout(Duration::from_secs(10), async {
                while host.target_port.as_ref().unwrap().load(Ordering::Acquire) != port {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            }).await.unwrap();
        }
        async fn transfer(address: &str, message: &[u8]) {
            let mut socket = TcpStream::connect(address).await.unwrap();
            socket.write_all(message).await.unwrap();
            let mut response = vec![0; message.len()];
            tokio::time::timeout(Duration::from_secs(5), socket.read_exact(&mut response)).await.unwrap().unwrap();
            assert_eq!(response, message);
        }
        let host = start_host_as(0, endpoint().await.unwrap(), RoomIdentity::default()).await.unwrap();
        assert!(!host.room.as_ref().unwrap().lock().await.world_ready);
        let invitation = parse_invitation(host.status.invitation.as_ref().unwrap()).unwrap();
        let secret = invitation.secret;
        let client = start_client_with(invitation, endpoint().await.unwrap()).await.unwrap();
        let address = client.status.local_address.as_ref().unwrap();
        let (first, first_server) = world().await;
        test_ports.set(vec![first]);
        wait_world(&host, first).await;
        transfer(address, b"first world").await;
        first_server.abort();
        let (second, second_server) = world().await;
        test_ports.set(vec![second]);
        wait_world(&host, second).await;
        transfer(address, b"second world with same guest").await;
        let snapshot = read_room_snapshot(client.connection.as_ref().unwrap(), secret).await.unwrap();
        assert!(snapshot.world_ready);
        assert_eq!(snapshot.members.len(), 2);
        second_server.abort();
        test_ports.set(Vec::new());
        wait_world(&host, 0).await;
        tokio::time::timeout(Duration::from_secs(8), async {
            loop {
                if !read_room_snapshot(client.connection.as_ref().unwrap(), secret).await.unwrap().world_ready { break; }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        }).await.unwrap();
        client.stop().await;
        host.stop().await;
    }
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    #[tokio::test]
    async fn encrypted_tunnel_transfers_bytes_and_stops() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let echo = tokio::spawn(async move {
            let mut jobs = JoinSet::new();
            loop {
                let (mut tcp, _) = listener.accept().await.unwrap();
                jobs.spawn(async move {
                    let (mut r, mut w) = tcp.split();
                    let _ = tokio::io::copy(&mut r, &mut w).await;
                });
            }
        });
        assert!(start_host(0).await.is_err());
        let host = start_host(port).await.unwrap();
        let invitation = host.status.invitation.clone().unwrap();
        let mut invalid = parse_invitation(&invitation).unwrap();
        invalid.secret[0] ^= 1;
        let wrong = format!(
            "{PREFIX}{}",
            URL_SAFE_NO_PAD.encode(serde_json::to_vec(&invalid).unwrap())
        );
        assert!(start_client(&wrong).await.is_err());
        *SESSION.lock().await = Some(host);
        stop_owned_server("unrelated-server").await.unwrap();
        assert!(tunnel_status().await.unwrap().is_some());
        let guest_identity = RoomIdentity { username: "Alex".into(), uuid: "alex-uuid".into(), avatar_url: Some("https://example.com/alex.png".into()), display_name: Some("Alex da turma".into()) };
        let mut different_clock_invite = parse_invitation(&invitation).unwrap();
        different_clock_invite.expires = 1;
        let client = start_client_as(different_clock_invite, endpoint().await.unwrap(), guest_identity).await.unwrap();
        let local = client.status.local_address.clone().unwrap();
        let status = tunnel_status().await.unwrap().unwrap();
        assert_eq!(status.members.len(), 2);
        assert_eq!(status.max_players, 10);
        assert!(status.members.iter().any(|member| member.username == "Alex" && !member.is_host));
        tunnel_set_locked(true).await.unwrap();
        assert!(start_client(&invitation).await.is_err());
        assert!(tunnel_status().await.unwrap().unwrap().room_locked);
        tunnel_set_locked(false).await.unwrap();
        let mut tcp = TcpStream::connect(&local).await.unwrap();
        let payload = vec![42u8; 1024 * 1024];
        let (mut read, mut write) = tcp.split();
        let mut received = vec![0; payload.len()];
        tokio::time::timeout(Duration::from_secs(20), async {
            let (sent, echoed) = tokio::join!(write.write_all(&payload), read.read_exact(&mut received));
            sent.unwrap(); echoed.unwrap();
        }).await.unwrap();
        assert_eq!(received, payload);
        let mut extra = TcpStream::connect(&local).await.unwrap();
        extra.write_all(b"status and login").await.unwrap();
        let mut extra_bytes = [0; 16];
        tokio::time::timeout(Duration::from_secs(10), extra.read_exact(&mut extra_bytes)).await.unwrap().unwrap();
        assert_eq!(&extra_bytes, b"status and login");
        drop(extra);
        let snapshot = tokio::time::timeout(Duration::from_secs(3), read_room_snapshot(client.connection.as_ref().unwrap(), parse_invitation(&invitation).unwrap().secret)).await.unwrap().unwrap();
        assert_eq!(snapshot.members.len(), 2);
        assert_eq!(snapshot.room_code, status.room_code.unwrap());
        let renewed = tunnel_refresh_invitation().await.unwrap();
        assert_ne!(renewed.invitation.as_ref().unwrap(), &invitation);
        assert!(start_client(&invitation).await.is_err());
        tcp.write_all(b"still connected").await.unwrap();
        let mut echo_bytes = [0; 15];
        tokio::time::timeout(Duration::from_secs(10), tcp.read_exact(&mut echo_bytes)).await.unwrap().unwrap();
        assert_eq!(&echo_bytes, b"still connected");
        let member_id = client.endpoint.id().to_string();
        tunnel_kick_member(member_id.clone()).await.unwrap();
        assert_eq!(tunnel_status().await.unwrap().unwrap().members.len(), 1);
        let mut ended = Vec::new();
        let _ = tokio::time::timeout(Duration::from_secs(10), tcp.read_to_end(&mut ended)).await.unwrap();
        assert!(ended.is_empty());
        let room = SESSION.lock().await.as_ref().unwrap().room.clone().unwrap();
        assert_eq!(room.lock().await.admission(&member_id), Err(4));
        client.stop().await;
        assert!(TcpStream::connect(local).await.is_err());
        room.lock().await.expires = 0;
        assert!(start_client(renewed.invitation.as_ref().unwrap()).await.err().unwrap().to_string().contains("expirou"));
        stop_session().await.unwrap();
        assert!(tunnel_status().await.unwrap().is_none());
        echo.abort();
    }

    #[test]
    fn game_windows_bound_queueing_without_capping_a_relay_path() {
        let queue_ms_at_10_mbps = GAME_STREAM_WINDOW as u64 * 8 * 1000 / 10_000_000;
        assert!(queue_ms_at_10_mbps <= 900, "stream window queues {queue_ms_at_10_mbps}ms at 10Mbps");
        let relay_ceiling_mbps = GAME_STREAM_WINDOW as u64 * 8 / 150_000;
        assert!(relay_ceiling_mbps >= 40, "stream window caps a 150ms relay at {relay_ceiling_mbps}Mbps");
        assert!(GAME_SEND_WINDOW <= 2 * GAME_STREAM_WINDOW as u64);
        assert!(LOCAL_TCP_BUFFER <= 128 * 1024);
        assert!(GAME_PUMP_BUFFER >= 64 * 1024);
    }

    #[test]
    fn host_status_reports_worst_guest_path() {
        assert_eq!(summarize_paths(&[]), None);
        assert_eq!(summarize_paths(&[(false, 24), (false, 41)]), Some(("Direto P2P", 41)));
        assert_eq!(summarize_paths(&[(false, 24), (true, 173)]), Some(("Relay criptografado", 173)));
    }

    #[test]
    fn pro_room_admits_nineteen_guests_and_counts_the_host() {
        let mut room = RoomRegistry { max_players: PRO_ROOM_CAPACITY, ..RoomRegistry::default() };
        for index in 0..19 {
            let id = format!("guest-{index}");
            assert!(room.admission(&id).is_ok());
            room.members.insert(id.clone(), TunnelMember::new(id, RoomIdentity::default(), false));
        }
        assert_eq!(room.capacity(), 20);
        assert_eq!(room.admission("twenty-first"), Err(2));
        assert_eq!(room.snapshot().max_players, 20);
        room.max_players = usize::MAX;
        assert_eq!(room.capacity(), 10);
    }

    #[test]
    fn lan_plan_limits_and_expiration_are_separate_from_dedicated_capacity() {
        let now = 100;
        for (plan, limit) in [("free", FREE_LAN_CAPACITY), ("plus", 5), ("pro", 10)] {
            assert_eq!(lan_capacity(&serde_json::json!({"membership":{"plan":plan,"expiresAt":101}}),now),limit);
            let mut room = RoomRegistry { max_players:limit, ..RoomRegistry::default() };
            for index in 0..limit-1 { let id=format!("peer-{index}"); assert!(room.admission(&id).is_ok()); room.members.insert(id.clone(),TunnelMember::new(id,RoomIdentity::default(),false)); }
            assert_eq!(room.admission("full"),Err(2));
            room.members.remove("peer-0"); assert!(room.admission("replacement").is_ok());
        }
        assert_eq!(lan_capacity(&serde_json::json!({"membership":{"plan":"plus","expiresAt":99}}),now),FREE_LAN_CAPACITY);
    }

    #[test]
    fn room_capacity_counts_host_and_rejects_duplicates_removed_and_locked_members() {
        let mut room = RoomRegistry::default();
        for index in 0..9 {
            let id = format!("peer-{index}");
            assert!(room.admission(&id).is_ok());
            room.members.insert(id.clone(), TunnelMember::new(id, RoomIdentity::default(), false));
        }
        assert_eq!(room.admission("eleventh-person"), Err(2));
        assert_eq!(room.admission("peer-0"), Err(2));
        room.remove("peer-0");
        assert!(room.admission("new-guest").is_ok());
        room.removed.insert("peer-0".into());
        assert_eq!(room.admission("peer-0"), Err(4));
        room.locked = true;
        assert_eq!(room.admission("new-guest"), Err(3));
    }

    #[test]
    fn validates_account_metadata_without_accepting_script_avatar_urls() {
        let avatar = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+aX1cAAAAASUVORK5CYII=";
        assert!(valid_avatar(avatar));
        assert!(!valid_avatar("data:image/svg+xml,<svg/>"));
        assert!(!valid_avatar("https://user:secret@example.com/avatar.png"));
        assert!(RoomIdentity { username: "\n".into(), ..RoomIdentity::default() }.validate().is_err());
        assert!(RoomIdentity { username: "x".repeat(33), ..RoomIdentity::default() }.validate().is_err());
        assert!(RoomIdentity { avatar_url: Some("javascript:alert(1)".into()), ..RoomIdentity::default() }.validate().unwrap().avatar_url.is_none());
    }

    #[tokio::test]
    #[ignore = "uses public relay infrastructure"]
    async fn relay_only_transfers_without_direct_ip_transport() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let echo = tokio::spawn(async move {
            let mut jobs = JoinSet::new();
            loop {
                let (mut tcp, _) = listener.accept().await.unwrap();
                jobs.spawn(async move {
                    let (mut r, mut w) = tcp.split();
                    let _ = tokio::io::copy(&mut r, &mut w).await;
                });
            }
        });
        let host_ep = Endpoint::builder(presets::N0)
            .clear_ip_transports()
            .alpns(vec![ALPN.to_vec()])
            .bind()
            .await
            .unwrap();
        let host = start_host_with(port, host_ep).await.unwrap();
        let client_ep = Endpoint::builder(presets::N0)
            .clear_ip_transports()
            .bind()
            .await
            .unwrap();
        let invite = parse_invitation(host.status.invitation.as_ref().unwrap()).unwrap();
        let client = start_client_with(invite, client_ep).await.unwrap();
        let mut socket = TcpStream::connect(client.status.local_address.as_ref().unwrap())
            .await
            .unwrap();
        socket.write_all(b"luxmc relay verified").await.unwrap();
        let mut received = [0; 20];
        tokio::time::timeout(Duration::from_secs(15), socket.read_exact(&mut received))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(&received, b"luxmc relay verified");
        assert!(client
            .connection
            .as_ref()
            .unwrap()
            .paths()
            .iter()
            .any(|p| p.is_selected() && p.is_relay()));
        drop(socket);
        client.stop().await;
        host.stop().await;
        echo.abort();
    }

    #[tokio::test]
    #[ignore = "uses published invite service"]
    async fn published_short_invitation_connects_to_the_running_room() {
        let listener = TcpListener::bind(("127.0.0.1",0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let echo = tokio::spawn(async move {
            let mut tasks = JoinSet::new();
            loop { let (mut stream,_) = listener.accept().await.unwrap(); tasks.spawn(async move { let (mut read,mut write) = stream.split(); let _ = tokio::io::copy(&mut read,&mut write).await; }); }
        });
        let status = host_world(Some(port),None,None).await.unwrap();
        let code = status.invitation.as_ref().unwrap();
        assert!(crate::core::share_codes::is_short_code(code));
        let raw = crate::core::share_codes::resolve(code,"room").await.unwrap();
        let client = start_client_with(parse_invitation(&raw).unwrap(),endpoint().await.unwrap()).await.unwrap();
        let mut stream = TcpStream::connect(client.status.local_address.as_ref().unwrap()).await.unwrap();
        stream.write_all(b"private invite").await.unwrap();
        let mut response = [0;14];
        tokio::time::timeout(Duration::from_secs(10),stream.read_exact(&mut response)).await.unwrap().unwrap();
        assert_eq!(&response,b"private invite");
        client.stop().await; stop_session().await.unwrap(); echo.abort();
    }
    #[test]
    fn invitation_accepts_links_and_different_computer_clocks() {
        let key = iroh::SecretKey::generate();
        for expires in [1, now() + 172800] {
            let invite = Invitation { version: 2, addr: EndpointAddr::new(key.public()), secret: [8; 32], expires };
            let raw = format!("LUX-ABCD|{PREFIX}{}", URL_SAFE_NO_PAD.encode(serde_json::to_vec(&invite).unwrap()));
            assert_eq!(parse_invitation(&raw).unwrap().expires, expires);
            let mut link = url::Url::parse("luxmc://join/world").unwrap();
            link.query_pairs_mut().append_pair("invitation", &raw);
            assert_eq!(parse_invitation(link.as_str()).unwrap().secret, [8; 32]);
        }
    }

    #[test]
    fn saves_local_world_without_losing_existing_servers_or_metadata() {
        use fastnbt::Value;
        use std::collections::HashMap;
        let original: HashMap<String, Value> = HashMap::from([("custom".into(), Value::Int(42)), ("servers".into(), Value::List(vec![Value::Compound(HashMap::from([("name".into(), Value::String("Meu servidor".into())), ("ip".into(), Value::String("example.org".into()))]))]))]);
        let bytes = fastnbt::to_bytes(&original).unwrap();
        let added = saved_server_bytes(Some(&bytes), "127.0.0.1:54321").unwrap();
        let updated = saved_server_bytes(Some(&added), "127.0.0.1:54322").unwrap();
        let root: HashMap<String, Value> = fastnbt::from_bytes(&updated).unwrap();
        assert_eq!(root.get("custom"), Some(&Value::Int(42)));
        let Value::List(servers) = &root["servers"] else { panic!("missing servers") };
        assert_eq!(servers.len(), 2);
        let Value::Compound(saved) = &servers[1] else { panic!("missing entry") };
        assert_eq!(saved["ip"], Value::String("127.0.0.1:54322".into()));
        assert!(saved_server_bytes(Some(b"invalid"), "127.0.0.1:1").is_err());
    }

    #[test]
    fn rejects_malformed_and_oversized_invitations() {
        assert!(parse_invitation("abc").is_err());
        assert!(parse_invitation(&"x".repeat(4097)).is_err());
    }

    #[test]
    fn lan_advertisement_uses_the_local_tunnel_port() {
        assert_eq!(
            lan_advertisement(42875),
            "[MOTD]§b[Luxmc] §fMundo de Amigo[/MOTD][AD]42875[/AD]"
        );
    }
}
