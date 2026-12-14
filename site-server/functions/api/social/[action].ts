import { membership } from "../../../lib/membership.js";
import { activeProfileImage, isProfileGif, retainedProfileImage, activeProfileStyle, parseProfileStyle, profileBenefits, profileStyleAllowed, retainedProfileStyle } from '../../../lib/profile-style.js';
import type { SiteContext } from "../../../lib/types.js";
import { validatePublicProfile } from "../../../lib/public-profile.js";
import { validAvatar } from "../../../lib/avatar.js";
import { isOwnerIdentity } from "../../../lib/owner.js";
import { friendSnapshot } from "../../../lib/social.js";
import { authenticate, sameOrigin, sessionToken } from "../../../lib/accounts.js";
const headers = { "Content-Type": "application/json", "Cache-Control": "no-store", "X-Content-Type-Options": "nosniff" };
const respond = (data: any, status: any = 200) => new Response(JSON.stringify(data), { status, headers });
const digest = async (value: any) => Array.from(new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(value))), (b: any) => b.toString(16).padStart(2, "0")).join("");
const nickname = (value: any) => typeof value === "string" && /^[A-Za-z0-9_]{3,16}$/.test(value);
const shortText = (value: any, max: any) => typeof value === "string" ? value.slice(0, max) : "";
export function validServer(host: any, port: any) {
    if (typeof host !== "string" || host.length > 253 || !Number.isInteger(port) || port < 1 || port > 65535)
        return false;
    if (host.startsWith("[")) {
        try {
            return new URL(`http://${host}:${port}`).hostname === host.toLowerCase();
        }
        catch {
            return false;
        }
    }
    return host.split(".").every((label: any) => /^[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?$/.test(label));
}
async function limited(db: any, key: any, now: any, window: any, max: any) {
    const bucket = `${key}:${Math.floor(now / window)}`;
    const row = await db.prepare("INSERT INTO social_limits(bucket, count, expires_at) VALUES (?, 1, ?) ON CONFLICT(bucket) DO UPDATE SET count = count + 1 RETURNING count")
        .bind(bucket, now + window).first();
    return row.count > max;
}
let cachedTurnIce: { expiresAt: number; servers: unknown[] } | null = null;

export async function onRequest({ request, env, params, waitUntil }: SiteContext) {
    if (!sameOrigin(request))
        return respond({ error: "Origem não permitida" }, 403);
    if (request.method !== "POST")
        return respond({ error: "Method not allowed" }, 405);
    if (!env.SOCIAL_DB)
        return respond({ error: "O serviço social ainda não foi configurado no portal." }, 503);
    if (!request.headers.get("Content-Type")?.startsWith("application/json"))
        return respond({ error: "JSON required" }, 415);
    if (Number(request.headers.get("Content-Length")) > (params.action === "profile_save" ? 1950000 : params.action === "appearance_save" ? 3000000 : params.action === "voice_signal" ? 65536 : 4096))
        return respond({ error: "Request too large" }, 413);
    const action = params.action;
    if (!["register", "sync", "search", "community", "invite", "accept", "remove", "block", "unblock", "room_create", "room_join", "room_close", "stream_ticket", "profile_get", "profile_save", "appearance_save", "owner_users", "owner_tags", "owner_plan", "owner_delete", "voice_invite", "voice_signal", "voice_poll", "voice_leave", "voice_ice"].includes(action))
        return respond({ error: "Unknown action" }, 404);
    const bearer = sessionToken(request);
    if (!bearer)
        return respond({ error: "Authentication required" }, 401);
    const db = env.SOCIAL_DB;
    const now = Math.floor(Date.now() / 1000);
    try {
        const reader = request.body?.getReader();
        let raw = "";
        let byteCount = 0;
        if (reader) {
            const decoder = new TextDecoder();
            while (true) {
                const { done, value } = await reader.read();
                if (done)
                    break;
                byteCount += value.byteLength;
                if (byteCount > (params.action === "profile_save" ? 1950000 : params.action === "appearance_save" ? 3000000 : params.action === "voice_signal" ? 65536 : 4096)) {
                    await reader.cancel();
                    return respond({ error: "Request too large" }, 413);
                }
                raw += decoder.decode(value, { stream: true });
            }
            raw += decoder.decode();
        }
        let body;
        try {
            body = JSON.parse(raw);
        }
        catch {
            return respond({ error: "Invalid JSON" }, 400);
        }
        if (!body || typeof body !== "object" || Array.isArray(body))
            return respond({ error: "Invalid body" }, 400);
        const tokenHash = await digest(bearer);
        const ipHash = await digest(request.headers.get("CF-Connecting-IP") || "local");
        const isVoiceAction = action === "voice_poll" || action === "voice_signal" || action === "voice_ice";
        if (await limited(db, isVoiceAction ? `voice:${ipHash}` : `ip:${ipHash}`, now, 60, isVoiceAction ? 600 : 120))
            return respond({ error: "Tente novamente em um minuto." }, 429);
        if (Math.random() < 0.01)
            waitUntil(db.prepare("DELETE FROM social_limits WHERE expires_at < ?").bind(now).run());
        const registered = await authenticate(request, db);
        if (!registered && (body.registeredAccount === true || request.headers.has("Cookie")))
            return respond({ error: "Sua sessão expirou. Entre novamente." }, 401);
        let me = registered ? { id: registered.social_id, username: registered.username } : await db.prepare("SELECT id, username, avatar_url AS avatarUrl FROM social_users WHERE token_hash = ?").bind(tokenHash).first();
        const removal = me ? await db.prepare("SELECT removed_at FROM social_users WHERE id = ?").bind(me.id).first() : null;
        if (removal?.removed_at) return respond({ error: "Este perfil foi removido da comunidade pelo dono do Luxmc." }, 410);
        if (action === "register") {
            if (registered)
                return respond({ me });
            if (!nickname(body.username))
                return respond({ error: "Nickname inválido (3–16 letras, números ou _)." }, 400);
            if (!me) {
                if (await limited(db, `register:${ipHash}`, now, 3600, 5))
                    return respond({ error: "Limite de novos perfis atingido." }, 429);
                const id = crypto.randomUUID();
                await db.prepare("INSERT INTO social_users(id, token_hash, username) VALUES (?, ?, ?) ON CONFLICT(token_hash) DO NOTHING").bind(id, tokenHash, body.username).run();
                me = await db.prepare("SELECT id, username, avatar_url AS avatarUrl FROM social_users WHERE token_hash = ?").bind(tokenHash).first();
            }
            return respond({ me });
        }
        if (!me)
            return respond({ error: "Perfil social não registrado." }, 401);
        if (action === "owner_users" || action === "owner_tags" || action === "owner_plan" || action === "owner_delete") {
            if (!isOwnerIdentity(env.OWNER_SOCIAL_ID, me.id))
                return respond({ error: "Acesso restrito ao dono do Luxmc." }, 403);
            if (action === "owner_delete") {
                if (typeof body.targetId !== "string" || !/^[a-f0-9-]{36}$/.test(body.targetId) || typeof body.confirmation !== "string") return respond({ error: "Perfil inválido." }, 400);
                if (body.targetId === me.id) return respond({ error: "O perfil do dono não pode ser excluído por este painel." }, 400);
                const target = await db.prepare("SELECT id, username FROM social_users WHERE id = ? AND removed_at = 0").bind(body.targetId).first();
                if (!target) return respond({ error: "Perfil não encontrado." }, 404);
                if (body.confirmation !== target.username) return respond({ error: "Digite o nome de usuário para confirmar a exclusão." }, 400);
                await db.batch([
                    db.prepare("UPDATE social_users SET removed_at = ?, last_seen = 0, activity = 'offline', avatar_url = NULL, instance_name = '', mc_version = '', loader = '', server_host = NULL, server_port = NULL WHERE id = ?").bind(now, target.id),
                    db.prepare("DELETE FROM social_relationships WHERE sender = ? OR recipient = ?").bind(target.id, target.id),
                    db.prepare("DELETE FROM social_blocks WHERE owner = ? OR target = ?").bind(target.id, target.id),
                    db.prepare("DELETE FROM social_public_profiles WHERE user_id = ?").bind(target.id),
                    db.prepare("DELETE FROM social_user_tags WHERE user_id = ?").bind(target.id),
                    db.prepare("DELETE FROM social_rooms WHERE owner = ?").bind(target.id),
                    db.prepare("DELETE FROM social_stream_tickets WHERE user_id = ?").bind(target.id)
                ]);
                return respond({ ok: true });
            }
            if (action === "owner_plan") {
                if (typeof body.targetId !== "string" || !/^[a-f0-9-]{36}$/.test(body.targetId))
                    return respond({ error: "Usuário inválido." }, 400);
                const plan = body.plan === "pro" || body.plan === "plus" || body.plan === "free" ? body.plan : null;
                if (!plan)
                    return respond({ error: "Plano inválido. Use free, plus ou pro." }, 400);
                const target = await db.prepare("SELECT id FROM social_users WHERE id = ? AND removed_at = 0").bind(body.targetId).first();
                if (!target) return respond({ error: "Usuário não encontrado." }, 404);
                let expiresAt: number | null = null;
                if (plan === "free") {
                    await db.prepare("DELETE FROM lux_memberships WHERE social_id = ?").bind(target.id).run();
                } else {
                    const rawHours = Number(body.hours);
                    const rawDays = Number(body.days);
                    let deltaSeconds = 30 * 86400;
                    if (Number.isFinite(rawHours) && rawHours > 0 && rawHours <= 3650 * 24) {
                        deltaSeconds = Math.max(3600, Math.round(rawHours * 3600));
                    } else if (Number.isFinite(rawDays) && rawDays > 0 && rawDays <= 3650) {
                        deltaSeconds = Math.max(3600, Math.round(rawDays * 86400));
                    }
                    const extend = Boolean(body.extend);
                    let baseTime = now;
                    if (extend) {
                        const currentMembership = await db
                            .prepare("SELECT expires_at FROM lux_memberships WHERE social_id = ?")
                            .bind(target.id)
                            .first();
                        const currentExp = Number(currentMembership?.expires_at || 0);
                        if (Number.isFinite(currentExp) && currentExp > now) {
                            baseTime = currentExp;
                        }
                    }
                    expiresAt = baseTime + deltaSeconds;
                    await db.prepare("INSERT INTO lux_memberships(social_id, plan, expires_at, revision, change_id) VALUES (?, ?, ?, 1, ?) ON CONFLICT(social_id) DO UPDATE SET plan = excluded.plan, expires_at = excluded.expires_at, revision = lux_memberships.revision + 1, change_id = excluded.change_id")
                        .bind(target.id, plan, expiresAt, `owner:${me.id}:${now}`).run();
                }
                const existingTagsRow = await db.prepare("SELECT tags FROM social_user_tags WHERE user_id = ?").bind(target.id).first();
                const currentTags: string[] = JSON.parse(existingTagsRow?.tags || "[]");
                const filteredTags = currentTags.filter((t) => !["pro", "plus", "luxmc pro", "luxmc plus"].includes(t.toLowerCase()));
                const nextTags = plan === "pro" ? [...filteredTags, "Pro"].slice(0, 5) : plan === "plus" ? [...filteredTags, "Plus"].slice(0, 5) : filteredTags;
                await db.prepare("INSERT INTO social_user_tags(user_id, tags, updated_by, updated_at) SELECT ?, ?, ?, ? WHERE EXISTS (SELECT 1 FROM social_users WHERE id = ? AND removed_at = 0) ON CONFLICT(user_id) DO UPDATE SET tags = excluded.tags, updated_by = excluded.updated_by, updated_at = excluded.updated_at")
                    .bind(target.id, JSON.stringify(nextTags), me.id, now, target.id).run();
                return respond({ ok: true, plan, expiresAt, tags: nextTags });
            }
            if (action === "owner_tags") {
                if (typeof body.targetId !== "string" || !/^[a-f0-9-]{36}$/.test(body.targetId) || !Array.isArray(body.tags) || body.tags.length > 5 || body.tags.some((tag: unknown) => typeof tag !== "string" || !/^[\p{L}\p{N} _-]{1,24}$/u.test(tag)))
                    return respond({ error: "Use até 5 tags com no máximo 24 caracteres." }, 400);
                const target = await db.prepare("SELECT id FROM social_users WHERE id = ? AND removed_at = 0").bind(body.targetId).first();
                if (!target) return respond({ error: "Usuário não encontrado." }, 404);
                const tags = [...new Set<string>(body.tags.map((tag: string) => tag.trim()).filter(Boolean))];
                await db.prepare("INSERT INTO social_user_tags(user_id, tags, updated_by, updated_at) SELECT ?, ?, ?, ? WHERE EXISTS (SELECT 1 FROM social_users WHERE id = ? AND removed_at = 0) ON CONFLICT(user_id) DO UPDATE SET tags = excluded.tags, updated_by = excluded.updated_by, updated_at = excluded.updated_at").bind(target.id, JSON.stringify(tags), me.id, now, target.id).run();
                const lowerTags = tags.map((tag) => tag.toLowerCase());
                const autoPlan = lowerTags.includes("pro") || lowerTags.includes("luxmc pro")
                    ? "pro"
                    : lowerTags.includes("plus") || lowerTags.includes("luxmc plus")
                        ? "plus"
                        : null;
                if (autoPlan) {
                    const existing = await db.prepare("SELECT plan, expires_at FROM lux_memberships WHERE social_id = ?").bind(target.id).first();
                    const currentExpires = Number(existing?.expires_at || 0);
                    const hasLongerSamePlan = existing?.plan === autoPlan && currentExpires >= now + 29 * 86400;
                    const hasActivePro = existing?.plan === "pro" && currentExpires > now && autoPlan === "plus";
                    if (!hasLongerSamePlan && !hasActivePro) {
                        const nextExpires = Math.max(now, existing?.plan === autoPlan ? currentExpires : now) + 30 * 86400;
                        await db.prepare("INSERT INTO lux_memberships(social_id, plan, expires_at, revision, change_id) VALUES (?, ?, ?, 1, ?) ON CONFLICT(social_id) DO UPDATE SET plan = excluded.plan, expires_at = excluded.expires_at, revision = lux_memberships.revision + 1, change_id = excluded.change_id")
                            .bind(target.id, autoPlan, nextExpires, `owner-tag:${me.id}:${now}`).run();
                    }
                }
                return respond({ ok: true, tags });
            }
            const offset = body.offset ?? 0;
            if (!Number.isInteger(offset) || offset < 0 || offset > 100000 || (body.query !== undefined && (typeof body.query !== "string" || body.query.length > 80)))
                return respond({ error: "Busca inválida." }, 400);
            const query = (body.query || "").trim().replace(/[!%_]/g, (value: string) => `!${value}`);
            const search = `%${query}%`;
            const stats = await db.prepare("SELECT COUNT(*) AS total, COALESCE(SUM(last_seen > ? AND activity != 'offline'), 0) AS online, COALESCE(SUM(last_seen > ? AND activity = 'in_game'), 0) AS playing FROM social_users WHERE removed_at = 0").bind(now - 75, now - 75).first();
            const filter = "WHERE u.removed_at = 0 AND (u.username LIKE ? ESCAPE '!' COLLATE NOCASE OR COALESCE(p.display_name, '') LIKE ? ESCAPE '!' COLLATE NOCASE)";
            const count = await db.prepare(`SELECT COUNT(*) AS total FROM social_users u LEFT JOIN social_public_profiles p ON p.user_id = u.id ${filter}`).bind(search, search).first();
            const { results } = await db.prepare(`SELECT u.id, u.username, u.avatar_url AS avatarUrl, u.last_seen, u.activity, COALESCE(p.display_name, '') AS displayName, COALESCE(t.tags, '[]') AS tags, m.plan AS plan, m.expires_at AS planExpiresAt FROM social_users u LEFT JOIN social_public_profiles p ON p.user_id = u.id LEFT JOIN social_user_tags t ON t.user_id = u.id LEFT JOIN lux_memberships m ON m.social_id = u.id ${filter} ORDER BY u.last_seen DESC, u.id LIMIT 24 OFFSET ?`).bind(search, search, offset).all();
            return respond({ stats, users: results.map((user: any) => { const activePlan = user.plan && Number(user.planExpiresAt || 0) > now ? user.plan : "free"; return { id: user.id, username: user.username, displayName: user.displayName, avatarUrl: user.avatarUrl || null, status: user.last_seen > now - 75 ? user.activity : "offline", lastSeen: user.last_seen ? new Date(user.last_seen * 1000).toISOString() : null, tags: JSON.parse(user.tags), plan: activePlan, planExpiresAt: activePlan === "free" ? null : Number(user.planExpiresAt) }; }), total: count?.total || 0, nextOffset: offset + results.length < (count?.total || 0) ? offset + results.length : null });
        }
        if (action === "appearance_save") {
            if (await limited(db, `appearance:${me.id}`, now, 60, 12))
                return respond({ error: "Aguarde antes de publicar sua skin novamente." }, 429);
            const validDataPng = (value: unknown) => typeof value === "string" && value.startsWith("data:image/png;base64,") && value.length <= 2800000;
            const skin = validDataPng(body.skin) ? body.skin : null;
            const cape = body.cape === null || body.cape === undefined ? null : validDataPng(body.cape) ? body.cape : undefined;
            const model = body.model === "slim" ? "slim" : "classic";
            if (!skin || cape === undefined) return respond({ error: "Textura PNG inválida." }, 400);
            await db.prepare("CREATE TABLE IF NOT EXISTS social_appearance (social_id TEXT PRIMARY KEY, username TEXT NOT NULL, skin TEXT, cape TEXT, model TEXT NOT NULL DEFAULT 'classic', updated_at INTEGER NOT NULL)").run();
            await db.prepare("INSERT INTO social_appearance(social_id, username, skin, cape, model, updated_at) VALUES (?, ?, ?, ?, ?, ?) ON CONFLICT(social_id) DO UPDATE SET username = excluded.username, skin = excluded.skin, cape = excluded.cape, model = excluded.model, updated_at = excluded.updated_at")
                .bind(me.id, me.username, skin, cape, model, now).run();
            return respond({ ok: true });
        }
        if (action === "profile_save") {
            if (await limited(db, `profile:${me.id}`, now, 60, 8))
                return respond({ error: "Aguarde antes de salvar novamente." }, 429);
            const entitlement = await membership(db, me.id);
            const savedCollections = await db.prepare("SELECT collections, packs, pack_artwork, profile_style, portrait, banner FROM social_public_profiles WHERE user_id = ?").bind(me.id).first();
            if (entitlement.plan === 'free' && (['portrait','banner'] as const).some(kind => isProfileGif(body[kind]) && body[kind] !== savedCollections?.[kind])) return respond({error:'GIFs no perfil requerem Luxmc Plus ou Pro ativo.'},403);
            const existingCollections = JSON.parse(savedCollections?.collections || "[]");
            const existingPacks: string[] = JSON.parse(savedCollections?.packs || '[]');
            if (body.profileStyle === undefined && Array.isArray(body.packs) && body.packs.length <= 8 && existingPacks.length > 8) body.packs = [...body.packs, ...existingPacks.slice(8).filter(pack => !body.packs.includes(pack))];
            const favourites = profileBenefits[entitlement.plan].favourites;
            const style = parseProfileStyle(body.profileStyle);
            if (!style) return respond({ error: 'Estilo de perfil inválido.' }, 400);
            if (body.profileStyle !== undefined && !profileStyleAllowed(style, entitlement.plan)) return respond({ error: 'Essa personalização requer um plano ativo compatível.' }, 403);
            if (Array.isArray(body.packs) && body.packs.length > favourites && body.packs.some((pack: unknown) => typeof pack !== 'string' || !existingPacks.includes(pack.trim()))) return respond({ error: `Seu plano permite ${favourites} favoritos.` }, 403);
            if (body.collectionsLimit !== 24 && Array.isArray(body.collections) && body.collections.length <= 6 && existingCollections.length > 6) body.collections = [...body.collections, ...existingCollections.slice(6).filter((saved: any) => !body.collections.some((item: any) => item?.id === saved.id))];
            if (Array.isArray(body.collections) && body.collections.length > entitlement.collections && body.collections.some((item: any) => !existingCollections.some((saved: any) => saved.id === item?.id))) return respond({ error: `Seu plano permite ${entitlement.collections} coleções.` }, 403);
            const profile = validatePublicProfile(body, Math.max(entitlement.collections, existingCollections.length), Math.max(favourites, existingPacks.length));
            if (!profile)
                return respond({ error: "Perfil inválido. Use imagens PNG, JPEG, WebP ou GIF de até 700 KB e uma descrição de até 400 caracteres." }, 400);
            const persistedStyle = body.profileStyle === undefined ? savedCollections?.profile_style || JSON.stringify(style) : JSON.stringify(retainedProfileStyle(style, JSON.parse(savedCollections?.profile_style || '{}'), entitlement.plan));
            await db.prepare("INSERT INTO social_public_profiles(user_id, description, banner, portrait, packs, updated_at, display_name, status, collections, profile_style, pack_artwork) SELECT ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ? WHERE EXISTS (SELECT 1 FROM social_users WHERE id = ? AND removed_at = 0) ON CONFLICT(user_id) DO UPDATE SET description = excluded.description, banner = excluded.banner, portrait = excluded.portrait, packs = excluded.packs, updated_at = excluded.updated_at, display_name = CASE WHEN ? THEN excluded.display_name ELSE social_public_profiles.display_name END, status = CASE WHEN ? THEN excluded.status ELSE social_public_profiles.status END, collections = CASE WHEN ? THEN excluded.collections ELSE social_public_profiles.collections END, profile_style = excluded.profile_style, pack_artwork = excluded.pack_artwork")
                .bind(me.id, profile.description, retainedProfileImage(profile.banner, savedCollections?.banner || '', entitlement.plan), retainedProfileImage(profile.portrait, savedCollections?.portrait || '', entitlement.plan), JSON.stringify(profile.packs), now, profile.displayName, profile.status, JSON.stringify(profile.collections), persistedStyle, JSON.stringify(profile.packArtwork ?? JSON.parse(savedCollections?.pack_artwork || '[]').filter((item: any) => profile.packs.includes(item.name))), me.id, Number(typeof body.displayName === "string"), Number(typeof body.status === "string"), Number(Array.isArray(body.collections))).run();
            return respond({ ok: true });
        }
        if (action === "profile_get") {
            const target = body.targetId || me.id;
            if (typeof target !== 'string' || !/^[a-f0-9-]{36}$/.test(target))
                return respond({ error: "Invalid profile" }, 400);
            if (target !== me.id) {
                const blocked = await db.prepare("SELECT 1 FROM social_blocks WHERE (owner = ? AND target = ?) OR (owner = ? AND target = ?)").bind(me.id, target, target, me.id).first();
                if (blocked)
                    return respond({ error: "Perfil indisponível." }, 403);
            }
            const user = await db.prepare("SELECT id, username, avatar_url AS avatarUrl FROM social_users WHERE id = ? AND removed_at = 0").bind(target).first();
            if (!user)
                return respond({ error: "Perfil não encontrado." }, 404);
            const saved = await db.prepare("SELECT description, banner, portrait, packs, pack_artwork, display_name, status, collections, profile_style FROM social_public_profiles WHERE user_id = ?").bind(target).first();
            const assigned = await db.prepare("SELECT tags FROM social_user_tags WHERE user_id = ?").bind(target).first();
            const benefits = await membership(db, target);
            const storedStyle = parseProfileStyle(JSON.parse(saved?.profile_style || '{}'));
            return respond({ profile: { ...user, membership: benefits, profileStyle: activeProfileStyle(storedStyle, benefits.plan), ...(target === me.id ? { savedProfileStyle: storedStyle } : {}), role: isOwnerIdentity(env.OWNER_SOCIAL_ID, target) ? "owner" : "member", tags: JSON.parse(assigned?.tags || '[]'), displayName: saved?.display_name || '', status: saved?.status || '', description: saved?.description || '', banner: activeProfileImage(saved?.banner || '', benefits.plan), portrait: activeProfileImage(saved?.portrait || '', benefits.plan), packArtwork: JSON.parse(saved?.pack_artwork || '[]'), packs: JSON.parse(saved?.packs || '[]').slice(0, body.favouritesLimit === 24 ? 24 : 8), collections: JSON.parse(saved?.collections || '[]').slice(0, body.collectionsLimit === 24 ? 24 : 6) } });
        }
        if (action === "community") {
            const rawQuery = typeof body.query === "string" ? body.query.trim().slice(0, 32) : "";
            const offset = Number.isInteger(body.offset) && body.offset >= 0 ? Math.min(body.offset, 500) : 0;
            const pattern = `%${rawQuery.replace(/[%_]/g, "")}%`;
            const { results } = rawQuery
                ? await db.prepare(
                    "SELECT u.id, u.username, u.avatar_url AS avatarUrl, u.last_seen AS lastSeen, u.activity, p.display_name AS displayName, p.portrait, p.banner, t.tags FROM social_users u LEFT JOIN social_public_profiles p ON p.user_id = u.id LEFT JOIN social_user_tags t ON t.user_id = u.id WHERE u.removed_at = 0 AND u.id NOT IN (SELECT target FROM social_blocks WHERE owner = ? UNION SELECT owner FROM social_blocks WHERE target = ?) AND (lower(u.username) LIKE lower(?) OR lower(COALESCE(p.display_name, '')) LIKE lower(?)) ORDER BY u.last_seen DESC, u.username ASC LIMIT 100 OFFSET ?"
                  ).bind(me.id, me.id, pattern, pattern, offset).all()
                : await db.prepare(
                    "SELECT u.id, u.username, u.avatar_url AS avatarUrl, u.last_seen AS lastSeen, u.activity, p.display_name AS displayName, p.portrait, p.banner, t.tags FROM social_users u LEFT JOIN social_public_profiles p ON p.user_id = u.id LEFT JOIN social_user_tags t ON t.user_id = u.id WHERE u.removed_at = 0 AND u.id NOT IN (SELECT target FROM social_blocks WHERE owner = ? UNION SELECT owner FROM social_blocks WHERE target = ?) ORDER BY u.last_seen DESC, u.username ASC LIMIT 100 OFFSET ?"
                  ).bind(me.id, me.id, offset).all();
            const rels = await db.prepare("SELECT sender, recipient, accepted FROM social_relationships WHERE sender = ? OR recipient = ?").bind(me.id, me.id).all();
            const relMap = new Map<string, string>();
            for (const r of rels.results || []) {
                const other = r.sender === me.id ? r.recipient : r.sender;
                relMap.set(other, r.accepted ? "friend" : r.sender === me.id ? "pending_out" : "pending_in");
            }
            const myId = me.id;
            const members = await Promise.all((results || []).map(async (row: any) => {
                const benefits = await membership(db, row.id);
                const online = Number(row.lastSeen || 0) >= now - 150 && row.activity !== "offline";
                const status = !online ? "offline" : row.activity === "in_game" ? "in_game" : "online";
                let parsedTags: string[] = [];
                try { parsedTags = JSON.parse(row.tags || "[]"); } catch {}
                return {
                    id: row.id,
                    username: row.username,
                    displayName: row.displayName || "",
                    avatarUrl: activeProfileImage(row.portrait || "", benefits.plan) || row.avatarUrl || null,
                    cardBackground: activeProfileImage(row.banner || "", benefits.plan) || "",
                    status,
                    lastSeen: row.lastSeen ? new Date(Number(row.lastSeen) * 1000).toISOString() : null,
                    role: isOwnerIdentity(env.OWNER_SOCIAL_ID, row.id) ? "owner" : "member",
                    plan: benefits.plan,
                    tags: Array.isArray(parsedTags) ? parsedTags : [],
                    relationship: row.id === myId ? "self" : (relMap.get(row.id) || "none")
                };
            }));
            const tierRank = (m: any) => {
                if (m.role === "owner") return 0;
                if (m.relationship === "friend") return 1;
                if (m.plan === "pro") return 2;
                if (m.plan === "plus") return 3;
                return 4;
            };
            const statusRank = (s: string) => (s === "in_game" ? 0 : s === "online" ? 1 : 2);
            members.sort((a: any, b: any) =>
                tierRank(a) - tierRank(b) ||
                statusRank(a.status) - statusRank(b.status) ||
                a.username.localeCompare(b.username)
            );
            return respond({ members });
        }
        if (action === "voice_ice") {
            const defaults = [
                { urls: "stun:stun.l.google.com:19302" },
                { urls: "stun:stun1.l.google.com:19302" },
                { urls: "stun:stun2.l.google.com:19302" },
                { urls: "stun:stun.cloudflare.com:3478" }
            ];
            let extra: unknown[] = [];
            if (env.CLOUDFLARE_TURN_KEY_ID && env.CLOUDFLARE_TURN_API_TOKEN) {
                if (cachedTurnIce && cachedTurnIce.expiresAt > now) {
                    extra = cachedTurnIce.servers;
                } else {
                    try {
                        const cf = await fetch(
                            `https://rtc.live.cloudflare.com/v1/turn/keys/${encodeURIComponent(env.CLOUDFLARE_TURN_KEY_ID)}/credentials/generate-ice-servers`,
                            {
                                method: "POST",
                                headers: {
                                    Authorization: `Bearer ${env.CLOUDFLARE_TURN_API_TOKEN}`,
                                    "Content-Type": "application/json"
                                },
                                body: JSON.stringify({ ttl: 86400 })
                            }
                        );
                        if (cf.ok) {
                            const data: any = await cf.json();
                            if (Array.isArray(data?.iceServers)) {
                                extra = data.iceServers;
                            } else if (data?.iceServers && typeof data.iceServers === "object") {
                                extra = [data.iceServers];
                            }
                            if (extra.length > 0) {
                                cachedTurnIce = { expiresAt: now + 15 * 60 * 1000, servers: extra };
                            }
                        }
                    } catch {}
                }
            } else if (env.TURN_URLS) {
                const urls = env.TURN_URLS.split(",").map(item => item.trim()).filter(Boolean);
                if (urls.length > 0) {
                    extra = [{
                        urls: urls.length === 1 ? urls[0] : urls,
                        ...(env.TURN_USERNAME ? { username: env.TURN_USERNAME } : {}),
                        ...(env.TURN_CREDENTIAL ? { credential: env.TURN_CREDENTIAL } : {})
                    }];
                }
            } else if (env.VOICE_ICE_SERVERS) {
                try {
                    const parsed = JSON.parse(env.VOICE_ICE_SERVERS);
                    if (Array.isArray(parsed)) extra = parsed;
                } catch {}
            }
            return respond({ iceServers: [...defaults, ...extra] });
        }
        if (action === "voice_invite" || action === "voice_signal" || action === "voice_poll" || action === "voice_leave") {
            await db.prepare("CREATE TABLE IF NOT EXISTS social_voice_signals (id TEXT PRIMARY KEY, room_id TEXT NOT NULL, sender_id TEXT NOT NULL, sender_name TEXT NOT NULL, sender_avatar TEXT, target_id TEXT NOT NULL, kind TEXT NOT NULL, payload TEXT NOT NULL, created_at INTEGER NOT NULL, expires_at INTEGER NOT NULL)").run();
            await db.prepare("CREATE TABLE IF NOT EXISTS social_voice_members (room_id TEXT NOT NULL, user_id TEXT NOT NULL, expires_at INTEGER NOT NULL, PRIMARY KEY (room_id, user_id))").run();
            await db.prepare("DELETE FROM social_voice_signals WHERE expires_at < ?").bind(now).run();
            await db.prepare("DELETE FROM social_voice_members WHERE expires_at < ?").bind(now).run();
            if (action === "voice_poll") {
                const { results } = await db.prepare("SELECT id, room_id AS roomId, sender_id AS senderId, sender_name AS senderName, sender_avatar AS senderAvatar, kind, payload, created_at AS createdAt FROM social_voice_signals WHERE target_id = ? AND expires_at >= ? ORDER BY created_at ASC, rowid ASC LIMIT 60").bind(me.id, now).all();
                if (results.length) {
                    const ids = results.map((row: any) => row.id);
                    await db.batch(ids.map((id: string) => db.prepare("DELETE FROM social_voice_signals WHERE id = ?").bind(id)));
                }
                return respond({
                    events: results.map((row: any) => ({
                        id: row.id,
                        roomId: row.roomId,
                        senderId: row.senderId,
                        senderName: row.senderName,
                        senderAvatar: row.senderAvatar || null,
                        kind: row.kind,
                        payload: JSON.parse(row.payload || "{}"),
                        createdAt: row.createdAt
                    }))
                });
            }
            const roomId = typeof body.roomId === "string" ? body.roomId.trim().slice(0, 64) : "";
            if (!roomId || !/^[A-Za-z0-9_-]{4,64}$/.test(roomId))
                return respond({ error: "Sala de voz inválida." }, 400);
            if (action === "voice_leave") {
                await db.prepare("DELETE FROM social_voice_signals WHERE room_id = ? AND sender_id = ?").bind(roomId, me.id).run();
                await db.prepare("DELETE FROM social_voice_members WHERE room_id = ? AND user_id = ?").bind(roomId, me.id).run();
                return respond({ ok: true });
            }
            if (typeof body.targetId !== "string" || !/^[a-f0-9-]{36}$/.test(body.targetId) || body.targetId === me.id)
                return respond({ error: "Destinatário inválido." }, 400);
            const blocked = await db.prepare("SELECT 1 FROM social_blocks WHERE (owner = ? AND target = ?) OR (owner = ? AND target = ?)").bind(me.id, body.targetId, body.targetId, me.id).first();
            if (blocked)
                return respond({ error: "Este jogador não está disponível para chamadas." }, 403);
            const relation = await db.prepare("SELECT 1 FROM social_relationships WHERE pair_key = ? AND accepted = 1").bind([me.id, body.targetId].sort().join(":")).first();
            if (action === "voice_invite") {
                if (!relation)
                    return respond({ error: "Só é possível chamar amigos aceitos." }, 403);
            } else if (!relation) {
                const memberCount = await db.prepare("SELECT COUNT(*) AS total FROM social_voice_members WHERE room_id = ? AND user_id IN (?, ?) AND expires_at >= ?").bind(roomId, me.id, body.targetId, now).first();
                if (Number(memberCount?.total || 0) < 2)
                    return respond({ error: "Só é possível conectar-se com amigos ou participantes da mesma sala." }, 403);
            }
            const kind = action === "voice_invite" ? "invite" : typeof body.kind === "string" ? body.kind.slice(0, 32) : "";
            if (!["invite", "accept", "decline", "offer", "answer", "ice", "leave", "screen_state", "room_peers"].includes(kind))
                return respond({ error: "Sinal de voz inválido." }, 400);
            if (kind === "invite" || kind === "accept" || kind === "room_peers") {
                await db.batch([
                    db.prepare("INSERT INTO social_voice_members(room_id, user_id, expires_at) VALUES (?, ?, ?) ON CONFLICT(room_id, user_id) DO UPDATE SET expires_at = excluded.expires_at").bind(roomId, me.id, now + 7200),
                    db.prepare("INSERT INTO social_voice_members(room_id, user_id, expires_at) VALUES (?, ?, ?) ON CONFLICT(room_id, user_id) DO UPDATE SET expires_at = excluded.expires_at").bind(roomId, body.targetId, now + 7200)
                ]);
            }
            const rawPayload = body.payload && typeof body.payload === "object" && !Array.isArray(body.payload) ? { ...body.payload } : {};
            const senderRow = await db.prepare("SELECT username, avatar_url FROM social_users WHERE id = ?").bind(me.id).first();
            const senderPublic = await db.prepare("SELECT display_name, portrait, banner FROM social_public_profiles WHERE user_id = ?").bind(me.id).first();
            const senderAvatar = senderPublic?.portrait || senderRow?.avatar_url || null;
            if (["invite", "accept", "room_peers"].includes(kind)) {
                rawPayload._senderProfile = {
                    displayName: senderPublic?.display_name || ""
                };
            }
            const payload = JSON.stringify(rawPayload);
            if (payload.length > 62000)
                return respond({ error: "Sinal muito grande." }, 413);
            await db.prepare("INSERT INTO social_voice_signals(id, room_id, sender_id, sender_name, sender_avatar, target_id, kind, payload, created_at, expires_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)").bind(crypto.randomUUID(), roomId, me.id, senderRow?.username || me.username, typeof senderAvatar === "string" && senderAvatar.length <= 16384 ? senderAvatar : (senderRow?.avatar_url || null), body.targetId, kind, payload, now, now + 90).run();
            return respond({ ok: true });
        }
        if (action === "stream_ticket") {
            if (!env.SOCIAL_STREAM_URL)
                return respond({ url: null });
            const url = new URL(env.SOCIAL_STREAM_URL);
            if (url.protocol !== "wss:")
                return respond({ error: "Invalid stream configuration" }, 503);
            if (await limited(db, `stream:${me.id}`, now, 60, 12))
                return respond({ error: "Aguarde antes de reconectar." }, 429);
            const ticket = `${crypto.randomUUID()}${crypto.randomUUID()}`;
            await db.prepare("DELETE FROM social_stream_tickets WHERE expires_at < ?").bind(now).run();
            await db.prepare("INSERT INTO social_stream_tickets(token_hash, user_id, expires_at) VALUES (?, ?, ?)").bind(await digest(ticket), me.id, now + 30).run();
            url.searchParams.set("ticket", ticket);
            return respond({ url: url.toString() });
        }
        if (action === "room_close") {
            await db.prepare("DELETE FROM social_rooms WHERE owner = ?").bind(me.id).run();
            return respond({ ok: true });
        }
        if (action === "room_create") {
            const octets = typeof body.host === "string" ? body.host.split(".").map(Number) : [];
            if (octets.length !== 4 || octets[0] !== 100 || octets[1] < 64 || octets[1] > 127 || !octets.every((n: any) => Number.isInteger(n) && n >= 0 && n <= 255) || !validServer(body.host, body.port))
                return respond({ error: "Use o IP virtual Tailscale e uma porta LAN válida." }, 400);
            if (await limited(db, `room:${me.id}`, now, 3600, 20))
                return respond({ error: "Limite de salas atingido." }, 429);
            await db.prepare("DELETE FROM social_rooms WHERE owner = ? OR expires_at < ?").bind(me.id, now).run();
            for (let attempt = 0; attempt < 8; attempt++) {
                const random = crypto.getRandomValues(new Uint32Array(1))[0];
                const code = String(100000 + random % 900000);
                const result = await db.prepare("INSERT OR IGNORE INTO social_rooms(code, owner, host, port, expires_at) VALUES (?, ?, ?, ?, ?)").bind(code, me.id, body.host, body.port, now + 3600).run();
                if (result.meta.changes)
                    return respond({ code, expiresAt: now + 3600 });
            }
            return respond({ error: "Tente criar a sala novamente." }, 503);
        }
        if (action === "room_join") {
            if (await limited(db, `join:${me.id}`, now, 60, 10))
                return respond({ error: "Muitas tentativas. Aguarde um minuto." }, 429);
            if (typeof body.code !== "string" || !/^\d{6}$/.test(body.code))
                return respond({ error: "Código inválido." }, 400);
            const room = await db.prepare("SELECT host, port, owner FROM social_rooms WHERE code = ? AND expires_at > ?").bind(body.code, now).first();
            if (!room)
                return respond({ error: "Sala expirada ou inexistente." }, 404);
            const relation = await db.prepare("SELECT accepted FROM social_relationships WHERE pair_key = ? AND accepted = 1").bind([me.id, room.owner].sort().join(":")).first();
            const blocked = await db.prepare("SELECT 1 FROM social_blocks WHERE (owner = ? AND target = ?) OR (owner = ? AND target = ?)").bind(me.id, room.owner, room.owner, me.id).first();
            if (blocked || (room.owner !== me.id && !relation))
                return respond({ error: "Esta sala é exclusiva para amigos aceitos pelo anfitrião." }, 403);
            return respond({ host: room.host, port: room.port });
        }
        if (action === "search") {
            const query = shortText(body.query, 64).trim();
            if (query.length < 3 || !/^[A-Za-z0-9_#-]+$/.test(query))
                return respond({ users: [] });
            const [name, code] = query.split("#");
            const escaped = name.replace(/_/g, "!_");
            const { results } = await db.prepare("SELECT u.id, u.username, u.avatar_url AS avatarUrl, COALESCE(t.tags, '[]') AS tags FROM social_users u LEFT JOIN social_user_tags t ON t.user_id = u.id WHERE u.removed_at = 0 AND u.username LIKE ? ESCAPE '!' COLLATE NOCASE AND u.id != ? AND NOT EXISTS (SELECT 1 FROM social_blocks b WHERE (b.owner = ? AND b.target = u.id) OR (b.target = ? AND b.owner = u.id)) AND (? = '' OR u.id LIKE ?) ORDER BY u.last_seen DESC, u.id LIMIT 8")
                .bind(`${escaped}%`, me.id, me.id, me.id, code || "", `${code || ""}%`).all();
            return respond({ users: results.map((user: any) => ({...user, role: isOwnerIdentity(env.OWNER_SOCIAL_ID, user.id) ? 'owner' : 'member', tags: JSON.parse(user.tags)})) });
        }
        if (action === "sync") {
            const activity = ["online", "in_game", "offline"].includes(body.status) ? body.status : "online";
            const server = activity === "in_game" && validServer(body.serverHost, body.serverPort);
            if (body.readOnly !== true)
                await db.prepare("UPDATE social_users SET last_seen = ?, activity = ?, instance_name = ?, mc_version = ?, loader = ?, server_host = ?, server_port = ?, avatar_url = CASE WHEN ? THEN ? ELSE avatar_url END WHERE id = ? AND removed_at = 0")
                    .bind(activity === "offline" ? 0 : now, activity, shortText(body.instanceName, 80), shortText(body.mcVersion, 40), shortText(body.loader, 20), server ? body.serverHost : null, server ? body.serverPort : null, Object.hasOwn(body, "avatarUrl") ? 1 : 0, validAvatar(body.avatarUrl) ? body.avatarUrl : null, me.id).run();
            me = await db.prepare("SELECT id, username, avatar_url AS avatarUrl FROM social_users WHERE id = ? AND removed_at = 0").bind(me.id).first();
            if (!me) return respond({error:"Perfil indisponível."},404);
            const assigned = await db.prepare("SELECT tags FROM social_user_tags WHERE user_id = ?").bind(me.id).first();
            const entitlement = await membership(db, me.id);
            const ownStyle = await db.prepare('SELECT profile_style, display_name FROM social_public_profiles WHERE user_id = ?').bind(me.id).first();
            me = {...me, displayName:ownStyle?.display_name || '', profileStyle:activeProfileStyle(JSON.parse(ownStyle?.profile_style || '{}'), entitlement.plan), membership: entitlement, role: isOwnerIdentity(env.OWNER_SOCIAL_ID, me.id) ? 'owner' : 'member', tags: JSON.parse(assigned?.tags || '[]')};
            const friends = await friendSnapshot(db, me.id, now, env.OWNER_SOCIAL_ID);
            return respond({ me, friends });
        }
        if (typeof body.targetId !== "string" || !/^[a-f0-9-]{36}$/.test(body.targetId) || body.targetId === me.id)
            return respond({ error: "Invalid friend" }, 400);
        const target = body.targetId;
        if (!await db.prepare("SELECT id FROM social_users WHERE id = ? AND removed_at = 0").bind(target).first()) return respond({error:"Perfil não encontrado."},404);
        if (action === "block") {
            await db.prepare("INSERT OR IGNORE INTO social_blocks(owner, target) VALUES (?, ?)").bind(me.id, target).run();
            await db.prepare("DELETE FROM social_relationships WHERE pair_key = ?").bind([me.id, target].sort().join(":")).run();
            return respond({ ok: true });
        }
        if (action === "unblock") {
            await db.prepare("DELETE FROM social_blocks WHERE owner = ? AND target = ?").bind(me.id, target).run();
            return respond({ ok: true });
        }
        if (["invite", "accept"].includes(action)) {
            const blocked = await db.prepare("SELECT 1 FROM social_blocks WHERE (owner = ? AND target = ?) OR (owner = ? AND target = ?)").bind(me.id, target, target, me.id).first();
            if (blocked)
                return respond({ error: "Este jogador não está disponível para convites." }, 403);
        }
        if (action === "invite") {
            if (await limited(db, `invite:${me.id}`, now, 3600, 20))
                return respond({ error: "Limite de convites atingido." }, 429);
            const exists = await db.prepare("SELECT id FROM social_users WHERE id = ? AND removed_at = 0").bind(target).first();
            if (!exists)
                return respond({ error: "Jogador não encontrado." }, 404);
            const pair = [me.id, target].sort().join(":");
            const result = await db.prepare("INSERT OR IGNORE INTO social_relationships(sender, recipient, pair_key, created_at) SELECT ?, ?, ?, ? WHERE (SELECT count(*) FROM social_relationships WHERE sender = ? OR recipient = ?) < 200 AND (SELECT count(*) FROM social_relationships WHERE sender = ? OR recipient = ?) < 200")
                .bind(me.id, target, pair, now, me.id, me.id, target, target).run();
            if (!result.meta.changes)
                return respond({ error: "Convite já existente ou lista de amigos cheia." }, 409);
        }
        else if (action === "accept") {
            const result = await db.prepare("UPDATE social_relationships SET accepted = 1 WHERE sender = ? AND recipient = ? AND accepted = 0").bind(target, me.id).run();
            if (!result.meta.changes)
                return respond({ error: "Convite recebido não encontrado." }, 404);
        }
        else {
            await db.prepare("DELETE FROM social_relationships WHERE (sender = ? AND recipient = ?) OR (sender = ? AND recipient = ?)").bind(me.id, target, target, me.id).run();
        }
        return respond({ ok: true });
    }
    catch {
        return respond({ error: "Serviço social temporariamente indisponível." }, 503);
    }
}
