import { digest, randomToken } from './accounts.js';
import { microsoftJson, type microsoftConfiguration } from './microsoft.js';
import type { Database } from './types.js';

const consumerTenant = '9188040d-6c67-4c5b-b112-36a304b66dad';
const issuer = `https://login.microsoftonline.com/${consumerTenant}/v2.0`;
const keysUrl = 'https://login.microsoftonline.com/consumers/discovery/v2.0/keys';
let cachedKeys: { values: any[]; at: number } | null = null;

async function signingKeys() {
    const now = Date.now();
    if (cachedKeys && now - cachedKeys.at < 300000) return cachedKeys.values;
    const response = await fetch(keysUrl, { headers: { Accept: 'application/json' } });
    if (!response.ok) throw new Error('Microsoft key discovery unavailable');
    const document: any = await response.json();
    if (!Array.isArray(document?.keys)) throw new Error('Microsoft key set invalid');
    cachedKeys = { values: document.keys, at: now };
    return cachedKeys.values;
}

function decodeBase64Url(value: string) {
    if (!/^[A-Za-z0-9_-]+$/.test(value)) throw new Error('Invalid token encoding');
    const base64 = value.replace(/-/g, '+').replace(/_/g, '/');
    const binary = atob(base64.padEnd(Math.ceil(base64.length / 4) * 4, '='));
    return Uint8Array.from(binary, character => character.charCodeAt(0));
}
export const MICROSOFT_LINK_COOKIE = '__Host-luxmc-microsoft-link';
export const microsoftNonce = (verifier: string) => digest(`luxmc-microsoft-identity:${verifier}`);
export const microsoftLinkCookie = (value: string, age = 7 * 86400) => `${MICROSOFT_LINK_COOKIE}=${value}; Path=/; HttpOnly; Secure; SameSite=Strict; Max-Age=${age}`;
export const microsoftLinkToken = (request: Request) => request.headers.get('Cookie')?.split(';').map(value => value.trim()).find(value => value.startsWith(`${MICROSOFT_LINK_COOKIE}=`))?.slice(MICROSOFT_LINK_COOKIE.length + 1) || '';

export async function verifiedMicrosoftIdentity(code: string, verifier: string, configuration: NonNullable<ReturnType<typeof microsoftConfiguration>>) {
    const result = await microsoftJson('https://login.microsoftonline.com/consumers/oauth2/v2.0/token', {
        method: 'POST',
        body: new URLSearchParams({ client_id: configuration.clientId, client_secret: configuration.secret, code, code_verifier: verifier, grant_type: 'authorization_code', redirect_uri: configuration.redirect })
    });
    const identity = await verifyMicrosoftToken(result.id_token, await microsoftNonce(verifier), configuration);
    return {...identity, accessToken: typeof result.access_token === 'string' && result.access_token.length < 32000 ? result.access_token : null};
}

export async function verifyMicrosoftToken(token: unknown, nonce: string, configuration: NonNullable<ReturnType<typeof microsoftConfiguration>>) {
    if (typeof token !== 'string' || token.length > 32000) throw new Error('Missing Microsoft identity token');
    const parts = token.split('.');
    if (parts.length !== 3) throw new Error('Invalid Microsoft identity token');
    let header: any;
    let payload: any;
    try {
        header = JSON.parse(new TextDecoder().decode(decodeBase64Url(parts[0])));
        payload = JSON.parse(new TextDecoder().decode(decodeBase64Url(parts[1])));
    }
    catch {
        throw new Error('Invalid Microsoft identity token');
    }
    if (header?.alg !== 'RS256' || typeof header.kid !== 'string' || header.kid.length > 128) throw new Error('Unsupported Microsoft token');
    const jwk = (await signingKeys()).find((candidate: any) => candidate?.kid === header.kid && candidate.alg === 'RS256' && candidate.use === 'sig');
    if (!jwk) throw new Error('Microsoft signing key unavailable');
    const key = await crypto.subtle.importKey('jwk', jwk, { name: 'RSASSA-PKCS1-v1_5', hash: 'SHA-256' }, false, ['verify']);
    const signatureValid = await crypto.subtle.verify({ name: 'RSASSA-PKCS1-v1_5' }, key, decodeBase64Url(parts[2]), new TextEncoder().encode(`${parts[0]}.${parts[1]}`));
    if (!signatureValid) throw new Error('Invalid Microsoft token signature');
    const now = Math.floor(Date.now() / 1000);
    if (payload?.iss !== issuer || payload?.aud !== configuration.clientId || payload?.tid !== consumerTenant || payload?.nonce !== nonce || typeof payload?.sub !== 'string' || !payload.sub || payload.sub.length > 255 || !Number.isFinite(payload?.exp) || !Number.isFinite(payload?.iat) || payload.exp <= now - 60 || payload.iat >= now + 60 || now - payload.iat > 960 || payload.exp <= payload.iat) throw new Error('Invalid Microsoft identity');
    const label = (typeof payload.preferred_username === 'string' ? payload.preferred_username : typeof payload.name === 'string' ? payload.name : 'Microsoft').replace(/[\u0000-\u001f\u007f]/g, '').slice(0, 200);
    return { subject: await digest(`${issuer}\n${configuration.clientId}\n${payload.sub}`), label };
}

