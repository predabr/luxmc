import assert from 'node:assert/strict';
import {
	openAppPage,
	navigateInApp,
	assertZeroRuntimeErrors,
	getIpcCalls,
	clearIpcCalls,
	getBoxes,
	checkElementUnobstructed,
	inspectImagesAtRest
} from '../lib/harness.mjs';
import {
	checkTokioRuntimeConfig,
	checkRustBackendContracts,
	checkFrontendCssPerfContract,
	checkProtectedFilesIntegrity,
	scanE2eCompliance,
	checkI18nParity
} from '../lib/contracts.mjs';

export function buildTier4Tests(contextOptions = {}) {
	const { baseUrl } = contextOptions;

	return [
		{
			id: 'S1-Home-Instances-Launch',
			tier: 4,
			feature: 'F1',
			features: ['F1', 'F2', 'F3', 'F4'],
			name: 'Scenario 1: Home library inspection -> Instances action buttons -> Launch & Stop instance',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/' });
				try {
					const homeText = await app.page.locator('main').innerText();
					assert.equal(/Luxmc Plus|Plus ou Pro|Plus or Pro|Profile and folder GIFs|GIFs no perfil/i.test(homeText), false);
					const homeIcons = await inspectImagesAtRest(app.page, '.home-instance-icon img');
					assert.ok(homeIcons.length >= 2);
					for (const icon of homeIcons) {
						assert.ok(icon.opacity >= 0.9);
						assert.notEqual(icon.imageRendering, 'pixelated');
					}

					await navigateInApp(app.page, '/instances');
					const card = app.page.locator('.instance-library-card').first();
					await card.waitFor({ state: 'visible' });
					const watermarkHits = await card.locator('span').evaluateAll((spans) =>
						spans.filter((s) => /^(VANILLA|FABRIC|FORGE|NEOFORGE|QUILT)$/i.test((s.textContent || '').trim()) && /uppercase/.test(s.className || '')).length
					);
					assert.equal(watermarkHits, 0);

					const playBtn = card.locator('button[aria-label^="Play "], button[aria-label^="Jogar "]').first();
					const playBox = (await getBoxes(playBtn))[0];
					assert.ok(playBox.height >= 36);
					await playBtn.click();
					await app.page.waitForTimeout(250);
					assert.equal((await getIpcCalls(app.page, 'launch_game')).length, 1);

					const stopBtn = card.locator('button[aria-label^="Parar "], button[aria-label^="Stop "]').first();
					await stopBtn.waitFor({ state: 'visible', timeout: 5000 });
					await stopBtn.click();
					await app.page.waitForTimeout(250);
					assert.equal((await getIpcCalls(app.page, 'stop_game')).length, 1);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'S2-Mods-Lateral-Install',
			tier: 4,
			feature: 'F6',
			features: ['F5', 'F6', 'F10'],
			name: 'Scenario 2: Mods catalog browse -> switch to lateral/list view -> search & install modpack',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/mods' });
				try {
					await app.page.locator('button[aria-label="Visualização em linhas"], button[aria-label="List rows"]').first().click();
					await app.page.waitForTimeout(350);
					const searchInput = app.page.locator('input[placeholder*="Buscar"], input[placeholder*="Search"]').first();
					await searchInput.fill('Fabulously');
					await searchInput.press('Enter');
					await app.page.waitForTimeout(350);

					const card = app.page.locator('.catalog-card').first();
					await card.waitFor({ state: 'visible', timeout: 8000 });
					const cardBox = (await getBoxes(card))[0];
					assert.ok(cardBox.height >= 76 && cardBox.height <= 220);

					const installBtn = card.locator('.catalog-install, button[aria-label^="Instalar:"], button[aria-label^="Install:"]').first();
					assert.equal(await installBtn.locator('.lucide-arrow-up-right').count(), 0);
					const hit = await checkElementUnobstructed(installBtn);
					assert.ok(hit.ok);
					await installBtn.click();
					const modal = app.page.locator('[role="dialog"]').first();
					await modal.waitFor({ state: 'visible', timeout: 8000 });
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'S3-New-Java-Instance-5Loaders',
			tier: 4,
			feature: 'F7',
			features: ['F7', 'F10', 'F2', 'F1'],
			name: 'Scenario 3: New Java Instance flow across all 5 loaders + concrete Quilt selection & creation',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances' });
				try {
					await app.page.locator('button').filter({ hasText: /Nova Instância|New Instance/i }).first().click();
					const dialog = app.page.locator('[role="dialog"]').first();
					await dialog.waitFor({ state: 'visible', timeout: 8000 });
					const javaCard = dialog.locator('button').filter({ hasText: /Java Edition/i }).first();
					if ((await javaCard.count()) > 0 && (await javaCard.isVisible())) await javaCard.click();

					const pedestalImg = dialog.locator('.instance-icon-pedestal img, [data-testid="instance-loader-preview"] img').first();
					const logos = new Set();
					for (const ldr of ['Vanilla', 'Fabric', 'NeoForge', 'Forge', 'Quilt']) {
						await dialog.getByRole('button', { name: new RegExp(`^${ldr}`, 'i') }).first().click();
						await app.page.waitForTimeout(180);
						logos.add((await pedestalImg.getAttribute('src')) || '');
					}
					assert.ok(logos.size >= 4);

					const opts = await dialog.locator('select option, [role="option"]').allTextContents();
					assert.ok(opts.some((t) => /0\.28\.1/.test(t)));

					await dialog.locator('#instance-name').fill('Journey Quilt 1.21.4');
					await dialog.getByRole('button', { name: /Criar Instância|Create Instance/i }).last().click();
					await app.page.waitForTimeout(350);

					const calls = await getIpcCalls(app.page, 'profiles_create');
					assert.equal(calls.length, 1);
					assert.equal(calls[0].args?.input?.loader, 'quilt');
					const newCard = app.page.locator('.instance-library-card').filter({ hasText: 'Journey Quilt 1.21.4' }).first();
					await newCard.waitFor({ state: 'visible', timeout: 5000 });
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'S4-New-Bedrock-Instance-MSA',
			tier: 4,
			feature: 'F8',
			features: ['F8', 'F9'],
			name: 'Scenario 4: New Bedrock Instance flow -> MSA notice review -> channel switch -> install -> verify Ctrl+K',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances' });
				try {
					await app.page.locator('button').filter({ hasText: /Nova Instância|New Instance/i }).first().click();
					const dialog = app.page.locator('[role="dialog"]').first();
					await dialog.waitFor({ state: 'visible', timeout: 8000 });
					await dialog.locator('button').filter({ hasText: /Bedrock Edition/i }).first().click();
					await app.page.waitForTimeout(250);

					const dialogText = await dialog.innerText();
					assert.ok(/(?:conta.*microsoft.*obrigat|official microsoft account.*mandatory|microsoft account.*required|conta oficial da microsoft)/i.test(dialogText));

					await dialog.getByRole('button', { name: /Preview/i }).click();
					await app.page.waitForTimeout(150);
					await dialog.locator('input[aria-label*="Buscar versão Bedrock"], input[aria-label*="Search Bedrock"]').first().fill('1.21.80.20');
					await dialog.locator('[role="option"]').first().click();
					await dialog.locator('input[aria-label*="Nome da instância Bedrock"], input[aria-label*="Bedrock instance"]').first().fill('Bedrock Preview Journey');
					await dialog.locator('button').filter({ hasText: /Instalar versão|Install version/i }).first().click();
					await app.page.waitForTimeout(300);

					const calls = await getIpcCalls(app.page, 'bedrock_install');
					assert.equal(calls.length, 1);
					assert.equal(calls[0].args?.versionId, 'uwp-prev-1.21.80.20');

					await app.page.keyboard.press('Escape');
					await app.page.waitForTimeout(150);
					await app.page.keyboard.press('Control+k');
					const palette = app.page.locator('[role="dialog"]').first();
					await palette.waitFor({ state: 'visible', timeout: 5000 });
					assert.ok(/Bedrock Preview Journey|Bedrock Survival/i.test(await palette.innerText()));
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'S5-CtrlK-Power-Workflow',
			tier: 4,
			feature: 'F9',
			features: ['F9', 'F5'],
			name: 'Scenario 5: Ctrl+K Command Palette -> launch instance -> stop running game -> Mod search jump',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/' });
				try {
					await app.page.keyboard.press('Control+k');
					let dialog = app.page.locator('[role="dialog"]').first();
					await dialog.waitFor({ state: 'visible', timeout: 5000 });
					assert.ok((await dialog.locator('img').count()) >= 1);

					const launchBtn = dialog.locator('[role="option"], [data-command-item], button').filter({ hasText: /Vanilla Survival/i }).first();
					await launchBtn.click();
					await app.page.waitForTimeout(250);
					assert.equal((await getIpcCalls(app.page, 'launch_game')).length, 1);

					await app.page.keyboard.press('Control+k');
					dialog = app.page.locator('[role="dialog"]').first();
					await dialog.waitFor({ state: 'visible', timeout: 5000 });
					const stopItem = dialog.locator('[role="option"], [data-command-item], button').filter({ hasText: /Parar|Stop/i }).first();
					await stopItem.click();
					await app.page.waitForTimeout(200);
					assert.equal((await getIpcCalls(app.page, 'stop_game')).length, 1);

					await app.page.keyboard.press('Control+k');
					dialog = app.page.locator('[role="dialog"]').first();
					await dialog.waitFor({ state: 'visible', timeout: 5000 });
					await dialog.locator('input').first().fill('Sodium');
					await app.page.waitForTimeout(150);
					const modJump = dialog.locator('[role="option"], [data-command-item], button').filter({ hasText: /Mods|Modpacks|Sodium/i }).first();
					await modJump.click();
					await app.page.waitForTimeout(350);
					assert.ok(app.page.url().includes('/mods'));
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'S6-Settings-Tuning-Persistence',
			tier: 4,
			feature: 'F10',
			features: ['F10', 'F6', 'F7'],
			name: 'Scenario 6: Settings tuning (JVM validation, catalogViewShape, RAM/backup) -> persistence & reflection in Mods',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/settings' });
				try {
					await app.page.locator('#settings-tab-java').click();
					await app.page.waitForTimeout(200);
					const jvmInput = app.page.locator('input[placeholder*="-XX"], input[aria-label*="JVM"], textarea[aria-label*="JVM"]').first();
					await jvmInput.fill('-XX:+UseG1GC');
					await jvmInput.dispatchEvent('change');
					await app.page.waitForTimeout(300);
					assert.ok((await getIpcCalls(app.page, 'jvm_args_validate')).length >= 1);

					await app.page.locator('#settings-tab-catalog').click();
					await app.page.waitForTimeout(200);
					const selectWithRow = app.page.locator('[role="tabpanel"] select:has(option[value="row"])').first();
					if ((await selectWithRow.count()) > 0) {
						await selectWithRow.selectOption('row');
					} else {
						await app.page.locator('[role="tabpanel"] button').filter({ hasText: /linhas|rows/i }).first().click();
					}
					await app.page.waitForTimeout(650);
					const setCalls = await getIpcCalls(app.page, 'settings_set');
					assert.ok(setCalls.some((c) => c.args?.value?.catalogViewShape === 'row'));

					await app.page.reload({ waitUntil: 'domcontentloaded' });
					await app.page.waitForSelector('.lux-window-frame, main', { timeout: 15000 });
					await navigateInApp(app.page, '/mods');
					await app.page.waitForTimeout(350);
					const boxes = await getBoxes(app.page.locator('.catalog-card'));
					assert.ok(boxes.length >= 2);
					assert.ok(boxes[1].top >= boxes[0].bottom - 1);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'S7-Multilingual-Responsive-Tour',
			tier: 4,
			feature: 'F13',
			features: ['F1', 'F3', 'F4', 'F6', 'F10', 'F13'],
			name: 'Scenario 7: Multilingual (pt-BR/en) & responsive (1440x900 -> 960x800) tour across Home, Instances, Mods, Settings',
			fn: async (browser) => {
				for (const loc of ['pt-BR', 'en']) {
					const app = await openAppPage(browser, { baseUrl, route: '/', locale: loc, viewport: { width: 960, height: 800 } });
					try {
						for (const route of ['/', '/instances', '/mods', '/settings']) {
							if (route !== '/') await navigateInApp(app.page, route);
							const overflow = await app.page.evaluate(() => ({
								scrollWidth: document.documentElement.scrollWidth,
								clientWidth: document.documentElement.clientWidth
							}));
							assert.ok(overflow.scrollWidth <= overflow.clientWidth + 1, `Horizontal overflow on ${route} (${loc})`);
							const text = await app.page.locator('main').innerText();
							assert.equal(/Luxmc Plus|Plus ou Pro|Plus or Pro/i.test(text), false);
						}
						assertZeroRuntimeErrors(app);
					} finally {
						await app.close();
					}
				}
			}
		},
		{
			id: 'S8-Runtime-And-Compliance-Audit',
			tier: 4,
			feature: 'F11',
			features: ['F11', 'F12', 'F13'],
			name: 'Scenario 8: End-to-end runtime performance & compliance audit (Tokio 3/3, rAF, focus dedup, protected files, i18n)',
			fn: async (browser) => {
				assert.equal(checkTokioRuntimeConfig().ok, true);
				const rustContracts = checkRustBackendContracts();
				assert.equal(rustContracts.hasSharedHttpClient, true);
				assert.equal(checkFrontendCssPerfContract().ok, true);
				assert.equal(checkProtectedFilesIntegrity().ok, true);
				assert.equal(scanE2eCompliance().ok, true);
				assert.equal(checkI18nParity().ok, true);

				const app = await openAppPage(browser, { baseUrl, route: '/', skipPerfOptOut: true });
				try {
					await app.page.waitForTimeout(500);
					const c1 = await app.page.evaluate(() => window.__E2E_RAF_COUNT__);
					await app.page.waitForTimeout(1200);
					const c2 = await app.page.evaluate(() => window.__E2E_RAF_COUNT__);
					assert.ok(c2 - c1 <= 15, `Idle rAF loop detected: ${c2 - c1}`);

					await clearIpcCalls(app.page);
					await app.page.evaluate(() => {
						window.dispatchEvent(new Event('focus'));
						window.dispatchEvent(new Event('focus'));
						window.dispatchEvent(new Event('focus'));
					});
					await app.page.waitForTimeout(250);
					assert.ok((await getIpcCalls(app.page, 'versions_list')).length <= 1);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		}
	];
}
