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
	inspectImagesAtRest
} from '../lib/harness.mjs';
import {
	readRepoFile,
	PROTECTED_BASELINES,
	findCommentsInJsSource,
	findHexLiteralsInSource,
	checkI18nParity,
	checkProtectedFilesIntegrity
} from '../lib/contracts.mjs';

const ACTION_SELECTORS = {
	trash: 'button[aria-label^="Remove "], button[aria-label^="Remover "]',
	manage: 'button[aria-label^="Gerenciar "], button[aria-label^="Manage "]',
	edit: 'button[aria-label^="Configurar "], button[aria-label^="Edit "]',
	menu: 'button[title="More Options"], button[title="Mais Opções"], button[aria-label*="More Options"], button[aria-label*="Mais Opções"]',
	play: 'button[aria-label^="Play "], button[aria-label^="Jogar "]'
};

async function openCreateJavaModal(page) {
	await page.locator('button').filter({ hasText: /Nova Instância|New Instance/i }).first().click();
	const dialog = page.locator('[role="dialog"]').first();
	await dialog.waitFor({ state: 'visible', timeout: 10000 });
	const javaCard = dialog.locator('button').filter({ hasText: /Java Edition/i }).first();
	if ((await javaCard.count()) > 0 && (await javaCard.isVisible())) {
		await javaCard.click();
		await page.waitForTimeout(200);
	}
	return dialog;
}

async function openCreateBedrockModal(page) {
	await page.locator('button').filter({ hasText: /Nova Instância|New Instance/i }).first().click();
	const dialog = page.locator('[role="dialog"]').first();
	await dialog.waitFor({ state: 'visible', timeout: 10000 });
	await dialog.locator('button').filter({ hasText: /Bedrock Edition/i }).first().click();
	await page.waitForTimeout(250);
	return dialog;
}