export async function microsoftSubjectAccount(db: Database, subject: string) {
    return db.prepare('SELECT a.* FROM lux_microsoft_subjects m JOIN lux_accounts a ON a.id = m.account_id JOIN social_users u ON u.id = a.social_id WHERE m.subject_hash = ? AND u.removed_at = 0').bind(subject).first();
}

export async function microsoftLinkPending(request: Request, db: Database, now: number) {
    const token = microsoftLinkToken(request);
    if (!/^[a-f0-9]{64}$/.test(token)) return null;
    return db.prepare('SELECT token_hash, subject_hash, display_name, minecraft_uuid, minecraft_name FROM lux_microsoft_link_pending WHERE token_hash = ? AND expires_at > ?').bind(await digest(token), now).first();
}

export async function linkMicrosoftIdentity(db: Database, pending: { token_hash: string; subject_hash: string }, socialId: string, now: number) {
    const user = await db.prepare('SELECT id, username FROM social_users WHERE id = ? AND removed_at = 0').bind(socialId).first();
    if (!user) throw Object.assign(new Error('Profile unavailable'), { reason: 'conflict' });
    const mapped = await microsoftSubjectAccount(db, pending.subject_hash);
    if (mapped && mapped.social_id !== socialId) throw Object.assign(new Error('Identity already linked'), { reason: 'conflict' });
    const existing = await db.prepare('SELECT * FROM lux_accounts WHERE social_id = ?').bind(socialId).first();
    const accountId = existing?.id || crypto.randomUUID();
    const linked = await db.prepare('SELECT subject_hash FROM lux_microsoft_subjects WHERE account_id = ?').bind(accountId).first();
    if (linked && linked.subject_hash !== pending.subject_hash) throw Object.assign(new Error('Profile already linked'), { reason: 'conflict' });
    const statements = [];
    if (!existing) statements.push(db.prepare("INSERT INTO lux_accounts(id, username, password_hash, password_salt, recovery_hash, social_id, created_at, auth_provider) VALUES (?, ?, ?, ?, ?, ?, ?, 'microsoft')").bind(accountId, user.username, await digest(randomToken()), randomToken(), await digest(randomToken()), socialId, now));
    if (!mapped) statements.push(db.prepare('INSERT INTO lux_microsoft_subjects(subject_hash, account_id, created_at) VALUES (?, ?, ?)').bind(pending.subject_hash, accountId, now));
    statements.push(db.prepare('DELETE FROM lux_microsoft_link_pending WHERE token_hash = ?').bind(pending.token_hash));
    try { await db.batch(statements); }
    catch { throw Object.assign(new Error('Account link conflict'), { reason: 'conflict' }); }
    return db.prepare('SELECT a.* FROM lux_accounts a JOIN social_users u ON u.id = a.social_id WHERE a.id = ? AND u.removed_at = 0').bind(accountId).first();
}
