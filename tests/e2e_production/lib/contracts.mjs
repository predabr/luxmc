import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import { execFile } from 'node:child_process';
import { promisify } from 'node:util';

const execFileAsync = promisify(execFile);

export const ROOT_DIR = 'D:\\Luxmc-official';
export const E2E_DIR = path.join(ROOT_DIR, 'tests', 'e2e_production');

export const PROTECTED_BASELINES = {
	'src/lib/api/__tests__/localServers.test.ts': {
		sha256: 'c7f340b37d2509a78575e023748ca4a83bc65fadad3fd8fad2225689d97355e6',
		size: 1093
	},
	'src/lib/api/localServers.ts': {
		sha256: '616334090d3edc1d2957a24daf77722195a4ca662a61941756778f4efd95d517',
		size: 7690
	},
	'src/lib/api/servers.ts': {
		sha256: 'a1d25f2c36fbf5c3bc05edd0dec35e3900a706a69dcd550ae627f11028148084',
		size: 1023
	},
	'src/lib/api/skins.ts': {
		sha256: 'a909e2b8ec0f38c4bfbfcdc73fcfd36584a6b23cf0de370b0589b10bd067b687',
		size: 2222
	},
	'src/lib/components/friends/LocalServerPanel.svelte': {
		sha256: '8faaa8fb6c4e1294348262c1e7aabfe5a056bfbf10518c67faf07721066f8785',
		size: 36714
	},
	'src/lib/components/friends/ServerBackupsPanel.svelte': {
		sha256: '7dd9a0f4d0c1e88d7b2c943c63efc8c38fcf7716ded63588c7781bdeff623ee3',
		size: 4103
	},
	'src/lib/components/friends/serverButton.ts': {
		sha256: 'e2eea3e5509b00c440eb0e8be5e6557c806d343b51c8bdba8e930cf019dbfe2d',
		size: 265
	},
	'src/lib/components/friends/ServerConsolePanel.svelte': {
		sha256: 'a42d5e61ddbfc84d0f988167dbbd78ec15ad69d734b61eef5e3bd8c49f6c49bc',
		size: 5414
	},
	'src/lib/components/friends/ServerContentCards.svelte': {
		sha256: '5c95fc01e72b36a0415dc45dc4b586b0b154f2772b016cd3c87e69a20262c536',
		size: 5977
	},
	'src/lib/components/friends/ServerContentPanel.svelte': {
		sha256: '4b30f918c8366f1bab7a58108ddf013cbd845fb4dea159c9277a4e3c86f708c1',
		size: 14339
	},
	'src/lib/components/friends/ServerCreator.svelte': {
		sha256: '8df4cd41a2a7a1c495b77f1f4e83c717612bc417c0e6d08e3e76b46abef536af',
		size: 21121
	},
	'src/lib/components/friends/ServerFileBrowser.svelte': {
		sha256: 'dbad4d02cbe7407efb337ec2f9c2bb634ffa9f98dde57feed69743af4981e3e5',
		size: 3525
	},
	'src/lib/components/friends/ServerPlayersPanel.svelte': {
		sha256: 'a0511831540b1aae2de419c84d3987db0b9985966b84c97caa8201cfd9989a93',
		size: 6867
	},
	'src/lib/components/friends/ServerPublicPanel.svelte': {
		sha256: '7013c7302af8a74a3662a7c38ee4bd37317a8b7d2a31171133554cf01d47a0d5',
		size: 4852
	},
	'src/lib/components/friends/ServerResourcePacks.svelte': {
		sha256: 'a960f73c18a4d20fd3681ef3c11fbed65a970d41b14ce21ba56ac543e0c9651c',
		size: 9151
	},
	'src/lib/components/friends/ServerSettingsPanel.svelte': {
		sha256: 'b139d1dc2747615c8e2e1c5aeaed186d9c819a48caf9050c3232849e03a3d733',
		size: 13924
	},
	'src/lib/components/home/FavoriteServerWidget.svelte': {
		sha256: '481a7dc9a0ca5b43fd0989dc59f76441a4da8dd2d31df46a5428d7a81d20dedc',
		size: 13406
	},
	'src/lib/components/server/AboutPanel.svelte': {
		sha256: 'cf54b573eaa5b6ecdc618168a433517418c56d9b137ed6628b6c3dbc3db595ab',
		size: 4388
	},
	'src/lib/components/server/BackupsPanel.svelte': {
		sha256: 'b370b284e726f98d11bd5f3b88bc4d9e43c2a0d2b2325d44bf0efdcc3a2c2fb8',
		size: 8914
	},
	'src/lib/components/server/ConsolePanel.svelte': {
		sha256: 'e0065c0d4bed72dff56ad29cabb4d346d597e1d65ca6fe4ee683788f0eef3cfd',
		size: 13108
	},
	'src/lib/components/server/GlassSelect.svelte': {
		sha256: '0f8716446a606ab78a66ebb75b8c5a938720099b30701a67111a38c3b71e6482',
		size: 5640
	},
	'src/lib/components/server/InstallTimeline.svelte': {
		sha256: '02c79b00276e14a626a93fb64730de02332ec4b4dbab8f96a7a9e6f874508486',
		size: 5680
	},
	'src/lib/components/server/ModpackServerDialog.svelte': {
		sha256: '0032094be37f8e8049fbad66dd00ae92ba7b1095d87afb02232b90a7ba6ad4b7',
		size: 14814
	},
	'src/lib/components/server/ModsPanel.svelte': {
		sha256: 'edf38e09a1f5321b66d900934499c08c4a6dacb4e15800d9c77780e60c0a4b60',
		size: 10631
	},
	'src/lib/components/server/OverviewPanel.svelte': {
		sha256: 'e147546d3b02d7f03529e40ade9c9251e437c69de0a8765590d74d84e3dafcfb',
		size: 18393
	},
	'src/lib/components/server/PerformancePanel.svelte': {
		sha256: '601e21a3ec66da3792b01e873b4e4c4b0367359cbca648841acda304f7ab4cc0',
		size: 16365
	},
	'src/lib/components/server/PlayersPanel.svelte': {
		sha256: '600b69289123fa8fcb4121ca15238bd03d103baace33ed56af743841abd24776',
		size: 13226
	},
	'src/lib/components/server/PluginsPanel.svelte': {
		sha256: '29a9e5885f9c9261f85af03f3121697366e05d2b4c6cff6851041370555b1320',
		size: 2169
	},
	'src/lib/components/server/ServerCreationWizard.svelte': {
		sha256: '75472b0d625f82fd4bd2dbccdf409584fff2e057f8fc37d680a11d3e16d26170',
		size: 50013
	},
	'src/lib/components/server/ServerNodeCanvas.svelte': {
		sha256: '01a604140d1d87e3eee86953e901862ea7d2e0e0a5e5cd1ddf83911dee1a5da3',
		size: 110729
	},
	'src/lib/components/server/ServersPanel.svelte': {
		sha256: 'dd1be7b3cbef589953eeec67cc2aa2535be89e7d0b74d30abdb6a9da1bdbaa95',
		size: 23516
	},
	'src/lib/components/server/ServerWorkspace.svelte': {
		sha256: 'c73c45b677226be7230f9ee87b5a39763dd21d86c67a7a1b465e2c67d5555c2e',
		size: 13929
	},
	'src/lib/components/server/SettingsPanel.svelte': {
		sha256: '6ed5cbd71fc4554269998d7674e6cc39ff5870891af3284a21f22b3b6e280671',
		size: 11676
	},
	'src/lib/components/server/WorldPanel.svelte': {
		sha256: '3aba68bc4ad952810ae5d0e00ef44f5738a0a1f2e045beaa7de1f29ffd1ece1e',
		size: 14902
	},
	'src/lib/components/skins/NameMcPicker.svelte': {
		sha256: '5ecd6290af008adf481cfc65bcd4a05acd8ed53e4efc06318a4a2ad6e038743f',
		size: 5955
	},
	'src/lib/components/skins/SkinAccessoriesStudio.svelte': {
		sha256: 'b0c1d73f03c1aa534a59b9f4078a2d6a8a4f1199c2a043397b3c5c078092d9a7',
		size: 10412
	},
	'src/lib/mcserver/gamerules.ts': {
		sha256: 'ab3c11778d6d25ca3b49cc8236489f0fe0358b65a3952ce5e138eefb3d87d16c',
		size: 15668
	},
	'src/lib/mcserver/packProvision.ts': {
		sha256: 'd3432e781abef090c6a0a80044e6ff6aa5f8c1e953ed39ec400c1e4a9e52cef8',
		size: 5208
	},
	'src/lib/mcserver/software.ts': {
		sha256: 'd92f9684c74e5405178b49b39e5415dbc561443375ba7a79fcb423287d856d96',
		size: 3152
	},
	'src/lib/mcserver/state.svelte.ts': {
		sha256: 'e9c4867a17a57f36fd551573268a6259b6225624c5647ade1a5363159fabea5a',
		size: 8244
	},
	'src/lib/mcserver/version.ts': {
		sha256: 'b8864d1ee5db3906f68428e5d08f003f81576fe368cd6bda3f33f0cca0713220',
		size: 2683
	},
	'src/lib/utils/serverMessages.ts': {
		sha256: '4bf9c303810621e9a1f937cac5acde15883c85b9182b43b74e9fc7b091b0d811',
		size: 211
	},
	'src/routes/hosting/+page.svelte': {
		sha256: '0bf829e81c3302ae5611f8f93a01c472ddf1257a108a961225e4b8bbce6e0f44',
		size: 539
	},
	'src/routes/hosting/server/+page.svelte': {
		sha256: '48a010d5e1bb820ce62f3ee2c86ff1a64ff1f0364e43e48516d9fe32fbd61099',
		size: 418
	},
	'src/routes/skins/+page.svelte': {
		sha256: '18b7fc07810b6b26fd3d4a1cf052a82a44ce413e44ad09c8a523f80624fc7cd0',
		size: 53756
	},
	'src-tauri/src/commands/local_servers.rs': {
		sha256: '45d106865ba6a1a62a349e7331e50ce6c54dad1a505f4115a475b3145dc35a7b',
		size: 37967
	},
	'src-tauri/src/commands/servers.rs': {
		sha256: '27601f796ec51af09dbd4198d78eb66908d011fe7d967894001c37e11d8d2137',
		size: 2663
	},
	'src-tauri/src/core/local_server.rs': {
		sha256: '6fae75ae22ad26f855411990d1853fa871cd97d4965f2353dd9384058527ea75',
		size: 63648
	},
	'src-tauri/src/core/server/mod.rs': {
		sha256: 'cc53115deb9eab99d5f0e1e06ea9a8632fe34eb0f117b7c33f17d0393b9d2591',
		size: 13596
	},
	'src-tauri/src/db/schema/servers.rs': {
		sha256: 'e3f7195ff1e4a34e16b1ec6e2b59cd0294113c68cf2f23da2c2d6e96dc93f289',
		size: 1817
	},
	'src-tauri/src/server_worker.rs': {
		sha256: '1fbc053273f5a4ebb250f04dfbc353a8d260a1e4ca23a91c252b6f6209984bb5',
		size: 12566
	}
};