export function buildTier2Tests(contextOptions = {}) {
	const { baseUrl } = contextOptions;

	return [
		{
			id: 'F1-B1',
			tier: 2,
			feature: 'F1',
			name: 'Instances action buttons keep >= 36px size and zero overlap at narrow 960x800 viewport',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances', viewport: { width: 960, height: 800 } });
				try {
					const card = app.page.locator('.instance-library-card').first();
					await card.waitFor({ state: 'visible' });
					const boxes = [];
					for (const [roleName, sel] of Object.entries(ACTION_SELECTORS)) {
						const b = (await getBoxes(card.locator(sel).first()))[0];
						assert.ok(b.height >= 36, `Narrow viewport ${roleName} height ${b.height} < 36`);
						boxes.push({ roleName, b });
					}
					for (let i = 0; i < boxes.length; i += 1) {
						for (let j = i + 1; j < boxes.length; j += 1) {
							assert.equal(rectsOverlap(boxes[i].b, boxes[j].b, 1), false, `${boxes[i].roleName} overlaps ${boxes[j].roleName}`);
						}
					}
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F1-B2',
			tier: 2,
			feature: 'F1',
			name: 'Trash button becomes disabled while its instance is actively running',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances' });
				try {
					const card = app.page.locator('.instance-library-card').first();
					await card.locator(ACTION_SELECTORS.play).first().click();
					await app.page.waitForTimeout(250);
					const trash = card.locator(ACTION_SELECTORS.trash).first();
					assert.equal(await trash.isDisabled(), true, 'Trash button should be disabled while instance is running');
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F1-B3',
			tier: 2,
			feature: 'F1',
			name: 'Extremely long instance name does not shrink or clip action buttons',
			fn: async (browser) => {
				const app = await openAppPage(browser, {
					baseUrl,
					route: '/instances',
					profiles: [
						{
							id: 'inst-long',
							name: 'UltraLongMinecraftModpackNameWithManyWordsAndZeroSpacesForBoundaryOverflowTesting',
							icon: 'grass_block',
							mcVersion: '1.21.4',
							loader: 'fabric',
							loaderVersion: '0.16.10',
							javaPath: null,
							jvmArgs: null,
							resolutionW: 1920,
							resolutionH: 1080,
							fullscreen: false,
							gameDir: 'D:\\Luxmc-official\\.mock-instances\\long',
							createdAt: '2026-10-01T10:00:00Z',
							updatedAt: '2026-11-26T18:00:00Z',
							favorite: false,
							notes: null,
							lastPlayed: null,
							launchCount: 0,
							modCount: 12,
							diskUsage: 1000,
							ramMb: 4096,
							instanceGroup: null
						}
					]
				});
				try {
					const card = app.page.locator('.instance-library-card').first();
					const cardBox = (await getBoxes(card))[0];
					for (const [roleName, sel] of Object.entries(ACTION_SELECTORS)) {
						const btn = card.locator(sel).first();
						const box = (await getBoxes(btn))[0];
						assert.ok(box.height >= 36, `Long-name ${roleName} shrunk to ${box.height}px`);
						assert.ok(box.right <= cardBox.right + 1, `Long-name ${roleName} pushed outside card`);
					}
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F1-B4',
			tier: 2,
			feature: 'F1',
			name: 'Empty instances state renders gracefully without broken action controls',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances', profiles: [] });
				try {
					assert.equal(await app.page.locator('.instance-library-card').count(), 0);
					const createBtn = app.page.locator('button').filter({ hasText: /Nova Instância|New Instance/i }).first();
					assert.equal(await createBtn.isVisible(), true);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F1-B5',
			tier: 2,
			feature: 'F1',
			name: '3-dots menu opens cleanly within viewport bounds without right-edge clipping',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances' });
				try {
					const menuBtn = app.page.locator('.instance-library-card').first().locator(ACTION_SELECTORS.menu).first();
					await menuBtn.click();
					const menu = app.page.locator('[role="menu"]').first();
					await menu.waitFor({ state: 'visible', timeout: 5000 });
					const box = (await getBoxes(menu))[0];
					assert.ok(box.right <= 1440, `Context menu clipped past viewport right: ${box.right}`);
					assert.ok(box.bottom <= 900, `Context menu clipped past viewport bottom: ${box.bottom}`);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},

		{
			id: 'F2-B1',
			tier: 2,
			feature: 'F2',
			name: 'Legacy loader (legacyfabric/babric) cards also render zero watermark badges',
			fn: async (browser) => {
				const app = await openAppPage(browser, {
					baseUrl,
					route: '/instances',
					profiles: [
						{
							id: 'inst-legacy',
							name: 'Legacy Pack',
							icon: 'grass_block',
							mcVersion: '1.8.9',
							loader: 'legacyfabric',
							loaderVersion: '0.15.2',
							javaPath: null,
							jvmArgs: null,
							resolutionW: 1280,
							resolutionH: 720,
							fullscreen: false,
							gameDir: 'D:\\Luxmc-official\\.mock-instances\\legacy',
							createdAt: '2026-10-01T10:00:00Z',
							updatedAt: '2026-10-01T10:00:00Z',
							favorite: false,
							notes: null,
							lastPlayed: null,
							launchCount: 0,
							modCount: 0,
							diskUsage: 1000,
							ramMb: 2048,
							instanceGroup: null
						}
					]
				});
				try {
					const count = await app.page.locator('.instance-library-card span').evaluateAll((spans) =>
						spans.filter((s) => /^(VANILLA|FABRIC|FORGE|NEOFORGE|QUILT|LEGACYFABRIC|BABRIC)$/i.test((s.textContent || '').trim()) && /uppercase/.test(s.className || '')).length
					);
					assert.equal(count, 0, 'Legacy loader card rendered a loader watermark badge');
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F2-B2',
			tier: 2,
			feature: 'F2',
			name: 'Searching/filtering instances preserves zero loader watermark badges',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances' });
				try {
					const input = app.page.locator('input[placeholder*="Buscar"], input[placeholder*="Search"]').first();
					await input.fill('Fabric');
					await app.page.waitForTimeout(200);
					const count = await app.page.locator('.instance-library-card span').evaluateAll((spans) =>
						spans.filter((s) => /^(VANILLA|FABRIC|FORGE|NEOFORGE|QUILT)$/i.test((s.textContent || '').trim()) && /uppercase/.test(s.className || '')).length
					);
					assert.equal(count, 0, 'Filtered instance card rendered a loader watermark badge');
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F2-B3',
			tier: 2,
			feature: 'F2',
			name: 'Toggling Grid -> List -> Grid never re-introduces loader watermark badges',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances' });
				try {
					const listBtn = app.page.locator('button[aria-label="Visualização em lista"], button[aria-label="List view"]').first();
					const gridBtn = app.page.locator('button[aria-label="Visualização em grade"], button[aria-label="Grid view"]').first();
					await listBtn.click();
					await app.page.waitForTimeout(150);
					await gridBtn.click();
					await app.page.waitForTimeout(150);
					const count = await app.page.locator('.instance-library-card span').evaluateAll((spans) =>
						spans.filter((s) => /^(VANILLA|FABRIC|FORGE|NEOFORGE|QUILT)$/i.test((s.textContent || '').trim()) && /uppercase/.test(s.className || '')).length
					);
					assert.equal(count, 0, 'Toggling view mode exposed a loader watermark badge');
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F2-B4',
			tier: 2,
			feature: 'F2',
			name: 'Instance with null loaderVersion renders cleanly without watermark fallback',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances/inst-vanilla' });
				try {
					await app.page.locator('.instance-hero').waitFor({ state: 'visible', timeout: 10000 });
					const count = await app.page.locator('.instance-hero span').evaluateAll((spans) =>
						spans.filter((s) => /^(VANILLA|FABRIC|FORGE|NEOFORGE|QUILT)$/i.test((s.textContent || '').trim()) && /uppercase/.test(s.className || '')).length
					);
					assert.equal(count, 0, 'InstanceHero with null loaderVersion rendered loader watermark');
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F2-B5',
			tier: 2,
			feature: 'F2',
			name: 'Home with 0 instances renders cleanly without stale hero loader watermark',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/', profiles: [] });
				try {
					const count = await app.page.locator('main span').evaluateAll((spans) =>
						spans.filter((s) => /^(VANILLA|FABRIC|FORGE|NEOFORGE|QUILT)$/i.test((s.textContent || '').trim()) && /uppercase/.test(s.className || '')).length
					);
					assert.equal(count, 0);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},

		{
			id: 'F3-B1',
			tier: 2,
			feature: 'F3',
			name: 'Home with empty instance library still shows zero Luxmc Plus/Pro promo notices',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/', profiles: [] });
				try {
					const text = await app.page.locator('main').innerText();
					assert.equal(/Luxmc Plus|Plus ou Pro|Plus or Pro|GIFs no perfil|Profile and folder GIFs/i.test(text), false);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F3-B2',
			tier: 2,
			feature: 'F3',
			name: 'Searching empty query in Home library shows zero promo notices',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/' });
				try {
					const search = app.page.locator('main input[type="text"], main input[type="search"]').first();
					if ((await search.count()) > 0 && (await search.isVisible())) {
						await search.fill('nonexistent-xyz-pack');
						await app.page.waitForTimeout(200);
					}
					const text = await app.page.locator('main').innerText();
					assert.equal(/Luxmc Plus|Plus ou Pro|Plus or Pro|GIFs no perfil|Profile and folder GIFs/i.test(text), false);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F3-B3',
			tier: 2,
			feature: 'F3',
			name: 'Spanish (es) locale on Home and Instances contains zero promotional GIF notices',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/', locale: 'es' });
				try {
					const homeText = await app.page.locator('main').innerText();
					assert.equal(/Luxmc Plus|Plus o Pro|GIFs en el perfil|Wallpapers/i.test(homeText), false);
					await navigateInApp(app.page, '/instances');
					const instText = await app.page.locator('main').innerText();
					assert.equal(/Luxmc Plus|Plus o Pro|GIFs/i.test(instText), false);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F3-B4',
			tier: 2,
			feature: 'F3',
			name: 'Narrow 960x800 Home layout contains zero Plus/Pro GIF promotional notices',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/', viewport: { width: 960, height: 800 } });
				try {
					const text = await app.page.locator('main').innerText();
					assert.equal(/Luxmc Plus|Plus ou Pro|Plus or Pro|GIFs no perfil|Profile and folder GIFs/i.test(text), false);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F3-B5',
			tier: 2,
			feature: 'F3',
			name: 'Instance detail page contains zero Luxmc Plus/Pro promotional notices',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances/inst-vanilla' });
				try {
					await app.page.locator('.instance-hero').waitFor({ state: 'visible', timeout: 10000 });
					const text = await app.page.locator('main').innerText();
					assert.equal(/Luxmc Plus|Plus ou Pro|Plus or Pro|GIFs no perfil|Profile and folder GIFs/i.test(text), false);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},

		{
			id: 'F4-B1',
			tier: 2,
			feature: 'F4',
			name: 'Broken custom icon falls back cleanly to non-pixelated crisp grass_block at rest',
			fn: async (browser) => {
				const app = await openAppPage(browser, {
					baseUrl,
					route: '/',
					profiles: [
						{
							id: 'inst-broken-icon',
							name: 'Broken Icon Test',
							icon: 'data:image/png;base64,INVALID',
							mcVersion: '1.21.4',
							loader: 'vanilla',
							loaderVersion: null,
							javaPath: null,
							jvmArgs: null,
							resolutionW: 1920,
							resolutionH: 1080,
							fullscreen: false,
							gameDir: 'D:\\Luxmc-official\\.mock-instances\\broken',
							createdAt: '2026-10-01T10:00:00Z',
							updatedAt: '2026-10-01T10:00:00Z',
							favorite: false,
							notes: null,
							lastPlayed: null,
							launchCount: 0,
							modCount: 0,
							diskUsage: 1000,
							ramMb: 4096,
							instanceGroup: null
						}
					]
				});
				try {
					await app.page.waitForTimeout(350);
					const imgs = await inspectImagesAtRest(app.page, '.home-instance-icon img');
					assert.ok(imgs.length >= 1);
					for (const img of imgs) {
						assert.ok(img.complete && img.naturalWidth > 0, 'Fallback icon did not load');
						assert.notEqual(img.imageRendering, 'pixelated', 'Fallback grass_block has pixelated rendering');
						assert.ok(img.opacity >= 0.9, `Fallback icon dimmed: ${img.opacity}`);
					}
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F4-B2',
			tier: 2,
			feature: 'F4',
			name: 'Square logo artwork used on Instance card cover stays >= 0.9 opacity at rest',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances' });
				try {
					const imgs = await inspectImagesAtRest(app.page, '.instance-card-artwork, .instance-library-card img');
					assert.ok(imgs.length >= 1);
					for (const img of imgs) {
						assert.ok(img.opacity >= 0.9, `Square logo banner dimmed to ${img.opacity} at rest`);
					}
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F4-B3',
			tier: 2,
			feature: 'F4',
			name: 'Narrow 960x800 viewport preserves >= 40px crisp icons at rest on Home',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/', viewport: { width: 960, height: 800 } });
				try {
					const imgs = await inspectImagesAtRest(app.page, '.home-instance-icon img');
					for (const img of imgs) {
						assert.ok(img.width >= 40 && img.height >= 40, `Icon collapsed at narrow viewport: ${img.width}x${img.height}`);
						assert.notEqual(img.imageRendering, 'pixelated');
						assert.ok(img.opacity >= 0.9);
					}
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F4-B4',
			tier: 2,
			feature: 'F4',
			name: 'Spanish locale Home library icons remain crisp and unblurred at rest',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/', locale: 'es' });
				try {
					const imgs = await inspectImagesAtRest(app.page, '.home-instance-icon img');
					for (const img of imgs) {
						assert.equal(/blur\(/i.test(img.filter), false);
						assert.notEqual(img.imageRendering, 'pixelated');
						assert.ok(img.opacity >= 0.9);
					}
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F4-B5',
			tier: 2,
			feature: 'F4',
			name: 'Scrolling Home library reveals lower cards with full clarity without hover',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/' });
				try {
					await app.page.evaluate(() => window.scrollTo(0, document.body.scrollHeight));
					await app.page.waitForTimeout(200);
					const imgs = await inspectImagesAtRest(app.page, '.home-instance-icon img');
					for (const img of imgs) {
						assert.ok(img.opacity >= 0.9, `Lower library card icon dimmed: ${img.opacity}`);
						assert.notEqual(img.imageRendering, 'pixelated');
					}
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},

		{
			id: 'F5-B1',
			tier: 2,
			feature: 'F5',
			name: 'Already-installed mod shows disabled Installed CTA with zero ArrowUpRight',
			fn: async (browser) => {
				const app = await openAppPage(browser, {
					baseUrl,
					route: '/mods?type=mod',
					installedMods: [
						{
							profileId: 'inst-vanilla',
							projectId: 'AANobbMI',
							versionId: 'ver-1',
							fileName: 'sodium.jar',
							sha1: '0000',
							source: 'modrinth',
							installedAt: '2026-11-01T00:00:00Z'
						}
					]
				});
				try {
					const installedBtn = app.page.locator('button[aria-label*="Sodium"]').first();
					await installedBtn.waitFor({ state: 'visible', timeout: 10000 });
					assert.equal(await installedBtn.isDisabled(), true, 'Already installed mod CTA should be disabled');
					assert.equal(await installedBtn.locator('.lucide-arrow-up-right').count(), 0);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F5-B2',
			tier: 2,
			feature: 'F5',
			name: 'Modpack with ultra-long title preserves unclipped upgraded Install CTA',
			fn: async (browser) => {
				const app = await openAppPage(browser, {
					baseUrl,
					route: '/mods',
					catalogItems: [
						{
							slug: 'ultra-long-pack',
							title: 'Extraordinarily Long Modpack Title That Wraps Across Two Lines And Tests CTA Overflow',
							description: 'Long description boundary test item.',
							downloads: 12000,
							iconUrl: '/modpack_fo_icon.png',
							bannerUrl: '/modpack_fo.webp',
							author: 'tester',
							categories: ['fabric'],
							versions: ['1.21.4'],
							source: 'modrinth',
							sourceId: 'LONG1'
						}
					]
				});
				try {
					const card = app.page.locator('.catalog-card').first();
					await card.waitFor({ state: 'visible', timeout: 10000 });
					const cardBox = (await getBoxes(card))[0];
					const btn = card.locator('.catalog-install, button[aria-label^="Instalar:"], button[aria-label^="Install:"]').first();
					const btnBox = (await getBoxes(btn))[0];
					assert.ok(btnBox.right <= cardBox.right + 1);
					assert.ok(btnBox.bottom <= cardBox.bottom + 1);
					assert.equal(await btn.locator('.lucide-arrow-up-right').count(), 0);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F5-B3',
			tier: 2,
			feature: 'F5',
			name: 'English locale Mods Install CTA contains zero ArrowUpRight or arrow symbol',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/mods', locale: 'en' });
				try {
					const btn = app.page.locator('.catalog-install, button[aria-label^="Install:"]').first();
					await btn.waitFor({ state: 'visible', timeout: 10000 });
					const text = await btn.innerText();
					assert.equal(text.includes('\u2197'), false);
					assert.equal(await btn.locator('.lucide-arrow-up-right').count(), 0);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F5-B4',
			tier: 2,
			feature: 'F5',
			name: 'Narrow 960x800 viewport preserves >= 34px unobstructed Mods Install CTA',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/mods', viewport: { width: 960, height: 800 } });
				try {
					const btn = app.page.locator('.catalog-install, button[aria-label^="Instalar:"], button[aria-label^="Install:"]').first();
					await btn.waitFor({ state: 'visible', timeout: 10000 });
					const box = (await getBoxes(btn))[0];
					assert.ok(box.height >= 34);
					const hit = await checkElementUnobstructed(btn);
					assert.ok(hit.ok, `Install CTA obstructed at 960x800 by ${hit.hitTag}`);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F5-B5',
			tier: 2,
			feature: 'F5',
			name: 'mods_versions failure on Install CTA click handles error gracefully with 0 uncaught pageerrors',
			fn: async (browser) => {
				const app = await openAppPage(browser, {
					baseUrl,
					route: '/mods?type=mod',
					faults: { mods_versions: { message: 'Simulated catalog timeout' } }
				});
				try {
					const btn = app.page.locator('.catalog-install, button[aria-label^="Instalar:"], button[aria-label^="Install:"]').first();
					await btn.waitFor({ state: 'visible', timeout: 10000 });
					await btn.click();
					const picker = app.page.locator('[role="dialog"]').first();
					if ((await picker.count()) > 0 && (await picker.isVisible())) {
						await picker.locator('button').filter({ hasText: /Instalar|Install|Confirmar|Confirm/i }).last().click();
					}
					await app.page.waitForTimeout(350);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},

		{
			id: 'F6-B1',
			tier: 2,
			feature: 'F6',
			name: 'Mods Minimal (compact) + List rows combination preserves unclipped row height and Install CTA',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/mods' });
				try {
					await app.page.locator('button[aria-label="Mínimo"], button[aria-label="Minimal"]').first().click();
					await app.page.locator('button[aria-label="Visualização em linhas"], button[aria-label="List rows"]').first().click();
					await app.page.waitForTimeout(350);
					const rows = app.page.locator('.catalog-result-row');
					const metrics = await rows.evaluateAll((els) =>
						els.map((r) => {
							const rr = r.getBoundingClientRect();
							const btn = r.querySelector('.catalog-install, button[aria-label^="Instalar:"], button[aria-label^="Install:"]');
							const br = btn ? btn.getBoundingClientRect() : null;
							return { rowBottom: rr.bottom, rowHeight: rr.height, btnBottom: br ? br.bottom : 0 };
						})
					);
					assert.ok(metrics.length >= 1);
					for (const m of metrics) {
						assert.ok(m.btnBottom <= m.rowBottom + 2, `Compact row clipped Install CTA (${m.btnBottom} > ${m.rowBottom})`);
					}
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F6-B2',
			tier: 2,
			feature: 'F6',
			name: 'Mods Large + List rows combination avoids row overlap and squashed banners',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/mods' });
				try {
					await app.page.locator('button[aria-label="Grande"], button[aria-label="Large"]').first().click();
					await app.page.locator('button[aria-label="Visualização em linhas"], button[aria-label="List rows"]').first().click();
					await app.page.waitForTimeout(350);
					const boxes = await getBoxes(app.page.locator('.catalog-card'));
					for (let i = 0; i < boxes.length - 1; i += 1) {
						assert.ok(boxes[i + 1].top >= boxes[i].bottom - 1, `Large row ${i + 1} overlaps row ${i}`);
					}
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F6-B3',
			tier: 2,
			feature: 'F6',
			name: 'Mods list row with null bannerUrl and null iconUrl renders clean compact fallback icon',
			fn: async (browser) => {
				const app = await openAppPage(browser, {
					baseUrl,
					route: '/mods',
					catalogItems: [
						{
							slug: 'no-art',
							title: 'No Artwork Pack',
							description: 'Item missing banner and icon URLs.',
							downloads: 500,
							iconUrl: null,
							bannerUrl: null,
							author: 'anon',
							categories: ['fabric'],
							versions: ['1.21.4'],
							source: 'modrinth',
							sourceId: 'NOART1'
						}
					]
				});
				try {
					await app.page.locator('button[aria-label="Visualização em linhas"], button[aria-label="List rows"]').first().click();
					await app.page.waitForTimeout(350);
					const card = app.page.locator('.catalog-card').first();
					const box = (await getBoxes(card))[0];
					assert.ok(box.height >= 72 && box.height <= 220, `Fallback row height ${box.height} out of bounds`);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F6-B4',
			tier: 2,
			feature: 'F6',
			name: 'Mods list row with ultra-long description keeps Install CTA inside row bounds',
			fn: async (browser) => {
				const app = await openAppPage(browser, {
					baseUrl,
					route: '/mods',
					catalogItems: [
						{
							slug: 'long-desc',
							title: 'Long Description Modpack',
							description: 'A'.repeat(240),
							downloads: 99999,
							iconUrl: '/modpack_fo_icon.png',
							bannerUrl: '/modpack_fo.webp',
							author: 'tester',
							categories: ['fabric'],
							versions: ['1.21.4'],
							source: 'modrinth',
							sourceId: 'LDESC1'
						}
					]
				});
				try {
					await app.page.locator('button[aria-label="Visualização em linhas"], button[aria-label="List rows"]').first().click();
					await app.page.waitForTimeout(350);
					const row = app.page.locator('.catalog-card').first();
					const rowBox = (await getBoxes(row))[0];
					const btnBox = (await getBoxes(row.locator('.catalog-install, button[aria-label^="Instalar:"], button[aria-label^="Install:"]').first()))[0];
					assert.ok(btnBox.bottom <= rowBox.bottom + 2);
					assert.ok(btnBox.right <= rowBox.right + 2);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F6-B5',
			tier: 2,
			feature: 'F6',
			name: 'Narrow 960x800 Mods list view has zero horizontal overflow and unobstructed Install CTA',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/mods', viewport: { width: 960, height: 800 } });
				try {
					await app.page.locator('button[aria-label="Visualização em linhas"], button[aria-label="List rows"]').first().click();
					await app.page.waitForTimeout(350);
					const overflow = await app.page.evaluate(() => ({
						scrollWidth: document.documentElement.scrollWidth,
						clientWidth: document.documentElement.clientWidth
					}));
					assert.ok(overflow.scrollWidth <= overflow.clientWidth + 1, 'Horizontal overflow in narrow Mods list view');
					const btn = app.page.locator('.catalog-card').first().locator('.catalog-install, button[aria-label^="Instalar:"], button[aria-label^="Install:"]').first();
					const hit = await checkElementUnobstructed(btn);
					assert.ok(hit.ok, `Install button obstructed at 960x800: ${hit.hitTag}`);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},

		{
			id: 'F7-B1',
			tier: 2,
			feature: 'F7',
			name: 'loaders_versions error displays alert with Retry button and recovers on retry',
			fn: async (browser) => {
				const app = await openAppPage(browser, {
					baseUrl,
					route: '/instances',
					faults: { loaders_versions: { message: 'Temporary loader API outage', once: true } }
				});
				try {
					const dialog = await openCreateJavaModal(app.page);
					await dialog.getByRole('button', { name: /^Fabric/i }).first().click();
					await app.page.waitForTimeout(250);
					const alert = dialog.locator('[role="alert"]').first();
					await alert.waitFor({ state: 'visible', timeout: 5000 });
					await dialog.getByRole('button', { name: /Tentar novamente|Retry/i }).first().click();
					await app.page.waitForTimeout(300);
					const opts = await dialog.locator('select option, [role="option"]').allTextContents();
					assert.ok(opts.some((t) => /0\.16\.10/.test(t)), 'Expected concrete Fabric version after retry');
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F7-B2',
			tier: 2,
			feature: 'F7',
			name: 'Quilt loader filters or surfaces supportedGameVersions compatibility helper cleanly',
			fn: async (browser) => {
				const app = await openAppPage(browser, {
					baseUrl,
					route: '/instances',
					loaderVersions: {
						fabric: { versions: [{ id: '0.16.10', stable: true }], supportedGameVersions: null },
						quilt: { versions: [], supportedGameVersions: ['1.21.1', '1.20.1'] },
						neoforge: { versions: [{ id: '21.4.158', stable: true }], supportedGameVersions: null },
						forge: { versions: [{ id: '54.1.0', stable: true }], supportedGameVersions: null }
					}
				});
				try {
					const dialog = await openCreateJavaModal(app.page);
					await dialog.getByRole('button', { name: /^Quilt/i }).first().click();
					await app.page.waitForTimeout(300);
					const status = dialog.locator('[role="status"]').first();
					await status.waitFor({ state: 'visible', timeout: 5000 });
					assert.ok((await status.innerText()).length > 0);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F7-B3',
			tier: 2,
			feature: 'F7',
			name: 'Switching Fabric -> Quilt -> Vanilla hides loader versions and restores Vanilla logo',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances' });
				try {
					const dialog = await openCreateJavaModal(app.page);
					await dialog.getByRole('button', { name: /^Fabric/i }).first().click();
					await app.page.waitForTimeout(200);
					await dialog.getByRole('button', { name: /^Quilt/i }).first().click();
					await app.page.waitForTimeout(200);
					await dialog.getByRole('button', { name: /^Vanilla/i }).first().click();
					await app.page.waitForTimeout(200);
					const pedestalSrc = (await dialog.locator('.instance-icon-pedestal img, [data-testid="instance-loader-preview"] img').first().getAttribute('src')) || '';
					assert.ok(pedestalSrc.includes('grass_block'), `Expected Vanilla logo restored, got ${pedestalSrc}`);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F7-B4',
			tier: 2,
			feature: 'F7',
			name: 'Empty loaderVersions response does not crash CreateInstanceModal',
			fn: async (browser) => {
				const app = await openAppPage(browser, {
					baseUrl,
					route: '/instances',
					loaderVersions: {
						fabric: { versions: [], supportedGameVersions: null },
						quilt: { versions: [], supportedGameVersions: null },
						neoforge: { versions: [], supportedGameVersions: null },
						forge: { versions: [], supportedGameVersions: null }
					}
				});
				try {
					const dialog = await openCreateJavaModal(app.page);
					await dialog.getByRole('button', { name: /^Fabric/i }).first().click();
					await app.page.waitForTimeout(250);
					assert.equal(await dialog.isVisible(), true);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F7-B5',
			tier: 2,
			feature: 'F7',
			name: 'Whitespace-only Java instance name cannot submit profiles_create',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances' });
				try {
					const dialog = await openCreateJavaModal(app.page);
					await dialog.locator('#instance-name').fill('   ');
					const submit = dialog.getByRole('button', { name: /Criar Instância|Create Instance/i }).last();
					if (await submit.isEnabled()) {
						await submit.click();
						await app.page.waitForTimeout(200);
					}
					const calls = await getIpcCalls(app.page, 'profiles_create');
					assert.equal(calls.length, 0, 'Empty whitespace name should not trigger profiles_create');
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},

		{
			id: 'F8-B1',
			tier: 2,
			feature: 'F8',
			name: 'Unsupported platform (bedrock_state.supported=false) shows graceful Windows-only status notice',
			fn: async (browser) => {
				const app = await openAppPage(browser, {
					baseUrl,
					route: '/instances',
					bedrock: { provider: null, installations: [], instances: [], warning: null, supported: false }
				});
				try {
					const dialog = await openCreateBedrockModal(app.page);
					const status = dialog.locator('[role="status"]').first();
					await status.waitFor({ state: 'visible', timeout: 5000 });
					assert.ok(/Windows/i.test(await status.innerText()));
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F8-B2',
			tier: 2,
			feature: 'F8',
			name: 'Empty bedrock_versions catalog displays clean empty state without crashing',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances', bedrockVersions: [] });
				try {
					const dialog = await openCreateBedrockModal(app.page);
					const text = await dialog.innerText();
					assert.ok(/Não há versões|No versions/i.test(text));
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F8-B3',
			tier: 2,
			feature: 'F8',
			name: 'Non-matching Bedrock search query shows empty message while keeping MSA notice visible',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances' });
				try {
					const dialog = await openCreateBedrockModal(app.page);
					const searchInput = dialog.locator('input[aria-label*="Buscar versão Bedrock"], input[aria-label*="Search Bedrock"]').first();
					await searchInput.fill('99.99.99');
					await app.page.waitForTimeout(150);
					assert.equal(await dialog.locator('[role="option"]').count(), 0);
					const dialogText = await dialog.innerText();
					assert.ok(/(?:conta.*microsoft.*obrigat|official microsoft account.*mandatory|microsoft account.*required|conta oficial da microsoft)/i.test(dialogText));
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F8-B4',
			tier: 2,
			feature: 'F8',
			name: 'bedrock_versions error surfaces role=alert cleanly without uncaught pageerror',
			fn: async (browser) => {
				const app = await openAppPage(browser, {
					baseUrl,
					route: '/instances',
					faults: { bedrock_versions: { message: 'Catalog network error' } }
				});
				try {
					const dialog = await openCreateBedrockModal(app.page);
					const alert = dialog.locator('[role="alert"]').first();
					await alert.waitFor({ state: 'visible', timeout: 5000 });
					assert.ok((await alert.innerText()).includes('Catalog network error'));
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F8-B5',
			tier: 2,
			feature: 'F8',
			name: 'Bedrock MSA mandatory notice stays readable (>= 12px) and unclipped at 960x800',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/instances', viewport: { width: 960, height: 800 } });
				try {
					const dialog = await openCreateBedrockModal(app.page);
					const dialogBox = (await getBoxes(dialog))[0];
					assert.ok(dialogBox.width <= 960);
					const noticeFont = await dialog.evaluate(() => {
						const re = /(?:conta.*microsoft.*obrigat|official microsoft account.*mandatory|microsoft account.*required|conta oficial da microsoft)/i;
						const el = Array.from(document.querySelectorAll('[role="dialog"] *')).find((n) => re.test(n.textContent || '') && n.children.length <= 2);
						return el ? parseFloat(window.getComputedStyle(el).fontSize || '0') : 0;
					});
					assert.ok(noticeFont >= 12, `MSA notice font ${noticeFont}px < 12px`);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},

		{
			id: 'F9-B1',
			tier: 2,
			feature: 'F9',
			name: 'Ctrl+K does not open Command Palette when logged out (account=null)',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/', loggedIn: false });
				try {
					await app.page.keyboard.press('Control+k');
					await app.page.waitForTimeout(200);
					assert.equal(await app.page.locator('[role="dialog"]').count(), 0);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F9-B2',
			tier: 2,
			feature: 'F9',
			name: 'Unmatched Ctrl+K query shows clean empty or Mod search fallback without crashing',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/' });
				try {
					await app.page.keyboard.press('Control+k');
					const dialog = app.page.locator('[role="dialog"]').first();
					await dialog.waitFor({ state: 'visible', timeout: 5000 });
					await dialog.locator('input').first().fill('zzz_nonexistent_query_999');
					await app.page.waitForTimeout(150);
					assert.equal(await dialog.isVisible(), true);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F9-B3',
			tier: 2,
			feature: 'F9',
			name: 'Special HTML/XSS characters in Ctrl+K query are safely escaped without script execution',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/' });
				try {
					await app.page.evaluate(() => {
						window.__XSS_FIRED__ = false;
					});
					await app.page.keyboard.press('Control+k');
					const dialog = app.page.locator('[role="dialog"]').first();
					await dialog.waitFor({ state: 'visible', timeout: 5000 });
					await dialog.locator('input').first().fill('<img src=x onerror="window.__XSS_FIRED__=true">&"\'');
					await app.page.waitForTimeout(200);
					assert.equal(await app.page.evaluate(() => window.__XSS_FIRED__), false);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F9-B4',
			tier: 2,
			feature: 'F9',
			name: 'Ctrl+K still displays Bedrock instances when Java profiles list is empty',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/', profiles: [] });
				try {
					await app.page.keyboard.press('Control+k');
					const dialog = app.page.locator('[role="dialog"]').first();
					await dialog.waitFor({ state: 'visible', timeout: 5000 });
					assert.ok(/Bedrock Survival/i.test(await dialog.innerText()), 'Expected Bedrock instance in Ctrl+K even when Java list is empty');
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F9-B5',
			tier: 2,
			feature: 'F9',
			name: 'Rapid Ctrl+K open/Escape/reopen cycles maintain clean state and zero errors',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/' });
				try {
					for (let i = 0; i < 3; i += 1) {
						await app.page.keyboard.press('Control+k');
						await app.page.locator('[role="dialog"]').first().waitFor({ state: 'visible', timeout: 5000 });
						await app.page.keyboard.press('Escape');
						await app.page.locator('[role="dialog"]').first().waitFor({ state: 'hidden', timeout: 5000 });
					}
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},

		{
			id: 'F10-B1',
			tier: 2,
			feature: 'F10',
			name: 'Invalid JVM argument triggers jvm_args_validate rejection warning cleanly',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/settings' });
				try {
					await app.page.locator('#settings-tab-java').click();
					await app.page.waitForTimeout(200);
					const jvmInput = app.page.locator('input[placeholder*="-XX"], input[aria-label*="JVM"], textarea[aria-label*="JVM"]').first();
					await jvmInput.fill('-XX:+BrokenFlag');
					await jvmInput.dispatchEvent('change');
					await app.page.waitForTimeout(400);
					const calls = await getIpcCalls(app.page, 'jvm_args_validate');
					assert.ok(calls.length >= 1, 'Expected jvm_args_validate IPC call');
					const tabText = await app.page.locator('[role="tabpanel"]').innerText();
					assert.ok(/BrokenFlag|UseG1GC|inválid|invalid|rejeitad|rejected/i.test(tabText), 'Expected validation warning in Java tab');
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F10-B2',
			tier: 2,
			feature: 'F10',
			name: 'minRamMb cannot persist greater than maxRamMb without clamping or guard',
			fn: async (browser) => {
				const app = await openAppPage(browser, {
					baseUrl,
					route: '/settings',
					settings: { minRamMb: 1024, maxRamMb: 2048 }
				});
				try {
					await app.page.locator('#settings-tab-java').click();
					await app.page.waitForTimeout(200);
					const minInput = app.page.locator('[role="tabpanel"] input[type="number"], [role="tabpanel"] input[type="range"]').first();
					assert.ok((await minInput.count()) >= 1);
					await minInput.fill('8192');
					await minInput.dispatchEvent('change');
					await app.page.waitForTimeout(650);
					const calls = await getIpcCalls(app.page, 'settings_set');
					if (calls.length > 0) {
						const last = calls[calls.length - 1].args?.value;
						assert.ok((last?.minRamMb ?? 0) <= (last?.maxRamMb ?? 8192), 'minRamMb exceeded maxRamMb in persisted settings');
					}
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F10-B3',
			tier: 2,
			feature: 'F10',
			name: 'Settings across all 12 tabs have zero horizontal overflow at narrow 960x800 viewport',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/settings', viewport: { width: 960, height: 800 } });
				try {
					const tabs = app.page.locator('[role="tab"]');
					const count = await tabs.count();
					for (let i = 0; i < count; i += 1) {
						await tabs.nth(i).click();
						await app.page.waitForTimeout(80);
						const overflow = await app.page.evaluate(() => ({
							scrollWidth: document.documentElement.scrollWidth,
							clientWidth: document.documentElement.clientWidth
						}));
						assert.ok(overflow.scrollWidth <= overflow.clientWidth + 1, `Tab ${i} overflow at 960px`);
					}
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F10-B4',
			tier: 2,
			feature: 'F10',
			name: 'backupLimitGb stays within valid numeric bounds when autoBackup is enabled',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/settings' });
				try {
					await app.page.locator('#settings-tab-runtime').click();
					await app.page.waitForTimeout(200);
					const limitInput = app.page.locator('[role="tabpanel"] input[type="number"]').first();
					assert.ok((await limitInput.count()) >= 1, 'Expected backupLimitGb numeric input in Storage/Runtime tab');
					const minAttr = Number((await limitInput.getAttribute('min')) || '1');
					assert.ok(minAttr >= 1, `Expected backupLimitGb min >= 1, got ${minAttr}`);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F10-B5',
			tier: 2,
			feature: 'F10',
			name: 'settings_set failure does not trigger uncaught pageerror',
			fn: async (browser) => {
				const app = await openAppPage(browser, {
					baseUrl,
					route: '/settings',
					faults: { settings_set: { message: 'Disk full during save' } }
				});
				try {
					await app.page.locator('#settings-tab-catalog').click();
					await app.page.waitForTimeout(200);
					const select = app.page.locator('[role="tabpanel"] select').first();
					if ((await select.count()) > 0) {
						await select.selectOption({ index: 0 });
						await app.page.waitForTimeout(650);
					}
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},

		{
			id: 'F11-B1',
			tier: 2,
			feature: 'F11',
			name: 'src-tauri/src/main.rs has zero leftover worker_threads(2) or max_blocking_threads(2)',
			fn: async () => {
				const mainRs = readRepoFile('src-tauri/src/main.rs');
				assert.equal(/\.worker_threads\(\s*2\s*\)/.test(mainRs), false);
				assert.equal(/\.max_blocking_threads\(\s*2\s*\)/.test(mainRs), false);
			}
		},
		{
			id: 'F11-B2',
			tier: 2,
			feature: 'F11',
			name: 'src-tauri/src/main.rs Tokio runtime configuration is balanced and clean',
			fn: async () => {
				const mainRs = readRepoFile('src-tauri/src/main.rs');
				assert.ok(/tokio::runtime::Builder::new_multi_thread\(\)/.test(mainRs));
				assert.ok(/\.worker_threads\(\s*3\s*\)/.test(mainRs));
				assert.ok(/\.max_blocking_threads\(\s*3\s*\)/.test(mainRs));
			}
		},
		{
			id: 'F11-B3',
			tier: 2,
			feature: 'F11',
			name: 'Quilt loader handles missing game versions safely without panicking on empty lists',
			fn: async () => {
				const quiltRs = readRepoFile('src-tauri/src/core/loaders/quilt.rs');
				assert.equal(/\.unwrap\(\)/.test(quiltRs), false, 'quilt.rs should avoid panicking .unwrap()');
			}
		},
		{
			id: 'F11-B4',
			tier: 2,
			feature: 'F11',
			name: 'commands/content_icons.rs handles empty file lists cleanly without redundant DB trips',
			fn: async () => {
				const iconsRs = readRepoFile('src-tauri/src/commands/content_icons.rs');
				assert.ok(/is_empty\(\)/.test(iconsRs), 'content_icons.rs should early-return on empty file lists');
			}
		},
		{
			id: 'F11-B5',
			tier: 2,
			feature: 'F11',
			name: 'core/launcher/mod.rs preserves explicit profile RAM/JVM overrides over global settings fallback',
			fn: async () => {
				const launcherRs = readRepoFile('src-tauri/src/core/launcher/mod.rs');
				assert.ok(/app_settings/.test(launcherRs), 'launcher should consult app_settings fallback');
				assert.ok(/ram_mb/.test(launcherRs), 'launcher should check profile ram_mb first');
			}
		},

		{
			id: 'F12-B1',
			tier: 2,
			feature: 'F12',
			name: 'reducedMotion=reduce + animations=false produces minimal idle rAF ticks',
			fn: async (browser) => {
				const app = await openAppPage(browser, {
					baseUrl,
					route: '/',
					reducedMotion: 'reduce',
					skipPerfOptOut: true,
					settings: { animations: false }
				});
				try {
					await app.page.waitForTimeout(500);
					const c1 = await app.page.evaluate(() => window.__E2E_RAF_COUNT__);
					await app.page.waitForTimeout(1000);
					const c2 = await app.page.evaluate(() => window.__E2E_RAF_COUNT__);
					assert.ok(c2 - c1 <= 10, `Too many idle rAF callbacks with animations off: ${c2 - c1}`);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F12-B2',
			tier: 2,
			feature: 'F12',
			name: 'Multi-route navigation cycle leaks zero duplicate versions_list timers',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/' });
				try {
					await navigateInApp(app.page, '/instances');
					await navigateInApp(app.page, '/mods');
					await navigateInApp(app.page, '/settings');
					await navigateInApp(app.page, '/');
					await clearIpcCalls(app.page);
					await app.page.evaluate(() => window.dispatchEvent(new Event('focus')));
					await app.page.waitForTimeout(250);
					const calls = await getIpcCalls(app.page, 'versions_list');
					assert.ok(calls.length <= 1, `Leaked focus listeners invoked versions_list ${calls.length} times`);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F12-B3',
			tier: 2,
			feature: 'F12',
			name: 'Switching Mods tabs and filters rapidly generates zero console or page errors',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/mods' });
				try {
					await app.page.locator('button[aria-label="Visualização em linhas"], button[aria-label="List rows"]').first().click();
					await app.page.locator('button[aria-label="Capas quadradas"], button[aria-label="Square covers"]').first().click();
					await app.page.locator('button[aria-label="Mínimo"], button[aria-label="Minimal"]').first().click();
					await app.page.locator('button[aria-label="Normal"]').first().click();
					await app.page.waitForTimeout(300);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},
		{
			id: 'F12-B4',
			tier: 2,
			feature: 'F12',
			name: 'src/app.css contains zero malformed rules or hardcoded hex in universal selectors',
			fn: async () => {
				const css = readRepoFile('src/app.css');
				const universalHex = css.match(/\*\s*\{[^}]*#[0-9a-fA-F]{3,8}/g) || [];
				assert.equal(universalHex.length, 0);
			}
		},
		{
			id: 'F12-B5',
			tier: 2,
			feature: 'F12',
			name: 'Rapid Settings tab switching executes smoothly with zero runtime errors',
			fn: async (browser) => {
				const app = await openAppPage(browser, { baseUrl, route: '/settings' });
				try {
					const tabs = app.page.locator('[role="tab"]');
					const count = await tabs.count();
					for (let i = 0; i < count; i += 1) {
						await tabs.nth(i).click();
					}
					await app.page.waitForTimeout(200);
					assertZeroRuntimeErrors(app);
				} finally {
					await app.close();
				}
			}
		},

		{
			id: 'F13-B1',
			tier: 2,
			feature: 'F13',
			name: 'Zero-comment scanner catches synthetic line and block comments while ignoring URLs',
			fn: async () => {
				const cleanUrlCode = "const u = 'https://127.0.0.1:1420';\nconst re = /https:\\/\\//;\n";
				assert.equal(findCommentsInJsSource(cleanUrlCode).length, 0);
				const dirtyCode = 'const x = 1; ' + '/' + '/ bad\n' + '/' + '* block *' + '/\n';
				assert.equal(findCommentsInJsSource(dirtyCode).length, 2);
			}
		},
		{
			id: 'F13-B2',
			tier: 2,
			feature: 'F13',
			name: 'Zero-hex scanner catches synthetic CSS hex literals while accepting clean RGB token code',
			fn: async () => {
				const clean = 'const c = "rgb(var(--fg))";';
				assert.equal(findHexLiteralsInSource(clean).length, 0);
				const sampleHex = 'const c = "' + String.fromCharCode(35) + 'ff00aa";';
				assert.equal(findHexLiteralsInSource(sampleHex).length, 1);
			}
		},
		{
			id: 'F13-B3',
			tier: 2,
			feature: 'F13',
			name: 'i18n parity validator detects missing keys and {{var}} mismatches accurately',
			fn: async () => {
				const broken = checkI18nParity({
					en: { a: 'Hello {{name}}' },
					'pt-BR': { a: 'Ola {{user}}' },
					es: {}
				});
				assert.equal(broken.ok, false);
				assert.ok(broken.missingKeys.length >= 1);
				assert.ok(broken.placeholderMismatches.length >= 1);
			}
		},
		{
			id: 'F13-B4',
			tier: 2,
			feature: 'F13',
			name: 'Protected files baseline list covers all 51 skins and server-manager artifacts',
			fn: async () => {
				assert.ok(Object.keys(PROTECTED_BASELINES).length >= 51);
				const check = checkProtectedFilesIntegrity();
				assert.equal(check.ok, true, `Protected files mismatch: ${JSON.stringify(check.mismatches)}`);
			}
		},
		{
			id: 'F13-B5',
			tier: 2,
			feature: 'F13',
			name: 'Every protected file baseline contains valid 64-char SHA-256 hex digest and non-zero byte size',
			fn: async () => {
				for (const [rel, meta] of Object.entries(PROTECTED_BASELINES)) {
					assert.ok(/^[a-f0-9]{64}$/.test(meta.sha256), `Invalid SHA-256 for ${rel}`);
					assert.ok(meta.size > 0, `Invalid size for ${rel}`);
				}
			}
		}
	];
}
