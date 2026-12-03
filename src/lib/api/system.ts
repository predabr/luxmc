import { api } from "./client";
import type {
	EnvCheckResult,
	StorageBreakdown,
	StorageFullReport,
	StorageOptimizeResult,
	ChangelogEntry,
	DriveInfo,
	DownloadRootInfo,
} from "./types";

export async function ping(): Promise<string> {
	return api.invoke<string>("ping");
}

export async function appRestart(): Promise<void> {
	return api.invoke<void>("app_restart");
}

export async function appSystemLocale(): Promise<string | null> {
	return api.invoke<string | null>("app_system_locale");
}

export async function appDataDirectory(): Promise<string> {
    return api.invoke<string>("app_data_directory");
}

export async function appOpenDataDirectory(): Promise<void> {
    return api.invoke<void>("app_open_data_directory");
}

let cachedMediaServerToken: string | null = null;

export async function mediaServerPort(): Promise<number | null> {
	return api.invoke<number | null>("media_server_port");
}

export async function mediaServerToken(): Promise<string> {
	if (cachedMediaServerToken) return cachedMediaServerToken;
	const token = await api.invoke<string>("media_server_token");
	cachedMediaServerToken = token;
	return token;
}

export async function appInit(): Promise<{
	devMode: boolean;
	tokenWarning?: string | null;
	account: {
		id: string;
		username: string;
		uuid: string;
		refreshToken: string;
		accessToken: string | null;
		expiresAt: string | null;
		createdAt: string;
		updatedAt: string;
		skinUrl?: string | null;
		skinVariant?: string | null;
		capeUrl?: string | null;
	} | null;
	profiles: Array<{
		id: string;
		name: string;
		icon: string;
		mcVersion: string;
		loader: string;
		loaderVersion: string | null;
		javaPath: string | null;
		jvmArgs: string | null;
		resolutionW: number | null;
		resolutionH: number | null;
		fullscreen: boolean;
		gameDir: string;
		createdAt: string;
		updatedAt: string;
		favorite: boolean;
		notes: string | null;
		lastPlayed: string | null;
		launchCount: number;
		modCount: number;
		diskUsage: number;
		ramMb: number | null;
		instanceGroup: string | null;
		autoOptimize?: boolean;
		useVulkan?: boolean;
		useGamemode?: boolean;
		useMangohud?: boolean;
		forceDedicatedGpu?: boolean;
		useGamescope?: boolean;
		gamescopeWidth?: number | null;
		gamescopeHeight?: number | null;
		gamescopeFsr?: boolean;
		forceFullVerification?: boolean;
	}>;
	activeProfileId: string | null;
	stressTest?: boolean;
}> {
	return api.invoke("app_init");
}

export async function envCheck(): Promise<EnvCheckResult> {
	return api.invoke("env_check");
}

export interface SystemSpecs {
	osDistro: string;
	kernelVersion: string;
	arch: string;
	totalRamMb: number;
	launcherVersion: string;
	gpuVendor: string;
	gpuRenderer: string;
	gpuSupportsZink: boolean;
}

export async function getSystemSpecs(): Promise<SystemSpecs> {
	return api.invoke<SystemSpecs>("get_system_specs");
}

export interface NetworkThroughputSample {
	receivedBytesPerSecond: number;
	transmittedBytesPerSecond: number;
	sampleMilliseconds: number;
}

export async function networkThroughputSample(): Promise<NetworkThroughputSample> {
	return api.invoke<NetworkThroughputSample>("network_throughput_sample");
}

export interface SystemResourceSample {
	cpuPercent: number;
	usedMemoryMb: number;
	totalMemoryMb: number;
	sampleMilliseconds: number;
}

export async function systemResourceSample(): Promise<SystemResourceSample> {
	return api.invoke<SystemResourceSample>("system_resource_sample");
}

export async function changelogGet(): Promise<ChangelogEntry[]> {
	return api.invoke<ChangelogEntry[]>("changelog_get");
}

export async function storageBreakdown(): Promise<StorageBreakdown[]> {
	return api.invoke<StorageBreakdown[]>("storage_breakdown");
}

export async function storageFullReport(refresh = false): Promise<StorageFullReport> {
	return api.invoke<StorageFullReport>("storage_full_report", {refresh});
}

export async function storageListDrives(): Promise<DriveInfo[]> {
	return api.invoke<DriveInfo[]>("storage_list_drives");
}

export async function storageDownloadRoot(): Promise<DownloadRootInfo> {
	return api.invoke<DownloadRootInfo>("storage_download_root");
}

export async function storageSetDownloadRoot(path: string): Promise<DownloadRootInfo> {
	return api.invoke<DownloadRootInfo>("storage_set_download_root", { path });
}

export async function storageResetDownloadRoot(): Promise<DownloadRootInfo> {
	return api.invoke<DownloadRootInfo>("storage_reset_download_root");
}

export async function storageClearLogs(): Promise<number> {
	return api.invoke<number>("storage_clear_logs");
}

export async function storageClearCache(): Promise<number> {
	return api.invoke<number>("storage_clear_cache");
}

export async function storageOptimize(): Promise<StorageOptimizeResult> {
	return api.invoke<StorageOptimizeResult>("storage_optimize");
}

export async function storageOpenPath(path: string): Promise<void> {
	return api.invoke<void>("storage_open_path", { path });
}

export async function storageDeleteInstance(id: string): Promise<void> {
	return api.invoke("storage_delete_instance", { id });
}

export async function storageTotal(paths: string[]): Promise<number> {
	return api.invoke<number>("storage_total", { paths });
}

export async function directoryExists(path: string): Promise<boolean> {
	return api.invoke<boolean>("directory_exists", { path });
}

export async function ensureDirectory(path: string): Promise<void> {
	return api.invoke("ensure_directory", { path });
}

export async function readTextFile(path: string): Promise<string> {
	return api.invoke<string>("read_text_file", { path });
}

export async function writeTextFile(path: string, contents: string): Promise<void> {
	return api.invoke("write_text_file", { path, contents });
}

export async function deleteFileOrDir(path: string): Promise<void> {
	return api.invoke("delete_file_or_dir", { path });
}

export async function openPortalAccount(mode: "login" | "register" | "recover"): Promise<void> {
    const url = `https://luxmc-official-3.sldz.shop/conta.html?mode=${mode}`;
    if (typeof window !== "undefined" && window.electronAPI) {
        await api.invoke<boolean>("open_url", { url });
    } else {
        const { openUrl } = await import("@tauri-apps/plugin-opener");
        await openUrl(url);
    }
}

export async function clientOverlayClose(): Promise<void> {
	return api.invoke("client_overlay_close");
}