export function readRepoFile(relPath) {
	return fs.readFileSync(path.join(ROOT_DIR, relPath), 'utf8');
}

export function sha256File(absPath) {
	const buf = fs.readFileSync(absPath);
	return {
		sha256: crypto.createHash('sha256').update(buf).digest('hex'),
		size: buf.length
	};
}

export function checkTokioRuntimeConfig() {
	const mainRs = readRepoFile('src-tauri/src/main.rs');
	const hasWorker3 = /\.worker_threads\(\s*3\s*\)/.test(mainRs);
	const hasBlocking3 = /\.max_blocking_threads\(\s*3\s*\)/.test(mainRs);
	const hasWorker2 = /\.worker_threads\(\s*2\s*\)/.test(mainRs);
	const hasBlocking2 = /\.max_blocking_threads\(\s*2\s*\)/.test(mainRs);
	return {
		ok: hasWorker3 && hasBlocking3 && !hasWorker2 && !hasBlocking2,
		hasWorker3,
		hasBlocking3,
		hasWorker2,
		hasBlocking2
	};
}

export function checkRustBackendContracts() {
	const stateRs = readRepoFile('src-tauri/src/state.rs');
	const quiltRs = readRepoFile('src-tauri/src/core/loaders/quilt.rs');
	const loadersModRs = readRepoFile('src-tauri/src/core/loaders/mod.rs');
	const bedrockCatRs = readRepoFile('src-tauri/src/commands/bedrock_catalog.rs');
	const contentIconsRs = readRepoFile('src-tauri/src/commands/content_icons.rs');
	const systemRs = readRepoFile('src-tauri/src/commands/system.rs');
	const launcherRs = readRepoFile('src-tauri/src/core/launcher/mod.rs');

	const hasSharedHttpClient = /reqwest::Client/.test(stateRs);
	const quiltHasSupportedVersions = /supported_game_versions|supportedGameVersions/.test(quiltRs) || /quilt/.test(loadersModRs);
	const loadersHaveCache = /ttl|Duration|Instant|HashMap|RwLock|Mutex/i.test(loadersModRs);
	const bedrockHasCache = /Duration|Instant|cache|TTL/i.test(bedrockCatRs);
	const contentIconsBatched = /WHERE.*IN|HashMap|batch|chunk/i.test(contentIconsRs);
	const systemUsesSpawnBlocking = /spawn_blocking/.test(systemRs);
	const launcherUsesAppSettingsFallback = /app_settings/.test(launcherRs);

	return {
		hasSharedHttpClient,
		quiltHasSupportedVersions,
		loadersHaveCache,
		bedrockHasCache,
		contentIconsBatched,
		systemUsesSpawnBlocking,
		launcherUsesAppSettingsFallback
	};
}

