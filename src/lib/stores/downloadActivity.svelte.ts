import { listen, listenDownloadProgress, type DownloadProgress } from "$lib/api";
import { transferComplete } from "$lib/utils/installProgress";
import { startVisibleInterval } from "$lib/utils/visiblePolling";
import { isTrackableDownload, isTrackableDownloadName } from "$lib/utils/downloadActivityFilter";

export type DownloadKind =
	| "modpack"
	| "mod"
	| "resourcepack"
	| "shader"
	| "datapack"
	| "world"
	| "minecraft"
	| "update"
	| "content";

export interface ActiveDownloadMeta {
	name: string;
	kind: DownloadKind;
	iconUrl?: string;
}

export interface CompletedDownload {
	id: string;
	name: string;
	kind?: DownloadKind;
	iconUrl?: string;
	phase: string;
	bytes: number;
	totalBytes: number;
	files: number;
	totalFiles: number;
	speedBps: number;
	finishedAt: number;
}

interface ModpackProgressPayload {
	phase?: string;
	status?: string;
	percent?: number;
	current?: number;
	total?: number;
	bytesDownloaded?: number;
	totalBytes?: number;
}

const HISTORY_KEY = "luxmc_download_history";
const HISTORY_LIMIT = 30;
const RAW_PHASES = new Set([
	"downloading",
	"files",
	"mods",
	"overrides",
	"extracting",
	"validation",
	"indexing",
	"preparing",
	"package",
	"assets",
	"libraries",
	"done",
	"complete",
]);

function looksLikeRawFile(name: string): boolean {
	const trimmed = name.trim();
	if (!trimmed) return true;
	const lower = trimmed.toLowerCase();
	if (RAW_PHASES.has(lower)) return true;
	if (lower.includes("/") || lower.includes("\\")) return true;
	if (/\.(jar|zip|json|mrpack|sha1|sha256|gz|tar|tmp|part|class|png|ogg|dat)$/i.test(lower)) return true;
	if (/^[a-f0-9]{16,}$/i.test(lower)) return true;
	return false;
}

let listening = false;
let current = $state<DownloadProgress | null>(null);
let lastEventAt = $state(0);
let history = $state<CompletedDownload[]>([]);
let activeMeta = $state<ActiveDownloadMeta | null>(null);
let localPlaceholder = false;
let sessionTotalBytes = $state(0);
let sessionDownloadedBytes = $state(0);
let unifiedPercent = $state(0);
let liveNetBps = $state(0);
let liveDiskBps = $state(0);
let osNetBps = 0;
let osNetAt = 0;
let lastBytes = 0;
let lastFile = "";
let lastPhase = "";
let lastSampleAt = 0;
let lastModpackCount = 0;
let lastModpackAt = 0;
let lastActivityAt = 0;
let sessionSawDownload = false;

function loadHistory(): void {
	if (typeof window === "undefined") return;
	try {
		const raw = window.localStorage.getItem(HISTORY_KEY);
		if (!raw) return;
		const parsed: unknown = JSON.parse(raw);
		if (!Array.isArray(parsed)) return;
		history = parsed
			.filter((item): item is CompletedDownload =>
				Boolean(item) &&
				typeof item === "object" &&
				typeof item.id === "string" &&
				typeof item.name === "string" &&
				typeof item.finishedAt === "number" &&
				isTrackableDownloadName(item.name) &&
				!looksLikeRawFile(item.name)
			)
			.slice(0, HISTORY_LIMIT);
	} catch {
		history = [];
	}
}

function persist(): void {
	if (typeof window === "undefined") return;
	try {
		window.localStorage.setItem(HISTORY_KEY, JSON.stringify($state.snapshot(history)));
	} catch {
		return;
	}
}

function resetSessionCounters(): void {
	sessionTotalBytes = 0;
	sessionDownloadedBytes = 0;
	unifiedPercent = 0;
	liveNetBps = 0;
	liveDiskBps = 0;
	osNetBps = 0;
	osNetAt = 0;
	lastBytes = 0;
	lastFile = "";
	lastPhase = "";
	lastSampleAt = 0;
	lastModpackCount = 0;
	lastModpackAt = 0;
	lastActivityAt = 0;
	sessionSawDownload = false;
}

