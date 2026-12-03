import assert from 'node:assert/strict';
import {
	openAppPage,
	navigateInApp,
	assertZeroRuntimeErrors,
	getIpcCalls,
	getBoxes,
	checkElementUnobstructed,
	inspectImagesAtRest
} from '../lib/harness.mjs';
import {
	checkTokioRuntimeConfig,
	checkFrontendCssPerfContract,
	checkProtectedFilesIntegrity,
	checkI18nParity
} from '../lib/contracts.mjs';

export function buildTier3Tests(contextOptions = {}) {
	const { baseUrl } = contextOptions;

	return [
		{
			id: 'P1-F10xF6',
			tier: 3,
			feature: 'F10',
			features: ['F10', 'F6'],
			name: 'Pairwise F10 x F6: Setting catalogViewShape="row" in Settings reflects as clean list view on /mods',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/settings' });
				try {
					await app.page.locator('#settings-tab-catalog').click();
					await app.page.waitForTimeout(200);
					const selectWithRow = app.page.locator('[role="tabpanel"] select:has(option[value="row"])').first();
					const rowToggle = app.page.locator('[role="tabpanel"] button').filter({ hasText: /linhas|rows/i }).first();
					assert.ok((await selectWithRow.count()) > 0 || (await rowToggle.count()) > 0, 'Missing catalogViewShape control in Settings');
					if ((await selectWithRow.count()) > 0) {
						await selectWithRow.selectOption('row');
					} else {
						await rowToggle.click();
					}
					await app.page.waitForTimeout(650);
					await navigateInApp(app.page, '/mods');
					await app.page.waitForTimeout(350);
					const boxes = await getBoxes(app.page.locator('.catalog-card'));
					assert.ok(boxes.length >= 2);
					for (let i = 0; i < boxes.length - 1; i += 1) {
						assert.ok(boxes[i + 1].top >= boxes[i].bottom - 1, `Row ${i + 1} overlaps row ${i} after Settings sync`);
					}
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'P2-F10xF7',
			tier: 3,
			feature: 'F10',
			features: ['F10', 'F7'],
			name: 'Pairwise F10 x F7: Global settings defaults + New Java Instance creation flow',
			fn: async (browser) => {
				const app = await openAppPage(browser, {
					baseUrl,
					route: '/settings',
					settings: { maxRamMb: 6144, minRamMb: 2048 }
				});
				try {
					await app.page.locator('#settings-tab-java').click();
					await app.page.waitForTimeout(200);
					const javaText = await app.page.locator('[role="tabpanel"]').innerText();
					assert.ok(/RAM mínima|Minimum RAM|minRam/i.test(javaText));
					await navigateInApp(app.page, '/instances');
					await app.page.locator('button').filter({ hasText: /Nova Instância|New Instance/i }).first().click();
					const dialog = app.page.locator('[role="dialog"]').first();
					await dialog.waitFor({ state: 'visible' });
					const javaCard = dialog.locator('button').filter({ hasText: /Java Edition/i }).first();
					if ((await javaCard.count()) > 0 && (await javaCard.isVisible())) await javaCard.click();
					await dialog.getByRole('button', { name: /^Fabric/i }).first().click();
					await app.page.waitForTimeout(250);
					const opts = await dialog.locator('select option, [role="option"]').allTextContents();
					assert.ok(opts.some((t) => /0\.16\.10/.test(t)));
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'P3-F7xF2xF1',
			tier: 3,
			feature: 'F7',
			features: ['F7', 'F2', 'F1'],
			name: 'Pairwise F7 x F2 x F1: Created Fabric instance appears with >= 36px buttons and zero loader watermark',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances' });
				try {
					await app.page.locator('button').filter({ hasText: /Nova Instância|New Instance/i }).first().click();
					const dialog = app.page.locator('[role="dialog"]').first();
					await dialog.waitFor({ state: 'visible' });
					const javaCard = dialog.locator('button').filter({ hasText: /Java Edition/i }).first();
					if ((await javaCard.count()) > 0 && (await javaCard.isVisible())) await javaCard.click();
					await dialog.locator('#instance-name').fill('Pairwise Fabric');
					await dialog.getByRole('button', { name: /^Fabric/i }).first().click();
					await app.page.waitForTimeout(250);
					await dialog.getByRole('button', { name: /Criar Instância|Create Instance/i }).last().click();
					await app.page.waitForTimeout(350);
					const newCard = app.page.locator('.instance-library-card').filter({ hasText: 'Pairwise Fabric' }).first();
					await newCard.waitFor({ state: 'visible', timeout: 5000 });
					const playBtn = newCard.locator('button[aria-label^="Play "], button[aria-label^="Jogar "]').first();
					const playBox = (await getBoxes(playBtn))[0];
					assert.ok(playBox.height >= 36);
					const badgeHits = await newCard.locator('span').evaluateAll((spans) =>
						spans.filter((s) => /^(VANILLA|FABRIC|FORGE|NEOFORGE|QUILT)$/i.test((s.textContent || '').trim()) && /uppercase/.test(s.className || '')).length
					);
					assert.equal(badgeHits, 0);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'P4-F8xF9',
			tier: 3,
			feature: 'F8',
			features: ['F8', 'F9'],
			name: 'Pairwise F8 x F9: Installing Bedrock version surfaces new Bedrock instance in Ctrl+K palette',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances' });
				try {
					await app.page.locator('button').filter({ hasText: /Nova Instância|New Instance/i }).first().click();
					const dialog = app.page.locator('[role="dialog"]').first();
					await dialog.waitFor({ state: 'visible' });
					await dialog.locator('button').filter({ hasText: /Bedrock Edition/i }).first().click();
					await app.page.waitForTimeout(250);
					const nameInput = dialog.locator('input[aria-label*="Nome da instância Bedrock"], input[aria-label*="Bedrock instance"]').first();
					await nameInput.fill('Bedrock Pairwise World');
					await dialog.locator('button').filter({ hasText: /Instalar versão|Install version/i }).first().click();
					await app.page.waitForTimeout(300);
					await app.page.keyboard.press('Escape');
					await app.page.waitForTimeout(150);
					await app.page.keyboard.press('Control+k');
					const palette = app.page.locator('[role="dialog"]').first();
					await palette.waitFor({ state: 'visible', timeout: 5000 });
					assert.ok(/Bedrock Pairwise World|Bedrock Survival/i.test(await palette.innerText()));
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'P5-F9xF5',
			tier: 3,
			feature: 'F9',
			features: ['F9', 'F5'],
			name: 'Pairwise F9 x F5: Ctrl+K Mod search jump navigates to /mods with upgraded non-ArrowUpRight CTA',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/' });
				try {
					await app.page.keyboard.press('Control+k');
					const dialog = app.page.locator('[role="dialog"]').first();
					await dialog.waitFor({ state: 'visible', timeout: 5000 });
					await dialog.locator('input').first().fill('Sodium');
					await app.page.waitForTimeout(200);
					const jump = dialog.locator('[role="option"], [data-command-item], button').filter({ hasText: /Mods|Modpacks|Sodium/i }).first();
					await jump.click();
					await app.page.waitForTimeout(400);
					assert.ok(app.page.url().includes('/mods'));
					const installBtn = app.page.locator('.catalog-install, button[aria-label^="Instalar:"], button[aria-label^="Install:"]').first();
					await installBtn.waitFor({ state: 'visible', timeout: 8000 });
					assert.equal(await installBtn.locator('.lucide-arrow-up-right').count(), 0);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'P6-F9xF1',
			tier: 3,
			feature: 'F9',
			features: ['F9', 'F1'],
			name: 'Pairwise F9 x F1: Launch from Instances PLAY button -> Stop from Ctrl+K restores PLAY state',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances' });
				try {
					const card = app.page.locator('.instance-library-card').first();
					await card.locator('button[aria-label^="Play "], button[aria-label^="Jogar "]').first().click();
					await app.page.waitForTimeout(250);
					await app.page.keyboard.press('Control+k');
					const dialog = app.page.locator('[role="dialog"]').first();
					await dialog.waitFor({ state: 'visible', timeout: 5000 });
					const stopBtn = dialog.locator('button, [role="option"], [data-command-item]').filter({ hasText: /Parar|Stop/i }).first();
					await stopBtn.click();
					await app.page.waitForTimeout(250);
					const playBtn = card.locator('button[aria-label^="Play "], button[aria-label^="Jogar "]').first();
					await playBtn.waitFor({ state: 'visible', timeout: 5000 });
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'P7-F1xF4',
			tier: 3,
			feature: 'F1',
			features: ['F1', 'F4'],
			name: 'Pairwise F1 x F4: Instances grid and list views maintain >= 36px buttons and crisp >= 0.9 opacity icons',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances' });
				try {
					for (const modeLabel of ['Visualização em grade', 'Visualização em lista']) {
						const btn = app.page.locator(`button[aria-label="${modeLabel}"]`).first();
						if ((await btn.count()) > 0) await btn.click();
						await app.page.waitForTimeout(200);
						const imgs = await inspectImagesAtRest(app.page, '.instance-library-card img');
						for (const img of imgs) {
							assert.ok(img.opacity >= 0.9);
							assert.notEqual(img.imageRendering, 'pixelated');
						}
						const playBox = (await getBoxes(app.page.locator('.instance-library-card button[aria-label^="Jogar "], .instance-library-card button[aria-label^="Play "]').first()))[0];
						assert.ok(playBox.height >= 36);
					}
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'P8-F3xF4',
			tier: 3,
			feature: 'F4',
			features: ['F3', 'F4'],
			name: 'Pairwise F3 x F4: Home renders crisp icons at rest AND zero promo notices across pt-BR and en',
			fn: async (browser) => {
				for (const loc of ['pt-BR', 'en']) {
					const app = await openAppPage(browser, { baseUrl, route: '/', locale: loc });
					try {
						const text = await app.page.locator('main').innerText();
						assert.equal(/Luxmc Plus|Plus ou Pro|Plus or Pro|Profile and folder GIFs|GIFs no perfil/i.test(text), false);
						const imgs = await inspectImagesAtRest(app.page, '.home-instance-icon img');
						for (const img of imgs) {
							assert.ok(img.opacity >= 0.9);
							assert.notEqual(img.imageRendering, 'pixelated');
						}
						assertZeroRuntimeErrors(app);
					} finally {
						await app.close();
					}
				}
			}
		},
		{
			id: 'P9-F5xF6',
			tier: 3,
			feature: 'F6',
			features: ['F5', 'F6'],
			name: 'Pairwise F5 x F6: Mods list/row view across Modpack and Mod keeps unclipped upgraded Install CTA',
			fn: async (browser) => {
				for (const pathSuffix of ['/mods', '/mods?type=mod']) {
					const app = await openAppPage(browser, { baseUrl, route: pathSuffix });
					try {
						await app.page.locator('button[aria-label="Visualização em linhas"], button[aria-label="List rows"]').first().click();
						await app.page.waitForTimeout(300);
						const card = app.page.locator('.catalog-card').first();
						const cardBox = (await getBoxes(card))[0];
						const btn = card.locator('.catalog-install, button[aria-label^="Instalar:"], button[aria-label^="Install:"]').first();
						const btnBox = (await getBoxes(btn))[0];
						assert.ok(btnBox.bottom <= cardBox.bottom + 2);
						assert.equal(await btn.locator('.lucide-arrow-up-right').count(), 0);
						assert.ok((await checkElementUnobstructed(btn)).ok);
						assertZeroRuntimeErrors(app);
					} finally {
						await app.close();
					}
				}
			}
		},
		{
			id: 'P10-F10xF12',
			tier: 3,
			feature: 'F12',
			features: ['F10', 'F12'],
			name: 'Pairwise F10 x F12: Performance settings persistence keeps idle rAF activity bounded',
			fn: async (browser) => {
				const app = await openAppPage(browser, {
					baseUrl,
					route: '/settings',
					settings: { performanceMode: true, animations: false }
				});
				try {
					await app.page.waitForTimeout(400);
					const c1 = await app.page.evaluate(() => window.__E2E_RAF_COUNT__);
					await app.page.waitForTimeout(1000);
					const c2 = await app.page.evaluate(() => window.__E2E_RAF_COUNT__);
					assert.ok(c2 - c1 <= 12, `Settings idle rAF loop: ${c2 - c1}`);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'P11-F7xF11',
			tier: 3,
			feature: 'F7',
			features: ['F7', 'F11'],
			name: 'Pairwise F7 x F11: Rapid Java loader switching exercises loaders_versions contract cleanly',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances' });
				try {
					await app.page.locator('button').filter({ hasText: /Nova Instância|New Instance/i }).first().click();
					const dialog = app.page.locator('[role="dialog"]').first();
					await dialog.waitFor({ state: 'visible' });
					const javaCard = dialog.locator('button').filter({ hasText: /Java Edition/i }).first();
					if ((await javaCard.count()) > 0 && (await javaCard.isVisible())) await javaCard.click();
					for (const ldr of ['Fabric', 'Quilt', 'NeoForge', 'Forge']) {
						await dialog.getByRole('button', { name: new RegExp(`^${ldr}`, 'i') }).first().click();
						await app.page.waitForTimeout(150);
					}
					const calls = await getIpcCalls(app.page, 'loaders_versions');
					const invokedLoaders = new Set(calls.map((c) => c.args?.loader));
					for (const expected of ['fabric', 'quilt', 'neoforge', 'forge']) {
						assert.ok(invokedLoaders.has(expected), `Missing loaders_versions call for ${expected}`);
					}
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'P12-F2xF3xF4',
			tier: 3,
			feature: 'F2',
			features: ['F2', 'F3', 'F4'],
			name: 'Pairwise F2 x F3 x F4: Home -> Instances -> InstanceHero maintains zero watermarks, zero promos, crisp images',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/' });
				try {
					for (const route of ['/', '/instances', '/instances/inst-fabric']) {
						if (route !== '/') await navigateInApp(app.page, route);
						const text = await app.page.locator('main').innerText();
						assert.equal(/Luxmc Plus|Plus ou Pro|Plus or Pro/i.test(text), false);
						const imgs = await inspectImagesAtRest(app.page, 'main img');
						for (const img of imgs.filter((i) => i.width >= 32 && i.height >= 32)) {
							assert.ok(img.opacity >= 0.9, `Dimmed image ${img.src} on ${route}: ${img.opacity}`);
						}
					}
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'P13-F10xF13',
			tier: 3,
			feature: 'F13',
			features: ['F10', 'F13'],
			name: 'Pairwise F10 x F13: Settings UI renders cleanly across en/pt-BR/es with 100% i18n key parity',
			fn: async (browser) => {
				const parity = checkI18nParity();
				assert.equal(parity.ok, true);
				for (const loc of ['pt-BR', 'en', 'es']) {
					const app = await openAppPage(browser, { baseUrl, route: '/settings', locale: loc });
					try {
						assert.ok((await app.page.locator('[role="tab"]').count()) >= 12);
						assertZeroRuntimeErrors(app);
					} finally {
						await app.close();
					}
				}
			}
		},
		{
			id: 'P14-F8xF3',
			tier: 3,
			feature: 'F8',
			features: ['F8', 'F3'],
			name: 'Pairwise F8 x F3: Bedrock New Instance shows mandatory MSA notice without Plus/Pro upsell text',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances' });
				try {
					await app.page.locator('button').filter({ hasText: /Nova Instância|New Instance/i }).first().click();
					const dialog = app.page.locator('[role="dialog"]').first();
					await dialog.waitFor({ state: 'visible' });
					await dialog.locator('button').filter({ hasText: /Bedrock Edition/i }).first().click();
					await app.page.waitForTimeout(250);
					const text = await dialog.innerText();
					assert.ok(/(?:conta.*microsoft.*obrigat|official microsoft account.*mandatory|microsoft account.*required|conta oficial da microsoft)/i.test(text));
					assert.equal(/Luxmc Plus|Plus ou Pro|Plus or Pro/i.test(text), false);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'P15-F11xF12xF13',
			tier: 3,
			feature: 'F11',
			features: ['F11', 'F12', 'F13'],
			name: 'Pairwise F11 x F12 x F13: Combined Tokio 3/3, CSS perf contract, and protected files integrity',
			fn: async () => {
				assert.equal(checkTokioRuntimeConfig().ok, true, 'Tokio config mismatch');
				assert.equal(checkFrontendCssPerfContract().ok, true, 'CSS perf contract mismatch');
				assert.equal(checkProtectedFilesIntegrity().ok, true, 'Protected files modified');
			}
		}
	];
}
