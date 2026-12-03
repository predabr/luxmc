import { spawn } from 'node:child_process';
import { setTimeout } from 'node:timers/promises';

const CORE_REQUIRED = new Set([
    'tests/launch-session.browser.cjs',
    'tests/launch-progress.browser.cjs',
    'tests/release-3.9.2.browser.cjs',
    'tests/launch-startup.browser.cjs',
    'tests/updater-installer.browser.cjs',
]);

let server;
async function ready() {
    try { return (await fetch('http://127.0.0.1:1420')).ok; }
    catch { return false; }
}

try {
    if (!await ready()) {
        server = spawn(process.execPath, ['node_modules/vite/bin/vite.js', '--mode', 'browser-test', '--host', '127.0.0.1'], { stdio: 'inherit' });
        for (let attempt = 0; attempt < 300 && !await ready(); attempt++) {
            if (server.exitCode !== null) throw new Error('O servidor de teste encerrou antes de iniciar.');
            await setTimeout(200);
        }
        if (!await ready()) throw new Error('O servidor de teste não iniciou em 60 segundos.');
    }
    for (const test of [...CORE_REQUIRED].filter((_, index) => index >= Number(process.env.LUXMC_BROWSER_START_AT || 0))) {
        console.log(`Running ${test}`);
        const child = spawn(process.execPath, [test], { stdio: 'inherit', env: process.env });
        const code = await new Promise((resolve, reject) => {
            child.once('error', reject);
            child.once('exit', resolve);
        });
        if (code !== 0) {
            throw new Error(`${test} falhou (${code}).`);
        }
    }
} catch (error) {
    console.error(error);
    process.exitCode = 1;
} finally {
    server?.kill();
}