function mapPhasePercent(kind: DownloadKind, phase: string, ratio: number): number {
	const r = Math.max(0, Math.min(1, ratio));
	const p = phase.toLowerCase();
	if (kind === "minecraft") {
		if (p.includes("java") || p.includes("runtime")) return 2 + r * 24;
		if (p.includes("librar") || p.includes("client") || p.includes("version")) return 26 + r * 30;
		if (p.includes("asset")) return 56 + r * 38;
		if (p.includes("extract") || p.includes("native") || p.includes("valid")) return 94 + r * 5;
		return 10 + r * 85;
	}
	if (kind === "modpack") {
		if (p === "package" || p === "preparing") return 2 + r * 14;
		if (p === "mods" || p === "files" || p === "downloading") return 16 + r * 69;
		if (p === "overrides" || p === "extracting") return 85 + r * 9;
		if (p === "validation" || p === "indexing" || p === "loader") return 94 + r * 5;
		if (p === "complete" || p === "done") return 100;
		return 10 + r * 85;
	}
	return r * 98;
}

function handle(progress: DownloadProgress): void {
	if (!isTrackableDownload(progress)) return;
	const now = Date.now();
	lastEventAt = now;
	lastActivityAt = now;

	if (transferComplete(progress)) {
		if (!activeMeta) {
			current = null;
			resetSessionCounters();
		}
		return;
	}

	sessionSawDownload = true;
	const bytes = progress.bytesDownloaded ?? 0;
	const total = progress.totalBytes ?? 0;
	const phase = (progress.phase || "downloading").toLowerCase();
	const currentFile = progress.currentFile || "";

	if (phase !== lastPhase || (currentFile && lastFile && currentFile !== lastFile && bytes < lastBytes)) {
		lastBytes = bytes;
		lastSampleAt = now;
		lastPhase = phase;
		lastFile = currentFile;
	}

	const reportedBps = progress.speed?.bytesPerSecond ?? 0;
	let measuredNet = reportedBps;
	if (lastSampleAt > 0 && now > lastSampleAt && bytes > lastBytes) {
		const dt = (now - lastSampleAt) / 1000;
		if (dt >= 0.12) {
			const delta = bytes - lastBytes;
			const deltaBps = delta / dt;
			measuredNet = Math.max(reportedBps, deltaBps);
			sessionDownloadedBytes += delta;
			lastBytes = bytes;
			lastSampleAt = now;
		}
	} else if (bytes < lastBytes) {
		lastBytes = bytes;
		lastSampleAt = now;
	}
	if (currentFile) lastFile = currentFile;
	if (total > 0 && total > sessionTotalBytes) {
		sessionTotalBytes = total;
	}

	const freshOsNet = now - osNetAt < 2200 ? osNetBps : 0;
	const isDiskHeavy = phase.includes("extract") || phase.includes("override") || phase.includes("valid") || phase.includes("index") || phase.includes("java");
	const combinedNet = Math.max(measuredNet, freshOsNet);
	const targetNet = isDiskHeavy && reportedBps === 0 && freshOsNet < 65536 ? 0 : Math.max(0, combinedNet);
	const targetDisk = isDiskHeavy
		? Math.max(targetNet * 1.4, 18 * 1024 * 1024)
		: targetNet * 1.08;

	liveNetBps = liveNetBps > 0 ? liveNetBps * 0.35 + targetNet * 0.65 : targetNet;
	liveDiskBps = liveDiskBps > 0 ? liveDiskBps * 0.35 + targetDisk * 0.65 : targetDisk;

	const ratio = total > 0 ? bytes / total : progress.total > 0 ? progress.completed / progress.total : 0;
	const kind = activeMeta?.kind ?? "content";
	const mapped = mapPhasePercent(kind, phase, ratio);
	unifiedPercent = Math.min(99, Math.max(unifiedPercent, mapped));

	localPlaceholder = false;
	current = progress;
}

