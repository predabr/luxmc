const { chromium } = require('playwright-core');
const assert = require('node:assert/strict');

(async () => {
    const browser = await chromium.launch({ headless: true, executablePath: process.env.LUXMC_CHROMIUM_EXECUTABLE });
    try {
        for (const [tag, display, title] of [
            ['v3.7.0', 'v4.1.10', 'Luxmc 4.1.10'],
            ['v4.0.1', 'v4.1.10', 'Luxmc 4.1.10'],
            ['v4.1.11-revision.2', 'v4.1.10', 'Luxmc 4.1.10 — revisão 2'],
            ['v4.1.10-build.123456.1', 'v4.1.10', 'Luxmc 4.1.10 — build 123456.1'],
            ['v4.0.0-build.123455.1', 'v4.1.10', 'Luxmc 4.1.10'],
            ['v4.1.10', 'v4.1.10', 'Luxmc 4.1.10'],
            ['v4.2.0', 'v4.2.0', 'Luxmc 4.2.0']
        ]) {
            const page = await browser.newPage({locale:'pt-BR'});
            await page.route('**/api/latest-release*', route => route.fulfill({ json: { tag_name: tag, assets: [] } }));
            await page.goto(process.env.LUXMC_SITE_URL || 'http://127.0.0.1:8790/');
            await page.waitForFunction(expected => window.LuxLatestVersion === expected && [...document.querySelectorAll('.live-version-tag')].every(node => node.title !== ''), display);
            const versions = await page.locator('.live-version-tag').evaluateAll(nodes => nodes.map(node => ({ text: node.textContent, title: node.title })));
            assert.ok(versions.length > 0);
            assert.ok(versions.every(node => node.text === display && node.title === title));
            await page.close();
        }
        console.log('Site release identity passed: older tags keep the shipped version, suffixes annotate it and future releases upgrade it.');
    } finally {
        await browser.close();
    }
})().catch(error => { console.error(error); process.exitCode = 1; });
