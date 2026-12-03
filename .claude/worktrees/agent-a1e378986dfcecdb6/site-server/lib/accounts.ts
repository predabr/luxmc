import type { Database } from "./types.js";
export const SESSION_SECONDS = 30 * 86400;
export const COOKIE = "__Host-luxmc";
export const hex = (bytes: any) => Array.from(new Uint8Array(bytes), (b: any) => b.toString(16).padStart(2, "0")).join("");
export const randomToken = () => hex(crypto.getRandomValues(new Uint8Array(32)));
export const digest = async (value: any) => hex(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(value)));
export const json = (value: any, status: any = 200, extra: any = {}) => new Response(JSON.stringify(value), { status, headers: { "Content-Type": "application/json", "Cache-Control": "no-store", "Pragma": "no-cache", "X-Content-Type-Options": "nosniff", "Content-Security-Policy": "default-src 'none'; frame-ancestors 'none'", "X-Frame-Options": "DENY", "Referrer-Policy": "no-referrer", "X-Robots-Tag": "noindex, nofollow", ...extra } });
export const publicAccount = (row: any) => ({ id: row.id, username: row.username, socialId: row.social_id, preferences: JSON.parse(row.preferences), revision: row.revision, ...(row.auth_provider === 'microsoft' ? { provider: 'microsoft' } : {}) });
export const validNickname = (value: any) => typeof value === "string" && /^[A-Za-z0-9_]{3,16}$/.test(value);
export const validPassword = (value: any) => typeof value === "string" && value.length >= 8 && value.length <= 128;
export const SITE_ORIGINS = [
    "https://luxmc-official-2.sldz.shop",
    "https://https-luxmc-official-2.sldz.shop",
    "https://luxmc-r92.pages.dev",
    "https://luxmc.top",
    "https://www.luxmc.top"
];
const ALLOWED_ORIGIN_PATTERNS = [
    "tauri://localhost",
    "http://localhost:1420",
    "http://127.0.0.1:1420",
    "http://tauri.localhost",
    "https://tauri.localhost",
    ...SITE_ORIGINS
];
export const sameOrigin = (request: any) => {
    if (request.headers.get("Sec-Fetch-Site") === "cross-site")
        return false;
    const origin = request.headers.get("Origin");
    if (!origin)
        return true;
    if (ALLOWED_ORIGIN_PATTERNS.includes(origin))
        return true;
    if (/^https:\/\/([a-z0-9-]+\.)?luxmc-r92\.pages\.dev$/i.test(origin) || /^https:\/\/[a-z0-9-]*luxmc[a-z0-9-]*\.sldz\.shop$/i.test(origin))
        return true;
    try {
        const reqOrigin = new URL(request.url).origin;
        if (origin === reqOrigin)
            return true;
    }
    catch { }
    return false;
};
export const cookie = (token: any, age: any = SESSION_SECONDS) => `${COOKIE}=${token}; Path=/; HttpOnly; Secure; SameSite=Strict; Max-Age=${age}`;
export async function limited(db: Database, key: any, seconds: any, maximum: any) {
    const now = Math.floor(Date.now() / 1000);
    const row = await db.prepare("INSERT INTO social_limits(bucket, count, expires_at) VALUES (?, 1, ?) ON CONFLICT(bucket) DO UPDATE SET count = count + 1 RETURNING count")
        .bind(`${key}:${Math.floor(now / seconds)}`, now + seconds).first();
    if (!row) throw new Error("Rate limit storage unavailable");
    return row.count > maximum;
}
export async function readJson(request: any, limit: any = 8192) {
    if (!request.headers.get("Content-Type")?.startsWith("application/json"))
        throw Object.assign(new Error("Envie JSON."), { status: 415 });
    if (Number(request.headers.get("Content-Length")) > limit)
        throw Object.assign(new Error("Pedido muito grande."), { status: 413 });
    const reader = request.body?.getReader();
    if (!reader)
        throw Object.assign(new Error("Pedido vazio."), { status: 400 });
    const chunks = [];
    let size = 0;
    while (true) {
        const { value, done } = await reader.read();
        if (done)
            break;
        size += value.byteLength;
        if (size > limit) {
            await reader.cancel();
            throw Object.assign(new Error("Pedido muito grande."), { status: 413 });
        }
        chunks.push(value);
    }
    const bytes = new Uint8Array(size);
    let offset = 0;
    for (const chunk of chunks) {
        bytes.set(chunk, offset);
        offset += chunk.length;
    }
    try {
        const value = JSON.parse(new TextDecoder().decode(bytes));
        if (!value || typeof value !== "object" || Array.isArray(value))
            throw new Error();
        return value;
    }
    catch {
        throw Object.assign(new Error("JSON inválido."), { status: 400 });
    }
}
export async function passwordHash(password: any, salt: any, pepper: any) {
    const material = await crypto.subtle.importKey("raw", new TextEncoder().encode(password), "PBKDF2", false, ["deriveBits"]);
    const derived = await crypto.subtle.deriveBits({ name: "PBKDF2", salt: new TextEncoder().encode(salt), iterations: 100000, hash: "SHA-256" }, material, 256);
    const key = await crypto.subtle.importKey("raw", new TextEncoder().encode(pepper), { name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
    return hex(await crypto.subtle.sign("HMAC", key, derived));
}
export function equalHash(a: any, b: any) {
    let diff = a.length ^ b.length;
    for (let i = 0; i < Math.max(a.length, b.length); i++)
        diff |= (a.charCodeAt(i) || 0) ^ (b.charCodeAt(i) || 0);
    return diff === 0;
}
export function sessionToken(request: any) {
    const authorization = request.headers.get("Authorization");
    if (authorization)
        return authorization.match(/^Bearer ([a-f0-9]{64})$/)?.[1] || null;
    return request.headers.get("Cookie")?.split(";").map((value: any) => value.trim()).find((value: any) => value.startsWith(`${COOKIE}=`))?.slice(COOKIE.length + 1) || null;
}
export async function authenticate(request: any, db: Database) {
    const token = sessionToken(request);
    if (!token || !/^[a-f0-9]{64}$/.test(token))
        return null;
    const session = await db.prepare("SELECT a.*, s.token_hash AS session_hash FROM lux_sessions s JOIN lux_accounts a ON a.id = s.account_id WHERE s.token_hash = ? AND s.expires_at > ?")
        .bind(await digest(token), Math.floor(Date.now() / 1000)).first();
    if (session || !request.headers.has('Authorization')) return session;
    return db.prepare('SELECT a.*, d.token_hash AS session_hash FROM lux_microsoft_devices d JOIN lux_accounts a ON a.id = d.account_id JOIN social_users u ON u.id = a.social_id JOIN lux_microsoft_subjects m ON m.account_id = a.id JOIN lux_microsoft_accounts p ON p.account_id = a.id WHERE d.token_hash = ? AND u.removed_at = 0').bind(await digest(token)).first();
}
export function preferences(value: any) {
    if (!value || typeof value !== "object" || Array.isArray(value))
        throw Object.assign(new Error("Preferências inválidas."), { status: 400 });
    const options: Record<string, (string | boolean)[]> = { theme: ["default-dark", "default-light"], accentTheme: ["gold", "cyan", "emerald", "rose", "violet", "orange", "blue"], language: ["pt-BR", "en", "es"], animations: [true, false] };
    const result: Record<string,string | boolean> = {};
    for (const [key, allowed] of Object.entries(options)) {
        if (Object.hasOwn(value, key)) {
            if (!allowed.includes(value[key]))
                throw Object.assign(new Error("Preferência inválida."), { status: 400 });
            result[key] = value[key];
        }
    }
    return result;
}
