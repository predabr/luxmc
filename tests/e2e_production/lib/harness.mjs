import fs from 'node:fs';
import path from 'node:path';
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { chromium } from 'playwright-core';
import { ROOT_DIR } from './contracts.mjs';

export const DEFAULT_BASE_URL = process.env.LUXMC_BROWSER_BASE_URL || process.env.LUXMC_BASE_URL || 'http://127.0.0.1:1420';
export const DEFAULT_EXECUTABLE = process.env.LUXMC_CHROMIUM_EXECUTABLE || 'C:\\Program Files (x86)\\Microsoft\\EdgeCore\\158.0.4370.33\\msedge.exe';

const PNG_1X1 = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=', 'base64');

let cachedDictionaries = null;

export function loadLocaleDictionaries() {
	if (cachedDictionaries) return cachedDictionaries;
	cachedDictionaries = {
		en: JSON.parse(fs.readFileSync(path.join(ROOT_DIR, 'src/lib/i18n/en.json'), 'utf8')),
		'pt-BR': JSON.parse(fs.readFileSync(path.join(ROOT_DIR, 'src/lib/i18n/pt-BR.json'), 'utf8')),
		es: JSON.parse(fs.readFileSync(path.join(ROOT_DIR, 'src/lib/i18n/es.json'), 'utf8'))
	};
	return cachedDictionaries;
}

export function tKey(locale, keyPath, vars = {}) {
	const dicts = loadLocaleDictionaries();
	const dict = dicts[locale] || dicts['pt-BR'];
	let cur = dict;
	for (const part of keyPath.split('.')) {
		if (cur && typeof cur === 'object' && part in cur) cur = cur[part];
		else return keyPath;
	}
	let text = String(cur);
	for (const [k, v] of Object.entries(vars)) {
		text = text.replaceAll(`{{${k}}}`, String(v)).replaceAll(`{${k}}`, String(v));
	}
	return text;
}

export async function isServerReady(baseUrl) {
	try {
		const res = await fetch(baseUrl);
		return res.ok;
	} catch {
		return false;
	}
}

export async function ensureViteServer(baseUrl = DEFAULT_BASE_URL) {
	if (await isServerReady(baseUrl)) {
		return {
			baseUrl,
			owned: false,
			close: async () => {}
		};
	}

	const parsed = new URL(baseUrl);
	const host = parsed.hostname || '127.0.0.1';
	const port = parsed.port || '1420';
	const child = spawn(
		process.execPath,
		['node_modules/vite/bin/vite.js', '--mode', 'browser-test', '--host', host, '--port', port],
		{ cwd: ROOT_DIR, stdio: 'pipe', windowsHide: true }
	);

	let stderr = '';
	child.stderr?.on('data', (chunk) => {
		stderr += chunk.toString();
	});

	for (let i = 0; i < 300; i += 1) {
		if (await isServerReady(baseUrl)) {
			return {
				baseUrl,
				owned: true,
				close: async () => {
					if (!child.killed) {
						child.kill();
					}
				}
			};
		}
		if (child.exitCode !== null) {
			throw new Error(`Vite exited early with code ${child.exitCode}: ${stderr}`);
		}
		await new Promise((r) => setTimeout(r, 200));
	}

	child.kill();
	throw new Error(`Timed out waiting for Vite server at ${baseUrl}`);
}

export async function launchBrowser() {
	const executablePath = fs.existsSync(DEFAULT_EXECUTABLE) ? DEFAULT_EXECUTABLE : undefined;
	return chromium.launch({
		headless: true,
		executablePath
	});
}