export function checkFrontendCssPerfContract() {
	const css = readRepoFile('src/app.css');
	const universalBackdropMatches = css.match(/(?:^|[}\s,])\*\s*\{[^}]*backdrop-filter/gm) || [];
	const starImportantBackdrop = /\*\s*\{[^}]*backdrop-filter\s*:\s*none\s*!important/i.test(css);
	return {
		ok: universalBackdropMatches.length === 0 && !starImportantBackdrop,
		universalBackdropCount: universalBackdropMatches.length,
		starImportantBackdrop
	};
}

export function checkProtectedFilesIntegrity(filterPrefix = null) {
	const mismatches = [];
	const checked = [];
	for (const [rel, expected] of Object.entries(PROTECTED_BASELINES)) {
		if (filterPrefix && !rel.startsWith(filterPrefix)) continue;
		const abs = path.join(ROOT_DIR, rel);
		if (!fs.existsSync(abs)) {
			mismatches.push({ file: rel, reason: 'missing' });
			continue;
		}
		const actual = sha256File(abs);
		checked.push(rel);
		if (actual.sha256 !== expected.sha256 || actual.size !== expected.size) {
			mismatches.push({
				file: rel,
				reason: 'modified',
				expectedSha256: expected.sha256,
				actualSha256: actual.sha256,
				expectedSize: expected.size,
				actualSize: actual.size
			});
		}
	}
	return {
		ok: mismatches.length === 0,
		checkedCount: checked.length,
		mismatches
	};
}

