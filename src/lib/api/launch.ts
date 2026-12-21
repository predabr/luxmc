import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
import { z } from "zod";
import { api } from "./client";
import { appState } from "$lib/stores/app.svelte";
import { downloadActivity } from "$lib/stores/downloadActivity.svelte";
import { launchTiming } from "$lib/utils/launchTiming";
import { categorizeLaunchError, reportTelemetry } from "./telemetry";

export function sanitizeLaunchDiagnostic(value: unknown): string {
    return String(value).replace(/(?:authorization[\s:="']+(?:bearer\s+)?|bearer\s+|(?:access[_-]?token|refresh[_-]?token|session[_-]?id|password)[\s:="']+)[^\s"',;]+|eyJ[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+/gi, "[redacted]").slice(0, 4096);
}

export async function launchGame(request: {
	versionId: string;
	accountId: string;
	profileId: string;
	enableVulkan?: boolean;
	skinUrl?: string | null;
	skinVariant?: string | null;
	capeUrl?: string | null;
	serverIp?: string | null;
	serverPort?: number | null;
	quickPlaySingleplayer?: string | null;
}): Promise<{ pid: number; sessionId?: string }> {
    const revision = appState.gameSessionRevision;
    appState.launchAttemptStartedAt = Date.now();
    appState.lastLaunchError = "";
    appState.wasManuallyTerminated = false;
    const sessionId = crypto.randomUUID();
    appState.activeLaunchSessionId = sessionId;
    let result: { pid: number; sessionId?: string };
    launchTiming.mark("invoke");
    try {
        result = await api.invoke<{ pid: number; sessionId?: string }>("launch_game", { request: { ...request, sessionId } });
    } catch (error) {
        void reportTelemetry("launch_failed", categorizeLaunchError(error));
        launchTiming.markStage("failed");
        appState.lastLaunchError = sanitizeLaunchDiagnostic(error);
        throw new Error(appState.lastLaunchError);
    }
    if (revision !== appState.gameSessionRevision || result.pid <= 0) {
        void reportTelemetry("launch_failed", "unknown");
        launchTiming.markStage("failed");
        appState.lastLaunchError = "O Minecraft encerrou durante o início. Consulte os logs da instância.";
        throw new Error("O Minecraft encerrou durante o início. Consulte os logs da instância.");
    }
    launchTiming.mark("spawned");
    appState.activeLaunchSessionId = result.sessionId || sessionId;
    return result;
}

export async function gameLaunchStatus(pid: number, sessionId?: string): Promise<{ running: boolean; windowReady: boolean }> {
    return api.invoke("game_launch_status", { pid, ...(sessionId ? { sessionId } : {}) });
}

export interface ActiveGameMetrics {
	pid: number;
	memoryMb: number;
	cpuPercent: number;
	uptimeSecs: number;
}

export async function activeGameMetrics(): Promise<ActiveGameMetrics | null> {
	return api.invoke<ActiveGameMetrics | null>("active_game_metrics");
}

export interface LaunchSession {
    sessionId: string;
    profileId: string;
    versionId: string;
    phase: "preparing" | "startingJava" | "waitingForWindow" | "opened" | "failed" | "cancelled" | "exited";
    stage: string;
    failedStage?: string | null;
    pid: number;
    startedAt: string;
    updatedAt: string;
    elapsedSeconds: number;
    error: string | null;
    exitCode: number | null;
}

export function launchSessionStatus(): Promise<LaunchSession | null> {
    return api.invoke("launch_session_status");
}

export function cancelLaunch(sessionId: string): Promise<boolean> {
    return api.invoke("cancel_launch", { sessionId });
}

export async function stopGame(pid?: number): Promise<boolean> {
	return api.invoke("stop_game", { pid });
}

export async function loadersVersions(loader: string, mcVersion: string): Promise<{
	supportedGameVersions?: string[] | null;
	versions: Array<{
		id: string;
		stable: boolean;
	}>;
}> {
	return api.invoke("loaders_versions", { loader, mcVersion });
}

export interface VersionsListResponse {
	versions: Array<{
		id: string;
		versionType: string;
		url: string;
		releaseTime: string;
	}>;
	latestRelease: string;
	latestSnapshot: string;
}

const VERSIONS_LIST_TTL_MS = 30_000;
let versionsListCache: { at: number; value: VersionsListResponse } | null = null;
let versionsListPending: Promise<VersionsListResponse> | null = null;

export function invalidateVersionsListCache() {
	versionsListCache = null;
}

export async function versionsList(): Promise<VersionsListResponse> {
	if (versionsListCache && Date.now() - versionsListCache.at < VERSIONS_LIST_TTL_MS) return versionsListCache.value;
	if (!versionsListPending) {
		versionsListPending = api.invoke<VersionsListResponse>("versions_list")
			.then((value) => {
				versionsListCache = { at: Date.now(), value };
				return value;
			})
			.finally(() => { versionsListPending = null; });
	}
	return versionsListPending;
}

export async function fetchVersionsDirect(): Promise<{
	versions: Array<{ id: string; versionType: string; releaseTime: string }>;
	latestRelease: string;
	latestSnapshot: string;
}> {
	const resp = await fetch("https://launchermeta.mojang.com/mc/game/version_manifest_v2.json");
	if (!resp.ok) throw new Error(uiText("ui.fcb9e551a3386696", {arg0: (resp.status)}));
	const data = z.object({ latest: z.object({ release: z.string(), snapshot: z.string() }), versions: z.array(z.object({ id: z.string(), type: z.string(), releaseTime: z.string() })) }).parse(await resp.json());
	return {
		versions: data.versions.map((v) => ({
			id: v.id,
			versionType: v.type,
			releaseTime: v.releaseTime,
		})),
		latestRelease: data.latest.release,
		latestSnapshot: data.latest.snapshot,
	};
}

export async function versionsListWithRetry(maxAttempts = 3): Promise<{
	versions: Array<{ id: string; versionType: string; url: string; releaseTime: string }>;
	latestRelease: string;
	latestSnapshot: string;
}> {
	let lastError: unknown;
	for (let attempt = 1; attempt <= maxAttempts; attempt += 1) {
		try {
			let response: Awaited<ReturnType<typeof versionsList>>;
			try {
				response = await versionsList();
				if (!response.versions.some((version) => version.id.trim() && version.versionType === "release")) {
					throw new Error("O catálogo oficial não retornou versões válidas.");
				}
			} catch (error) {
				const direct = await fetchVersionsDirect();
				if (!direct.versions.some((version) => version.id.trim() && version.versionType === "release")) {
					throw new Error(`Catálogo principal: ${String(error)}; catálogo direto sem versões válidas.`);
				}
				response = { ...direct, versions: direct.versions.map((version) => ({ ...version, url: "" })) };
			}
			return {
				...response,
				versions: response.versions.filter((version) => version.id.trim())
			};
		} catch (error) {
			lastError = error;
			if (attempt < maxAttempts) await new Promise((resolve) => setTimeout(resolve, 350 * attempt));
		}
	}
	throw new Error(`Falha ao carregar o catálogo de versões após ${maxAttempts} tentativas: ${String(lastError)}`);
}

export async function versionsDetail(id: string): Promise<{
	id: string;
	versionType: string;
	mainClass: string;
	assetIndex: { id: string; url: string; size: number };
}> {
	return api.invoke("versions_detail", { id });
}

export async function versionsDownload(id: string): Promise<void> {
	return api.invoke("versions_download", { id });
}

export async function versionsCheckInstalled(id: string): Promise<boolean> {
	return api.invoke("versions_check_installed", { id });
}

export async function versionsCacheList(): Promise<Array<{ id: string; metadata: boolean; clientJar: boolean }>> {
	return api.invoke("versions_cache_list");
}
