import test from "node:test";
import assert from "node:assert/strict";
import { createHash, randomBytes } from "node:crypto";
import { spawn } from "node:child_process";
import { mkdtemp, rm } from "node:fs/promises";
import { connect } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const server = fileURLToPath(new URL("../site-host/server.mjs", import.meta.url));
const canonical = "https://luxmc-official-3.sldz.shop";

function launch(port, database, extra = {}) {
    const child = spawn(process.execPath, [server], {
        cwd: root,
        env: {
            ...process.env,
            PORT: String(port),
            HOST: "127.0.0.1",
            SITE_ROOT: join(root, "website"),
            DB_PATH: database,
            AUTH_PEPPER: "a".repeat(64),
            DISABLE_LIVE_STREAM: "1",
            PUBLIC_ORIGIN: canonical,
            ...extra
        },
        stdio: ["ignore", "pipe", "pipe"],
        windowsHide: true
    });
    child.output = "";
    child.stdout.on("data", chunk => { child.output += chunk; });
    child.stderr.on("data", chunk => { child.output += chunk; });
    return child;
}

function stop(child) {
    if (!child || child.exitCode !== null) return Promise.resolve();
    return new Promise(resolve => {
        const timer = setTimeout(() => { try { child.kill("SIGKILL"); } catch { } resolve(); }, 5000);
        timer.unref?.();
        child.once("exit", () => { clearTimeout(timer); resolve(); });
        try { child.kill("SIGTERM"); } catch { clearTimeout(timer); resolve(); }
    });
}

async function ready(url, child, timeout = 25000) {
    const started = Date.now();
    while (Date.now() - started < timeout) {
        if (child.exitCode !== null) throw new Error(`Servidor encerrou: ${child.output}`);
        try {
            const response = await fetch(url);
            if (response.ok) return response;
        } catch { }
        await new Promise(resolve => setTimeout(resolve, 100));
    }
    throw new Error(`Servidor não respondeu: ${child.output}`);
}

async function boot(database, extra) {
    let child;
    let origin = "";
    for (let attempt = 0; attempt < 6 && !child; attempt++) {
        const port = 21000 + Math.floor(Math.random() * 20000);
        const candidate = launch(port, database, extra);
        try {
            await ready(`http://127.0.0.1:${port}/__luxmc/health`, candidate);
            child = candidate;
            origin = `http://127.0.0.1:${port}`;
        } catch {
            await stop(candidate);
        }
    }
    if (!child) throw new Error("Não foi possível iniciar o servidor do site em uma porta livre.");
    return { child, origin };
}

test("site host serves the website, API and migrations from a persistent SQLite database", async () => {
    const directory = await mkdtemp(join(tmpdir(), "luxmc-site-host-"));
    const database = join(directory, "site.sqlite");
    let child;
    try {
        const booted = await boot(database);
        child = booted.child;
        const origin = booted.origin;

        const health = await (await fetch(`${origin}/__luxmc/health`)).json();
        assert.equal(health.ok, true);
        assert.equal(health.origin, canonical);
        assert.equal(health.database, "sqlite");
        assert.ok(health.migrations.applied.length >= 20);

        const home = await fetch(`${origin}/`);
        assert.equal(home.status, 200);
        assert.match(home.headers.get("content-type"), /text\/html/);
        assert.match(home.headers.get("content-security-policy"), /default-src 'self'/);
        assert.match(await home.text(), /Luxmc/i);

        const plans = await fetch(`${origin}/planos`);
        assert.equal(plans.status, 200);
        assert.match(await plans.text(), /Plus/);

        const css = await fetch(`${origin}/design.css`);
        assert.equal(css.status, 200);
        const etag = css.headers.get("etag");
        assert.ok(etag);
        const cached = await fetch(`${origin}/design.css`, { headers: { "If-None-Match": etag } });
        assert.equal(cached.status, 304);

        const session = await fetch(`${origin}/api/session`);
        assert.equal(session.status, 200);
        assert.deepEqual(await session.json(), { user: null });

        const tunnels = await fetch(`${origin}/api/tunnels/list`);
        assert.equal(tunnels.status, 200);
        assert.deepEqual((await tunnels.json()).servers, []);

        const social = await fetch(`${origin}/api/social/register`, { method: "POST", headers: { "Content-Type": "application/json" }, body: "{}" });
        assert.equal(social.status, 401);
        assert.equal((await social.json()).error, "Authentication required");

        const unknown = await fetch(`${origin}/api/social/unknown`, { method: "POST", headers: { "Content-Type": "application/json" }, body: "{}" });
        assert.equal(unknown.status, 404);

        const account = await fetch(`${origin}/api/account/login`, { method: "POST", headers: { "Content-Type": "application/json", Origin: canonical }, body: "{}" });
        assert.equal(account.status, 400);

        const redirect = await fetch(`${origin}/download`, { redirect: "manual" });
        assert.equal(redirect.status, 302);
        assert.equal(redirect.headers.get("location"), "https://github.com/predabr/luxmc/releases/latest");

        const missing = await fetch(`${origin}/api/missing`);
        assert.equal(missing.status, 404);
        assert.match(missing.headers.get("content-type"), /application\/json/);

        const notFound = await fetch(`${origin}/pagina-inexistente`);
        assert.equal(notFound.status, 404);
        assert.match(await notFound.text(), /Luxmc/i);

        const sqlite = new DatabaseSync(database);
        try {
            const tables = new Set(sqlite.prepare("SELECT name FROM sqlite_master WHERE type = 'table'").all().map(row => row.name));
            for (const table of ["lux_accounts", "social_users", "lux_sessions", "lux_dedicated_servers", "luxmc_schema_migrations"]) assert.ok(tables.has(table), table);
            const migrations = sqlite.prepare("SELECT COUNT(*) AS total FROM luxmc_schema_migrations").get();
            assert.ok(migrations.total >= 20);
        } finally {
            sqlite.close();
        }
    } finally {
        await stop(child);
        await rm(directory, { recursive: true, force: true, retryDelay: 100, maxRetries: 10 });
    }
});

