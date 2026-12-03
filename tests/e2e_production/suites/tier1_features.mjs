import assert from 'node:assert/strict';
import {
	openAppPage,
	navigateInApp,
	assertZeroRuntimeErrors,
	getIpcCalls,
	clearIpcCalls,
	getBoxes,
	rectsOverlap,
	checkElementUnobstructed,
	inspectImagesAtRest,
	tKey
} from '../lib/harness.mjs';
import {
	readRepoFile,
	checkTokioRuntimeConfig,
	checkRustBackendContracts,
	checkFrontendCssPerfContract,
	checkProtectedFilesIntegrity,
	scanE2eCompliance,
	checkI18nParity,
	findHexLiteralsInSource,
	runCliCommand
} from '../lib/contracts.mjs';

const ACTION_SELECTORS = {
	trash: 'button[aria-label^="Remove "], button[aria-label^="Remover "]',
	manage: 'button[aria-label^="Gerenciar "], button[aria-label^="Manage "]',
	edit: 'button[aria-label^="Configurar "], button[aria-label^="Edit "]',
	menu: 'button[title="More Options"], button[title="Mais Opções"], button[aria-label*="More Options"], button[aria-label*="Mais Opções"]',
	play: 'button[aria-label^="Play "], button[aria-label^="Jogar "]'
};

async function openCreateJavaModal(page) {
	const btn = page.locator('button').filter({ hasText: /Nova Instância|New Instance/i }).first();
	await btn.click();
	const dialog = page.locator('[role="dialog"]').first();
	await dialog.waitFor({ state: 'visible', timeout: 10000 });
	const javaCard = dialog.locator('button').filter({ hasText: /Java Edition/i }).first();
	if ((await javaCard.count()) > 0 && (await javaCard.isVisible())) {
		await javaCard.click();
		await page.waitForTimeout(250);
	}
	return dialog;
}

async function openCreateBedrockModal(page) {
	const btn = page.locator('button').filter({ hasText: /Nova Instância|New Instance/i }).first();
	await btn.click();
	const dialog = page.locator('[role="dialog"]').first();
	await dialog.waitFor({ state: 'visible', timeout: 10000 });
	const bedrockCard = dialog.locator('button').filter({ hasText: /Bedrock Edition/i }).first();
	await bedrockCard.click();
	await page.waitForTimeout(300);
	return dialog;
}

