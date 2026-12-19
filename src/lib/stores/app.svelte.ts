import { launchTiming } from "$lib/utils/launchTiming";

let devMode = $state(false);
let performanceMode = $state(false);
let isScrolling = $state(false);
let showCutscene = $state(false);
let showProfileModal = $state(false);
let showSettingsModal = $state(false);
let settingsModalTab = $state<string>("general");
let isGameRunning = $state(false);
let isStopping = $state(false);
let isLaunching = $state(false);
let launchStatusText = $state("");
let launchingProfileId = $state<string | null>(null);
let wasManuallyTerminated = $state(false);
let activeGameDetails = $state<{ name: string; version: string; loader: string; profileId?: string } | null>(null);
let gameSessionRevision = $state(0);
let activeLaunchSessionId = $state<string | null>(null);
let lastLaunchError = $state("");
let launchAttemptStartedAt = $state(0);
let launchStage = $state("preparing");
let launchDownloadPercent = $state<number | null>(null);
let launchDownloadPhase = $state("");

export const appState = {
    get launchStage() { return launchStage; },
    set launchStage(value: string) { launchStage = value; },
    get launchDownloadPercent() { return launchDownloadPercent; },
    set launchDownloadPercent(value: number | null) { launchDownloadPercent = value; },
    get launchDownloadPhase() { return launchDownloadPhase; },
    set launchDownloadPhase(value: string) { launchDownloadPhase = value; },
    get launchAttemptStartedAt() { return launchAttemptStartedAt; },
    set launchAttemptStartedAt(value: number) { launchAttemptStartedAt = value; },
    get activeLaunchSessionId() { return activeLaunchSessionId; },
    set activeLaunchSessionId(value: string | null) { activeLaunchSessionId = value; },
    get lastLaunchError() { return lastLaunchError; },
    set lastLaunchError(value: string) { lastLaunchError = value; },
    get gameSessionRevision() { return gameSessionRevision; },
    recordGameExit() { gameSessionRevision++; },
    get isScrolling() { return isScrolling; },
    set isScrolling(v: boolean) { isScrolling = v; },
	get performanceMode() { return performanceMode; },
	set performanceMode(v: boolean) { performanceMode = v; },
	get devMode() { return devMode; },
	set devMode(v: boolean) { devMode = v; },
	get showCutscene() { return showCutscene; },
	set showCutscene(v: boolean) { showCutscene = v; },
	get showProfileModal() { return showProfileModal; },
	set showProfileModal(v: boolean) { showProfileModal = v; },
	get showSettingsModal() { return showSettingsModal; },
	set showSettingsModal(v: boolean) { showSettingsModal = v; },
	get settingsModalTab() { return settingsModalTab; },
	set settingsModalTab(v: string) { settingsModalTab = v; },
	openSettings(tab?: string) {
		if (tab) settingsModalTab = tab;
		showSettingsModal = true;
	},
	closeSettings() {
		showSettingsModal = false;
	},
	get isGameRunning() { return isGameRunning; },
	set isGameRunning(v: boolean) { isGameRunning = v; },
	get isStopping() { return isStopping; },
	set isStopping(v: boolean) { isStopping = v; },
	get isLaunching() { return isLaunching; },
	set isLaunching(v: boolean) { if (v && !isLaunching) { launchAttemptStartedAt = Date.now(); launchStage = "preparing"; launchDownloadPercent = null; launchDownloadPhase = ""; launchTiming.begin(); } isLaunching = v; },
	get launchStatusText() { return launchStatusText; },
	set launchStatusText(v: string) { launchStatusText = v; },
	get launchingProfileId() { return launchingProfileId; },
	set launchingProfileId(v: string | null) { launchingProfileId = v; },
	get wasManuallyTerminated() { return wasManuallyTerminated; },
	set wasManuallyTerminated(v: boolean) { wasManuallyTerminated = v; },
	get activeGameDetails() { return activeGameDetails; },
	set activeGameDetails(v: { name: string; version: string; loader: string; profileId?: string } | null) { activeGameDetails = v; },
	playCutscene() { showCutscene = true; },
};

export interface LogEntry {
	id: number;
	timestamp: Date;
	stream: "stdout" | "stderr" | "system" | "game";
	message: string;
}

let logEntries = $state<LogEntry[]>([]);
let logIdCounter = 0;
let pendingLogEntries: LogEntry[] = [];
let logFlushRaf = 0;

function flushPendingLogs() {
	logFlushRaf = 0;
	if (pendingLogEntries.length === 0) return;
	const combined = [...logEntries, ...pendingLogEntries];
	pendingLogEntries = [];
	logEntries = combined.length > 1000 ? combined.slice(combined.length - 850) : combined;
}

export const gameLogs = {
	get entries() { return logEntries; },
	clear() {
		pendingLogEntries = [];
		if (logFlushRaf && typeof cancelAnimationFrame === "function") {
			cancelAnimationFrame(logFlushRaf);
			logFlushRaf = 0;
		}
		logEntries = [];
	},
	add(stream: "stdout" | "stderr" | "system" | "game", message: string) {
		const now = new Date();
		const lines = message.split("\n");
		for (const line of lines) {
			if (!line) continue;
			const trimmed = line.length > 500 ? line.slice(0, 500) + "…" : line;
			pendingLogEntries.push({
				id: ++logIdCounter,
				timestamp: now,
				stream,
				message: trimmed,
			});
		}
		if (pendingLogEntries.length > 1000) {
			pendingLogEntries = pendingLogEntries.slice(-850);
		}
		if (typeof requestAnimationFrame === "function") {
			if (!logFlushRaf) logFlushRaf = requestAnimationFrame(flushPendingLogs);
		} else {
			flushPendingLogs();
		}
	},
};
