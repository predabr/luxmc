import { api } from "./client";
import type {
	HealthCheckResult,
	FileTreeEntry,
	WorldDetail,
	WorldSnapshotInfo,
	ShieldScanResult,
	InstanceMinecraftOptions,
	ConfigFileInfo,
	ProfileRow,
} from "./types";

export async function profilesList(): Promise<ProfileRow[]> {
	return api.invoke<ProfileRow[]>("profiles_list");
}

export async function profilesGet(id: string): Promise<{
	id: string;
	ramMb?: number | null;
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
}> {
	return api.invoke("profiles_get", { id });
}

export async function profilesCreate(input: {
	name: string;
	icon?: string;
	mcVersion: string;
	loader: string;
	loaderVersion?: string;
	javaPath?: string;
	jvmArgs?: string;
	resolutionW?: number;
	resolutionH?: number;
	fullscreen?: boolean;
	gameDir?: string;
	ramMb?: number;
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
	preLaunchHook?: string | null;
	postExitHook?: string | null;
}): Promise<{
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
	ramMb?: number | null;
	autoOptimize: boolean;
	useVulkan: boolean;
	createdAt: string;
	updatedAt: string;
}> {
	return api.invoke("profiles_create", { input });
}

export async function profilesUpdate(input: {
	id: string;
	instanceGroup?: string | null;
	name?: string;
	icon?: string;
	mcVersion?: string;
	loader?: string;
	loaderVersion?: string | null;
	javaPath?: string | null;
	jvmArgs?: string | null;
	resolutionW?: number | null;
	resolutionH?: number | null;
	fullscreen?: boolean;
	gameDir?: string;
	ramMb?: number;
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
	preLaunchHook?: string | null;
	postExitHook?: string | null;
	lastPlayed?: string;
	launchCount?: number;
}): Promise<{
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
	ramMb?: number | null;
	autoOptimize: boolean;
	useVulkan: boolean;
	createdAt: string;
	updatedAt: string;
}> {
	return api.invoke("profiles_update", { input });
}

export async function profilesDelete(id: string): Promise<void> {
	return api.invoke("profiles_delete", { id });
}

export async function instancesList(): Promise<Array<{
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
}>> {
	return api.invoke("instances_list");
}

export async function instancesDuplicate(id: string): Promise<{
	id: string;
	name: string;
	icon: string;
	mcVersion: string;
	loader: string;
	loaderVersion: string | null;
	gameDir: string;
	createdAt: string;
	updatedAt: string;
}> {
	return api.invoke("instances_duplicate", { id });
}

export async function instancesOpenFolder(id: string): Promise<void> {
	return api.invoke("instances_open_folder", { id });
}

export async function instancesScreenshots(id: string): Promise<Array<{
	name: string;
	path: string;
	modified: string;
	dataUrl?: string | null;
	thumbPath?: string | null;
}>> {
	return api.invoke("instances_screenshots", { id });
}

export async function screenshotDelete(path: string): Promise<void> {
	return api.invoke("screenshot_delete", { path });
}

export async function screenshotsOpenFolder(profileId: string): Promise<void> {
	return api.invoke("screenshots_open_folder", { profileId });
}

export async function instanceImportModpack(
	filePath: string,
	profileName: string,
	mcVersion: string,
	loader: string,
	icon?: string,
	ramMb?: number,
    operationId?: string
): Promise<ProfileRow> {
	return api.invoke("instance_import_modpack", { filePath, profileName, mcVersion, loader, icon, ramMb, operationId });
}

export async function instanceCancelImport(operationId?:string): Promise<void> {
	return api.invoke("instance_cancel_import",{operationId});
}

export async function instanceImportMrpack(
	filePath: string,
	profileName: string,
	icon?: string,
	ramMb?: number,
    operationId?: string
): Promise<ProfileRow> {
	return api.invoke("instance_import_mrpack", { filePath, profileName, icon, ramMb, operationId });
}

export async function instanceImportFtb(
	projectId: string,
	versionId: string,
	profileName: string,
	icon?: string,
	ramMb?: number,
    operationId?: string
): Promise<ProfileRow> {
	return api.invoke("instance_import_ftb", { projectId, versionId, profileName, icon, ramMb, operationId });
}

export async function instanceImportAtlauncher(
	projectId: string,
	versionId: string,
	profileName: string,
	icon?: string,
	ramMb?: number,
    operationId?: string
): Promise<ProfileRow> {
	return api.invoke("instance_import_atlauncher", { projectId, versionId, profileName, icon, ramMb, operationId });
}