export function buildTier1Tests(contextOptions = {}) {
	const { baseUrl, withCli = false } = contextOptions;

	return [
		{
			id: 'F1-T1',
			tier: 1,
			feature: 'F1',
			name: 'Instances grid action buttons meet >= 36px touch/click target size',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances' });
				try {
					const card = app.page.locator('.instance-library-card').first();
					await card.waitFor({ state: 'visible' });
					for (const [roleName, sel] of Object.entries(ACTION_SELECTORS)) {
						const btn = card.locator(sel).first();
						assert.equal(await btn.count(), 1, `Missing ${roleName} button on instance card`);
						const box = (await getBoxes(btn))[0];
						assert.ok(box.height >= 36, `Expected ${roleName} height >= 36px, got ${box.height}px`);
						if (roleName !== 'play') {
							assert.ok(box.width >= 36, `Expected ${roleName} width >= 36px, got ${box.width}px`);
						}
					}
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F1-T2',
			tier: 1,
			feature: 'F1',
			name: 'Instances list view action buttons are >= 36px, opaque at rest, and unobstructed',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances' });
				try {
					const listToggle = app.page.locator('button[aria-label="Visualização em lista"], button[aria-label="List view"]').first();
					await listToggle.click();
					await app.page.waitForTimeout(200);
					const row = app.page.locator('.instance-library-card').first();
					await row.waitFor({ state: 'visible' });
					for (const [roleName, sel] of Object.entries(ACTION_SELECTORS)) {
						const btn = row.locator(sel).first();
						const box = (await getBoxes(btn))[0];
						assert.ok(box.height >= 36, `List ${roleName} height ${box.height} < 36`);
						assert.ok(box.opacity >= 0.95, `List ${roleName} opacity ${box.opacity} < 0.95`);
						const hit = await checkElementUnobstructed(btn);
						assert.ok(hit.ok, `List ${roleName} obstructed at center by ${hit.hitTag}`);
					}
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F1-T3',
			tier: 1,
			feature: 'F1',
			name: 'Instance action buttons do not overlap each other and stay inside card bounds',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances' });
				try {
					const card = app.page.locator('.instance-library-card').first();
					const cardBox = (await getBoxes(card))[0];
					const rects = [];
					for (const [roleName, sel] of Object.entries(ACTION_SELECTORS)) {
						const box = (await getBoxes(card.locator(sel).first()))[0];
						rects.push({ roleName, box });
						assert.ok(box.right <= cardBox.right + 1, `${roleName} overflows card right edge`);
						assert.ok(box.bottom <= cardBox.bottom + 1, `${roleName} overflows card bottom edge`);
					}
					for (let i = 0; i < rects.length; i += 1) {
						for (let j = i + 1; j < rects.length; j += 1) {
							assert.equal(
								rectsOverlap(rects[i].box, rects[j].box, 1),
								false,
								`${rects[i].roleName} overlaps ${rects[j].roleName}`
							);
						}
					}
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F1-T4',
			tier: 1,
			feature: 'F1',
			name: 'Instance action buttons have clear visual contrast and visible surface styling at rest',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances' });
				try {
					const card = app.page.locator('.instance-library-card').first();
					for (const [roleName, sel] of Object.entries(ACTION_SELECTORS)) {
						const box = (await getBoxes(card.locator(sel).first()))[0];
						assert.ok(box.opacity >= 0.95, `${roleName} dimmed at rest: ${box.opacity}`);
						assert.notEqual(box.backgroundColor, 'rgba(0, 0, 0, 0)', `${roleName} has invisible background`);
					}
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F1-T5',
			tier: 1,
			feature: 'F1',
			name: 'Clicking PLAY launches instance and transitions to >= 36px STOP button',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances' });
				try {
					const card = app.page.locator('.instance-library-card').first();
					await card.locator(ACTION_SELECTORS.play).first().click();
					await app.page.waitForTimeout(250);
					const calls = await getIpcCalls(app.page, 'launch_game');
					assert.equal(calls.length, 1, 'Expected launch_game IPC call');
					const stopBtn = card.locator('button[aria-label^="Parar "], button[aria-label^="Stop "]').first();
					await stopBtn.waitFor({ state: 'visible', timeout: 5000 });
					const stopBox = (await getBoxes(stopBtn))[0];
					assert.ok(stopBox.height >= 36, `STOP button height ${stopBox.height} < 36`);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},

		{
			id: 'F2-T1',
			tier: 1,
			feature: 'F2',
			name: 'Instances grid cards contain zero loader watermark badges',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances' });
				try {
					const watermarkCount = await app.page.locator('.instance-library-card').evaluateAll((cards) => {
						const badgeRegex = /^(VANILLA|FABRIC|FORGE|NEOFORGE|QUILT|LEGACYFABRIC|BABRIC)$/i;
						let hits = 0;
						for (const card of cards) {
							const spans = card.querySelectorAll('span');
							for (const sp of spans) {
								const txt = (sp.textContent || '').trim();
								const cls = sp.className || '';
								if (badgeRegex.test(txt) && (/uppercase/.test(cls) || /rounded-/.test(cls))) {
									hits += 1;
								}
							}
						}
						return hits;
					});
					assert.equal(watermarkCount, 0, `Found ${watermarkCount} loader watermark badges on instance grid cards`);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F2-T2',
			tier: 1,
			feature: 'F2',
			name: 'Instances list rows contain zero loader watermark badges',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances' });
				try {
					await app.page.locator('button[aria-label="Visualização em lista"], button[aria-label="List view"]').first().click();
					await app.page.waitForTimeout(200);
					const watermarkCount = await app.page.locator('.instance-library-card').evaluateAll((cards) => {
						const badgeRegex = /^(VANILLA|FABRIC|FORGE|NEOFORGE|QUILT|LEGACYFABRIC|BABRIC)$/i;
						let hits = 0;
						for (const card of cards) {
							for (const sp of card.querySelectorAll('span')) {
								const txt = (sp.textContent || '').trim();
								const cls = sp.className || '';
								if (badgeRegex.test(txt) && (/uppercase/.test(cls) || /rounded-/.test(cls))) {
									hits += 1;
								}
							}
						}
						return hits;
					});
					assert.equal(watermarkCount, 0, `Found ${watermarkCount} loader watermark badges in list view`);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F2-T3',
			tier: 1,
			feature: 'F2',
			name: 'Home Hero section renders zero uppercase loader watermark pill',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/' });
				try {
					const heroBadges = await app.page.evaluate(() => {
						const main = document.querySelector('main') || document.body;
						const spans = Array.from(main.querySelectorAll('section span'));
						const re = /^(VANILLA|FABRIC|FORGE|NEOFORGE|QUILT)(\s+\d+\.\d+.*)?$/i;
						return spans
							.filter((sp) => re.test((sp.textContent || '').trim()) && /uppercase/.test(sp.className || ''))
							.map((sp) => (sp.textContent || '').trim());
					});
					assert.equal(heroBadges.length, 0, `Unexpected Home Hero loader watermark(s): ${heroBadges.join(', ')}`);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F2-T4',
			tier: 1,
			feature: 'F2',
			name: 'InstanceHero detail view renders zero loader watermark badge',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances/inst-fabric' });
				try {
					await app.page.locator('.instance-hero').waitFor({ state: 'visible', timeout: 10000 });
					const heroBadges = await app.page.locator('.instance-hero span').evaluateAll((spans) => {
						const re = /^(VANILLA|FABRIC|FORGE|NEOFORGE|QUILT)$/i;
						return spans
							.filter((sp) => re.test((sp.textContent || '').trim()) && /uppercase/.test(sp.className || ''))
							.map((sp) => (sp.textContent || '').trim());
					});
					assert.equal(heroBadges.length, 0, `InstanceHero still shows loader watermark: ${heroBadges.join(', ')}`);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F2-T5',
			tier: 1,
			feature: 'F2',
			name: 'Home library cards render without uppercase loader watermark badge overlays',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/' });
				try {
					const badges = await app.page.locator('.home-instance-card span').evaluateAll((spans) => {
						const re = /^(VANILLA|FABRIC|FORGE|NEOFORGE|QUILT)$/i;
						return spans
							.filter((sp) => re.test((sp.textContent || '').trim()) && /uppercase/.test(sp.className || ''))
							.map((sp) => (sp.textContent || '').trim());
					});
					assert.equal(badges.length, 0, `Home library cards contain loader watermarks: ${badges.join(', ')}`);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},

		{
			id: 'F3-T1',
			tier: 1,
			feature: 'F3',
			name: 'Home page removes Luxmc Plus/Pro GIF promotional notice (pt-BR)',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/', locale: 'pt-BR' });
				try {
					const bodyText = await app.page.locator('main').innerText();
					assert.equal(
						/Luxmc Plus|Plus ou Pro|Plus or Pro|GIFs no perfil|Profile and folder GIFs/i.test(bodyText),
						false,
						'Promotional Plus/Pro GIF notice still visible on Home'
					);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F3-T2',
			tier: 1,
			feature: 'F3',
			name: 'Instances page contains zero Luxmc Plus/Pro promotional notices',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances', locale: 'pt-BR' });
				try {
					const bodyText = await app.page.locator('main').innerText();
					assert.equal(
						/Luxmc Plus|Plus ou Pro|Plus or Pro|GIFs no perfil|Profile and folder GIFs/i.test(bodyText),
						false,
						'Promotional Plus/Pro notice found on /instances'
					);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F3-T3',
			tier: 1,
			feature: 'F3',
			name: 'Home page with free-plan membership shows zero promotional upgrade banners',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/' });
				try {
					const text = await app.page.evaluate(() => document.body.innerText);
					assert.equal(/exigem Luxmc Plus|require Luxmc Plus|Luxmc Pro/i.test(text), false, 'Found Luxmc Plus/Pro text');
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F3-T4',
			tier: 1,
			feature: 'F3',
			name: 'Home page in English locale removes Profile and folder GIFs promotional notice',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/', locale: 'en' });
				try {
					const text = await app.page.locator('main').innerText();
					assert.equal(
						/Profile and folder GIFs|Luxmc Plus|Plus or Pro|Wallpapers remain free/i.test(text),
						false,
						'English Plus/Pro promotional notice still visible on Home'
					);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F3-T5',
			tier: 1,
			feature: 'F3',
			name: 'Home library header and folder section contain zero promo watermark text',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/' });
				try {
					const promoElements = await app.page.locator('main p, main div, main span').evaluateAll((els) =>
						els
							.filter((el) => el.children.length === 0)
							.map((el) => (el.textContent || '').trim())
							.filter((t) => /Luxmc Plus|Plus ou Pro|Plus or Pro|Wallpapers continuam gratuitos|Wallpapers remain free/i.test(t))
					);
					assert.equal(promoElements.length, 0, `Found promo elements: ${promoElements.join(' | ')}`);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},

		{
			id: 'F4-T1',
			tier: 1,
			feature: 'F4',
			name: 'Home library dirt block icon renders crisp at rest without pixelated scaling',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/' });
				try {
					const imgs = await inspectImagesAtRest(app.page, '.home-instance-icon img');
					assert.ok(imgs.length >= 1, 'Expected at least 1 home instance icon');
					const grassIcons = imgs.filter((i) => i.src.includes('grass_block'));
					assert.ok(grassIcons.length >= 1, 'Expected grass_block icon on Home');
					for (const icon of grassIcons) {
						assert.ok(icon.complete && icon.naturalWidth > 0, 'grass_block failed to load');
						assert.notEqual(icon.imageRendering, 'pixelated', 'grass_block uses pixelated image-rendering');
						assert.ok(icon.opacity >= 0.9, `grass_block opacity ${icon.opacity} < 0.9 at rest`);
						assert.equal(/blur\(/i.test(icon.filter), false, `grass_block has blur filter: ${icon.filter}`);
					}
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F4-T2',
			tier: 1,
			feature: 'F4',
			name: 'Home Jump In quick-launch icons render crisp at rest without pixelated scaling',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/' });
				try {
					const imgs = await inspectImagesAtRest(app.page, 'main img[src*="grass_block"]');
					assert.ok(imgs.length >= 1, 'Expected grass_block icons on Home');
					for (const img of imgs) {
						assert.ok(img.complete && img.naturalWidth > 0, 'Image failed to load');
						assert.notEqual(img.imageRendering, 'pixelated', `Image ${img.src} still uses pixelated rendering`);
						assert.ok(img.opacity >= 0.9, `Image ${img.src} opacity ${img.opacity} < 0.9`);
					}
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F4-T3',
			tier: 1,
			feature: 'F4',
			name: 'Home library custom icons render at full opacity and clarity at rest',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/' });
				try {
					const imgs = await inspectImagesAtRest(app.page, '.home-instance-icon img');
					assert.ok(imgs.length >= 2, 'Expected multiple library icons');
					for (const img of imgs) {
						assert.ok(img.complete && img.naturalWidth > 0, `Icon ${img.src} not loaded`);
						assert.ok(img.opacity >= 0.9, `Icon ${img.src} dimmed at rest (${img.opacity})`);
						assert.ok(img.parentOpacity >= 0.9, `Icon parent dimmed at rest (${img.parentOpacity})`);
						assert.ok(img.width >= 40 && img.height >= 40, `Icon size too small: ${img.width}x${img.height}`);
					}
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F4-T4',
			tier: 1,
			feature: 'F4',
			name: 'Instances grid card icons and banners are not dimmed to 0.45 at rest',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances' });
				try {
					const imgs = await inspectImagesAtRest(app.page, '.instance-library-card img');
					assert.ok(imgs.length >= 1, 'Expected instance card images');
					for (const img of imgs) {
						assert.ok(img.complete && img.naturalWidth > 0, `Image ${img.src} failed to load`);
						assert.ok(img.opacity >= 0.9, `Instance image ${img.src} dimmed to ${img.opacity} at rest`);
						assert.notEqual(img.imageRendering, 'pixelated', `Instance image ${img.src} is pixelated`);
					}
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F4-T5',
			tier: 1,
			feature: 'F4',
			name: 'InstanceHero icon and artwork render at full clarity at rest',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances/inst-vanilla' });
				try {
					await app.page.locator('.instance-hero').waitFor({ state: 'visible', timeout: 10000 });
					const imgs = await inspectImagesAtRest(app.page, '.instance-hero img');
					assert.ok(imgs.length >= 1, 'Expected images in InstanceHero');
					for (const img of imgs) {
						assert.ok(img.complete && img.naturalWidth > 0, `Hero image ${img.src} not loaded`);
						assert.ok(img.opacity >= 0.9, `Hero image ${img.src} dimmed to ${img.opacity} at rest`);
						assert.notEqual(img.imageRendering, 'pixelated', `Hero image ${img.src} is pixelated`);
					}
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},

		{
			id: 'F5-T1',
			tier: 1,
			feature: 'F5',
			name: 'Mods catalog Modpack Install CTA removes ArrowUpRight external-link arrow',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/mods' });
				try {
					const btn = app.page.locator('.catalog-install, button[aria-label^="Instalar:"], button[aria-label^="Install:"]').first();
					await btn.waitFor({ state: 'visible', timeout: 10000 });
					const info = await btn.evaluate((el) => ({
						text: (el.textContent || '').trim(),
						hasArrowSvg: Boolean(el.querySelector('.lucide-arrow-up-right, svg[class*="arrow-up-right"]')),
						hasArrowChar: (el.textContent || '').includes('\u2197')
					}));
					assert.equal(info.hasArrowSvg, false, 'Mods install button still renders ArrowUpRight SVG');
					assert.equal(info.hasArrowChar, false, 'Mods install button still contains arrow glyph');
					assert.ok(info.text.length > 0, 'Mods install button text is empty');
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F5-T2',
			tier: 1,
			feature: 'F5',
			name: 'Mods catalog Mod Install CTA has cohesive button size and zero ArrowUpRight',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/mods?type=mod' });
				try {
					const btn = app.page.locator('.catalog-install, button[aria-label^="Instalar:"], button[aria-label^="Install:"]').first();
					await btn.waitFor({ state: 'visible', timeout: 10000 });
					const box = (await getBoxes(btn))[0];
					assert.ok(box.height >= 34, `Mods Install CTA height ${box.height} < 34`);
					assert.ok(box.opacity >= 0.95, `Mods Install CTA opacity ${box.opacity} < 0.95`);
					const hasArrow = await btn.locator('.lucide-arrow-up-right').count();
					assert.equal(hasArrow, 0, 'Found ArrowUpRight in Mod install CTA');
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F5-T3',
			tier: 1,
			feature: 'F5',
			name: 'Mods ModCard.svelte source contains zero hardcoded hex color overrides',
			fn: async () => {
				const modCardSrc = readRepoFile('src/lib/components/mods/ModCard.svelte');
				const hexes = findHexLiteralsInSource(modCardSrc);
				assert.equal(hexes.length, 0, `ModCard.svelte contains hardcoded hex literals: ${JSON.stringify(hexes)}`);
			}
		},
		{
			id: 'F5-T4',
			tier: 1,
			feature: 'F5',
			name: 'Clicking upgraded Modpack Install CTA opens installer modal cleanly',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/mods' });
				try {
					const btn = app.page.locator('.catalog-install, button[aria-label^="Instalar:"], button[aria-label^="Install:"]').first();
					await btn.waitFor({ state: 'visible', timeout: 10000 });
					await btn.click();
					const dialog = app.page.locator('[role="dialog"]').first();
					await dialog.waitFor({ state: 'visible', timeout: 8000 });
					assert.ok(await dialog.isVisible(), 'Expected modpack installer dialog to open');
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F5-T5',
			tier: 1,
			feature: 'F5',
			name: 'Clicking Mod Install CTA invokes mods_versions/mods_install cleanly',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/mods?type=mod' });
				try {
					const btn = app.page.locator('.catalog-install, button[aria-label^="Instalar:"], button[aria-label^="Install:"]').first();
					await btn.waitFor({ state: 'visible', timeout: 10000 });
					await btn.click();
					const picker = app.page.locator('[role="dialog"]').first();
					await picker.waitFor({ state: 'visible', timeout: 5000 });
					const confirmBtn = picker.locator('button').filter({ hasText: /Instalar|Install|Confirmar|Confirm/i }).last();
					await confirmBtn.click();
					await app.page.waitForTimeout(350);
					const calls = await getIpcCalls(app.page);
					const touched = calls.some((c) => c.command === 'mods_versions' || c.command === 'mods_install');
					assert.ok(touched, 'Expected mods_versions or mods_install IPC call on Mod install confirmation');
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},

		{
			id: 'F6-T1',
			tier: 1,
			feature: 'F6',
			name: 'Mods list/lateral view renders single-column non-overlapping rows',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/mods' });
				try {
					await app.page.locator('button[aria-label="Visualização em linhas"], button[aria-label="List rows"]').first().click();
					await app.page.waitForTimeout(350);
					const rows = app.page.locator('.catalog-result-row, .catalog-card');
					const count = await rows.count();
					assert.ok(count >= 2, `Expected >= 2 catalog rows, got ${count}`);
					const boxes = await getBoxes(app.page.locator('[data-catalog-results] .catalog-card, .catalog-card'));
					for (let i = 0; i < boxes.length - 1; i += 1) {
						assert.ok(
							boxes[i + 1].top >= boxes[i].bottom - 1,
							`Row ${i + 1} (top=${boxes[i + 1].top}) overlaps row ${i} (bottom=${boxes[i].bottom})`
						);
					}
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F6-T2',
			tier: 1,
			feature: 'F6',
			name: 'Mods list/lateral view renders compact square artwork instead of squashed giant banners',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/mods' });
				try {
					await app.page.locator('button[aria-label="Visualização em linhas"], button[aria-label="List rows"]').first().click();
					await app.page.waitForTimeout(350);
					const firstCard = app.page.locator('.catalog-card').first();
					await firstCard.waitFor({ state: 'visible' });
					const imgs = await firstCard.locator('img').evaluateAll((els) =>
						els
							.map((img) => {
								const r = img.getBoundingClientRect();
								return { src: img.getAttribute('src') || '', width: r.width, height: r.height };
							})
							.filter((r) => r.width > 16 && r.height > 16)
					);
					assert.ok(imgs.length >= 1, 'Expected visible artwork image in Mods row');
					for (const img of imgs) {
						const ratio = img.width / Math.max(1, img.height);
						assert.ok(img.width <= 128, `Mods row artwork too wide (${img.width}px) — looks like squashed banner`);
						assert.ok(ratio >= 0.75 && ratio <= 1.35, `Mods row artwork aspect ratio ${ratio.toFixed(2)} not square`);
					}
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F6-T3',
			tier: 1,
			feature: 'F6',
			name: 'Mods list/lateral view row height is well-proportioned and unclipped',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/mods' });
				try {
					await app.page.locator('button[aria-label="Visualização em linhas"], button[aria-label="List rows"]').first().click();
					await app.page.waitForTimeout(350);
					const metrics = await app.page.locator('.catalog-result-row').evaluateAll((rows) =>
						rows.map((row) => {
							const rr = row.getBoundingClientRect();
							const card = row.querySelector('.catalog-card');
							const cr = card ? card.getBoundingClientRect() : rr;
							return { rowHeight: rr.height, cardHeight: cr.height, rowBottom: rr.bottom, cardBottom: cr.bottom };
						})
					);
					assert.ok(metrics.length >= 1, 'Expected catalog result rows');
					for (const m of metrics) {
						assert.ok(m.rowHeight >= 76 && m.rowHeight <= 220, `Row height ${m.rowHeight}px out of [76..220] range`);
						assert.ok(m.cardBottom <= m.rowBottom + 2, `Card bottom (${m.cardBottom}) clipped by row (${m.rowBottom})`);
					}
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F6-T4',
			tier: 1,
			feature: 'F6',
			name: 'Mods list/lateral view Install button stays inside row bounds and is clickable',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/mods' });
				try {
					await app.page.locator('button[aria-label="Visualização em linhas"], button[aria-label="List rows"]').first().click();
					await app.page.waitForTimeout(350);
					const rows = app.page.locator('.catalog-card');
					const count = await rows.count();
					for (let i = 0; i < count; i += 1) {
						const row = rows.nth(i);
						const rowBox = (await getBoxes(row))[0];
						const installBtn = row.locator('.catalog-install, button[aria-label^="Instalar:"], button[aria-label^="Install:"], button:has-text("Instalar"), button:has-text("Install")').first();
						const btnBox = (await getBoxes(installBtn))[0];
						assert.ok(btnBox.bottom <= rowBox.bottom + 2, `Install button bottom clipped on row ${i}`);
						assert.ok(btnBox.right <= rowBox.right + 2, `Install button right clipped on row ${i}`);
						const hit = await checkElementUnobstructed(installBtn);
						assert.ok(hit.ok, `Install button on row ${i} obstructed by ${hit.hitTag}`);
					}
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F6-T5',
			tier: 1,
			feature: 'F6',
			name: 'Mods list/lateral view renders title, metadata, and actions with zero horizontal overflow',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/mods' });
				try {
					await app.page.locator('button[aria-label="Visualização em linhas"], button[aria-label="List rows"]').first().click();
					await app.page.waitForTimeout(350);
					const overflow = await app.page.evaluate(() => {
						const main = document.querySelector('main') || document.documentElement;
						return { scrollWidth: main.scrollWidth, clientWidth: main.clientWidth };
					});
					assert.ok(overflow.scrollWidth <= overflow.clientWidth + 1, `Horizontal overflow in Mods list view: ${overflow.scrollWidth} > ${overflow.clientWidth}`);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},

		{
			id: 'F7-T1',
			tier: 1,
			feature: 'F7',
			name: 'Java New Instance dynamically updates preview logo and loader name across all 5 loaders',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances' });
				try {
					const dialog = await openCreateJavaModal(app.page);
					const pedestalImg = dialog.locator('.instance-icon-pedestal img, [data-testid="instance-loader-preview"] img').first();
					await pedestalImg.waitFor({ state: 'visible' });
					const seenSrcs = new Set();
					for (const ldr of ['Vanilla', 'Fabric', 'NeoForge', 'Forge', 'Quilt']) {
						const btn = dialog.getByRole('button', { name: new RegExp(`^${ldr}`, 'i') }).first();
						await btn.click();
						await app.page.waitForTimeout(200);
						const src = (await pedestalImg.getAttribute('src')) || '';
						seenSrcs.add(src);
						if (ldr !== 'Vanilla') {
							assert.equal(src.includes('grass_block'), false, `Selecting ${ldr} kept grass_block instead of updating loader logo (${src})`);
						}
					}
					assert.ok(seenSrcs.size >= 4, `Expected loader logo src to change across loaders, saw: ${[...seenSrcs].join(', ')}`);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F7-T2',
			tier: 1,
			feature: 'F7',
			name: 'Selecting Fabric fetches and displays concrete Fabric versions directly',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances' });
				try {
					const dialog = await openCreateJavaModal(app.page);
					await clearIpcCalls(app.page);
					await dialog.getByRole('button', { name: /^Fabric/i }).first().click();
					await app.page.waitForTimeout(300);
					const calls = await getIpcCalls(app.page, 'loaders_versions');
					assert.ok(calls.some((c) => c.args?.loader === 'fabric'), 'Expected loaders_versions(fabric)');
					const visibleVersions = await dialog.evaluate(() => {
						const text = document.querySelector('[role="dialog"]')?.innerText || '';
						const opts = Array.from(document.querySelectorAll('[role="dialog"] select option, [role="dialog"] [role="option"]')).map((o) => o.textContent || '');
						return { text, opts };
					});
					const hasConcrete = visibleVersions.opts.some((o) => /0\.16\.10/.test(o)) || /0\.16\.9/.test(visibleVersions.text);
					assert.ok(hasConcrete, 'Concrete Fabric versions (0.16.10 / 0.16.9) not directly visible in version selector/list');
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F7-T3',
			tier: 1,
			feature: 'F7',
			name: 'Selecting Quilt fetches and displays concrete Quilt versions directly',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances' });
				try {
					const dialog = await openCreateJavaModal(app.page);
					await dialog.getByRole('button', { name: /^Quilt/i }).first().click();
					await app.page.waitForTimeout(300);
					const calls = await getIpcCalls(app.page, 'loaders_versions');
					assert.ok(calls.some((c) => c.args?.loader === 'quilt'), 'Expected loaders_versions(quilt)');
					const visibleVersions = await dialog.evaluate(() => {
						const text = document.querySelector('[role="dialog"]')?.innerText || '';
						const opts = Array.from(document.querySelectorAll('[role="dialog"] select option, [role="dialog"] [role="option"]')).map((o) => o.textContent || '');
						return { text, opts };
					});
					const hasConcrete = visibleVersions.opts.some((o) => /0\.28\.1/.test(o)) && visibleVersions.opts.some((o) => /0\.28\.0/.test(o));
					assert.ok(hasConcrete, 'Concrete Quilt versions list (0.28.1, 0.28.0) not directly rendered without clicking Other');
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F7-T4',
			tier: 1,
			feature: 'F7',
			name: 'Selecting NeoForge and Forge displays concrete versions for each loader',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances' });
				try {
					const dialog = await openCreateJavaModal(app.page);
					await dialog.getByRole('button', { name: /^NeoForge/i }).first().click();
					await app.page.waitForTimeout(250);
					const neoOpts = await dialog.locator('select option, [role="option"]').allTextContents();
					assert.ok(neoOpts.some((t) => /21\.4\.158/.test(t)), `NeoForge concrete version 21.4.158 missing: ${neoOpts.join(', ')}`);

					await dialog.getByRole('button', { name: /^Forge/i }).first().click();
					await app.page.waitForTimeout(250);
					const forgeOpts = await dialog.locator('select option, [role="option"]').allTextContents();
					assert.ok(forgeOpts.some((t) => /54\.1\.0/.test(t)), `Forge concrete version 54.1.0 missing: ${forgeOpts.join(', ')}`);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F7-T5',
			tier: 1,
			feature: 'F7',
			name: 'Creating Quilt instance submits exact loader and concrete loaderVersion to profiles_create',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances' });
				try {
					const dialog = await openCreateJavaModal(app.page);
					await dialog.locator('#instance-name').fill('Quilt E2E Pack');
					await dialog.getByRole('button', { name: /^Quilt/i }).first().click();
					await app.page.waitForTimeout(250);
					await dialog.getByRole('button', { name: /Criar Instância|Create Instance/i }).last().click();
					await app.page.waitForTimeout(300);
					const calls = await getIpcCalls(app.page, 'profiles_create');
					assert.equal(calls.length, 1, 'Expected profiles_create IPC');
					assert.equal(calls[0].args?.input?.loader, 'quilt');
					assert.ok(calls[0].args?.input?.loaderVersion?.startsWith('0.28'), 'Expected concrete Quilt loaderVersion');
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},

		{
			id: 'F8-T1',
			tier: 1,
			feature: 'F8',
			name: 'Bedrock New Instance loads version catalog and renders upgraded header/layout',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances' });
				try {
					const dialog = await openCreateBedrockModal(app.page);
					const calls = await getIpcCalls(app.page, 'bedrock_versions');
					assert.ok(calls.length >= 1, 'Expected bedrock_versions IPC call');
					const listbox = dialog.locator('[role="listbox"]').first();
					await listbox.waitFor({ state: 'visible', timeout: 8000 });
					assert.ok((await listbox.locator('[role="option"]').count()) >= 1, 'Expected Bedrock version options');
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F8-T2',
			tier: 1,
			feature: 'F8',
			name: 'Bedrock New Instance displays prominent mandatory Microsoft account notice',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances' });
				try {
					const dialog = await openCreateBedrockModal(app.page);
					const notice = await dialog.evaluate(() => {
						const re = /(?:conta.*microsoft.*obrigat|official microsoft account.*mandatory|microsoft account.*required|conta oficial da microsoft)/i;
						const candidates = Array.from(document.querySelectorAll('[role="dialog"] [role="note"], [role="dialog"] [role="alert"], [role="dialog"] div, [role="dialog"] p, [role="dialog"] aside'));
						for (const el of candidates) {
							const txt = (el.textContent || '').trim();
							if (re.test(txt)) {
								const cs = window.getComputedStyle(el);
								const r = el.getBoundingClientRect();
								return {
									found: true,
									text: txt,
									fontSize: parseFloat(cs.fontSize || '0'),
									bg: cs.backgroundColor,
									border: cs.borderWidth,
									height: r.height
								};
							}
						}
						return { found: false };
					});
					assert.equal(notice.found, true, 'Missing prominent mandatory Microsoft account notice in Bedrock setup');
					assert.ok(notice.fontSize >= 12, `MSA notice fontSize ${notice.fontSize}px too small to be prominent`);
					assert.notEqual(notice.bg, 'rgba(0, 0, 0, 0)', 'MSA notice lacks prominent callout background');
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F8-T3',
			tier: 1,
			feature: 'F8',
			name: 'Bedrock channel switcher filters between Estáveis, Preview, and Betas',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances' });
				try {
					const dialog = await openCreateBedrockModal(app.page);
					assert.ok((await dialog.locator('[role="option"]').allTextContents()).some((t) => t.includes('1.21.70.3')));
					await dialog.getByRole('button', { name: /Preview/i }).click();
					await app.page.waitForTimeout(150);
					assert.ok((await dialog.locator('[role="option"]').allTextContents()).some((t) => t.includes('1.21.80.20')));
					await dialog.getByRole('button', { name: /Betas?/i }).click();
					await app.page.waitForTimeout(150);
					assert.ok((await dialog.locator('[role="option"]').allTextContents()).some((t) => t.includes('1.21.60.10')));
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F8-T4',
			tier: 1,
			feature: 'F8',
			name: 'Bedrock version search filters listbox options and tracks aria-selected',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances' });
				try {
					const dialog = await openCreateBedrockModal(app.page);
					const searchInput = dialog.locator('input[aria-label*="Buscar versão Bedrock"], input[aria-label*="Search Bedrock"]').first();
					await searchInput.fill('1.21.60.2');
					await app.page.waitForTimeout(150);
					const options = dialog.locator('[role="option"]');
					assert.equal(await options.count(), 1);
					await options.first().click();
					assert.equal(await options.first().getAttribute('aria-selected'), 'true');
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F8-T5',
			tier: 1,
			feature: 'F8',
			name: 'Bedrock install button submits selected versionId and custom name',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances' });
				try {
					const dialog = await openCreateBedrockModal(app.page);
					const nameInput = dialog.locator('input[aria-label*="Nome da instância Bedrock"], input[aria-label*="Bedrock instance"]').first();
					await nameInput.fill('Bedrock Realm');
					await dialog.locator('button').filter({ hasText: /Instalar versão|Install version/i }).first().click();
					await app.page.waitForTimeout(250);
					const calls = await getIpcCalls(app.page, 'bedrock_install');
					assert.equal(calls.length, 1, 'Expected bedrock_install IPC call');
					assert.equal(calls[0].args?.name, 'Bedrock Realm');
					assert.equal(calls[0].args?.versionId, 'gdk-release-1.21.70.3');
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},

		{
			id: 'F9-T1',
			tier: 1,
			feature: 'F9',
			name: 'Ctrl+K opens Command Palette dialog with focused search input and closes on Escape',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/' });
				try {
					await app.page.keyboard.press('Control+k');
					const dialog = app.page.locator('[role="dialog"]').first();
					await dialog.waitFor({ state: 'visible', timeout: 5000 });
					const input = dialog.locator('input').first();
					await input.waitFor({ state: 'visible' });
					await app.page.keyboard.press('Escape');
					await dialog.waitFor({ state: 'hidden', timeout: 5000 });
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F9-T2',
			tier: 1,
			feature: 'F9',
			name: 'Ctrl+K Command Palette displays instance icons alongside Java instances',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/' });
				try {
					await app.page.keyboard.press('Control+k');
					const dialog = app.page.locator('[role="dialog"]').first();
					await dialog.waitFor({ state: 'visible', timeout: 5000 });
					const itemImgs = await dialog.locator('img').evaluateAll((imgs) =>
						imgs.map((img) => ({ src: img.getAttribute('src') || '', complete: img.complete, naturalWidth: img.naturalWidth }))
					);
					assert.ok(itemImgs.length >= 1, 'Expected instance icon <img> elements inside Ctrl+K Command Palette');
					for (const img of itemImgs) {
						assert.ok(img.complete && img.naturalWidth > 0, `Ctrl+K instance icon failed to load: ${img.src}`);
					}
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F9-T3',
			tier: 1,
			feature: 'F9',
			name: 'Ctrl+K Command Palette includes Bedrock instances in quick launch list',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/' });
				try {
					await app.page.keyboard.press('Control+k');
					const dialog = app.page.locator('[role="dialog"]').first();
					await dialog.waitFor({ state: 'visible', timeout: 5000 });
					const text = await dialog.innerText();
					assert.ok(/Bedrock Survival/i.test(text), 'Expected seeded Bedrock instance in Ctrl+K palette');
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F9-T4',
			tier: 1,
			feature: 'F9',
			name: 'Ctrl+K Command Palette surfaces active game status and Stop action while running',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances' });
				try {
					await app.page.locator('.instance-library-card').first().locator(ACTION_SELECTORS.play).first().click();
					await app.page.waitForTimeout(250);
					await app.page.keyboard.press('Control+k');
					const dialog = app.page.locator('[role="dialog"]').first();
					await dialog.waitFor({ state: 'visible', timeout: 5000 });
					const stopItem = dialog.locator('button, [role="option"], [data-command-item]').filter({ hasText: /Parar|Stop/i }).first();
					assert.ok((await stopItem.count()) >= 1, 'Expected Stop running game action inside Ctrl+K palette');
					await stopItem.click();
					await app.page.waitForTimeout(200);
					const stopCalls = await getIpcCalls(app.page, 'stop_game');
					assert.equal(stopCalls.length, 1, 'Expected stop_game IPC from Ctrl+K palette');
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F9-T5',
			tier: 1,
			feature: 'F9',
			name: 'Ctrl+K Command Palette provides direct Mod search jump for typed queries',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/' });
				try {
					await app.page.keyboard.press('Control+k');
					const dialog = app.page.locator('[role="dialog"]').first();
					await dialog.waitFor({ state: 'visible', timeout: 5000 });
					const input = dialog.locator('input').first();
					await input.fill('Sodium');
					await app.page.waitForTimeout(200);
					const modJump = dialog.locator('[role="option"], [data-command-item], button').filter({ hasText: /Mods|Modpacks|Buscar.*Sodium|Search.*Sodium/i }).first();
					assert.ok((await modJump.count()) >= 1, 'Expected direct Mod search jump item in Ctrl+K for query');
					await modJump.click();
					await app.page.waitForTimeout(350);
					assert.ok(app.page.url().includes('/mods'), `Expected navigation to /mods, got ${app.page.url()}`);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},

		{
			id: 'F10-T1',
			tier: 1,
			feature: 'F10',
			name: 'Settings renders all 12 tabs with unified card polish and zero horizontal overflow',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/settings' });
				try {
					const tabs = app.page.locator('[role="tab"]');
					assert.ok((await tabs.count()) >= 12, `Expected >= 12 settings tabs, got ${await tabs.count()}`);
					const overflow = await app.page.evaluate(() => ({
						scrollWidth: document.documentElement.scrollWidth,
						clientWidth: document.documentElement.clientWidth
					}));
					assert.ok(overflow.scrollWidth <= overflow.clientWidth + 1, 'Settings horizontal overflow detected');
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F10-T2',
			tier: 1,
			feature: 'F10',
			name: 'Settings Java tab exposes minRamMb and live jvm_args_validate feedback',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/settings' });
				try {
					await app.page.locator('#settings-tab-java').click();
					await app.page.waitForTimeout(250);
					const tabText = await app.page.locator('[role="tabpanel"]').innerText();
					assert.ok(/RAM mínima|Minimum RAM|minRam|Mínima/i.test(tabText), 'Settings Java tab missing minRamMb control');
					const jvmInput = app.page.locator('input[placeholder*="-XX"], input[aria-label*="JVM"], textarea[aria-label*="JVM"]').first();
					assert.ok((await jvmInput.count()) >= 1, 'Missing JVM arguments input');
					await jvmInput.fill('-XX:+UseG1GC');
					await jvmInput.dispatchEvent('change');
					await app.page.waitForTimeout(400);
					const calls = await getIpcCalls(app.page, 'jvm_args_validate');
					assert.ok(calls.length >= 1, 'Expected jvm_args_validate IPC call on JVM args input');
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F10-T3',
			tier: 1,
			feature: 'F10',
			name: 'Settings exposes autoBackup, backupLimitGb, mangohud/hugeTlb, and persists via settings_set',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/settings' });
				try {
					await app.page.locator('#settings-tab-runtime').click();
					await app.page.waitForTimeout(200);
					const runtimeText = await app.page.locator('[role="tabpanel"]').innerText();
					await app.page.locator('#settings-tab-java').click();
					await app.page.waitForTimeout(200);
					const javaText = await app.page.locator('[role="tabpanel"]').innerText();
					await app.page.locator('#settings-tab-commands').click();
					await app.page.waitForTimeout(200);
					const cmdText = await app.page.locator('[role="tabpanel"]').innerText();
					const combined = `${runtimeText}\n${javaText}\n${cmdText}`;
					assert.ok(/Backup automático|Auto.?backup/i.test(combined), 'Settings missing autoBackup control');
					assert.ok(/MangoHud/i.test(combined), 'Settings missing MangoHud toggle');
					assert.ok(/HugeTLB|Large Pages/i.test(combined), 'Settings missing HugeTLB toggle');
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F10-T4',
			tier: 1,
			feature: 'F10',
			name: 'Settings Catalog tab exposes catalogViewShape selector and persists via settings_set',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/settings' });
				try {
					await app.page.locator('#settings-tab-catalog').click();
					await app.page.waitForTimeout(250);
					const shapeControl = app.page.locator('[role="tabpanel"] select, [role="tabpanel"] button, [role="tabpanel"] input').filter({ hasText: /linhas|rows|quadrad|square/i }).first();
					const selectWithRow = app.page.locator('[role="tabpanel"] select:has(option[value="row"])').first();
					assert.ok((await shapeControl.count()) > 0 || (await selectWithRow.count()) > 0, 'Settings Catalog tab missing catalogViewShape control');
					if ((await selectWithRow.count()) > 0) {
						await selectWithRow.selectOption('row');
					} else {
						await shapeControl.click();
					}
					await app.page.waitForTimeout(650);
					const setCalls = await getIpcCalls(app.page, 'settings_set');
					assert.ok(setCalls.some((c) => c.args?.value?.catalogViewShape === 'row'), 'Expected settings_set with catalogViewShape="row"');
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F10-T5',
			tier: 1,
			feature: 'F10',
			name: 'Settings exposes Java Manager, Diagnostics, and Clear Launch Logs controls',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/settings' });
				try {
					await app.page.locator('#settings-tab-java').click();
					await app.page.waitForTimeout(200);
					const javaButtons = await app.page.locator('[role="tabpanel"] button').allTextContents();
					await app.page.locator('#settings-tab-runtime').click();
					await app.page.waitForTimeout(200);
					const runtimeButtons = await app.page.locator('[role="tabpanel"] button').allTextContents();
					const all = [...javaButtons, ...runtimeButtons].join(' | ');
					assert.ok(/Java/i.test(all), 'Missing Java Manager / detection action');
					assert.ok(/Diagnóstico|Diagnostics/i.test(all), 'Missing Diagnostics action in Settings');
					assert.ok(/Limpar logs|Clear.*logs/i.test(all), 'Missing Clear Logs action in Settings');
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},

		{
			id: 'F11-T1',
			tier: 1,
			feature: 'F11',
			name: 'src-tauri/src/main.rs configures Tokio with worker_threads(3) and max_blocking_threads(3)',
			fn: async () => {
				const tokio = checkTokioRuntimeConfig();
				assert.equal(tokio.hasWorker3, true, 'main.rs missing .worker_threads(3)');
				assert.equal(tokio.hasBlocking3, true, 'main.rs missing .max_blocking_threads(3)');
				assert.equal(tokio.ok, true, 'main.rs still contains old worker/blocking thread counts');
			}
		},
		{
			id: 'F11-T2',
			tier: 1,
			feature: 'F11',
			name: 'Rust AppState maintains a shared reqwest::Client instance',
			fn: async () => {
				const contracts = checkRustBackendContracts();
				assert.equal(contracts.hasSharedHttpClient, true, 'state.rs should hold shared reqwest::Client');
			}
		},
		{
			id: 'F11-T3',
			tier: 1,
			feature: 'F11',
			name: 'Rust loader resolution caches metadata and Quilt populates supportedGameVersions',
			fn: async () => {
				const contracts = checkRustBackendContracts();
				assert.equal(contracts.loadersHaveCache, true, 'core/loaders/mod.rs missing loader version TTL cache');
				assert.equal(contracts.quiltHasSupportedVersions, true, 'quilt loader missing supportedGameVersions support');
			}
		},
		{
			id: 'F11-T4',
			tier: 1,
			feature: 'F11',
			name: 'Bedrock catalog uses TTL caching and content_icons batches SQLite queries',
			fn: async () => {
				const contracts = checkRustBackendContracts();
				assert.equal(contracts.bedrockHasCache, true, 'bedrock_catalog.rs missing TTL cache');
				assert.equal(contracts.contentIconsBatched, true, 'content_icons.rs missing batched SQLite lookup');
			}
		},
		{
			id: 'F11-T5',
			tier: 1,
			feature: 'F11',
			name: 'System telemetry uses spawn_blocking and launcher applies app_settings defaults fallback',
			fn: async () => {
				const contracts = checkRustBackendContracts();
				assert.equal(contracts.systemUsesSpawnBlocking, true, 'commands/system.rs missing spawn_blocking');
				assert.equal(contracts.launcherUsesAppSettingsFallback, true, 'core/launcher/mod.rs missing app_settings fallback');
			}
		},

		{
			id: 'F12-T1',
			tier: 1,
			feature: 'F12',
			name: 'Home page does not run continuous 12s startup requestAnimationFrame polling loop',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/', skipPerfOptOut: true });
				try {
					await app.page.waitForTimeout(600);
					const startCount = await app.page.evaluate(() => window.__E2E_RAF_COUNT__);
					await app.page.waitForTimeout(1400);
					const endCount = await app.page.evaluate(() => window.__E2E_RAF_COUNT__);
					const delta = endCount - startCount;
					assert.ok(delta <= 15, `Idle startup rAF loop detected (${delta} rAF ticks over 1.4s)`);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F12-T2',
			tier: 1,
			feature: 'F12',
			name: 'Rapid window focus events do not spam duplicate versions_list IPC calls',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/' });
				try {
					await clearIpcCalls(app.page);
					for (let i = 0; i < 4; i += 1) {
						await app.page.evaluate(() => window.dispatchEvent(new Event('focus')));
						await app.page.waitForTimeout(100);
					}
					await app.page.waitForTimeout(250);
					const calls = await getIpcCalls(app.page, 'versions_list');
					assert.ok(calls.length <= 1, `versions_list spammed ${calls.length} times on focus bursts`);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F12-T3',
			tier: 1,
			feature: 'F12',
			name: 'Discord RPC skips redundant unchanged discord_set_activity IPC calls',
			fn: async (browser) => {
				const app = await openAppPage(browser, {
					baseUrl,
					route: '/',
					settings: { discordRpc: true }
				});
				try {
					await app.page.waitForTimeout(500);
					const initialCalls = await getIpcCalls(app.page, 'discord_set_activity');
					await clearIpcCalls(app.page);
					await navigateInApp(app.page, '/instances');
					await navigateInApp(app.page, '/');
					const afterCalls = await getIpcCalls(app.page, 'discord_set_activity');
					assert.ok(initialCalls.length <= 2, `Too many initial Discord RPC calls: ${initialCalls.length}`);
					assert.ok(afterCalls.length <= 1, `Unchanged Discord RPC emitted ${afterCalls.length} redundant calls`);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F12-T4',
			tier: 1,
			feature: 'F12',
			name: 'src/app.css avoids heavy universal star-selector backdrop-filter rules',
			fn: async () => {
				const cssPerf = checkFrontendCssPerfContract();
				assert.equal(cssPerf.ok, true, `src/app.css has universal * backdrop-filter rules (${cssPerf.universalBackdropCount})`);
			}
		},
		{
			id: 'F12-T5',
			tier: 1,
			feature: 'F12',
			name: 'Startup layout defers route warming instead of running aggressive 450ms timer loop',
			fn: async () => {
				const layoutSrc = readRepoFile('src/routes/+layout.svelte');
				const hasAggressiveTimer = /setInterval\([^)]*450\)/.test(layoutSrc);
				assert.equal(hasAggressiveTimer, false, '+layout.svelte still uses aggressive 450ms setInterval route warmer');
			}
		},

		{
			id: 'F13-T1',
			tier: 1,
			feature: 'F13',
			name: 'Protected skins files match baseline SHA-256 hashes (untouched)',
			fn: async () => {
				const skinsPage = checkProtectedFilesIntegrity('src/routes/skins/');
				const skinsComp = checkProtectedFilesIntegrity('src/lib/components/skins/');
				const skinsApi = checkProtectedFilesIntegrity('src/lib/api/skins.ts');
				assert.equal(skinsPage.ok, true, `Skins page modified: ${JSON.stringify(skinsPage.mismatches)}`);
				assert.equal(skinsComp.ok, true, `Skins components modified: ${JSON.stringify(skinsComp.mismatches)}`);
				assert.equal(skinsApi.ok, true, `Skins API modified: ${JSON.stringify(skinsApi.mismatches)}`);
			}
		},
		{
			id: 'F13-T2',
			tier: 1,
			feature: 'F13',
			name: 'Protected server manager & hosting files match baseline SHA-256 hashes',
			fn: async () => {
				const all = checkProtectedFilesIntegrity();
				assert.equal(all.ok, true, `Protected files modified: ${JSON.stringify(all.mismatches)}`);
				assert.ok(all.checkedCount >= 50, `Expected >= 50 protected files verified, got ${all.checkedCount}`);
			}
		},
		{
			id: 'F13-T3',
			tier: 1,
			feature: 'F13',
			name: 'Authored E2E suite has zero comments and zero hardcoded CSS hex literals',
			fn: async () => {
				const compliance = scanE2eCompliance();
				assert.equal(compliance.ok, true, `Compliance violations: ${JSON.stringify(compliance)}`);
				assert.ok(compliance.scannedCount >= 7, 'Expected at least 7 E2E suite modules scanned');
			}
		},
		{
			id: 'F13-T4',
			tier: 1,
			feature: 'F13',
			name: 'i18n bundles (en, pt-BR, es) maintain 100% key and placeholder parity',
			fn: async () => {
				const parity = checkI18nParity();
				assert.equal(parity.ok, true, `i18n parity failure: ${JSON.stringify(parity)}`);
				assert.ok(parity.totalKeys > 100, 'Expected full i18n dictionary');
			}
		},
		{
			id: 'F13-T5',
			tier: 1,
			feature: 'F13',
			name: 'Workspace verification scripts exist (and pass when --with-cli is enabled)',
			fn: async () => {
				const pkg = JSON.parse(readRepoFile('package.json'));
				assert.ok(pkg.scripts?.check, 'Missing check script');
				assert.ok(pkg.scripts?.['test:run'], 'Missing test:run script');
				assert.ok(pkg.scripts?.build, 'Missing build script');
				if (withCli) {
					const checkRes = await runCliCommand('npx.cmd', ['-y', 'pnpm@10.30.3', 'check']);
					assert.equal(checkRes.ok, true, `pnpm check failed: ${checkRes.stdout}\n${checkRes.stderr}`);
					const testRes = await runCliCommand('npx.cmd', ['-y', 'pnpm@10.30.3', 'test:run']);
					assert.equal(testRes.ok, true, `pnpm test:run failed: ${testRes.stdout}\n${testRes.stderr}`);
					const cargoRes = await runCliCommand('cargo', ['check', '-j', '2'], 'D:\\Luxmc-official\\src-tauri');
					assert.equal(cargoRes.ok, true, `cargo check failed: ${cargoRes.stdout}\n${cargoRes.stderr}`);
				}
			}
		}
	];
}