export function createDefaultFixtures(overrides = {}) {
	const account = overrides.loggedIn === false
		? null
		: overrides.account || {
			id: 'ms_test_1',
			username: 'LuxTester',
			uuid: '11111111-1111-4111-8111-111111111111',
			accessToken: 'tok_mock',
			refreshToken: 'ref_mock',
			expiresAt: null,
			createdAt: '2026-01-01T00:00:00Z',
			updatedAt: '2026-01-01T00:00:00Z',
			skinUrl: null,
			skinVariant: 'classic',
			capeUrl: null
		};

	const profiles = overrides.profiles || [
		{
			id: 'inst-vanilla',
			name: 'Vanilla Survival',
			icon: '/grass_block.png',
			mcVersion: '1.21.4',
			loader: 'vanilla',
			loaderVersion: null,
			javaPath: null,
			jvmArgs: null,
			resolutionW: 1920,
			resolutionH: 1080,
			fullscreen: false,
			gameDir: 'D:\\Luxmc-official\\.mock-instances\\inst-vanilla',
			createdAt: '2026-10-01T10:00:00Z',
			updatedAt: '2026-11-26T18:00:00Z',
			favorite: true,
			notes: null,
			lastPlayed: '2026-11-26T18:00:00Z',
			launchCount: 12,
			modCount: 0,
			diskUsage: 420000000,
			ramMb: 4096,
			instanceGroup: null
		},
		{
			id: 'inst-fabric',
			name: 'Fabric Optimized',
			icon: '/modpack_fo_icon.png',
			mcVersion: '1.21.4',
			loader: 'fabric',
			loaderVersion: '0.16.10',
			javaPath: null,
			jvmArgs: null,
			resolutionW: 1920,
			resolutionH: 1080,
			fullscreen: false,
			gameDir: 'D:\\Luxmc-official\\.mock-instances\\inst-fabric',
			createdAt: '2026-10-02T10:00:00Z',
			updatedAt: '2026-11-25T15:00:00Z',
			favorite: false,
			notes: null,
			lastPlayed: '2026-11-25T15:00:00Z',
			launchCount: 7,
			modCount: 24,
			diskUsage: 680000000,
			ramMb: 4096,
			instanceGroup: 'Modded'
		},
		{
			id: 'inst-quilt',
			name: 'Quilt Studio',
			icon: '/grass_block.png',
			mcVersion: '1.21.1',
			loader: 'quilt',
			loaderVersion: '0.28.1',
			javaPath: null,
			jvmArgs: null,
			resolutionW: 1920,
			resolutionH: 1080,
			fullscreen: false,
			gameDir: 'D:\\Luxmc-official\\.mock-instances\\inst-quilt',
			createdAt: '2026-10-03T10:00:00Z',
			updatedAt: '2026-11-20T12:00:00Z',
			favorite: false,
			notes: null,
			lastPlayed: '2026-11-20T12:00:00Z',
			launchCount: 3,
			modCount: 9,
			diskUsage: 510000000,
			ramMb: 4096,
			instanceGroup: 'Modded'
		},
		{
			id: 'inst-neoforge',
			name: 'NeoForge Craft',
			icon: '/modpack_bmc_icon.webp',
			mcVersion: '1.21.1',
			loader: 'neoforge',
			loaderVersion: '21.4.158',
			javaPath: null,
			jvmArgs: null,
			resolutionW: 1920,
			resolutionH: 1080,
			fullscreen: false,
			gameDir: 'D:\\Luxmc-official\\.mock-instances\\inst-neoforge',
			createdAt: '2026-10-04T10:00:00Z',
			updatedAt: '2026-11-18T10:00:00Z',
			favorite: false,
			notes: null,
			lastPlayed: '2026-11-18T10:00:00Z',
			launchCount: 2,
			modCount: 41,
			diskUsage: 940000000,
			ramMb: 6144,
			instanceGroup: 'Modded'
		}
	];

	const settings = {
		theme: 'default-dark',
		density: 'comfortable',
		animations: false,
		blur: false,
		sidebarPosition: 'left',
		language: overrides.locale || 'pt-BR',
		languageMode: 'manual',
		accentTheme: 'blue',
		activeProfileId: profiles[0]?.id || null,
		liveWallpaper: false,
		soundscapesEnabled: false,
		soundEnabled: false,
		discordRpc: false,
		autoCheckUpdates: false,
		catalogViewShape: 'square',
		catalogViewMode: 'grid',
		catalogPageSize: 36,
		preloadContentIcons: true,
		minRamMb: 1024,
		maxRamMb: 4096,
		autoBackup: false,
		backupLimitGb: 5,
		mangohud: false,
		hugeTlb: false,
		gamemode: false,
		concurrentDownloads: 24,
		...(overrides.settings || {})
	};

	const bedrock = overrides.bedrock || {
		provider: null,
		installations: [],
		instances: [
			{
				id: 'br-inst-1',
				name: 'Bedrock Survival',
				installationId: 'br-gdk-1',
				profileId: 'br-prof-1'
			}
		],
		warning: null,
		supported: true
	};

	const bedrockVersions = overrides.bedrockVersions || [
		{ id: 'gdk-release-1.21.70.3', version: '1.21.70.3', channel: 'release', packageType: 'GDK', packageVersion: '1.21.7003.0', urls: ['https://example.invalid/bedrock-1.21.70.3.msixvc'] },
		{ id: 'gdk-release-1.21.60.2', version: '1.21.60.2', channel: 'release', packageType: 'GDK', packageVersion: '1.21.6002.0', urls: ['https://example.invalid/bedrock-1.21.60.2.msixvc'] },
		{ id: 'uwp-prev-1.21.80.20', version: '1.21.80.20', channel: 'preview', packageType: 'UWP', packageVersion: '1.21.8020.0', urls: [] },
		{ id: 'uwp-prev-1.21.80.21', version: '1.21.80.21', channel: 'preview', packageType: 'UWP', packageVersion: '1.21.8021.0', urls: [] },
		{ id: 'uwp-beta-1.21.60.10', version: '1.21.60.10', channel: 'beta', packageType: 'UWP', packageVersion: '1.21.6010.0', urls: [] },
		{ id: 'uwp-beta-1.21.50.10', version: '1.21.50.10', channel: 'beta', packageType: 'UWP', packageVersion: '1.21.5010.0', urls: [] }
	];

	const catalogItems = overrides.catalogItems || [
		{
			slug: 'fabulously-optimized',
			title: 'Fabulously Optimized',
			description: 'A simple Minecraft modpack focusing on performance and graphics enhancements.',
			downloads: 18500000,
			iconUrl: '/modpack_fo_icon.png',
			bannerUrl: '/modpack_fo.webp',
			author: 'robotkoer',
			categories: ['optimization', 'fabric'],
			versions: ['1.21.4', '1.21.1'],
			source: 'modrinth',
			sourceId: '1KVo5zza'
		},
		{
			slug: 'sodium',
			title: 'Sodium',
			description: 'Modern rendering engine and client-side optimization mod for Minecraft.',
			downloads: 45000000,
			iconUrl: '/modpack_fo_icon.png',
			bannerUrl: '/modpack_fo.webp',
			author: 'jellysquid3',
			categories: ['optimization', 'fabric', 'neoforge'],
			versions: ['1.21.4', '1.21.1', '1.20.1'],
			source: 'modrinth',
			sourceId: 'AANobbMI'
		},
		{
			slug: 'better-mc',
			title: 'Better MC',
			description: 'Exploration, RPG dungeons, and expanded vanilla progression modpack.',
			downloads: 9400000,
			iconUrl: '/modpack_bmc_icon.webp',
			bannerUrl: '/modpack_better_mc.webp',
			author: 'LunaPixelStudios',
			categories: ['adventure', 'forge', 'neoforge'],
			versions: ['1.21.1', '1.20.1'],
			source: 'curseforge',
			sourceId: '496030'
		},
		{
			slug: 'cobblemon-official',
			title: 'Cobblemon Official Modpack',
			description: 'Catch, battle, and explore across biomes with seamless Fabric performance.',
			downloads: 6200000,
			iconUrl: '/modpack_cobblemon_icon.png',
			bannerUrl: '/modpack_cobblemon.webp',
			author: 'Cobblemon',
			categories: ['adventure', 'fabric'],
			versions: ['1.21.1'],
			source: 'modrinth',
			sourceId: 'MdwFAVRL'
		}
	];

	const loaderVersions = overrides.loaderVersions || {
		fabric: {
			versions: [
				{ id: '0.16.10', stable: true },
				{ id: '0.16.9', stable: true },
				{ id: '0.17.0-beta.1', stable: false }
			],
			supportedGameVersions: null
		},
		quilt: {
			versions: [
				{ id: '0.28.1', stable: true },
				{ id: '0.28.0', stable: true },
				{ id: '0.29.0-beta.1', stable: false }
			],
			supportedGameVersions: ['1.21.4', '1.21.1', '1.20.1']
		},
		neoforge: {
			versions: [
				{ id: '21.4.158', stable: true },
				{ id: '21.4.140', stable: true },
				{ id: '21.4.159-beta', stable: false }
			],
			supportedGameVersions: null
		},
		forge: {
			versions: [
				{ id: '54.1.0', stable: true },
				{ id: '54.0.28', stable: true },
				{ id: '54.0.20', stable: false }
			],
			supportedGameVersions: null
		},
		legacyfabric: {
			versions: [{ id: '0.15.2', stable: true }],
			supportedGameVersions: ['1.8.9']
		},
		babric: {
			versions: [{ id: '0.14.25', stable: true }],
			supportedGameVersions: ['b1.7.3']
		}
	};

	const versionsList = overrides.versionsList || {
		latestRelease: '1.21.4',
		latestSnapshot: '25w10a',
		versions: [
			{ id: '1.21.4', versionType: 'release', url: '', releaseTime: '2024-12-03T00:00:00Z' },
			{ id: '1.21.1', versionType: 'release', url: '', releaseTime: '2024-08-08T00:00:00Z' },
			{ id: '1.20.1', versionType: 'release', url: '', releaseTime: '2023-06-12T00:00:00Z' },
			{ id: '1.8.9', versionType: 'release', url: '', releaseTime: '2015-12-09T00:00:00Z' },
			{ id: '25w10a', versionType: 'snapshot', url: '', releaseTime: '2025-03-05T00:00:00Z' }
		]
	};

	return {
		account,
		profiles,
		activeProfileId: overrides.activeProfileId !== undefined ? overrides.activeProfileId : profiles[0]?.id || null,
		settings,
		bedrock,
		bedrockVersions,
		catalogItems,
		loaderVersions,
		versionsList,
		installedMods: overrides.installedMods || [],
		faults: overrides.faults || {},
		newsEntries: overrides.newsEntries || [
			{
				id: 'news-1',
				title: 'Minecraft 1.21.4 Release',
				category: 'Release',
				date: '2026-11-01',
				text: 'New features and performance updates.',
				image: '/news_1.jpg',
				link: 'https://www.minecraft.net'
			}
		]
	};
}