function handleModpackEvent(payload: ModpackProgressPayload): void {
	if (!payload) return;
	const now = Date.now();
	const phase = (payload.phase || "mods").toLowerCase();
	if (phase === "cancelled" || phase === "cancelling") return;

	lastEventAt = now;
	lastActivityAt = now;
	sessionSawDownload = true;

	const cur = payload.current ?? 0;
	const tot = payload.total ?? 0;
	let ratio = 0;
	if (typeof payload.percent === "number" && payload.percent >= 0) {
		ratio = Math.min(1, payload.percent / 100);
	} else if (tot > 0) {
		ratio = Math.min(1, cur / tot);
	}

	const mapped = mapPhasePercent("modpack", phase, ratio);
	unifiedPercent = Math.min(99, Math.max(unifiedPercent, mapped));

	if (cur > lastModpackCount && lastModpackAt > 0) {
		const dt = Math.max(0.15, (now - lastModpackAt) / 1000);
		const filesPerSec = (cur - lastModpackCount) / dt;
		const avgModBytes = 1.6 * 1024 * 1024;
		const estBps = Math.min(95 * 1024 * 1024, filesPerSec * avgModBytes);
		sessionDownloadedBytes += (cur - lastModpackCount) * avgModBytes;
		if (phase === "mods" || phase === "files" || phase === "downloading") {
			liveNetBps = liveNetBps > 0 ? liveNetBps * 0.45 + estBps * 0.55 : estBps;
			liveDiskBps = liveDiskBps > 0 ? liveDiskBps * 0.45 + estBps * 1.12 * 0.55 : estBps * 1.12;
		} else {
			liveNetBps = liveNetBps * 0.5;
			liveDiskBps = liveDiskBps > 0 ? liveDiskBps * 0.45 + estBps * 1.6 * 0.55 : estBps * 1.6;
		}
		lastModpackCount = cur;
		lastModpackAt = now;
	} else if (cur > 0 && lastModpackAt === 0) {
		lastModpackCount = cur;
		lastModpackAt = now;
	} else if (phase === "extracting" || phase === "overrides" || phase === "validation") {
		liveNetBps = liveNetBps * 0.4;
		liveDiskBps = Math.max(liveDiskBps * 0.7, 14 * 1024 * 1024);
	}
}

function decayLiveRates(): void {
	const age = Date.now() - lastActivityAt;
	if (age > 1600) {
		liveNetBps = liveNetBps < 4096 ? 0 : liveNetBps * 0.55;
		liveDiskBps = liveDiskBps < 4096 ? 0 : liveDiskBps * 0.55;
	}
	if (age > 4500) {
		liveNetBps = 0;
		liveDiskBps = 0;
	}
}

