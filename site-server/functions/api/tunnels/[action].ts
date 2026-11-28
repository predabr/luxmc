import type { SiteContext, Database } from '../../../lib/types.js';
import { json, limited, readJson, sameOrigin } from '../../../lib/accounts.js';
import { commerceIdentity, fail, nowSeconds } from '../../../lib/membership.js';
import { requireOwnerSession } from '../../../lib/owner-security.js';
import { isOwnerIdentity } from '../../../lib/owner.js';

const TUNNEL_SUFFIX = '.luxmc.play';
const STALE_SECONDS = 180;

function slugify(value: string): string {
    const clean = value
        .normalize('NFD')
        .replace(/[\u0300-\u036f]/g, '')
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, '-')
        .replace(/^-+|-+$/g, '')
        .slice(0, 28);
    return clean || 'servidor';
}

function normalizeAddressSlug(raw: string): string {
    return raw
        .trim()
        .toLowerCase()
        .replace(/^luxmc:\/\/(?:server|join)\//, '')
        .replace(/\.luxmc\.play$/, '')
        .replace(/\.luxmc$/, '')
        .replace(/[^a-z0-9-]+/g, '')
        .slice(0, 48);
}

async function ensureSchema(db: Database) {
    await db.batch([
        db.prepare(`CREATE TABLE IF NOT EXISTS lux_dedicated_servers (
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
        )`),
        db.prepare(`CREATE TABLE IF NOT EXISTS lux_tunnel_connections (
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
        )`)
    ]);
}

function formatServerRow(row: Record<string, any>, now: number) {
    const fresh = row.status === 'online' && Number(row.last_heartbeat_at || 0) >= now - STALE_SECONDS;
    return {
        id: String(row.id),
        ownerSocialId: String(row.owner_social_id),
        ownerUsername: String(row.owner_username),
        name: String(row.name),
        slug: String(row.slug),
        address: String(row.tunnel_address),
        mcVersion: String(row.mc_version),
        loader: String(row.loader || 'vanilla'),
        modpackName: row.modpack_name || null,
        modpackSource: row.modpack_source || null,
        modpackProjectId: row.modpack_project_id || null,
        status: fresh ? 'online' : 'offline',
        playersOnline: fresh ? Number(row.players_online || 0) : 0,
        maxPlayers: Number(row.max_players || 20),
        ramMb: Number(row.ram_mb || 4096),
        hasInvite: Boolean(row.invite_code && fresh),
        lastHeartbeatAt: Number(row.last_heartbeat_at || 0),
        createdAt: Number(row.created_at || 0),
        updatedAt: Number(row.updated_at || 0)
    };
}

const CORS_HEADERS: Record<string, string> = {
    'Access-Control-Allow-Origin': '*',
    'Access-Control-Allow-Methods': 'GET, POST, OPTIONS',
    'Access-Control-Allow-Headers': 'Content-Type, Authorization, X-Luxmc-CSRF',
    'Access-Control-Max-Age': '86400'
};

function withCors(response: Response): Response {
    const res = new Response(response.body, response);
    for (const [k, v] of Object.entries(CORS_HEADERS)) res.headers.set(k, v);
    return res;
}

export async function onRequest({ request, env, params }: SiteContext) {
    if (request.method === 'OPTIONS') {
        return new Response(null, { status: 204, headers: CORS_HEADERS });
    }
    const db = env.SOCIAL_DB;
    if (!db) return withCors(json({ error: 'Banco de dados indisponível.' }, 503));
    const action = params.action || '';
    const now = nowSeconds();

    try {
        await ensureSchema(db);

        if (request.method === 'GET' && action === 'resolve') {
            const url = new URL(request.url);
            const rawAddress = url.searchParams.get('address') || '';
            const guestUsername = (url.searchParams.get('guest') || '').trim().slice(0, 32) || null;
            const slug = normalizeAddressSlug(rawAddress);
            if (!slug) return withCors(fail('Informe o endereço exclusivo do servidor (ex.: meu-mundo.luxmc.play).', 400));

            const row = await db
                .prepare('SELECT * FROM lux_dedicated_servers WHERE slug = ? OR lower(tunnel_address) = ? LIMIT 1')
                .bind(slug, rawAddress.trim().toLowerCase())
                .first();

            if (!row) return withCors(fail('Nenhum servidor encontrado com este endereço exclusivo.', 404));
            const fresh = row.status === 'online' && Number(row.last_heartbeat_at || 0) >= now - STALE_SECONDS;
            if (!fresh || !row.invite_code) {
                return withCors(fail('Este servidor está offline no momento. Peça ao anfitrião para iniciar o servidor e ativar o Túnel LuxMC.', 409));
            }

            await db
                .prepare(`INSERT INTO lux_tunnel_connections
                    (id, server_id, server_name, server_slug, host_username, guest_username, guest_social_id, event_type, transport, active, connected_at, disconnected_at)
                    VALUES (?, ?, ?, ?, ?, ?, NULL, 'player_join', 'luxmc-p2p', 1, ?, NULL)`)
                .bind(
                    crypto.randomUUID(),
                    String(row.id),
                    String(row.name),
                    String(row.slug),
                    String(row.owner_username),
                    guestUsername,
                    now
                )
                .run();

            return withCors(json({
                server: formatServerRow(row, now),
                inviteCode: String(row.invite_code)
            }));
        }

        if (request.method === 'GET' && action === 'list') {
            const url = new URL(request.url);
            const ownerId = (url.searchParams.get('ownerId') || '').trim();
            const query = ownerId
                ? db.prepare('SELECT * FROM lux_dedicated_servers WHERE owner_social_id = ? ORDER BY updated_at DESC LIMIT 50').bind(ownerId)
                : db.prepare('SELECT * FROM lux_dedicated_servers WHERE status = ? AND last_heartbeat_at >= ? ORDER BY players_online DESC, updated_at DESC LIMIT 50').bind('online', now - STALE_SECONDS);
            const { results } = await query.all();
            return withCors(json({ servers: results.map(r => formatServerRow(r, now)) }));
        }

        if (request.method !== 'POST') return withCors(json({ error: 'Método não permitido.' }, 405));
        const body = await readJson(request, 16384);

        if (action === 'admin_dashboard') {
            if (!sameOrigin(request)) return withCors(json({ error: 'Origem não permitida.' }, 403));
            const me = await commerceIdentity(request, db);
            if (!me) return withCors(fail('Entre com sua conta de dono.', 401));
            if (!isOwnerIdentity(env.OWNER_SOCIAL_ID, me.id)) return withCors(fail('Acesso restrito ao dono.', 403));
            await requireOwnerSession(request, db, me.id, false);

            const staleCutoff = now - STALE_SECONDS;
            await db.batch([
                db.prepare("UPDATE lux_dedicated_servers SET status = 'offline', players_online = 0 WHERE status = 'online' AND last_heartbeat_at < ?").bind(staleCutoff),
                db.prepare("UPDATE lux_tunnel_connections SET active = 0, disconnected_at = COALESCE(disconnected_at, ?) WHERE active = 1 AND server_id IN (SELECT id FROM lux_dedicated_servers WHERE status != 'online')").bind(now)
            ]);

            const [serversRes, connectionsRes, statsRow] = await Promise.all([
                db.prepare('SELECT * FROM lux_dedicated_servers ORDER BY status DESC, last_heartbeat_at DESC LIMIT 100').all(),
                db.prepare('SELECT * FROM lux_tunnel_connections ORDER BY connected_at DESC LIMIT 120').all(),
                db.prepare(`SELECT
                    (SELECT COUNT(*) FROM lux_dedicated_servers) AS total_servers,
                    (SELECT COUNT(*) FROM lux_dedicated_servers WHERE status = 'online' AND last_heartbeat_at >= ?) AS online_servers,
                    (SELECT COALESCE(SUM(players_online), 0) FROM lux_dedicated_servers WHERE status = 'online' AND last_heartbeat_at >= ?) AS active_players,
                    (SELECT COUNT(*) FROM lux_tunnel_connections WHERE active = 1) AS active_connections,
                    (SELECT COUNT(*) FROM lux_tunnel_connections) AS total_connections
                `).bind(staleCutoff, staleCutoff).first()
            ]);

            return withCors(json({
                stats: {
                    totalServers: Number(statsRow?.total_servers || 0),
                    onlineServers: Number(statsRow?.online_servers || 0),
                    activePlayers: Number(statsRow?.active_players || 0),
                    activeConnections: Number(statsRow?.active_connections || 0),
                    totalConnections: Number(statsRow?.total_connections || 0)
                },
                servers: serversRes.results.map(r => formatServerRow(r, now)),
                connections: connectionsRes.results.map(c => ({
                    id: String(c.id),
                    serverId: String(c.server_id),
                    serverName: String(c.server_name),
                    serverSlug: String(c.server_slug),
                    hostUsername: String(c.host_username),
                    guestUsername: c.guest_username || null,
                    eventType: String(c.event_type),
                    transport: String(c.transport || 'luxmc-p2p'),
                    active: Number(c.active || 0) === 1,
                    connectedAt: Number(c.connected_at || 0),
                    disconnectedAt: c.disconnected_at ? Number(c.disconnected_at) : null
                }))
            }));
        }

        const ipKey = request.headers.get('CF-Connecting-IP') || 'launcher';
        if (await limited(db, `tunnels:${action}:${ipKey}`, 60, 90)) return withCors(fail('Muitas requisições. Aguarde um instante.', 429));

        if (action === 'register') {
            const serverId = String(body.serverId || '').trim().slice(0, 80);
            const name = String(body.name || '').trim().slice(0, 64);
            const ownerSocialId = String(body.ownerSocialId || 'local').trim().slice(0, 80);
            const ownerUsername = String(body.ownerUsername || 'Anfitrião').trim().slice(0, 32);
            const mcVersion = String(body.mcVersion || '1.21.1').trim().slice(0, 32);
            const loader = String(body.loader || 'vanilla').trim().slice(0, 24);
            const modpackName = body.modpackName ? String(body.modpackName).trim().slice(0, 80) : null;
            const modpackSource = body.modpackSource ? String(body.modpackSource).trim().slice(0, 24) : null;
            const modpackProjectId = body.modpackProjectId ? String(body.modpackProjectId).trim().slice(0, 64) : null;
            const inviteCode = body.inviteCode ? String(body.inviteCode).trim().slice(0, 1024) : null;
            const maxPlayers = Math.max(1, Math.min(100, Number(body.maxPlayers || 20)));
            const ramMb = Math.max(512, Math.min(32768, Number(body.ramMb || 4096)));
            const playersOnline = Math.max(0, Math.min(maxPlayers, Number(body.playersOnline || 0)));

            if (!serverId || !name) return withCors(fail('Dados do servidor incompletos.', 400));

            const existing = await db.prepare('SELECT slug, created_at FROM lux_dedicated_servers WHERE id = ?').bind(serverId).first();
            let slug = existing?.slug ? String(existing.slug) : '';
            if (!slug) {
                const base = slugify(String(body.preferredSlug || name));
                const suffix = serverId.replace(/[^a-z0-9]/gi, '').toLowerCase().slice(0, 4) || Math.random().toString(36).slice(2, 6);
                const taken = await db.prepare('SELECT id FROM lux_dedicated_servers WHERE slug = ?').bind(base).first();
                slug = taken ? `${base}-${suffix}` : base;
            }
            const tunnelAddress = `${slug}${TUNNEL_SUFFIX}`;
            const status = inviteCode ? 'online' : 'offline';

            await db.prepare(`INSERT INTO lux_dedicated_servers
                (id, owner_social_id, owner_username, name, slug, mc_version, loader, modpack_name, modpack_source, modpack_project_id, status, players_online, max_players, ram_mb, invite_code, tunnel_address, last_heartbeat_at, created_at, updated_at)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                ON CONFLICT(id) DO UPDATE SET
                    owner_social_id = excluded.owner_social_id,
                    owner_username = excluded.owner_username,
                    name = excluded.name,
                    mc_version = excluded.mc_version,
                    loader = excluded.loader,
                    modpack_name = COALESCE(excluded.modpack_name, lux_dedicated_servers.modpack_name),
                    modpack_source = COALESCE(excluded.modpack_source, lux_dedicated_servers.modpack_source),
                    modpack_project_id = COALESCE(excluded.modpack_project_id, lux_dedicated_servers.modpack_project_id),
                    status = excluded.status,
                    players_online = excluded.players_online,
                    max_players = excluded.max_players,
                    ram_mb = excluded.ram_mb,
                    invite_code = excluded.invite_code,
                    last_heartbeat_at = excluded.last_heartbeat_at,
                    updated_at = excluded.updated_at`)
                .bind(
                    serverId, ownerSocialId, ownerUsername, name, slug, mcVersion, loader,
                    modpackName, modpackSource, modpackProjectId, status, playersOnline,
                    maxPlayers, ramMb, inviteCode, tunnelAddress, now,
                    existing?.created_at ? Number(existing.created_at) : now, now
                )
                .run();

            if (inviteCode) {
                await db.batch([
                    db.prepare("UPDATE lux_tunnel_connections SET active = 0, disconnected_at = ? WHERE server_id = ? AND event_type = 'tunnel_open' AND active = 1").bind(now, serverId),
                    db.prepare(`INSERT INTO lux_tunnel_connections
                        (id, server_id, server_name, server_slug, host_username, guest_username, guest_social_id, event_type, transport, active, connected_at, disconnected_at)
                        VALUES (?, ?, ?, ?, ?, NULL, NULL, 'tunnel_open', 'luxmc-p2p', 1, ?, NULL)`)
                        .bind(crypto.randomUUID(), serverId, name, slug, ownerUsername, now)
                ]);
            }

            const updated = await db.prepare('SELECT * FROM lux_dedicated_servers WHERE id = ?').bind(serverId).first();
            return withCors(json({ server: formatServerRow(updated!, now) }));
        }

        if (action === 'heartbeat') {
            const serverId = String(body.serverId || '').trim();
            if (!serverId) return withCors(fail('serverId obrigatório.', 400));
            const playersOnline = Math.max(0, Number(body.playersOnline || 0));
            const status = body.status === 'offline' ? 'offline' : 'online';
            const inviteCode = body.inviteCode ? String(body.inviteCode).trim().slice(0, 1024) : null;

            await db.prepare(`UPDATE lux_dedicated_servers
                SET status = ?, players_online = ?, invite_code = COALESCE(?, invite_code), last_heartbeat_at = ?, updated_at = ?
                WHERE id = ?`)
                .bind(status, playersOnline, inviteCode, now, now, serverId)
                .run();
            return withCors(json({ ok: true, timestamp: now }));
        }

        if (action === 'close') {
            const serverId = String(body.serverId || '').trim();
            if (!serverId) return withCors(fail('serverId obrigatório.', 400));
            await db.batch([
                db.prepare("UPDATE lux_dedicated_servers SET status = 'offline', players_online = 0, invite_code = NULL, updated_at = ? WHERE id = ?").bind(now, serverId),
                db.prepare("UPDATE lux_tunnel_connections SET active = 0, disconnected_at = ? WHERE server_id = ? AND active = 1").bind(now, serverId)
            ]);
            return withCors(json({ ok: true }));
        }

        return withCors(fail('Ação desconhecida.', 404));
    } catch (error: any) {
        return withCors(json({ error: error?.message || 'Erro interno nos túneis LuxMC.' }, error?.status || 500));
    }
}
