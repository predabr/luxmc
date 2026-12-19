import test from 'node:test';
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdir, readFile, rm } from 'node:fs/promises';
import { DatabaseSync } from 'node:sqlite';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const ownerId = 'eb8ae030-9372-4403-a612-64fb73104826';
const cleanup = async path => {
  for (let attempt = 0; attempt < 10; attempt++) {
    try { await rm(path, { recursive: true, force: true }); return; }
    catch { await new Promise(done => setTimeout(done, 250)); }
  }
};

test('owner panel hardening assets are wired into the site', async () => {
  const guard = await readFile(join(root, 'website', 'security-guard.js'), 'utf8');
  assert.match(guard, /f12/);
  assert.match(guard, /ctrlKey/);
  assert.match(guard, /owner/);
  assert.match(guard, /desenvolvedor/);
  assert.match(guard, /outerWidth/);

  for (const page of ['index.html', 'conta.html', 'planos.html', 'painel-luxmc.html', '404.html']) {
    const html = await readFile(join(root, 'website', page), 'utf8');
    assert.match(html, /\/security-guard\.js/, page);
  }

  const headers = await readFile(join(root, 'website', '_headers'), 'utf8');
  for (const header of ['Cache-Control: no-store', 'X-Robots-Tag: noindex, nofollow', 'X-Frame-Options: DENY', 'Cross-Origin-Opener-Policy: same-origin', 'Content-Security-Policy']) {
    assert.match(headers, new RegExp(header.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')));
  }

  const host = await readFile(join(root, 'site-host', 'server.mjs'), 'utf8');
  assert.match(host, /ownerSessionAllowed/);
  assert.match(host, /\/painel-luxmc/);
});

test('owner panel is hidden server-side without an owner session', async t => {
  const dataDirectory = join(root, '..', 'opencode-panel-hardening-test');
  await cleanup(dataDirectory);
  await mkdir(dataDirectory, { recursive: true });
  const port = 22000 + (process.pid % 9000);
  const token = 'c'.repeat(64);
  const child = spawn(process.execPath, [join(root, 'site-host', 'server.mjs')], {
    env: {
      ...process.env,
      PORT: String(port),
      HOST: '127.0.0.1',
      SITE_ROOT: join(root, 'website'),
      DATA_DIR: dataDirectory,
      PUBLIC_ORIGIN: `http://127.0.0.1:${port}`,
      AUTH_PEPPER: 'd'.repeat(64),
      OWNER_SOCIAL_ID: ownerId,
      DISABLE_LIVE_STREAM: '1'
    },
    stdio: ['ignore', 'pipe', 'pipe']
  });
  let logs = '';
  child.stdout.on('data', chunk => { logs += chunk; });
  child.stderr.on('data', chunk => { logs += chunk; });
  t.after(async () => {
    child.kill('SIGKILL');
    await new Promise(done => setTimeout(done, 500));
    await cleanup(dataDirectory);
  });

  const base = `http://127.0.0.1:${port}`;
  let ready = false;
  for (let attempt = 0; attempt < 50; attempt++) {
    try {
      const response = await fetch(`${base}/__luxmc/health`);
      if (response.ok) { ready = true; break; }
    } catch { }
    await new Promise(done => setTimeout(done, 150));
  }
  assert.ok(ready, `site host failed to start: ${logs}`);

  const anonymous = await fetch(`${base}/painel-luxmc`);
  assert.equal(anonymous.status, 404);
  assert.equal(anonymous.headers.get('cache-control'), 'no-store');
  assert.equal(anonymous.headers.get('x-robots-tag'), 'noindex, nofollow');
  assert.equal((await fetch(`${base}/`)).status, 200);

  const now = Math.floor(Date.now() / 1000);
  const database = new DatabaseSync(join(dataDirectory, 'data', 'luxmc.sqlite'));
  database.prepare('INSERT INTO social_users(id, token_hash, username) VALUES (?, ?, ?)').run(ownerId, 'e'.repeat(64), 'Owner');
  database.prepare('INSERT INTO lux_commerce_sessions(token_hash, social_id, expires_at, verified_at, created_at, last_activity_at) VALUES (?, ?, ?, ?, ?, ?)').run(createHash('sha256').update(token).digest('hex'), ownerId, now + 900, now, now, now);
  database.close();

  const authorized = await fetch(`${base}/painel-luxmc`, { headers: { Cookie: `__Host-luxmc-commerce=${token}` } });
  assert.equal(authorized.status, 200);
  assert.match(await authorized.text(), /\/security-guard\.js/);
});
