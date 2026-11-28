import { DEFAULT_BASE_URL, ensureViteServer, launchBrowser } from './lib/harness.mjs';
import { buildTier1Tests } from './suites/tier1_features.mjs';
import { buildTier2Tests } from './suites/tier2_boundaries.mjs';
import { buildTier3Tests } from './suites/tier3_pairwise.mjs';
import { buildTier4Tests } from './suites/tier4_scenarios.mjs';

const VALID_TIERS = new Set([1, 2, 3, 4]);
const VALID_FEATURES = new Set([
	'F1', 'F2', 'F3', 'F4', 'F5', 'F6', 'F7',
	'F8', 'F9', 'F10', 'F11', 'F12', 'F13'
]);

function parseArgs(argv) {
	const opts = {
		tiers: new Set(),
		features: new Set(),
		url: DEFAULT_BASE_URL,
		json: false,
		bail: false,
		withCli: false
	};

	for (let i = 0; i < argv.length; i += 1) {
		const arg = argv[i];
		if (arg === '--json') {
			opts.json = true;
		} else if (arg === '--bail') {
			opts.bail = true;
		} else if (arg === '--with-cli') {
			opts.withCli = true;
		} else if (arg === '--tier' || arg.startsWith('--tier=')) {
			const raw = arg.includes('=') ? arg.split('=')[1] : argv[++i];
			if (!raw) throw new Error('Missing value for --tier');
			for (const part of raw.split(',')) {
				const num = Number(part.trim());
				if (!VALID_TIERS.has(num)) throw new Error(`Invalid tier: ${part}`);
				opts.tiers.add(num);
			}
		} else if (arg === '--feature' || arg.startsWith('--feature=')) {
			const raw = arg.includes('=') ? arg.split('=')[1] : argv[++i];
			if (!raw) throw new Error('Missing value for --feature');
			for (const part of raw.split(',')) {
				const feat = part.trim().toUpperCase();
				if (!VALID_FEATURES.has(feat)) throw new Error(`Invalid feature: ${part}`);
				opts.features.add(feat);
			}
		} else if (arg === '--url' || arg.startsWith('--url=')) {
			const raw = arg.includes('=') ? arg.split('=')[1] : argv[++i];
			if (!raw) throw new Error('Missing value for --url');
			opts.url = raw;
		} else {
			throw new Error(`Unknown CLI argument: ${arg}`);
		}
	}

	if (opts.tiers.size === 0) {
		for (const t of VALID_TIERS) opts.tiers.add(t);
	}

	return opts;
}

function formatSummaryText(report) {
	const lines = [];
	lines.push('=== Luxmc E2E Production Suite Summary ===');
	lines.push(`Base URL: ${report.baseUrl}`);
	lines.push(`Duration: ${report.durationMs}ms`);
	lines.push(`Total: ${report.total} | Passed: ${report.passed} | Failed: ${report.failed}`);
	lines.push('');
	lines.push('--- By Tier ---');
	for (const tier of [1, 2, 3, 4]) {
		const row = report.byTier[String(tier)];
		if (!row) continue;
		lines.push(`Tier ${tier}: ${row.passed}/${row.total} passed (${row.failed} failed)`);
	}
	lines.push('');
	lines.push('--- By Feature ---');
	for (const feat of VALID_FEATURES) {
		const row = report.byFeature[feat];
		if (!row) continue;
		lines.push(`${feat}: ${row.passed}/${row.total} passed (${row.failed} failed)`);
	}

	const failures = report.results.filter((r) => r.status === 'fail');
	if (failures.length > 0) {
		lines.push('');
		lines.push('--- Failures ---');
		for (const f of failures) {
			lines.push(`[FAIL] ${f.id} (${f.feature} / Tier ${f.tier}): ${f.name}`);
			lines.push(`       ${f.error}`);
		}
	}

	return lines.join('\n');
}

async function main() {
	let opts;
	try {
		opts = parseArgs(process.argv.slice(2));
	} catch (err) {
		process.stderr.write(`Argument error: ${err.message}\n`);
		process.exit(2);
	}

	const contextOptions = {
		baseUrl: opts.url,
		withCli: opts.withCli
	};

	const allTests = [
		...buildTier1Tests(contextOptions),
		...buildTier2Tests(contextOptions),
		...buildTier3Tests(contextOptions),
		...buildTier4Tests(contextOptions)
	];

	const selected = allTests.filter((test) => {
		if (!opts.tiers.has(test.tier)) return false;
		if (opts.features.size === 0) return true;
		if (opts.features.has(test.feature)) return true;
		if (Array.isArray(test.features)) {
			return test.features.some((f) => opts.features.has(f));
		}
		return false;
	});

	let viteServer = null;
	let browser = null;
	const suiteStart = Date.now();
	const results = [];

	try {
		viteServer = await ensureViteServer(opts.url);
		browser = await launchBrowser();

		for (const test of selected) {
			const t0 = Date.now();
			try {
				await test.fn(browser);
				results.push({
					id: test.id,
					tier: test.tier,
					feature: test.feature,
					name: test.name,
					status: 'pass',
					durationMs: Date.now() - t0
				});
				if (!opts.json) {
					process.stdout.write(`[PASS] ${test.id} (${Date.now() - t0}ms) ${test.name}\n`);
				}
			} catch (err) {
				const message = err instanceof Error ? err.message : String(err);
				results.push({
					id: test.id,
					tier: test.tier,
					feature: test.feature,
					name: test.name,
					status: 'fail',
					durationMs: Date.now() - t0,
					error: message
				});
				if (!opts.json) {
					process.stdout.write(`[FAIL] ${test.id} (${Date.now() - t0}ms) ${test.name}\n       ${message}\n`);
				}
				if (opts.bail) break;
			}
		}
	} catch (infraErr) {
		const msg = infraErr instanceof Error ? infraErr.stack || infraErr.message : String(infraErr);
		process.stderr.write(`Harness error: ${msg}\n`);
		process.exitCode = 2;
		return;
	} finally {
		if (browser) {
			try {
				await browser.close();
			} catch {}
		}
		if (viteServer) {
			try {
				await viteServer.close();
			} catch {}
		}
	}

	const byTier = {};
	const byFeature = {};
	for (const r of results) {
		const tk = String(r.tier);
		if (!byTier[tk]) byTier[tk] = { total: 0, passed: 0, failed: 0 };
		byTier[tk].total += 1;
		if (r.status === 'pass') byTier[tk].passed += 1;
		else byTier[tk].failed += 1;

		if (!byFeature[r.feature]) byFeature[r.feature] = { total: 0, passed: 0, failed: 0 };
		byFeature[r.feature].total += 1;
		if (r.status === 'pass') byFeature[r.feature].passed += 1;
		else byFeature[r.feature].failed += 1;
	}

	const passed = results.filter((r) => r.status === 'pass').length;
	const failed = results.filter((r) => r.status === 'fail').length;

	const report = {
		baseUrl: opts.url,
		durationMs: Date.now() - suiteStart,
		total: results.length,
		passed,
		failed,
		byTier,
		byFeature,
		results
	};

	if (opts.json) {
		process.stdout.write(`${JSON.stringify(report, null, 2)}\n`);
	} else {
		process.stdout.write(`\n${formatSummaryText(report)}\n`);
	}

	process.exitCode = failed === 0 ? 0 : 1;
}

await main();