export async function openAppPage(browser, options = {}) {
	const baseUrl = options.baseUrl || DEFAULT_BASE_URL;
	const route = options.route || '/';
	const locale = options.locale || 'pt-BR';
	const viewport = options.viewport || { width: 1440, height: 900 };
	const reducedMotion = options.reducedMotion || 'reduce';
	const fixtures = createDefaultFixtures({ ...options, locale });

	const context = await browser.newContext({
		locale: locale === 'en' ? 'en-US' : locale,
		viewport,
		reducedMotion
	});
	const page = await context.newPage();

	const pageErrors = [];
	const consoleErrors = [];
	page.on('pageerror', (err) => {
		pageErrors.push(String(err));
	});
	page.on('console', (msg) => {
		if (msg.type() === 'error') {
			consoleErrors.push(msg.text());
		}
	});

	await page.route('https://**/*', async (routeReq) => {
		const url = routeReq.request().url();
		if (/\.(png|jpg|jpeg|webp|gif)(\?|$)/i.test(url) || /mc-heads\.net|minotar\.net|crafatar\.com|textures\.minecraft\.net|launchercontent\.mojang\.com/i.test(url)) {
			await routeReq.fulfill({ status: 200, contentType: 'image/png', body: PNG_1X1 });
			return;
		}
		if (/api\.github\.com/i.test(url)) {
			await routeReq.fulfill({
				status: 200,
				contentType: 'application/json',
				body: JSON.stringify({ tag_name: 'v4.1.0', name: '4.1.0', body: '', assets: [] })
			});
			return;
		}
		if (/launchermeta\.mojang\.com/i.test(url)) {
			await routeReq.fulfill({
				status: 200,
				contentType: 'application/json',
				body: JSON.stringify({ latest: { release: '1.21.4', snapshot: '25w10a' }, versions: [] })
			});
			return;
		}
		await routeReq.fulfill({
			status: 200,
			contentType: 'application/json',
			body: '{}'
		});
	});

	await page.addInitScript((seed) => {
		try {
			localStorage.setItem('luxmc.locale', seed.locale);
			localStorage.setItem('luxmc_theme', seed.fixtures.settings.theme || 'default-dark');
			localStorage.setItem('luxmc_accent', seed.fixtures.settings.accentTheme || 'blue');
			localStorage.setItem('luxmc_sidebar_expanded', '1');
			if (!seed.skipPerfOptOut) {
				localStorage.setItem('luxmc.perfAutoOptOut', '1');
			} else {
				localStorage.removeItem('luxmc.perfAutoOptOut');
			}
			localStorage.setItem('luxmc_minecraft_news_v2', JSON.stringify({
				ts: Date.now(),
				entries: seed.fixtures.newsEntries
			}));
			if (seed.localStorageInit) {
				for (const [k, v] of Object.entries(seed.localStorageInit)) {
					localStorage.setItem(k, v);
				}
			}
		} catch {}

		window.__E2E_RAF_COUNT__ = 0;
		window.__E2E_RAF_TIMESTAMPS__ = [];
		const origRaf = window.requestAnimationFrame.bind(window);
		window.requestAnimationFrame = (cb) => {
			window.__E2E_RAF_COUNT__ += 1;
			window.__E2E_RAF_TIMESTAMPS__.push(performance.now());
			if (window.__E2E_RAF_TIMESTAMPS__.length > 2000) {
				window.__E2E_RAF_TIMESTAMPS__.shift();
			}
			return origRaf(cb);
		};

		let persistedSettings = seed.fixtures.settings;
		try {
			const rawSettings = sessionStorage.getItem('__E2E_PERSISTED_SETTINGS__');
			if (rawSettings) {
				persistedSettings = { ...persistedSettings, ...JSON.parse(rawSettings) };
			}
		} catch {}

		const state = {
			account: seed.fixtures.account,
			profiles: seed.fixtures.profiles,
			activeProfileId: seed.fixtures.activeProfileId,
			settings: persistedSettings,
			bedrock: seed.fixtures.bedrock,
			bedrockVersions: seed.fixtures.bedrockVersions,
			catalogItems: seed.fixtures.catalogItems,
			loaderVersions: seed.fixtures.loaderVersions,
			versionsList: seed.fixtures.versionsList,
			installedMods: seed.fixtures.installedMods,
			faults: seed.fixtures.faults,
			runningGame: { active: false, pid: 0, profileId: null, sessionId: null },
			storeData: {
				'settings.json': { app: persistedSettings },
				'auth.json': { current_account: seed.fixtures.account }
			},
			storeRids: new Map(),
			nextRid: 1,
			nextCallbackId: 1,
			callbacks: new Map(),
			eventListeners: new Map(),
			nextEventId: 1
		};

		window.__E2E_STATE__ = state;
		window.__IPC_CALLS__ = [];

		const emitEvent = (event, payload) => {
			const listeners = state.eventListeners.get(event) || [];
			for (const listener of listeners) {
				const fn = state.callbacks.get(listener.handler);
				if (typeof fn === 'function') {
					fn({ event, id: listener.eventId, payload });
				}
			}
		};
		window.__E2E_EMIT__ = emitEvent;

		const invoke = async (command, args = {}) => {
			window.__IPC_CALLS__.push({ command, args: JSON.parse(JSON.stringify(args || {})), at: Date.now() });

			if (state.faults && state.faults[command]) {
				const fault = state.faults[command];
				if (fault.once) {
					delete state.faults[command];
				}
				throw new Error(fault.message || `Mock failure for ${command}`);
			}

			switch (command) {
				case 'ping':
					return 'pong';
				case 'app_system_locale':
					return seed.locale;
				case 'app_data_directory':
					return 'D:\\Luxmc-official\\.mock-data';
				case 'app_open_data_directory':
				case 'app_update_environment':
					return null;
				case 'env_check':
					return { ok: true, issues: [] };
				case 'media_server_port':
					return null;
				case 'media_server_token':
					return 'mock-media-token';
				case 'get_system_specs':
					return {
						osDistro: 'Windows 11',
						kernelVersion: '10.0.22631',
						arch: 'x86_64',
						totalRamMb: 16384,
						launcherVersion: '4.1.0',
						gpuVendor: 'NVIDIA',
						gpuRenderer: 'GeForce RTX',
						gpuSupportsZink: true
					};
				case 'system_resource_sample':
					return { cpuPercent: 4.2, usedMemoryMb: 5120, totalMemoryMb: 16384, sampleMilliseconds: 100 };
				case 'network_throughput_sample':
					return { receivedBytesPerSecond: 0, transmittedBytesPerSecond: 0, sampleMilliseconds: 100 };
				case 'launcher_resource_sample':
					return { ramMb: 180, cpuPercent: 1.5, processes: 1, sampleMilliseconds: 100 };
				case 'app_init':
					return {
						devMode: true,
						tokenWarning: null,
						account: state.account,
						profiles: state.profiles,
						activeProfileId: state.activeProfileId,
						stressTest: false
					};
				case 'auth_resolve_texture':
					return 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=';
				case 'local_server_list':
					return { servers: [], active: null, states: [], warnings: [] };
				case 'deep_links_take':
					return [];
				case 'installation_queue_get':
					return [];
				case 'launch_session_status':
					if (state.runningGame.active) {
						return {
							sessionId: state.runningGame.sessionId,
							profileId: state.runningGame.profileId,
							versionId: '1.21.4',
							phase: 'opened',
							stage: 'running',
							pid: state.runningGame.pid,
							startedAt: '2026-11-27T10:00:00Z',
							updatedAt: '2026-11-27T10:00:05Z',
							elapsedSeconds: 5,
							error: null,
							exitCode: null
						};
					}
					return null;
				case 'game_launch_status':
					return { running: state.runningGame.active, windowReady: state.runningGame.active };
				case 'active_game_metrics':
					return state.runningGame.active
						? { pid: state.runningGame.pid, memoryMb: 1420, cpuPercent: 12.5, uptimeSecs: 25 }
						: null;
				case 'settings_get':
					return state.settings;
				case 'settings_set':
					if (args?.value && typeof args.value === 'object') {
						state.settings = { ...state.settings, ...args.value };
						state.storeData['settings.json'].app = state.settings;
						try {
							sessionStorage.setItem('__E2E_PERSISTED_SETTINGS__', JSON.stringify(state.settings));
						} catch {}
					}
					return null;
				case 'settings_set_concurrent_downloads':
					if (typeof args?.value === 'number') {
						state.settings.concurrentDownloads = args.value;
					}
					return null;
				case 'discord_set_activity':
					return true;
				case 'discord_clear_activity':
					return null;
				case 'minecraft_news':
					return { entries: seed.fixtures.newsEntries };
				case 'gaming_stats_get':
					return null;
				case 'gaming_stats_record':
				case 'changelog_get':
					return [];
				case 'membership_request': {
					const action = args?.request?.action;
					if (action === 'status') {
						return {
							identity: {
								id: '11111111-1111-4111-8111-111111111111',
								username: state.account?.username || 'LuxTester',
								owner: false
							},
							membership: {
								plan: 'free',
								expiresAt: null,
								revision: 1,
								collections: 6,
								presets: 0
							},
							settings: {
								preferences: {},
								presets: [],
								revision: 1
							}
						};
					}
					if (action === 'preferences') {
						return { ok: true, revision: (args?.request?.revision || 1) + 1 };
					}
					return { ok: true };
				}
				case 'social_request': {
					const action = args?.request?.action;
					const meObj = {
						id: '11111111-1111-4111-8111-111111111111',
						username: state.account?.username || 'LuxTester',
						avatarUrl: null,
						role: 'member'
					};
					if (action === 'register') return { me: meObj };
					if (action === 'sync') return { me: meObj, friends: [] };
					if (action === 'profile_get') {
						return {
							profile: {
								...meObj,
								displayName: meObj.username,
								status: '',
								description: '',
								banner: '',
								portrait: '',
								packs: [],
								packArtwork: [],
								collections: []
							}
						};
					}
					if (action === 'stream_ticket') return { url: null };
					if (action === 'voice_poll') return { events: [] };
					if (action === 'search') return { users: [] };
					return { ok: true };
				}
				case 'social_presence_start':
					return false;
				case 'social_presence_stop':
					return null;
				case 'lux_account_sync':
					return {
						id: '11111111-1111-4111-8111-111111111111',
						username: state.account?.username || 'LuxTester',
						socialId: '22222222-2222-4222-8222-222222222222',
						preferences: {},
						revision: 1
					};
				case 'versions_list':
					return state.versionsList;
				case 'versions_detail':
					return {
						id: args?.id || '1.21.4',
						versionType: 'release',
						mainClass: 'net.minecraft.client.main.Main',
						assetIndex: { id: '19', url: 'https://example.invalid/assets.json', size: 1024 }
					};
				case 'versions_download':
					return null;
				case 'versions_check_installed':
					return true;
				case 'loaders_versions': {
					const loader = String(args?.loader || 'fabric').toLowerCase();
					return state.loaderVersions[loader] || { versions: [], supportedGameVersions: null };
				}
				case 'bedrock_state':
					return state.bedrock;
				case 'bedrock_versions':
					return state.bedrockVersions;
				case 'bedrock_install': {
					const instId = `br-inst-${Date.now()}`;
					const newInst = {
						id: instId,
						name: args?.name || 'Bedrock Instance',
						installationId: args?.versionId || 'gdk-release-1.21.70.3',
						profileId: `br-prof-${Date.now()}`
					};
					state.bedrock = {
						...state.bedrock,
						instances: [...state.bedrock.instances, newInst]
					};
					return null;
				}
				case 'bedrock_add': {
					state.bedrock = {
						...state.bedrock,
						instances: [
							...state.bedrock.instances,
							{
								id: `br-inst-${Date.now()}`,
								name: args?.name || 'Bedrock Custom',
								installationId: args?.installationId || 'inst',
								profileId: args?.profileId || 'prof'
							}
						]
					};
					return null;
				}
				case 'bedrock_remove':
					state.bedrock = {
						...state.bedrock,
						instances: state.bedrock.instances.filter((item) => item.id !== args?.id)
					};
					return null;
				case 'bedrock_rename':
					state.bedrock = {
						...state.bedrock,
						instances: state.bedrock.instances.map((item) =>
							item.id === args?.id ? { ...item, name: args?.name || item.name } : item
						)
					};
					return null;
				case 'bedrock_open':
					return { providerOpened: true, notice: null };
				case 'bedrock_cancel_install':
				case 'bedrock_connect':
					return null;
				case 'profiles_list':
				case 'instances_list':
					return state.profiles;
				case 'profiles_get':
					return state.profiles.find((p) => p.id === args?.id) || state.profiles[0];
				case 'profiles_create': {
					const inp = args?.input || {};
					const created = {
						id: `inst-${Date.now()}-${Math.floor(Math.random() * 1000)}`,
						name: inp.name || 'New Instance',
						icon: inp.icon || 'grass_block',
						mcVersion: inp.mcVersion || '1.21.4',
						loader: inp.loader || 'vanilla',
						loaderVersion: inp.loaderVersion || null,
						javaPath: inp.javaPath || null,
						jvmArgs: inp.jvmArgs || null,
						resolutionW: inp.resolutionW || 1920,
						resolutionH: inp.resolutionH || 1080,
						fullscreen: Boolean(inp.fullscreen),
						gameDir: inp.gameDir || `D:\\Luxmc-official\\.mock-instances\\${inp.name || 'new'}`,
						ramMb: inp.ramMb || 4096,
						autoOptimize: Boolean(inp.autoOptimize),
						useVulkan: Boolean(inp.useVulkan),
						createdAt: new Date().toISOString(),
						updatedAt: new Date().toISOString(),
						favorite: false,
						notes: null,
						lastPlayed: null,
						launchCount: 0,
						modCount: 0,
						diskUsage: 120000000,
						instanceGroup: null
					};
					state.profiles = [...state.profiles, created];
					return created;
				}
				case 'profiles_update': {
					const inp = args?.input || {};
					let updated = null;
					state.profiles = state.profiles.map((p) => {
						if (p.id !== inp.id) return p;
						updated = { ...p, ...inp, updatedAt: new Date().toISOString() };
						return updated;
					});
					return updated || state.profiles[0];
				}
				case 'profiles_delete':
					state.profiles = state.profiles.filter((p) => p.id !== args?.id);
					return null;
				case 'instances_duplicate': {
					const src = state.profiles.find((p) => p.id === args?.id) || state.profiles[0];
					const dup = {
						...src,
						id: `inst-dup-${Date.now()}`,
						name: `${src.name} (Copy)`,
						createdAt: new Date().toISOString(),
						updatedAt: new Date().toISOString()
					};
					state.profiles = [...state.profiles, dup];
					return dup;
				}
				case 'instances_open_folder':
				case 'instance_set_notes':
				case 'instance_set_favorite':
					if (command === 'instance_set_favorite') {
						state.profiles = state.profiles.map((p) =>
							p.id === args?.profileId ? { ...p, favorite: Boolean(args?.favorite) } : p
						);
					}
					return null;
				case 'instance_file_tree':
				case 'instance_content_icons':
				case 'instance_worlds_list':
				case 'instance_config_list':
				case 'instances_screenshots':
				case 'instance_world_snapshots_list':
				case 'mods_find_duplicates':
				case 'mods_resolve_duplicates':
				case 'dependency_graph':
					return [];
				case 'mods_rollback_status':
					return null;
				case 'mods_rollback_snapshot':
					return { createdAt: new Date().toISOString(), modCount: 0 };
				case 'mods_rollback_restore':
				case 'mods_resolve_names':
				case 'mods_resolve_icons':
					return 0;
				case 'mods_check_missing_deps':
					return { missing: [], allOk: true };
				case 'instance_shield_scan':
					return { totalScanned: 0, isClean: true, threats: [], scanTimeMs: 12 };
				case 'instance_options_get':
					return {
						gamma: 1,
						fov: 70,
						renderDistance: 12,
						simulationDistance: 12,
						maxFps: 120,
						guiScale: 0,
						fullscreen: false,
						vsync: true,
						autoJump: false,
						bobView: true,
						soundMaster: 1,
						soundMusic: 1
					};
				case 'instance_health_check':
					return { clientJar: true, natives: true, modsOk: true, issues: [] };
				case 'instance_compatibility':
					return { mcVersion: '1.21.4', loader: 'fabric', modFingerprint: 'abc', modCount: 0 };
				case 'instance_pack_reference':
					return null;
				case 'instance_disk_usage':
					return 420000000;
				case 'mods_search':
				case 'mods_search_typed': {
					const q = String(args?.query || '').trim().toLowerCase();
					const items = state.catalogItems.filter((item) => {
						if (!q) return true;
						return (
							item.title.toLowerCase().includes(q) ||
							item.description.toLowerCase().includes(q) ||
							item.slug.toLowerCase().includes(q)
						);
					});
					return items;
				}
				case 'mods_list':
					return state.installedMods.filter((m) => !args?.profileId || m.profileId === args.profileId);
				case 'mods_versions':
					return [
						{
							id: 'ver-1',
							name: 'v1.0.0',
							versionNumber: '1.0.0',
							gameVersions: ['1.21.4', '1.21.1'],
							loaders: ['fabric', 'neoforge', 'quilt', 'forge'],
							releaseType: 'release',
							publishedAt: '2026-10-01T00:00:00Z',
							files: [
								{
									url: 'https://example.invalid/pack.mrpack',
									filename: 'pack.mrpack',
									size: 1024,
									sha1: '0000000000000000000000000000000000000000'
								}
							]
						}
					];
				case 'mods_project_details': {
					const found = state.catalogItems.find((i) => i.sourceId === args?.projectId) || state.catalogItems[0];
					return {
						id: found.sourceId,
						slug: found.slug,
						title: found.title,
						description: found.description,
						body: `# ${found.title}\n\n${found.description}`,
						bodyType: 'markdown',
						iconUrl: found.iconUrl,
						downloads: found.downloads,
						categories: found.categories,
						loaders: ['fabric', 'neoforge'],
						gameVersions: found.versions,
						latestVersion: '1.0.0',
						source: found.source,
						gallery: []
					};
				}
				case 'mods_changelog':
					return 'Initial release';
				case 'mods_version_history':
					return { versions: [], nextOffset: null };
				case 'mods_install': {
					const req = args?.request || {};
					state.installedMods = [
						...state.installedMods,
						{
							profileId: req.profileId || 'inst-fabric',
							projectId: req.projectId || 'AANobbMI',
							versionId: req.versionId || 'ver-1',
							fileName: 'mod.jar',
							sha1: '0000',
							source: req.source || 'modrinth',
							installedAt: new Date().toISOString()
						}
					];
					return null;
				}
				case 'mods_remove':
					state.installedMods = state.installedMods.filter((m) => m.projectId !== args?.projectId);
					return null;
				case 'mods_check_updates':
					return [];
				case 'curseforge_status':
					return true;
				case 'modpack_check_update':
					return {
						hasUpdate: false,
						currentVersion: '1.0.0',
						latestVersion: '1.0.0',
						changelog: null,
						source: 'modrinth',
						projectId: null,
						versionId: null
					};
				case 'instance_begin_import':
					return `import-${Date.now()}`;
				case 'instance_end_import':
				case 'verify_pack_download':
				case 'discard_pack_download':
				case 'instance_link_pack':
					return null;
				case 'mods_download_to_temp':
					return 'D:\\Luxmc-official\\.mock-data\\pack.mrpack';
				case 'instance_import_mrpack':
				case 'instance_import_modpack':
				case 'instance_import_ftb': {
					const imported = {
						id: `inst-pack-${Date.now()}`,
						name: args?.profileName || 'Imported Pack',
						icon: args?.icon || '/modpack_fo_icon.png',
						mcVersion: args?.mcVersion || '1.21.4',
						loader: args?.loader || 'fabric',
						loaderVersion: '0.16.10',
						javaPath: null,
						jvmArgs: null,
						resolutionW: 1920,
						resolutionH: 1080,
						fullscreen: false,
						gameDir: 'D:\\Luxmc-official\\.mock-instances\\imported',
						createdAt: new Date().toISOString(),
						updatedAt: new Date().toISOString(),
						importedNew: true
					};
					state.profiles = [...state.profiles, imported];
					return imported;
				}
				case 'java_scan':
					return {
						runtimes: [
							{ major: 21, installed: true, path: 'C:\\Java\\21\\bin\\java.exe', versionString: '21.0.5', isSystem: false },
							{ major: 17, installed: true, path: 'C:\\Java\\17\\bin\\java.exe', versionString: '17.0.12', isSystem: true },
							{ major: 8, installed: false, path: null, versionString: null, isSystem: false }
						]
					};
				case 'java_install':
					return { major: args?.major || 21, installed: true, path: 'C:\\Java\\21\\bin\\java.exe', versionString: '21.0.5', isSystem: false };
				case 'jvm_args_validate': {
					const input = String(args?.args || args?.input || '');
					const bad = input.includes('BrokenFlag') || input.includes('InvalidArg');
					return {
						valid: !bad,
						rejected: bad ? ['-XX:+BrokenFlag'] : [],
						normalized: input.trim(),
						suggestions: bad ? ['Use -XX:+UseG1GC instead'] : []
					};
				}
				case 'storage_full_report':
					return {
						totalBytes: 2500000000,
						categories: [
							{ category: 'instances', bytes: 2000000000, path: 'D:\\Luxmc-official\\.mock-instances' },
							{ category: 'logs', bytes: 50000000, path: 'D:\\Luxmc-official\\.mock-logs' }
						],
						instances: [],
						logsBytes: 50000000,
						cacheBytes: 120000000,
						warnings: [],
						diskFreeBytes: 80000000000,
						diskTotalBytes: 250000000000,
						reclaimableBytes: 170000000
					};
				case 'storage_breakdown':
					return [];
				case 'storage_clear_logs':
				case 'storage_clear_cache':
				case 'launch_logs_clear':
					return 0;
				case 'launch_logs_list':
					return [];
				case 'storage_optimize':
					return {
						freedBytes: 1024000,
						deduplicatedFiles: 12,
						removedOrphans: 2,
						trimmedBackups: 1,
						clearedWorkerBytes: 0,
						databaseCompacted: true
					};
				case 'optimizer_trim_memory':
					return true;
				case 'optimizer_native_cpu_profile':
					return { cores: 8, avx2: true, avx512: false, sse42: true, aes: true, engine: 'mock' };
				case 'doctor_instance_readiness':
					return { ready: true, checks: [] };
				case 'pc_recommendations':
					return { totalRamMb: 16384, availableRamMb: 10240, budgetMb: 8192, items: [] };
				case 'performance_history':
					return [];
				case 'launch_game': {
					const req = args?.request || {};
					const sessionId = req.sessionId || `sess-${Date.now()}`;
					const pid = 4242;
					state.runningGame = {
						active: true,
						pid,
						profileId: req.profileId || state.profiles[0]?.id || 'inst-vanilla',
						sessionId
					};
					setTimeout(() => {
						emitEvent('launch-stage', { sessionId, stage: 'opened', pid });
						emitEvent('game-state-change', { running: true, pid, profileId: state.runningGame.profileId, sessionId });
					}, 30);
					return { pid, sessionId };
				}
				case 'stop_game': {
					const prev = { ...state.runningGame };
					state.runningGame = { active: false, pid: 0, profileId: null, sessionId: null };
					setTimeout(() => {
						emitEvent('game-exit', { sessionId: prev.sessionId, pid: prev.pid, versionId: '1.21.4', code: 0, success: true, errorMessage: null });
						emitEvent('game-state-change', { running: false, pid: prev.pid, profileId: prev.profileId, sessionId: prev.sessionId });
					}, 20);
					return true;
				}
				case 'cancel_launch':
					state.runningGame = { active: false, pid: 0, profileId: null, sessionId: null };
					return true;
				case 'auth_dev_login':
					return state.account;
				case 'auth_list_accounts':
					return state.account ? [state.account] : [];
				case 'skin_get_active':
					return null;
				case 'skin_presets_list':
					return [];
				case 'plugin:store|load': {
					const storePath = String(args?.path || 'settings.json');
					if (!state.storeData[storePath]) state.storeData[storePath] = {};
					const rid = state.nextRid++;
					state.storeRids.set(rid, storePath);
					return rid;
				}
				case 'plugin:store|get': {
					const storePath = state.storeRids.get(args?.rid) || 'settings.json';
					const storeObj = state.storeData[storePath] || {};
					const key = String(args?.key || '');
					if (key in storeObj && storeObj[key] !== undefined && storeObj[key] !== null) {
						return [storeObj[key], true];
					}
					return [null, false];
				}
				case 'plugin:store|set': {
					const storePath = state.storeRids.get(args?.rid) || 'settings.json';
					if (!state.storeData[storePath]) state.storeData[storePath] = {};
					state.storeData[storePath][String(args?.key || '')] = args?.value;
					return null;
				}
				case 'plugin:store|delete': {
					const storePath = state.storeRids.get(args?.rid) || 'settings.json';
					if (state.storeData[storePath]) {
						delete state.storeData[storePath][String(args?.key || '')];
					}
					return true;
				}
				case 'plugin:store|save':
					return null;
				case 'plugin:event|listen': {
					const eventName = String(args?.event || '');
					const eventId = state.nextEventId++;
					if (!state.eventListeners.has(eventName)) {
						state.eventListeners.set(eventName, []);
					}
					state.eventListeners.get(eventName).push({ eventId, handler: args?.handler });
					return eventId;
				}
				case 'plugin:event|unlisten': {
					const eventName = String(args?.event || '');
					const existing = state.eventListeners.get(eventName) || [];
					state.eventListeners.set(
						eventName,
						existing.filter((entry) => entry.eventId !== args?.eventId)
					);
					return null;
				}
				case 'plugin:event|emit':
				case 'plugin:event|emit_to':
					emitEvent(String(args?.event || ''), args?.payload);
					return null;
				case 'plugin:window|is_maximized':
					return false;
				case 'plugin:window|minimize':
				case 'plugin:window|toggle_maximize':
				case 'plugin:window|close':
				case 'plugin:window|show':
				case 'plugin:window|hide':
				case 'plugin:window|set_focus':
					return null;
				case 'plugin:app|version':
					return '4.1.0';
				case 'plugin:app|name':
					return 'Luxmc';
				case 'plugin:dialog|open':
				case 'plugin:dialog|save':
				case 'plugin:opener|open_url':
				case 'open_url':
					return null;
				default:
					return null;
			}
		};

		window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
			unregisterListener: (event, eventId) => {
				const existing = state.eventListeners.get(event) || [];
				state.eventListeners.set(
					event,
					existing.filter((entry) => entry.eventId !== eventId)
				);
			}
		};

		window.__TAURI_INTERNALS__ = {
			metadata: {
				currentWindow: { label: 'main' },
				currentWebview: { label: 'main' }
			},
			plugins: {
				path: { sep: '\\', delimiter: ';' }
			},
			callbacks: state.callbacks,
			transformCallback: (callback, once = false) => {
				const id = state.nextCallbackId++;
				state.callbacks.set(id, (data) => {
					if (once) state.callbacks.delete(id);
					if (typeof callback === 'function') callback(data);
				});
				return id;
			},
			unregisterCallback: (id) => {
				state.callbacks.delete(id);
			},
			runCallback: (id, data) => {
				const fn = state.callbacks.get(id);
				if (typeof fn === 'function') fn(data);
			},
			convertFileSrc: (filePath) => filePath,
			invoke
		};

		window.electronAPI = {
			invoke,
			on: (channel, handler) => {
				const id = window.__TAURI_INTERNALS__.transformCallback(handler, false);
				const eventId = state.nextEventId++;
				if (!state.eventListeners.has(channel)) {
					state.eventListeners.set(channel, []);
				}
				state.eventListeners.get(channel).push({ eventId, handler: id });
				return () => {
					window.__TAURI_EVENT_PLUGIN_INTERNALS__.unregisterListener(channel, eventId);
					state.callbacks.delete(id);
				};
			},
			window: {
				minimize: async () => {},
				maximize: async () => {},
				close: async () => {},
				isMaximized: async () => false
			}
		};
	}, { locale, fixtures, skipPerfOptOut: Boolean(options.skipPerfOptOut), localStorageInit: options.localStorageInit || null });

	await page.goto(`${baseUrl}${route}`, { waitUntil: 'domcontentloaded', timeout: 40000 });
	if (options.loggedIn === false) {
		await page.waitForSelector('.lux-window-frame', { timeout: 40000 });
	} else {
		await page.waitForSelector('main', { timeout: 40000 });
	}
	await page.waitForTimeout(350);

	const getErrors = () => ({ pageErrors: [...pageErrors], consoleErrors: [...consoleErrors] });
	const clearErrors = () => {
		pageErrors.length = 0;
		consoleErrors.length = 0;
	};
	const close = async () => {
		await context.close();
	};

	return { context, page, getErrors, clearErrors, close };
}