function websocketSnapshot(port, ticket) {
    return new Promise((resolve, reject) => {
        const socket = connect({ host: "127.0.0.1", port }, () => {
            socket.write(`GET /connect?ticket=${encodeURIComponent(ticket)} HTTP/1.1\r\nHost: 127.0.0.1:${port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: ${randomBytes(16).toString("base64")}\r\nSec-WebSocket-Version: 13\r\n\r\n`);
        });
        let buffer = Buffer.alloc(0);
        let upgraded = false;
        const timer = setTimeout(() => { socket.destroy(); reject(new Error("WebSocket sem resposta.")); }, 10000);
        socket.on("data", chunk => {
            buffer = Buffer.concat([buffer, chunk]);
            if (!upgraded) {
                const end = buffer.indexOf("\r\n\r\n");
                if (end < 0) return;
                const head = buffer.subarray(0, end).toString();
                if (!head.startsWith("HTTP/1.1 101")) {
                    clearTimeout(timer);
                    socket.destroy();
                    reject(new Error(head));
                    return;
                }
                upgraded = true;
                buffer = buffer.subarray(end + 4);
            }
            while (buffer.length >= 2) {
                const opcode = buffer[0] & 0x0f;
                let length = buffer[1] & 0x7f;
                let offset = 2;
                if (length === 126) {
                    if (buffer.length < 4) return;
                    length = buffer.readUInt16BE(2);
                    offset = 4;
                } else if (length === 127) {
                    if (buffer.length < 10) return;
                    length = Number(buffer.readBigUInt64BE(2));
                    offset = 10;
                }
                if (buffer.length < offset + length) return;
                const payload = buffer.subarray(offset, offset + length).toString();
                buffer = buffer.subarray(offset + length);
                if (opcode === 0x1) {
                    clearTimeout(timer);
                    socket.destroy();
                    resolve(JSON.parse(payload));
                    return;
                }
            }
        });
        socket.on("error", error => { clearTimeout(timer); reject(error); });
        socket.on("close", () => clearTimeout(timer));
    });
}

test("site host issues a stream ticket and pushes friend presence over websocket", async () => {
    const directory = await mkdtemp(join(tmpdir(), "luxmc-site-stream-"));
    const database = join(directory, "stream.sqlite");
    let child;
    try {
        const booted = await boot(database, { DISABLE_LIVE_STREAM: "0" });
        child = booted.child;
        const origin = booted.origin;

        const token = "a".repeat(64);
        const tokenHash = createHash("sha256").update(token).digest("hex");
        const accountId = "11111111-1111-4111-8111-111111111111";
        const socialId = "22222222-2222-4222-8222-222222222222";
        const now = Math.floor(Date.now() / 1000);
        const sqlite = new DatabaseSync(database);
        try {
            sqlite.prepare("INSERT INTO social_users(id, token_hash, username, last_seen) VALUES (?, ?, ?, ?)").run(socialId, tokenHash, "Host_Lux", now);
            sqlite.prepare("INSERT INTO lux_accounts(id, username, password_hash, password_salt, recovery_hash, social_id, created_at) VALUES (?, ?, ?, ?, ?, ?, ?)").run(accountId, "Host_Lux", "x", "x", "x", socialId, now);
            sqlite.prepare("INSERT INTO lux_sessions(token_hash, account_id, created_at, expires_at, client) VALUES (?, ?, ?, ?, 'launcher')").run(tokenHash, accountId, now, now + 3600);
        } finally {
            sqlite.close();
        }

        const ticketResponse = await fetch(`${origin}/api/social/stream_ticket`, {
            method: "POST",
            headers: { "Content-Type": "application/json", Authorization: `Bearer ${token}` },
            body: "{}"
        });
        assert.equal(ticketResponse.status, 200);
        const ticketUrl = new URL((await ticketResponse.json()).url);
        assert.equal(ticketUrl.protocol, "wss:");
        assert.equal(ticketUrl.hostname, "luxmc-official-3.sldz.shop");
        assert.equal(ticketUrl.pathname, "/connect");
        const ticket = ticketUrl.searchParams.get("ticket");
        assert.equal(ticket?.length, 72);

        const port = Number(new URL(origin).port);
        const snapshot = await websocketSnapshot(port, ticket);
        assert.ok(Array.isArray(snapshot.friends));

        await assert.rejects(
            websocketSnapshot(port, "b".repeat(72)),
            error => error.message.startsWith("HTTP/1.1 401")
        );
    } finally {
        await stop(child);
        await rm(directory, { recursive: true, force: true, retryDelay: 100, maxRetries: 10 });
    }
});
