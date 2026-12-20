import { api } from "./client";
import type { JavaScanResult, JavaInstallStatus, DepCheckResult, ModpackUpdateInfo, ModpackVersionDiff } from "./types";

const JAVA_SCAN_TTL_MS = 60_000;
let javaScanCache: { at: number; value: JavaScanResult } | null = null;
let javaScanPending: Promise<JavaScanResult> | null = null;

export function invalidateJavaScanCache() {
	javaScanCache = null;
}

export async function javaScan(): Promise<JavaScanResult> {
	if (javaScanCache && Date.now() - javaScanCache.at < JAVA_SCAN_TTL_MS) return javaScanCache.value;
	if (!javaScanPending) {
		javaScanPending = api.invoke<JavaScanResult>("java_scan")
			.then((value) => {
				javaScanCache = { at: Date.now(), value };
				return value;
			})
			.finally(() => { javaScanPending = null; });
	}
	return javaScanPending;
}

export async function javaInstall(major: number): Promise<JavaInstallStatus> {
	const result = await api.invoke<JavaInstallStatus>("java_install", { major });
	invalidateJavaScanCache();
	return result;
}

export async function javaUninstall(major: number): Promise<void> {
	await api.invoke("java_uninstall", { major });
	invalidateJavaScanCache();
}

export async function modsCheckMissingDeps(
	profileId: string,
	mcVersion: string,
	loader: string
): Promise<DepCheckResult> {
	return api.invoke<DepCheckResult>("mods_check_missing_deps", { profileId, mcVersion, loader });
}

export async function modsInstallMissingDeps(
	profileId: string,
	mcVersion: string,
	loader: string,
	projectIds: string[]
): Promise<number> {
	return api.invoke<number>("mods_install_missing_deps", { profileId, mcVersion, loader, projectIds });
}

export async function modpackCheckUpdate(profileId: string): Promise<ModpackUpdateInfo> {
	return api.invoke<ModpackUpdateInfo>("modpack_check_update", { profileId });
}

export async function modpackUpdateAtomic(
	profileId: string,
	versionId: string,
	source: string,
	projectId: string
): Promise<void> {
	return api.invoke("modpack_update_atomic", { profileId, versionId, source, projectId });
}

export async function modpackVersionDiff(
	profileId: string,
	versionId: string,
	source: string
): Promise<ModpackVersionDiff> {
	return api.invoke<ModpackVersionDiff>("modpack_version_diff", { profileId, versionId, source });
}
