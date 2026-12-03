CREATE TABLE IF NOT EXISTS lux_dedicated_servers (
    id TEXT PRIMARY KEY,
    owner_social_id TEXT NOT NULL,
    owner_username TEXT NOT NULL,
    name TEXT NOT NULL,
    slug TEXT NOT NULL UNIQUE,
    mc_version TEXT NOT NULL,
    loader TEXT NOT NULL DEFAULT 'vanilla',
    modpack_name TEXT,
    modpack_source TEXT,
    modpack_project_id TEXT,
    status TEXT NOT NULL DEFAULT 'offline',
    players_online INTEGER NOT NULL DEFAULT 0,
    max_players INTEGER NOT NULL DEFAULT 20,
    ram_mb INTEGER NOT NULL DEFAULT 4096,
    invite_code TEXT,
    tunnel_address TEXT NOT NULL,
    last_heartbeat_at INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_lux_dedicated_servers_owner ON lux_dedicated_servers(owner_social_id);
CREATE INDEX IF NOT EXISTS idx_lux_dedicated_servers_status ON lux_dedicated_servers(status, last_heartbeat_at);

CREATE TABLE IF NOT EXISTS lux_tunnel_connections (
    id TEXT PRIMARY KEY,
    server_id TEXT NOT NULL,
    server_name TEXT NOT NULL,
    server_slug TEXT NOT NULL,
    host_username TEXT NOT NULL,
    guest_username TEXT,
    guest_social_id TEXT,
    event_type TEXT NOT NULL,
    transport TEXT NOT NULL DEFAULT 'luxmc-p2p',
    active INTEGER NOT NULL DEFAULT 1,
    connected_at INTEGER NOT NULL,
    disconnected_at INTEGER
);

CREATE INDEX IF NOT EXISTS idx_lux_tunnel_connections_server ON lux_tunnel_connections(server_id, connected_at DESC);
CREATE INDEX IF NOT EXISTS idx_lux_tunnel_connections_active ON lux_tunnel_connections(active, connected_at DESC);
