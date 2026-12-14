#!/usr/bin/env node
import { createHash } from "node:crypto";
import { createReadStream, existsSync, readFileSync } from "node:fs";
import { mkdir, readFile, readdir, stat } from "node:fs/promises";
import { createServer } from "node:http";
import { dirname, extname, join, resolve, sep } from "node:path";
import { Readable } from "node:stream";
import { fileURLToPath, pathToFileURL } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const CANONICAL_ORIGIN = "https://luxmc-official-3.sldz.shop";
const MAX_BODY = 12 * 1024 * 1024;

function loadEnvFile(file) {
    if (!existsSync(file)) return;
    const text = readFileSync(file, "utf8").replace(/^\uFEFF/, "");
    for (const raw of text.split(/\r?\n/)) {
        const line = raw.trim();
        if (!line || line.startsWith("#")) continue;
        const match = /^(?:export\s+)?([A-Za-z_][A-Za-z0-9_]*)\s*=\s*(.*)$/.exec(line);
        if (!match) continue;
        const key = match[1];
        if (process.env[key] !== undefined) continue;
        let value = match[2].trim();
        if ((value.startsWith('"') && value.endsWith('"')) || (value.startsWith("'") && value.endsWith("'"))) value = value.slice(1, -1);
        else value = value.replace(/\s+#.*$/, "");
        process.env[key] = value.replace(/\\n/g, "\n");
    }
}

loadEnvFile(join(process.cwd(), ".env"));
loadEnvFile(join(HERE, ".env"));

const value = key => {
    const raw = process.env[key];
    return raw === undefined || raw === "" ? undefined : raw;
};

const siteRoot = resolve(value("SITE_ROOT") || (existsSync(join(HERE, "website", "index.html")) ? join(HERE, "website") : join(HERE, "..", "website")));
if (!existsSync(join(siteRoot, "index.html"))) {
    console.error(`[luxmc] Pasta do site não encontrada em ${siteRoot}. Defina SITE_ROOT ou mantenha website/ ao lado de server.mjs.`);
    process.exit(1);
}

const port = Number(value("PORT") || 3000);
const host = value("HOST") || "0.0.0.0";
const publicOrigin = value("PUBLIC_ORIGIN") || "";
const canonicalOrigin = publicOrigin || CANONICAL_ORIGIN;
const dataDirectory = resolve(value("DATA_DIR") || value("LUXMC_DATA_DIR") || HERE);

function databasePath() {
    const raw = value("DB_PATH") || value("SQLITE_PATH") || value("DATABASE_URL");
    if (!raw) return join(dataDirectory, "data", "luxmc.sqlite");
    if (raw === ":memory:" || raw === "file::memory:") return ":memory:";
    if (/^sqlite:\/\//i.test(raw)) {
        const parsed = new URL(raw);
        const path = decodeURIComponent(`${parsed.host}${parsed.pathname}`);
        return resolve(path.startsWith("/") ? path : `/${path}`);
    }
    if (/^sqlite:/i.test(raw)) return resolve(raw.slice(7));
    if (/^file:/i.test(raw)) return fileURLToPath(raw);
    return resolve(raw);
}

const dbFile = databasePath();
if (dbFile !== ":memory:") await mkdir(dirname(dbFile), { recursive: true });

function normalizeValue(input) {
    if (input === undefined) return null;
    if (input === true) return 1;
    if (input === false) return 0;
    if (input instanceof ArrayBuffer) return new Uint8Array(input);
    if (ArrayBuffer.isView(input) && !(input instanceof Uint8Array)) return new Uint8Array(input.buffer, input.byteOffset, input.byteLength);
    if (input instanceof Date) return Math.floor(input.getTime() / 1000);
    return input;
}

class NodeSqliteDatabase {
    constructor(sqlite, file) {
        this.sqlite = sqlite;
        this.file = file;
        this.sqlite.exec("PRAGMA foreign_keys = ON");
        this.sqlite.exec("PRAGMA busy_timeout = 5000");
        if (file !== ":memory:") {
            try { this.sqlite.exec("PRAGMA journal_mode = WAL"); } catch { this.sqlite.exec("PRAGMA journal_mode = DELETE"); }
        }
    }
    prepare(query) {
        const statement = this.sqlite.prepare(query);
        const run = values => statement.run(...values);
        return {
            bind(...values) {
                const bound = values.map(normalizeValue);
                return {
                    first: async () => statement.get(...bound) ?? null,
                    all: async () => ({ results: statement.all(...bound) }),
                    run: async () => {
                        const result = run(bound);
                        return { success: true, meta: { changes: Number(result.changes), last_row_id: Number(result.lastInsertRowid ?? 0) } };
                    },
                    execute: () => {
                        const result = run(bound);
                        return { success: true, meta: { changes: Number(result.changes), last_row_id: Number(result.lastInsertRowid ?? 0) } };
                    }
                };
            },
            first: async () => statement.get() ?? null,
            all: async () => ({ results: statement.all() }),
            run: async () => {
                const result = statement.run();
                return { success: true, meta: { changes: Number(result.changes), last_row_id: Number(result.lastInsertRowid ?? 0) } };
            },
            execute: () => {
                const result = statement.run();
                return { success: true, meta: { changes: Number(result.changes), last_row_id: Number(result.lastInsertRowid ?? 0) } };
            }
        };
    }
    async batch(statements) {
        this.sqlite.exec("BEGIN IMMEDIATE");
        try {
            const results = statements.map(statement => statement.execute());
            this.sqlite.exec("COMMIT");
            return results;
        } catch (error) {
            try { this.sqlite.exec("ROLLBACK"); } catch { }
            throw error;
        }
    }
    exec(sql) { this.sqlite.exec(sql); }
    close() { this.sqlite.close(); }
}

async function openDatabase(file) {
    let DatabaseSync;
    try {
        ({ DatabaseSync } = await import("node:sqlite"));
    } catch {
        console.error("[luxmc] Este servidor precisa de Node.js 22.13 ou superior, que inclui o módulo nativo node:sqlite.");
        console.error("[luxmc] No painel da hospedagem, selecione a runtime Node 22 (ou mais recente) e inicie a aplicação novamente.");
        process.exit(1);
    }
    return new NodeSqliteDatabase(new DatabaseSync(file), file);
}

const db = await openDatabase(dbFile);

async function migrate() {
    db.exec("CREATE TABLE IF NOT EXISTS luxmc_schema_migrations (name TEXT PRIMARY KEY, applied_at INTEGER NOT NULL)");
    const directory = join(siteRoot, "migrations");
    const names = existsSync(directory) ? (await readdir(directory)).filter(name => name.endsWith(".sql")).sort() : [];
    const appliedRows = await db.prepare("SELECT name FROM luxmc_schema_migrations").all();
    const applied = new Set((appliedRows.results || []).map(row => row.name));
    if (!applied.size) {
        const sentinel = await db.prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name = 'lux_dedicated_servers'").first();
        if (sentinel) {
            const insert = db.prepare("INSERT OR IGNORE INTO luxmc_schema_migrations(name, applied_at) VALUES (?, ?)");
            const now = Math.floor(Date.now() / 1000);
            for (const name of names) await insert.bind(name, now).run();
            return { applied: [], adopted: names.length };
        }
    }
    const executed = [];
    const now = Math.floor(Date.now() / 1000);
    for (const name of names) {
        if (applied.has(name)) continue;
        const sql = await readFile(join(directory, name), "utf8");
        db.exec("BEGIN IMMEDIATE");
        try {
            db.exec(sql);
            await db.prepare("INSERT INTO luxmc_schema_migrations(name, applied_at) VALUES (?, ?)").bind(name, now).run();
            db.exec("COMMIT");
            executed.push(name);
        } catch (error) {
            try { db.exec("ROLLBACK"); } catch { }
            if (/duplicate column name/i.test(String(error?.message))) {
                await db.prepare("INSERT OR IGNORE INTO luxmc_schema_migrations(name, applied_at) VALUES (?, ?)").bind(name, now).run();
                executed.push(name);
                continue;
            }
            throw new Error(`Falha na migração ${name}: ${error.message}`);
        }
    }
    return { applied: executed, adopted: 0 };
}

let migrationState;
try {
    migrationState = await migrate();
    if (migrationState.applied.length) console.log(`[luxmc] Migrações aplicadas: ${migrationState.applied.join(", ")}`);
    if (migrationState.adopted) console.log(`[luxmc] Banco existente reconhecido; ${migrationState.adopted} migrações marcadas como aplicadas.`);
} catch (error) {
    console.error(`[luxmc] ${error.message}`);
    process.exit(1);
}

const streamUrl = value("DISABLE_LIVE_STREAM") === "1" ? undefined : value("SOCIAL_STREAM_URL") || "wss://luxmc-official-3.sldz.shop/connect";

function parseHeaderFile(file) {
    if (!existsSync(file)) return [];
    const rules = [];
    let current = null;
    for (const raw of readFileSync(file, "utf8").split(/\r?\n/)) {
        const line = raw.replace(/\s+$/, "");
        if (!line.trim()) { current = null; continue; }
        if (!/^\s/.test(line)) {
            current = { pattern: line.trim(), headers: {} };
            rules.push(current);
            continue;
        }
        const separator = line.indexOf(":");
        if (!current || separator < 0) continue;
        current.headers[line.slice(0, separator).trim()] = line.slice(separator + 1).trim();
    }
    return rules;
}

function globToRegex(pattern) {
    return new RegExp(`^${pattern.replace(/[.+?^${}()|[\]\\]/g, "\\$&").replace(/\*/g, ".*")}$`);
}

const headerRules = parseHeaderFile(join(siteRoot, "_headers")).map(rule => ({ ...rule, regex: globToRegex(rule.pattern) }));

function headersFor(pathname) {
    const result = {};
    for (const rule of headerRules) if (rule.regex.test(pathname)) Object.assign(result, rule.headers);
    return result;
}

async function ownerSessionAllowed(request) {
    const allowedIds = effectiveOwnerSocialId.split(",").map(item => item.trim().toLowerCase()).filter(Boolean);
    if (!allowedIds.length) return false;
    const token = String(request.headers.get?.("cookie") || "").split(";").map(part => part.trim()).find(part => part.startsWith("__Host-luxmc-commerce="))?.slice("__Host-luxmc-commerce=".length);
    if (!token || !/^[a-f0-9]{64}$/.test(token)) return false;
    const session = await db.prepare("SELECT s.social_id, s.expires_at FROM lux_commerce_sessions s JOIN social_users u ON u.id = s.social_id WHERE s.token_hash = ? AND s.expires_at > ? AND u.removed_at = 0").bind(digest(token), Math.floor(Date.now() / 1000)).first();
    return Boolean(session?.social_id && allowedIds.includes(String(session.social_id).trim().toLowerCase()));
}

const redirectRules = new Map();
{
    const file = join(siteRoot, "_redirects");
    if (existsSync(file)) {
        for (const raw of readFileSync(file, "utf8").split(/\r?\n/)) {
            const line = raw.trim();
            if (!line || line.startsWith("#")) continue;
            const [from, to, status] = line.split(/\s+/);
            if (from && to) redirectRules.set(from, { to, status: Number(status) === 301 ? 301 : 302 });
        }
    }
}

const mime = {
    ".html": "text/html; charset=utf-8",
    ".js": "text/javascript; charset=utf-8",
    ".mjs": "text/javascript; charset=utf-8",
    ".css": "text/css; charset=utf-8",
    ".json": "application/json; charset=utf-8",
    ".webmanifest": "application/manifest+json",
    ".txt": "text/plain; charset=utf-8",
    ".xml": "application/xml; charset=utf-8",
    ".xsl": "text/xsl; charset=utf-8",
    ".svg": "image/svg+xml",
    ".png": "image/png",
    ".jpg": "image/jpeg",
    ".jpeg": "image/jpeg",
    ".gif": "image/gif",
    ".webp": "image/webp",
    ".avif": "image/avif",
    ".ico": "image/x-icon",
    ".mp4": "video/mp4",
    ".webm": "video/webm",
    ".mp3": "audio/mpeg",
    ".ogg": "audio/ogg",
    ".woff": "font/woff",
    ".woff2": "font/woff2",
    ".ttf": "font/ttf",
    ".otf": "font/otf",
    ".wasm": "application/wasm",
    ".zip": "application/zip",
    ".gz": "application/gzip",
    ".zst": "application/zstd",
    ".exe": "application/octet-stream",
    ".dmg": "application/octet-stream",
    ".deb": "application/vnd.debian.binary-package",
    ".rpm": "application/x-rpm",
    ".sh": "text/x-shellscript; charset=utf-8"
};

function mimeFor(file) {
    return mime[extname(file).toLowerCase()] || "application/octet-stream";
}

function safeFile(pathname) {
    let decoded;
    try { decoded = decodeURIComponent(pathname); } catch { return null; }
    if (decoded.includes("\0")) return null;
    const file = resolve(siteRoot, `.${decoded.startsWith("/") ? decoded : `/${decoded}`}`);
    return file === siteRoot || file.startsWith(siteRoot + sep) ? file : null;
}

async function fileResponse(request, file, info, status, extra) {
    const etag = `"${info.size.toString(16)}-${Math.floor(info.mtimeMs).toString(16)}"`;
    const headers = new Headers(extra);
    if (!headers.has("Content-Type")) headers.set("Content-Type", mimeFor(file));
    headers.set("ETag", etag);
    headers.set("Last-Modified", info.mtime.toUTCString());
    headers.set("Accept-Ranges", "bytes");
    if (status === 200 && request.headers.get("if-none-match") === etag) return new Response(null, { status: 304, headers });
    const range = request.headers.get("range");
    if (range && status === 200) {
        const match = /^bytes=(\d*)-(\d*)$/.exec(range.trim());
        if (!match || (!match[1] && !match[2])) {
            headers.set("Content-Range", `bytes */${info.size}`);
            return new Response(null, { status: 416, headers });
        }
        const start = match[1] ? Number(match[1]) : Math.max(0, info.size - Number(match[2]));
        const end = match[1] ? (match[2] ? Math.min(info.size - 1, Number(match[2])) : info.size - 1) : info.size - 1;
        if (!Number.isSafeInteger(start) || !Number.isSafeInteger(end) || start < 0 || start >= info.size || end < start) {
            headers.set("Content-Range", `bytes */${info.size}`);
            return new Response(null, { status: 416, headers });
        }
        headers.set("Content-Range", `bytes ${start}-${end}/${info.size}`);
        headers.set("Content-Length", String(end - start + 1));
        return new Response(request.method === "HEAD" ? null : Readable.toWeb(createReadStream(file, { start, end })), { status: 206, headers });
    }
    headers.set("Content-Length", String(info.size));
    return new Response(request.method === "HEAD" ? null : Readable.toWeb(createReadStream(file)), { status, headers });
}

async function serveStatic(request, pathname) {
    if (pathname === "/index.html") {
        return new Response(null, { status: 301, headers: { Location: "/", "Cache-Control": "public, max-age=3600" } });
    }
    if (pathname.endsWith(".html") && !/^\/(?:google[a-f0-9]+\.html|404\.html|painel-luxmc\.html)$/i.test(pathname)) {
        const cleanPath = pathname.slice(0, -5) || "/";
        const candidate = safeFile(pathname);
        if (candidate && (await stat(candidate).catch(() => null))?.isFile()) {
            return new Response(null, { status: 301, headers: { Location: cleanPath, "Cache-Control": "public, max-age=3600" } });
        }
    }
    if (pathname.length > 1 && pathname.endsWith("/")) {
        const trimmed = pathname.replace(/\/+$/, "");
        const htmlCandidate = safeFile(`${trimmed}.html`);
        if (htmlCandidate && (await stat(htmlCandidate).catch(() => null))?.isFile()) {
            return new Response(null, { status: 301, headers: { Location: trimmed, "Cache-Control": "public, max-age=3600" } });
        }
    }
    let file = safeFile(pathname === "/" ? "/index.html" : pathname);
    if (!file) return new Response("Forbidden", { status: 403 });
    let info = await stat(file).catch(() => null);
    if (info?.isDirectory()) {
        file = join(file, "index.html");
        info = await stat(file).catch(() => null);
    }
    if (!info?.isFile() && !extname(file)) {
        const html = `${file}.html`;
        const htmlInfo = await stat(html).catch(() => null);
        if (htmlInfo?.isFile()) { file = html; info = htmlInfo; }
    }
    if (!info?.isFile()) {
        const notFound = join(siteRoot, "404.html");
        const notFoundInfo = await stat(notFound).catch(() => null);
        if (notFoundInfo?.isFile()) return fileResponse(request, notFound, notFoundInfo, 404, headersFor(pathname));
        return new Response("Not found", { status: 404, headers: { "Content-Type": "text/plain; charset=utf-8" } });
    }
    const extraHeaders = { ...headersFor(pathname) };
    if (extname(file).toLowerCase() === ".html" && !/^\/(?:404|painel-luxmc)(?:\.html)?$/i.test(pathname)) {
        const canonicalPath = pathname === "/" ? "/" : pathname.replace(/\.html$/i, "").replace(/\/+$/, "");
        extraHeaders["Link"] = `<${canonicalOrigin}${canonicalPath}>; rel="canonical"`;
    }
    return fileResponse(request, file, info, 200, extraHeaders);
}

const assets = {
    async fetch(request) {
        const url = new URL(request.url);
        const file = safeFile(url.pathname);
        if (!file) return new Response("Not found", { status: 404 });
        const info = await stat(file).catch(() => null);
        if (!info?.isFile()) return new Response("Not found", { status: 404 });
        return fileResponse(request, file, info, 200, { "Cache-Control": "no-store" });
    }
};

const configuredOwnerIds = [
    ...(value("OWNER_SOCIAL_ID") || "c92226ee-89f7-47c1-83f4-48874455aea6").split(","),
    "eb8ae030-9372-4403-a612-64fb73104826",
    "ce6f69e9-2c88-4e92-bf8c-8ee2207fe47c"
].map(item => item.trim()).filter(Boolean);
const effectiveOwnerSocialId = [...new Set(configuredOwnerIds)].join(",");

const env = {
    SOCIAL_DB: db,
    AUTH_PEPPER: value("AUTH_PEPPER"),
    OWNER_SOCIAL_ID: effectiveOwnerSocialId,
    VOICE_ICE_SERVERS: value("VOICE_ICE_SERVERS"),
    CLOUDFLARE_TURN_KEY_ID: value("CLOUDFLARE_TURN_KEY_ID"),
    CLOUDFLARE_TURN_API_TOKEN: value("CLOUDFLARE_TURN_API_TOKEN"),
    TURN_URLS: value("TURN_URLS"),
    TURN_USERNAME: value("TURN_USERNAME"),
    TURN_CREDENTIAL: value("TURN_CREDENTIAL"),
    MICROSOFT_CLIENT_ID: value("MICROSOFT_CLIENT_ID"),
    MICROSOFT_CLIENT_SECRET: value("MICROSOFT_CLIENT_SECRET"),
    MICROSOFT_REDIRECT_URI: value("MICROSOFT_REDIRECT_URI"),
    SOCIAL_STREAM_URL: streamUrl,
    WINDOWS_LOCAL_VERSION: value("WINDOWS_LOCAL_VERSION") || "4.2.3",
    WINDOWS_LOCAL_BUILD: value("WINDOWS_LOCAL_BUILD"),
    ASSETS: assets
};

async function load(relative) {
    const module = await import(pathToFileURL(join(siteRoot, relative)).href);
    return module.onRequest || module.onRequestGet;
}

const handlers = {
    session: await load("functions/api/session.js"),
    account: await load("functions/api/account/[action].js"),
    social: await load("functions/api/social/[action].js"),
    commerce: await load("functions/api/commerce/[action].js"),
    microsoft: await load("functions/api/microsoft/[action].js"),
    receipts: await load("functions/api/receipts/[id].js"),
    purchaseReceipts: await load("functions/api/purchase-receipts/[id].js"),
    latestRelease: await load("functions/api/latest-release.js"),
    player: await load("functions/api/player.js"),
    appearance: await load("functions/api/appearance/[name].js"),
    invites: await load("functions/api/invites/[code].js"),
    tunnels: await load("functions/api/tunnels/[action].js"),
    download: await load("functions/download/[platform].js"),
    google: await load("functions/google13eed2225453caeb.html.js"),
    middleware: await load("functions/_middleware.js")
};

const routes = [
    { pattern: /^\/api\/session\/?$/, handler: handlers.session },
    { pattern: /^\/api\/account\/([a-z_]+)\/?$/, handler: handlers.account, params: ["action"] },
    { pattern: /^\/api\/social\/([a-z_]+)\/?$/, handler: handlers.social, params: ["action"] },
    { pattern: /^\/api\/commerce\/([a-z_]+)\/?$/, handler: handlers.commerce, params: ["action"] },
    { pattern: /^\/api\/microsoft\/([a-z_]+)\/?$/, handler: handlers.microsoft, params: ["action"] },
    { pattern: /^\/api\/receipts\/([a-f0-9-]{36})\/?$/, handler: handlers.receipts, params: ["id"] },
    { pattern: /^\/api\/purchase-receipts\/([a-f0-9-]{36})\/?$/, handler: handlers.purchaseReceipts, params: ["id"] },
    { pattern: /^\/api\/latest-release\/?$/, handler: handlers.latestRelease },
    { pattern: /^\/api\/player\/?$/, handler: handlers.player },
    { pattern: /^\/api\/appearance\/([A-Za-z0-9_]{3,16})\/?$/, handler: handlers.appearance, params: ["name"] },
    { pattern: /^\/api\/invites\/([A-Za-z0-9-]+)\/?$/, handler: handlers.invites, params: ["code"] },
    { pattern: /^\/api\/tunnels\/([a-z_]+)\/?$/, handler: handlers.tunnels, params: ["action"] },
    { pattern: /^\/download\/([a-z.]+)\/?$/, handler: handlers.download, params: ["platform"] },
    { pattern: /^\/google13eed2225453caeb\.html$/, handler: handlers.google }
];

function matchRoute(pathname) {
    for (const route of routes) {
        const match = route.pattern.exec(pathname);
        if (!match) continue;
        const params = {};
        (route.params || []).forEach((name, index) => { params[name] = decodeURIComponent(match[index + 1] || ""); });
        return { handler: route.handler, params };
    }
    return null;
}

function requestUrl(request) {
    const forwardedHost = String(request.headers["x-forwarded-host"] || "").split(",")[0].trim();
    const forwardedProto = String(request.headers["x-forwarded-proto"] || "").split(",")[0].trim();
    const hostHeader = forwardedHost || String(request.headers.host || "").split(",")[0].trim() || new URL(canonicalOrigin).host;
    const protocol = forwardedProto || (request.socket?.encrypted ? "https" : "http");
    return new URL(request.url || "/", publicOrigin || `${protocol}://${hostHeader}`);
}

function webHeaders(raw) {
    const headers = new Headers();
    for (const [name, headerValue] of Object.entries(raw)) {
        if (["connection", "keep-alive", "transfer-encoding", "upgrade", "proxy-authorization", "proxy-authenticate", "te", "trailer", "expect"].includes(name.toLowerCase())) continue;
        if (headerValue === undefined) continue;
        headers.set(name, Array.isArray(headerValue) ? headerValue.join(", ") : String(headerValue));
    }
    return headers;
}

function readBody(request) {
    return new Promise((resolve, reject) => {
        const chunks = [];
        let size = 0;
        const fail = error => {
            request.off("data", onData);
            request.off("end", onEnd);
            request.off("error", fail);
            request.resume();
            reject(error);
        };
        const onData = chunk => {
            size += chunk.length;
            if (size > MAX_BODY) { fail(Object.assign(new Error("Payload too large"), { status: 413 })); return; }
            chunks.push(chunk);
        };
        const onEnd = () => resolve(Buffer.concat(chunks));
        request.on("data", onData);
        request.on("end", onEnd);
        request.on("error", fail);
    });
}

function copyHeaders(response, extra) {
    const headers = { ...extra };
    const cookies = typeof response.headers.getSetCookie === "function" ? response.headers.getSetCookie() : [];
    for (const [name, headerValue] of response.headers) {
        if (name.toLowerCase() === "set-cookie") continue;
        headers[name] = headerValue;
    }
    if (cookies.length) headers["set-cookie"] = cookies;
    return headers;
}

function sendResponse(response, request, outgoing) {
    const headers = copyHeaders(response, {});
    outgoing.writeHead(response.status, headers);
    if (request.method === "HEAD" || !response.body) { outgoing.end(); return; }
    const stream = Readable.fromWeb(response.body);
    stream.on("error", () => outgoing.destroy());
    outgoing.on("close", () => stream.destroy());
    stream.pipe(outgoing);
}

const httpVoiceRelayRooms = new Map();
const httpVoiceAuthCache = new Map();

async function resolveHttpVoiceUser(bearer) {
    if (!bearer || bearer.length < 16) return null;
    const tokenHash = digest(bearer);
    const now = Date.now();
    const nowSec = Math.floor(now / 1000);
    const cached = httpVoiceAuthCache.get(tokenHash);
    if (cached && cached.expiresAt > now) return cached.userId;
    let userId = null;
    const regRow = await db
        .prepare("SELECT a.social_id FROM lux_sessions s JOIN lux_accounts a ON a.id = s.account_id WHERE s.token_hash = ? AND s.expires_at > ?")
        .bind(tokenHash, nowSec)
        .first()
        .catch(() => null);
    if (regRow?.social_id) {
        userId = String(regRow.social_id);
    } else {
        const msRow = await db
            .prepare("SELECT a.social_id FROM lux_microsoft_devices d JOIN lux_accounts a ON a.id = d.account_id JOIN social_users u ON u.id = a.social_id WHERE d.token_hash = ? AND COALESCE(u.removed_at, 0) = 0")
            .bind(tokenHash)
            .first()
            .catch(() => null);
        if (msRow?.social_id) {
            userId = String(msRow.social_id);
        } else {
            const socialRow = await db
                .prepare("SELECT id, removed_at FROM social_users WHERE token_hash = ?")
                .bind(tokenHash)
                .first()
                .catch(() => null);
            if (socialRow?.id && Number(socialRow.removed_at || 0) === 0) {
                userId = String(socialRow.id);
            }
        }
    }
    if (userId) {
        httpVoiceAuthCache.set(tokenHash, { userId, expiresAt: now + 60_000 });
        if (httpVoiceAuthCache.size > 500) {
            for (const [k, v] of httpVoiceAuthCache) {
                if (v.expiresAt <= now) httpVoiceAuthCache.delete(k);
            }
        }
    }
    return userId;
}

async function handleHttpVoiceRelay(incoming, outgoing) {
    const authHeader = String(incoming.headers.authorization || "");
    const bearer = authHeader.startsWith("Bearer ") ? authHeader.slice(7).trim() : "";
    const userId = await resolveHttpVoiceUser(bearer);
    if (!userId) {
        outgoing.writeHead(401, { "Content-Type": "application/json; charset=utf-8", "Cache-Control": "no-store" });
        outgoing.end(JSON.stringify({ error: "Unauthorized" }));
        return;
    }
    const raw = await readBody(incoming);
    let payload;
    try { payload = JSON.parse(raw.toString("utf8")); } catch {
        outgoing.writeHead(400, { "Content-Type": "application/json; charset=utf-8" });
        outgoing.end(JSON.stringify({ error: "Invalid JSON" }));
        return;
    }
    const roomId = typeof payload?.roomId === "string" ? payload.roomId.trim().slice(0, 64) : "";
    if (!roomId || !/^[A-Za-z0-9_-]{4,64}$/.test(roomId)) {
        outgoing.writeHead(400, { "Content-Type": "application/json; charset=utf-8" });
        outgoing.end(JSON.stringify({ error: "Invalid roomId" }));
        return;
    }
    const now = Date.now();
    let room = httpVoiceRelayRooms.get(roomId);
    if (!room) {
        room = { peers: new Map(), seq: 0, events: [] };
        httpVoiceRelayRooms.set(roomId, room);
    }
    room.peers.set(userId, now);
    for (const [pid, seen] of room.peers) {
        if (now - seen > 15_000) room.peers.delete(pid);
    }
    const audio = typeof payload.audio === "string" && payload.audio.length > 0 && payload.audio.length <= 96_000 ? payload.audio : null;
    const screenAudio = typeof payload.screenAudio === "string" && payload.screenAudio.length > 0 && payload.screenAudio.length <= 131_072 ? payload.screenAudio : null;
    const screen = typeof payload.screen === "string" && payload.screen.length > 0 && payload.screen.length <= 524_288 ? payload.screen : null;
    const screenStop = payload.screenStop === true;
    if (audio) {
        room.events.push({ seq: ++room.seq, from: userId, kind: "audio", data: audio, at: now });
    }
    if (screenAudio) {
        room.events.push({ seq: ++room.seq, from: userId, kind: "screen_audio", data: screenAudio, at: now });
    }
    if (screen) {
        // Replace any older unconsumed screen frame from the same sender so viewers always get the latest frame
        room.events = room.events.filter((e) => !(e.from === userId && e.kind === "screen"));
        room.events.push({ seq: ++room.seq, from: userId, kind: "screen", data: screen, at: now });
    }
    if (screenStop) {
        room.events = room.events.filter((e) => !(e.from === userId && e.kind === "screen"));
        room.events.push({ seq: ++room.seq, from: userId, kind: "screen_stop", at: now });
    }
    // Keep ring buffer bounded to last 60 events and 10 seconds
    if (room.events.length > 60) room.events = room.events.slice(-60);
    room.events = room.events.filter((e) => now - e.at <= 10_000);

    const sinceSeq = typeof payload.seq === "number" && Number.isFinite(payload.seq) ? payload.seq : 0;
    const events = room.events
        .filter((e) => e.seq > sinceSeq && e.from !== userId)
        .map((e) => (e.data ? { from: e.from, kind: e.kind, data: e.data } : { from: e.from, kind: e.kind }));

    if (httpVoiceRelayRooms.size > 100) {
        for (const [rid, r] of httpVoiceRelayRooms) {
            if (r.peers.size === 0) httpVoiceRelayRooms.delete(rid);
        }
    }
    outgoing.writeHead(200, { "Content-Type": "application/json; charset=utf-8", "Cache-Control": "no-store" });
    outgoing.end(JSON.stringify({ peers: Array.from(room.peers.keys()), nextSeq: room.seq, events }));
}

const server = createServer(async (incoming, outgoing) => {
    try {
        const url = requestUrl(incoming);
        const pathname = url.pathname;
        if (pathname === "/api/social/voice_relay" && incoming.method === "POST") {
            await handleHttpVoiceRelay(incoming, outgoing);
            return;
        }
        if (pathname === "/__luxmc/health" || pathname === "/healthz") {
            outgoing.writeHead(200, { "Content-Type": "application/json; charset=utf-8", "Cache-Control": "no-store" });
            outgoing.end(JSON.stringify({
                ok: true,
                service: "luxmc-site",
                origin: canonicalOrigin,
                node: process.version,
                database: dbFile === ":memory:" ? "memory" : "sqlite",
                migrations: migrationState,
                uptime: Math.round(process.uptime())
            }));
            return;
        }
        const redirect = redirectRules.get(pathname);
        if (redirect) {
            outgoing.writeHead(redirect.status, { Location: redirect.to, "Cache-Control": "no-store" });
            outgoing.end();
            return;
        }
        const route = matchRoute(pathname);
        if (route) {
            const body = ["GET", "HEAD"].includes(incoming.method || "GET") ? undefined : await readBody(incoming);
            const headers = webHeaders(incoming.headers);
            if (!headers.has("cf-connecting-ip")) {
                const forwarded = headers.get("x-forwarded-for");
                if (forwarded) headers.set("cf-connecting-ip", forwarded.split(",")[0].trim());
            }
            const request = new Request(url, { method: incoming.method, headers, body });
            const pending = [];
            const context = {
                request,
                env,
                params: route.params,
                waitUntil(promise) { pending.push(Promise.resolve(promise).catch(() => { })); }
            };
            let response = await route.handler(context);
            if (/^\/(?:api|download)\//.test(pathname)) {
                response = await handlers.middleware({ request, next: async () => response });
            }
            sendResponse(response, incoming, outgoing);
            return;
        }
        if (/^\/(?:api|download)\//.test(pathname)) {
            const response = new Response(JSON.stringify({ error: "Not found" }), { status: 404, headers: { "Content-Type": "application/json", "Cache-Control": "no-store" } });
            sendResponse(response, incoming, outgoing);
            return;
        }
        if (!["GET", "HEAD"].includes(incoming.method || "GET")) {
            outgoing.writeHead(405, { Allow: "GET, HEAD", "Content-Type": "text/plain; charset=utf-8" });
            outgoing.end("Method not allowed");
            return;
        }
        const request = new Request(url, { method: incoming.method || "GET", headers: webHeaders(incoming.headers) });
        if (/^\/painel-luxmc(?:\/|$)/.test(pathname) && !(await ownerSessionAllowed(request))) {
            outgoing.writeHead(404, { "Content-Type": "text/plain; charset=utf-8", "Cache-Control": "no-store", "X-Robots-Tag": "noindex, nofollow", "Referrer-Policy": "no-referrer" });
            outgoing.end("Not found");
            return;
        }
        const response = await serveStatic(request, pathname);
        sendResponse(response, incoming, outgoing);
    } catch (error) {
        console.error(`[luxmc] ${new Date().toISOString()} ${error?.stack || error}`);
        if (outgoing.headersSent) { outgoing.destroy(); return; }
        const status = Number(error?.status) || 500;
        outgoing.writeHead(status, { "Content-Type": "application/json; charset=utf-8", "Cache-Control": "no-store" });
        outgoing.end(JSON.stringify({ error: status === 413 ? "Pedido muito grande." : "Serviço temporariamente indisponível." }));
    }
});

const { friendSnapshot } = await import(pathToFileURL(join(siteRoot, "lib", "social.js")).href);
const streams = new Map();
const websocketGuid = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

function sendFrame(socket, opcode, payload) {
    if (socket.destroyed) return;
    const length = payload.length;
    let header;
    if (length < 126) {
        header = Buffer.from([0x80 | opcode, length]);
    } else if (length < 65536) {
        header = Buffer.alloc(4);
        header[0] = 0x80 | opcode;
        header[1] = 126;
        header.writeUInt16BE(length, 2);
    } else {
        header = Buffer.alloc(10);
        header[0] = 0x80 | opcode;
        header[1] = 127;
        header.writeBigUInt64BE(BigInt(length), 2);
    }
    socket.write(Buffer.concat([header, payload]));
}

function closeStream(socket, code, reason) {
    if (socket.destroyed) return;
    const message = Buffer.from(reason);
    const payload = Buffer.alloc(2 + message.length);
    payload.writeUInt16BE(code, 0);
    message.copy(payload, 2);
    try { sendFrame(socket, 0x8, payload); } catch { }
    socket.end();
}

function rejectUpgrade(socket, status, message) {
    if (socket.destroyed) return;
    const body = Buffer.from(message);
    socket.write(`HTTP/1.1 ${status} ${status === 401 ? "Unauthorized" : "Bad Request"}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: ${body.length}\r\nConnection: close\r\n\r\n`);
    socket.end(body);
}

function digest(value) {
    return createHash("sha256").update(value).digest("hex");
}

const voiceRelayRooms = new Map();

server.on("upgrade", async (incoming, socket) => {
    try {
        const url = requestUrl(incoming);
        const isConnect = url.pathname === "/connect";
        const isVoiceRelay = url.pathname === "/voice-relay";
        if ((!isConnect && !isVoiceRelay) || String(incoming.headers.upgrade || "").toLowerCase() !== "websocket") { rejectUpgrade(socket, 400, "Bad request"); return; }
        const key = incoming.headers["sec-websocket-key"];
        if (!key) { rejectUpgrade(socket, 400, "Missing key"); return; }
        const ticket = url.searchParams.get("ticket") || "";
        if (ticket.length !== 72) { rejectUpgrade(socket, 401, "Unauthorized"); return; }
        const now = Math.floor(Date.now() / 1000);
        const ticketRow = await db.prepare("DELETE FROM social_stream_tickets WHERE token_hash = ? AND expires_at > ? RETURNING user_id").bind(digest(ticket), now).first();
        if (!ticketRow?.user_id) { rejectUpgrade(socket, 401, "Unauthorized"); return; }
        const profile = await db.prepare("SELECT removed_at FROM social_users WHERE id = ?").bind(ticketRow.user_id).first();
        if (!profile || profile.removed_at) { rejectUpgrade(socket, 401, "Unauthorized"); return; }
        const userId = String(ticketRow.user_id);

        if (isVoiceRelay) {
            const roomId = String(url.searchParams.get("room") || "").trim().slice(0, 64);
            if (!roomId || !/^[A-Za-z0-9_-]{4,64}$/.test(roomId)) { rejectUpgrade(socket, 400, "Invalid room"); return; }
            const accept = createHash("sha1").update(`${key}${websocketGuid}`).digest("base64");
            socket.write(`HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ${accept}\r\n\r\n`);
            socket.setNoDelay(true);
            const room = voiceRelayRooms.get(roomId) || new Set();
            for (const existing of [...room]) {
                if (existing.userId === userId) {
                    closeStream(existing.socket, 1000, "Replaced");
                    room.delete(existing);
                }
            }
            const senderIdBuf = Buffer.from(userId.padEnd(36, " ").slice(0, 36), "ascii");
            const member = { socket, userId, closed: false, pingTimer: undefined };
            room.add(member);
            voiceRelayRooms.set(roomId, room);
            const currentPeers = [...room].filter(m => m.userId !== userId && !m.closed).map(m => m.userId);
            try { sendFrame(socket, 0x1, Buffer.from(JSON.stringify({ type: "peers", peers: currentPeers }))); } catch { }
            const joinMsg = Buffer.from(JSON.stringify({ type: "peer_join", userId }));
            for (const other of room) {
                if (other !== member && !other.closed && !other.socket.destroyed) {
                    try { sendFrame(other.socket, 0x1, joinMsg); } catch { }
                }
            }
            const cleanupRelay = () => {
                if (member.closed) return;
                member.closed = true;
                clearInterval(member.pingTimer);
                room.delete(member);
                const leaveMsg = Buffer.from(JSON.stringify({ type: "peer_leave", userId }));
                for (const other of room) {
                    if (!other.closed && !other.socket.destroyed) {
                        try { sendFrame(other.socket, 0x1, leaveMsg); } catch { }
                    }
                }
                if (!room.size && voiceRelayRooms.get(roomId) === room) voiceRelayRooms.delete(roomId);
            };
            member.pingTimer = setInterval(() => {
                if (!member.closed && !socket.destroyed) {
                    try { sendFrame(socket, 0x9, Buffer.alloc(0)); } catch { cleanupRelay(); }
                }
            }, 20000);
            socket.on("close", cleanupRelay);
            socket.on("error", cleanupRelay);
            socket.on("end", cleanupRelay);
            let relayBuf = Buffer.alloc(0);
            socket.on("data", chunk => {
                relayBuf = Buffer.concat([relayBuf, chunk]);
                while (relayBuf.length >= 2) {
                    const opcode = relayBuf[0] & 0x0f;
                    const masked = (relayBuf[1] & 0x80) !== 0;
                    let length = relayBuf[1] & 0x7f;
                    let offset = 2;
                    if (length === 126) {
                        if (relayBuf.length < 4) return;
                        length = relayBuf.readUInt16BE(2);
                        offset = 4;
                    } else if (length === 127) {
                        if (relayBuf.length < 10) return;
                        const big = relayBuf.readBigUInt64BE(2);
                        if (big > 524288n) { closeStream(socket, 1009, "Frame too large"); cleanupRelay(); return; }
                        length = Number(big);
                        offset = 10;
                    }
                    let mask;
                    if (masked) {
                        if (relayBuf.length < offset + 4) return;
                        mask = relayBuf.subarray(offset, offset + 4);
                        offset += 4;
                    }
                    if (relayBuf.length < offset + length) return;
                    let payload = relayBuf.subarray(offset, offset + length);
                    if (masked) payload = Buffer.from(payload.map((b, i) => b ^ mask[i % 4]));
                    relayBuf = relayBuf.subarray(offset + length);
                    if (opcode === 0x8) { closeStream(socket, 1000, "Closed"); cleanupRelay(); return; }
                    if (opcode === 0x9) { sendFrame(socket, 0xA, payload); continue; }
                    if (opcode === 0xA) continue;
                    if (opcode === 0x2 && payload.length >= 2 && payload.length <= 524288) {
                        const kind = payload[0];
                        const kindByte = payload.subarray(0, 1);
                        const body = payload.subarray(1);
                        const outFrame = Buffer.concat([kindByte, senderIdBuf, body]);
                        // Prioritize voice & screen audio (kind 1 & 3) over video frames (kind 2)
                        // so slow peers drop stale video frames early without ever stuttering audio.
                        const maxQueued = kind === 2 ? 262144 : 786432;
                        for (const other of room) {
                            if (other !== member && !other.closed && !other.socket.destroyed && other.socket.writableLength < maxQueued) {
                                try { sendFrame(other.socket, 0x2, outFrame); } catch { }
                            }
                        }
                    } else if (opcode === 0x1 && payload.length <= 8192) {
                        try {
                            const parsed = JSON.parse(payload.toString("utf8"));
                            const out = Buffer.from(JSON.stringify({ ...parsed, from: userId }));
                            for (const other of room) {
                                if (other !== member && !other.closed && !other.socket.destroyed) {
                                    try { sendFrame(other.socket, 0x1, out); } catch { }
                                }
                            }
                        } catch { }
                    }
                }
            });
            return;
        }

        const accept = createHash("sha1").update(`${key}${websocketGuid}`).digest("base64");
        socket.write(`HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ${accept}\r\n\r\n`);
        socket.setNoDelay(true);
        const connection = { socket, userId, last: "", timer: undefined, pingTimer: undefined, sending: false, closed: false };
        const group = streams.get(userId) || new Set();
        if (group.size >= 4) closeStream([...group][0].socket, 1008, "Connection limit");
        group.add(connection);
        streams.set(userId, group);
        const cleanup = () => {
            if (connection.closed) return;
            connection.closed = true;
            clearInterval(connection.timer);
            clearInterval(connection.pingTimer);
            group.delete(connection);
            if (!group.size && streams.get(userId) === group) streams.delete(userId);
        };
        const push = async () => {
            if (connection.closed || connection.sending || socket.destroyed) return;
            connection.sending = true;
            try {
                const active = await db.prepare("SELECT removed_at FROM social_users WHERE id = ?").bind(userId).first();
                if (!active || active.removed_at) { closeStream(socket, 1008, "Profile removed"); cleanup(); return; }
                const snapshot = JSON.stringify({ friends: await friendSnapshot(db, userId, Math.floor(Date.now() / 1000), env.OWNER_SOCIAL_ID) });
                if (snapshot !== connection.last) {
                    sendFrame(socket, 0x1, Buffer.from(snapshot));
                    connection.last = snapshot;
                }
            } catch {
                closeStream(socket, 1011, "Stream error");
                cleanup();
            } finally {
                connection.sending = false;
            }
        };
        connection.timer = setInterval(() => void push(), 5000);
        connection.pingTimer = setInterval(() => {
            if (!connection.closed && !socket.destroyed) {
                try { sendFrame(socket, 0x9, Buffer.alloc(0)); } catch { cleanup(); }
            }
        }, 25000);
        socket.on("close", cleanup);
        socket.on("error", cleanup);
        socket.on("end", cleanup);
        let buffer = Buffer.alloc(0);
        socket.on("data", chunk => {
            buffer = Buffer.concat([buffer, chunk]);
            while (buffer.length >= 2) {
                const opcode = buffer[0] & 0x0f;
                const masked = (buffer[1] & 0x80) !== 0;
                let length = buffer[1] & 0x7f;
                let offset = 2;
                if (length === 126) {
                    if (buffer.length < 4) return;
                    length = buffer.readUInt16BE(2);
                    offset = 4;
                } else if (length === 127) {
                    if (buffer.length < 10) return;
                    const big = buffer.readBigUInt64BE(2);
                    if (big > 1000000n) { closeStream(socket, 1009, "Frame too large"); cleanup(); return; }
                    length = Number(big);
                    offset = 10;
                }
                let mask;
                if (masked) {
                    if (buffer.length < offset + 4) return;
                    mask = buffer.subarray(offset, offset + 4);
                    offset += 4;
                }
                if (buffer.length < offset + length) return;
                let payload = buffer.subarray(offset, offset + length);
                if (masked) payload = Buffer.from(payload.map((byte, index) => byte ^ mask[index % 4]));
                buffer = buffer.subarray(offset + length);
                if (opcode === 0x8) { closeStream(socket, 1000, "Closed"); cleanup(); return; }
                if (opcode === 0x9) { sendFrame(socket, 0xA, payload); continue; }
                if (opcode === 0xA) continue;
                closeStream(socket, 1008, "Read-only stream");
                cleanup();
                return;
            }
        });
        await push();
    } catch (error) {
        console.error(`[luxmc] websocket ${error?.stack || error}`);
        rejectUpgrade(socket, 400, "Bad request");
    }
});

server.listen(port, host, () => {
    console.log(`[luxmc] Site disponível em http://${host}:${port}`);
    console.log(`[luxmc] Origem canônica: ${canonicalOrigin}`);
    console.log(`[luxmc] Banco: ${dbFile === ":memory:" ? "memória" : dbFile}`);
    console.log(`[luxmc] Stream ao vivo: ${streamUrl || "desativado (polling REST)"}`);
});

function shutdown(signal) {
    console.log(`[luxmc] Encerrando (${signal})...`);
    server.close(() => {
        try { db.close(); } catch { }
        process.exit(0);
    });
    setTimeout(() => process.exit(0), 8000).unref();
}

process.on("SIGINT", () => shutdown("SIGINT"));
process.on("SIGTERM", () => shutdown("SIGTERM"));
process.on("unhandledRejection", error => console.error(`[luxmc] unhandledRejection ${error?.stack || error}`));
process.on("uncaughtException", error => console.error(`[luxmc] uncaughtException ${error?.stack || error}`));