export const downloadActivity = {
	start(): void {
		if (listening || typeof window === "undefined") return;
		listening = true;
		loadHistory();
		void listenDownloadProgress(handle).catch(() => { listening = false; });
		void listen<ModpackProgressPayload>("modpack-progress", (ev) => {
			handleModpackEvent(ev.payload);
		}).catch(() => {});
		startVisibleInterval(decayLiveRates, 500);
	},
	get current(): DownloadProgress | null {
		return current;
	},
	get activeMeta(): ActiveDownloadMeta | null {
		return activeMeta;
	},
	get history(): CompletedDownload[] {
		return history;
	},
	get active(): boolean {
		return (current !== null && !transferComplete(current)) || activeMeta !== null;
	},
	get unifiedPercent(): number {
		return unifiedPercent;
	},
	get sessionDownloadedBytes(): number {
		return Math.max(sessionDownloadedBytes, current?.bytesDownloaded ?? 0);
	},
	get sessionTotalBytes(): number {
		return Math.max(sessionTotalBytes, current?.totalBytes ?? 0);
	},
	get speedBps(): number {
		return liveNetBps;
	},
	get diskReadBps(): number {
		return liveDiskBps;
	},
	recordNetworkSample(receivedBps: number, isActiveDownload: boolean): void {
		const now = Date.now();
		const clean = Number.isFinite(receivedBps) && receivedBps > 0 ? receivedBps : 0;
		osNetBps = clean;
		osNetAt = now;
		if (!isActiveDownload) return;
		lastActivityAt = now;
		if (clean > 0) {
			const targetNet = Math.max(clean, liveNetBps * 0.65);
			const targetDisk = Math.max(clean * 1.08, liveDiskBps * 0.65);
			liveNetBps = liveNetBps > 0 ? liveNetBps * 0.3 + targetNet * 0.7 : targetNet;
			liveDiskBps = liveDiskBps > 0 ? liveDiskBps * 0.3 + targetDisk * 0.7 : targetDisk;
		}
	},
	get lastEventAt(): number {
		return lastEventAt;
	},
	get sourceLabel(): string {
		return activeMeta?.name || "";
	},
	beginLocal(name: string, meta?: Partial<ActiveDownloadMeta>): void {
		const inferredKind: DownloadKind =
			meta?.kind ??
			(name.toLowerCase().startsWith("minecraft ") ? "minecraft" : "modpack");
		resetSessionCounters();
		activeMeta = {
			name,
			kind: inferredKind,
			iconUrl: meta?.iconUrl || (inferredKind === "minecraft" ? "/grass_block.png" : ""),
		};
		localPlaceholder = true;
		lastEventAt = Date.now();
		lastActivityAt = Date.now();
		unifiedPercent = 2;
		current = {
			phase: "preparing",
			total: 0,
			completed: 0,
			currentFile: name,
			bytesDownloaded: 0,
			totalBytes: 0,
			speed: null,
		};
	},
	finishLocal(recordIfDownloaded = false): void {
		if (recordIfDownloaded && activeMeta && sessionSawDownload) {
			const entry: CompletedDownload = {
				id: `${activeMeta.kind}:${activeMeta.name}:${Date.now()}`,
				name: activeMeta.name,
				kind: activeMeta.kind,
				iconUrl: activeMeta.iconUrl || (activeMeta.kind === "minecraft" ? "/grass_block.png" : ""),
				phase: "complete",
				bytes: this.sessionDownloadedBytes,
				totalBytes: Math.max(this.sessionTotalBytes, this.sessionDownloadedBytes),
				files: current?.completed ?? 0,
				totalFiles: current?.total ?? 0,
				speedBps: 0,
				finishedAt: Date.now(),
			};
			history = [entry, ...history.filter(item => item.name !== entry.name)].slice(0, HISTORY_LIMIT);
			persist();
		}
		if (!localPlaceholder && !activeMeta) return;
		current = null;
		activeMeta = null;
		localPlaceholder = false;
		lastEventAt = 0;
		resetSessionCounters();
	},
	cancelActive(): void {
		current = null;
		activeMeta = null;
		localPlaceholder = false;
		lastEventAt = 0;
		resetSessionCounters();
		persist();
	},
	clearHistory(): void {
		history = [];
		persist();
	},
	completeInstall(name: string, id: string, iconUrl = "", kind: DownloadKind = "modpack"): void {
		const finalBytes = Math.max(this.sessionTotalBytes, this.sessionDownloadedBytes);
		const entry: CompletedDownload = {
			id: `${kind}:${id}`,
			name,
			kind,
			iconUrl: iconUrl || activeMeta?.iconUrl || "",
			phase: "complete",
			bytes: finalBytes,
			totalBytes: finalBytes,
			files: current?.completed ?? 0,
			totalFiles: current?.total ?? 0,
			speedBps: 0,
			finishedAt: Date.now(),
		};
		history = [entry, ...history.filter(item => item.id !== entry.id)].slice(0, HISTORY_LIMIT);
		current = null;
		activeMeta = null;
		localPlaceholder = false;
		lastEventAt = 0;
		resetSessionCounters();
		persist();
	},
};