export function assertZeroRuntimeErrors(app) {
	const { pageErrors, consoleErrors } = app.getErrors();
	assert.equal(pageErrors.length, 0, `Uncaught pageerrors: ${pageErrors.join(' | ')}`);
	assert.equal(consoleErrors.length, 0, `Console errors: ${consoleErrors.join(' | ')}`);
}

export async function navigateInApp(page, routePath) {
	const link = page.locator(`a[href="${routePath}"]`).first();
	if ((await link.count()) > 0 && (await link.isVisible())) {
		await link.click();
		await page.waitForTimeout(350);
		return;
	}
	const url = new URL(page.url());
	await page.goto(`${url.origin}${routePath}`, { waitUntil: 'domcontentloaded' });
	await page.waitForSelector('.lux-window-frame, main', { timeout: 20000 });
	await page.waitForTimeout(350);
}

export async function getIpcCalls(page, command = null) {
	return page.evaluate((cmd) => {
		const calls = window.__IPC_CALLS__ || [];
		return cmd ? calls.filter((c) => c.command === cmd) : calls;
	}, command);
}

export async function clearIpcCalls(page) {
	await page.evaluate(() => {
		window.__IPC_CALLS__ = [];
	});
}

export async function getBoxes(locator) {
	return locator.evaluateAll((els) =>
		els.map((el) => {
			const r = el.getBoundingClientRect();
			const cs = window.getComputedStyle(el);
			return {
				x: r.x,
				y: r.y,
				left: r.left,
				top: r.top,
				right: r.right,
				bottom: r.bottom,
				width: r.width,
				height: r.height,
				opacity: parseFloat(cs.opacity || '1'),
				visibility: cs.visibility,
				display: cs.display,
				color: cs.color,
				backgroundColor: cs.backgroundColor,
				borderColor: cs.borderColor
			};
		})
	);
}