export async function instanceImportTechnic(
	projectId: string,
	versionId: string,
	profileName: string,
	icon?: string,
	ramMb?: number,
    operationId?: string
): Promise<ProfileRow> {
	return api.invoke("instance_import_technic", { projectId, versionId, profileName, icon, ramMb, operationId });
}

export async function instanceHealthCheck(profileId: string): Promise<HealthCheckResult> {
	return api.invoke("instance_health_check", { profileId });
}

export async function instanceRepairModpack(profileId: string): Promise<number> {
	return api.invoke<number>("instance_repair_modpack", { profileId });
}

export async function instanceFileTree(profileId: string, subPath?: string): Promise<FileTreeEntry[]> {
	return api.invoke("instance_file_tree", { profileId, subPath });
}

export async function instanceSyncModCount(profileId: string): Promise<number> {
	return api.invoke<number>("instance_sync_mod_count", { profileId });
}

export async function instanceFileRead(profileId: string, path: string): Promise<string> {
	return api.invoke<string>("instance_file_read", { profileId, path });
}

export async function instanceFileWrite(
	profileId: string,
	path: string,
	content: string
): Promise<void> {
	return api.invoke<void>("instance_file_write", { profileId, path, content });
}

export async function instanceFileDelete(profileId: string, path: string): Promise<void> {
	return api.invoke<void>("instance_file_delete", { profileId, path });
}

export async function instanceExport(profileId: string, destPath: string): Promise<string> {
	return api.invoke("instance_export", { profileId, destPath });
}

export async function instanceSetNotes(profileId: string, notes: string | null): Promise<void> {
	return api.invoke("instance_set_notes", { profileId, notes });
}

export async function instanceSetFavorite(profileId: string, favorite: boolean): Promise<void> {
	return api.invoke("instance_set_favorite", { profileId, favorite });
}

export async function instanceModToggle(profileId: string, fileName: string, enabled: boolean): Promise<string> {
	return api.invoke<string>("instance_mod_toggle", { profileId, fileName, enabled });
}

export async function instanceModDelete(profileId: string, fileName: string): Promise<void> {
	return api.invoke("instance_mod_delete", { profileId, fileName });
}

export async function instanceModAdd(profileId: string, sourcePath: string, worldName?: string): Promise<string> {
	return api.invoke<string>("instance_mod_add", { profileId, sourcePath });
}

export async function instanceModAddBytes(profileId: string, fileName: string, dataBase64: string): Promise<string> {
	return api.invoke<string>("instance_mod_add_bytes", { profileId, fileName, dataBase64 });
}

export async function instanceModsOpenFolder(profileId: string): Promise<void> {
	return api.invoke("instance_mods_open_folder", { profileId });
}

export async function instancePackAdd(profileId: string, packType: string, sourcePath: string, worldName?: string): Promise<string> {
	return api.invoke<string>("instance_pack_add", { profileId, packType, sourcePath, worldName });
}

export async function instancePackDelete(profileId: string, packType: string, fileName: string, worldName?: string): Promise<void> {
	return api.invoke("instance_pack_delete", { profileId, packType, fileName, worldName });
}

export async function instancePackOpenFolder(profileId: string, packType: string, worldName?: string): Promise<void> {
	return api.invoke("instance_pack_open_folder", { profileId, packType, worldName });
}

export async function instanceExportZip(profileId: string, outputPath: string): Promise<string> {
	return api.invoke<string>("instance_export_zip", { profileId, outputPath });
}

export async function instanceBackupSaves(profileId: string, outputPath: string): Promise<string> {
	return api.invoke<string>("instance_backup_saves", { profileId, outputPath });
}

export async function instanceRestoreSaves(profileId: string, zipPath: string): Promise<string> {
	return api.invoke<string>("instance_restore_saves", { profileId, zipPath });
}

export async function instanceRepair(profileId: string): Promise<void> {
	return api.invoke("instance_repair", { profileId });
}

export async function instanceDiskUsage(profileId: string): Promise<number> {
	return api.invoke<number>("instance_disk_usage", { profileId });
}

export async function versionRepair(versionId: string): Promise<void> {
	return api.invoke("version_repair", { versionId });
}

export async function instanceWorldsList(profileId: string): Promise<WorldDetail[]> {
	return api.invoke<WorldDetail[]>("instance_worlds_list", { profileId });
}

export async function instanceWorldDelete(profileId: string, folderName: string): Promise<void> {
	return api.invoke<void>("instance_world_delete", { profileId, folderName });
}

export async function instanceWorldImport(profileId: string, sourcePath: string): Promise<WorldDetail> {
	return api.invoke<WorldDetail>("instance_world_import", { profileId, sourcePath });
}