export function findCommentsInJsSource(source) {
	const findings = [];
	let mode = 'code';
	let line = 1;
	let quote = '';
	let prevNonSpace = '';

	for (let i = 0; i < source.length; i += 1) {
		const ch = source[i];
		const next = source[i + 1] || '';

		if (ch === '\n') {
			if (mode === 'line_comment') {
				mode = 'code';
			}
			line += 1;
			continue;
		}

		if (mode === 'line_comment') {
			continue;
		}

		if (mode === 'block_comment') {
			if (ch === '*' && next === '/') {
				mode = 'code';
				i += 1;
			}
			continue;
		}

		if (mode === 'string') {
			if (ch === '\\') {
				i += 1;
				continue;
			}
			if (ch === quote) {
				mode = 'code';
				prevNonSpace = quote;
			}
			continue;
		}

		if (mode === 'regex') {
			if (ch === '\\') {
				i += 1;
				continue;
			}
			if (ch === '[') {
				mode = 'regex_class';
				continue;
			}
			if (ch === '/') {
				mode = 'code';
				prevNonSpace = '/';
			}
			continue;
		}

		if (mode === 'regex_class') {
			if (ch === '\\') {
				i += 1;
				continue;
			}
			if (ch === ']') {
				mode = 'regex';
			}
			continue;
		}

		if (ch === '\'' || ch === '"' || ch === '`') {
			mode = 'string';
			quote = ch;
			continue;
		}

		if (ch === '/' && next === '/') {
			findings.push({ type: 'line', line });
			mode = 'line_comment';
			i += 1;
			continue;
		}

		if (ch === '/' && next === '*') {
			findings.push({ type: 'block', line });
			mode = 'block_comment';
			i += 1;
			continue;
		}

		if (ch === '/') {
			const canBeRegex = !prevNonSpace || '(=[,:!&|?{};+~^*-'.includes(prevNonSpace);
			if (canBeRegex) {
				mode = 'regex';
				continue;
			}
		}

		if (!/\s/.test(ch)) {
			prevNonSpace = ch;
		}
	}

	return findings;
}