export function rectsOverlap(a, b, tolerance = 1) {
	return !(
		a.right <= b.left + tolerance ||
		b.right <= a.left + tolerance ||
		a.bottom <= b.top + tolerance ||
		b.bottom <= a.top + tolerance
	);
}

export async function checkElementUnobstructed(locator) {
	return locator.evaluate((el) => {
		const r = el.getBoundingClientRect();
		if (r.width <= 0 || r.height <= 0) return { ok: false, reason: 'zero-size' };
		const cx = r.left + r.width / 2;
		const cy = r.top + r.height / 2;
		const hit = document.elementFromPoint(cx, cy);
		const ok = Boolean(hit && (el === hit || el.contains(hit) || hit.contains(el)));
		return { ok, cx, cy, hitTag: hit ? hit.tagName : null };
	});
}

export async function inspectImagesAtRest(page, selector) {
	return page.locator(selector).evaluateAll((imgs) =>
		imgs.map((img) => {
			const r = img.getBoundingClientRect();
			const cs = window.getComputedStyle(img);
			const parentCs = img.parentElement ? window.getComputedStyle(img.parentElement) : null;
			return {
				src: img.getAttribute('src') || '',
				alt: img.getAttribute('alt') || '',
				complete: img.complete,
				naturalWidth: img.naturalWidth,
				naturalHeight: img.naturalHeight,
				width: r.width,
				height: r.height,
				opacity: parseFloat(cs.opacity || '1'),
				parentOpacity: parentCs ? parseFloat(parentCs.opacity || '1') : 1,
				imageRendering: cs.imageRendering,
				filter: cs.filter,
				visibility: cs.visibility
			};
		})
	);
}