export async function instanceExportShareCode(profileId: string): Promise<string> {
	return api.invoke<string>("instance_export_share_code", { profileId });
}

export async function instanceImportShareCode(shareCode: string): Promise<ProfileRow> {
	return api.invoke<ProfileRow>("instance_import_share_code", { shareCode });
}

export async function instanceWorldSnapshotCreate(
	profileId: string,
	folderName: string,
	label?: string
): Promise<WorldSnapshotInfo> {
	return api.invoke<WorldSnapshotInfo>("instance_world_snapshot_create", {
		profileId,
		folderName,
		label
	});
}

export async function instanceWorldSnapshotsList(
	profileId: string,
	folderName: string
): Promise<WorldSnapshotInfo[]> {
	return api.invoke<WorldSnapshotInfo[]>("instance_world_snapshots_list", {
		profileId,
		folderName
	});
}

export async function instanceWorldSnapshotRestore(
	profileId: string,
	folderName: string,
	filename: string
): Promise<void> {
	return api.invoke<void>("instance_world_snapshot_restore", {
		profileId,
		folderName,
		filename
	});
}

export async function instanceWorldSnapshotDelete(
	profileId: string,
	folderName: string,
	filename: string
): Promise<void> {
	return api.invoke<void>("instance_world_snapshot_delete", {
		profileId,
		folderName,
		filename
	});
}

export interface WorldChunkInfo {
	x: number;
	z: number;
	status?: string | null;
	dataVersion?: number | null;
}

export interface RegionSummary {
	regionFile: string;
	totalChunksAllocated: number;
	sampleChunks: WorldChunkInfo[];
}

export async function instanceWorldInspectRegion(
	profileId: string,
	folderName: string,
	regionFile?: string
): Promise<RegionSummary | null> {
	return api.invoke<RegionSummary | null>("instance_world_inspect_region", {
		profileId,
		folderName,
		regionFile
	});
}

export async function instanceShieldScan(profileId: string): Promise<ShieldScanResult> {
	return api.invoke<ShieldScanResult>("instance_shield_scan", { profileId });
}

export async function instanceOptionsGet(profileId: string): Promise<InstanceMinecraftOptions> {
	return api.invoke<InstanceMinecraftOptions>("instance_options_get", { profileId });
}

export async function instanceOptionsSet(
	profileId: string,
	options: InstanceMinecraftOptions
): Promise<void> {
	return api.invoke<void>("instance_options_set", { profileId, options });
}

export async function instanceConfigList(profileId: string): Promise<string[]> {
	return api.invoke<string[]>("instance_config_list", { profileId });
}

export async function instanceConfigRead(
	profileId: string,
	relativePath: string
): Promise<ConfigFileInfo> {
	return api.invoke<ConfigFileInfo>("instance_config_read", { profileId, relativePath });
}

export async function instanceConfigWrite(
	profileId: string,
	relativePath: string,
	content: string
): Promise<void> {
	return api.invoke<void>("instance_config_write", { profileId, relativePath, content });
}

export async function optimizerTrimMemory(): Promise<boolean> {
	return api.invoke<boolean>("optimizer_trim_memory");
}

export async function optimizerNativeCpuProfile(): Promise<{
	cores: number;
	avx2: boolean;
	avx512: boolean;
	sse42: boolean;
	aes: boolean;
	engine: string;
}> {
	return api.invoke("optimizer_native_cpu_profile");
}

export async function instanceInstallQuickPack(
	profileId: string,
	packType: string,
	projectId: string
): Promise<string> {
	return api.invoke<string>("instance_install_quick_pack", { profileId, packType, projectId });
}


export interface ContentIcon { name: string; icon: string | null; iconKey: string; resolved: boolean; }
const contentIconRequests = new Map<string, Promise<ContentIcon[]>>();
export async function instanceContentIcons(profileId: string, subPath: string, fileNames: string[], lookup = false, cacheImages = false): Promise<ContentIcon[]> {
    const key = JSON.stringify([profileId, subPath, fileNames, lookup, cacheImages]);
    const pending = contentIconRequests.get(key);
    if (pending) return pending;
    const request = api.invoke<ContentIcon[]>("instance_content_icons", { profileId, subPath, fileNames, lookup, cacheImages }).finally(() => contentIconRequests.delete(key));
    contentIconRequests.set(key, request);
    return request;
}

export const instanceBeginImport = (): Promise<string> => api.invoke("instance_begin_import");
export const instanceEndImport = (operationId:string): Promise<void> => api.invoke("instance_end_import",{operationId});