export function findHexLiteralsInSource(source) {
	const regex = new RegExp('(?:^|[^\\w&])(#(?:[0-9a-fA-F]{3,4}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8}))\\b', 'g');
	const findings = [];
	const lines = source.split(/\r?\n/);
	for (let idx = 0; idx < lines.length; idx += 1) {
		let m;
		regex.lastIndex = 0;
		while ((m = regex.exec(lines[idx])) !== null) {
			findings.push({ line: idx + 1, match: m[1] });
		}
	}
	return findings;
}

export function listFilesRecursive(dir, extFilter) {
	const results = [];
	if (!fs.existsSync(dir)) return results;
	for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
		const full = path.join(dir, entry.name);
		if (entry.isDirectory()) {
			results.push(...listFilesRecursive(full, extFilter));
		} else if (!extFilter || extFilter.some((ext) => entry.name.endsWith(ext))) {
			results.push(full);
		}
	}
	return results;
}

export function scanE2eCompliance() {
	const files = listFilesRecursive(E2E_DIR, ['.mjs', '.js', '.ts']);
	const commentViolations = [];
	const hexViolations = [];
	for (const file of files) {
		const content = fs.readFileSync(file, 'utf8');
		const rel = path.relative(ROOT_DIR, file).replace(/\\/g, '/');
		const comments = findCommentsInJsSource(content);
		if (comments.length > 0) {
			commentViolations.push({ file: rel, comments });
		}
		const hexes = findHexLiteralsInSource(content);
		if (hexes.length > 0) {
			hexViolations.push({ file: rel, hexes });
		}
	}
	return {
		ok: commentViolations.length === 0 && hexViolations.length === 0,
		scannedCount: files.length,
		commentViolations,
		hexViolations
	};
}

function flattenKeys(obj, prefix = '') {
	const out = {};
	for (const [k, v] of Object.entries(obj)) {
		const full = prefix ? `${prefix}.${k}` : k;
		if (v !== null && typeof v === 'object' && !Array.isArray(v)) {
			Object.assign(out, flattenKeys(v, full));
		} else {
			out[full] = String(v);
		}
	}
	return out;
}

function extractPlaceholders(str) {
	const matches = str.match(/\{\{[^}]+\}\}|\{[a-zA-Z0-9_]+\}/g) || [];
	return [...new Set(matches)].sort();
}

export function checkI18nParity(customBundles = null) {
	const bundles = customBundles || {
		en: JSON.parse(readRepoFile('src/lib/i18n/en.json')),
		'pt-BR': JSON.parse(readRepoFile('src/lib/i18n/pt-BR.json')),
		es: JSON.parse(readRepoFile('src/lib/i18n/es.json'))
	};
	const flat = {
		en: flattenKeys(bundles.en),
		'pt-BR': flattenKeys(bundles['pt-BR']),
		es: flattenKeys(bundles.es)
	};
	const allKeys = new Set([
		...Object.keys(flat.en),
		...Object.keys(flat['pt-BR']),
		...Object.keys(flat.es)
	]);
	const missingKeys = [];
	const placeholderMismatches = [];

	for (const key of allKeys) {
		for (const loc of ['en', 'pt-BR', 'es']) {
			if (!(key in flat[loc])) {
				missingKeys.push({ locale: loc, key });
			}
		}
		if (key in flat.en && key in flat['pt-BR'] && key in flat.es) {
			const pEn = extractPlaceholders(flat.en[key]).join(',');
			const pPt = extractPlaceholders(flat['pt-BR'][key]).join(',');
			const pEs = extractPlaceholders(flat.es[key]).join(',');
			if (pEn !== pPt || pEn !== pEs) {
				placeholderMismatches.push({ key, en: pEn, ptBR: pPt, es: pEs });
			}
		}
	}

	return {
		ok: missingKeys.length === 0 && placeholderMismatches.length === 0,
		totalKeys: allKeys.size,
		missingKeys,
		placeholderMismatches
	};
}

export async function runCliCommand(command, args, cwd = ROOT_DIR) {
	try {
		const { stdout, stderr } = await execFileAsync(command, args, {
			cwd,
			windowsHide: true,
			maxBuffer: 10 * 1024 * 1024
		});
		return { ok: true, code: 0, stdout, stderr };
	} catch (err) {
		return {
			ok: false,
			code: typeof err.code === 'number' ? err.code : 1,
			stdout: err.stdout || '',
			stderr: err.stderr || err.message || ''
		};
	}
}
