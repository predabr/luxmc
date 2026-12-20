import { api } from "./client";
import { CatalogCache } from "./catalogCache";
import type {
	ModSearchResultItem,
	ModVersion,
	ModProjectDetails,
	PluginServerTarget,
} from "./types";

const searchCache = new CatalogCache<ModSearchResultItem[]>({
	namespace: "mods-search",
	freshMs: 2 * 60_000,
	staleMs: 30 * 60_000,
	maxAgeMs: 24 * 60 * 60_000,
	maxEntries: 48,
	maxBytes: 4_000_000,
	persistMaxBytes: 384_000,
	persistMaxEntryBytes: 128_000,
	serveStaleOnError: true,
	shouldCache: (value) => value.length > 0
});
const detailsCache = new CatalogCache<ModProjectDetails>({
	namespace: "mods-details",
	freshMs: 5 * 60_000,
	staleMs: 60 * 60_000,
	maxAgeMs: 7 * 24 * 60 * 60_000,
	maxEntries: 32,
	maxBytes: 4_000_000,
	persistMaxBytes: 384_000,
	persistMaxEntryBytes: 192_000,
	serveStaleOnError: true
});
const versionsCache = new CatalogCache<ModVersion[]>({
	namespace: "mods-versions",
	freshMs: 2 * 60_000,
	staleMs: 30 * 60_000,
	maxEntries: 48,
	maxBytes: 2_000_000,
	persistMaxBytes: 192_000,
	persistMaxEntryBytes: 96_000
});
const versionHistoryCache = new CatalogCache<{ versions: ModVersion[]; nextOffset: number | null }>({
	namespace: "mods-version-history",
	freshMs: 2 * 60_000,
	staleMs: 30 * 60_000,
	maxEntries: 32,
	maxBytes: 2_000_000,
	persistMaxBytes: 96_000,
	persistMaxEntryBytes: 96_000
});
const changelogCache = new CatalogCache<string>({
	namespace: "mods-changelog",
	freshMs: 30 * 60_000,
	staleMs: 24 * 60 * 60_000,
	maxAgeMs: 30 * 24 * 60 * 60_000,
	maxEntries: 32,
	maxBytes: 2_000_000,
	persistMaxBytes: 96_000,
	persistMaxEntryBytes: 64_000,
	serveStaleOnError: true
});

function markProjectStale(projectId: string): void {
	const matches = (parts: unknown) =>
		typeof parts === "object" && parts !== null && (parts as { projectId?: unknown }).projectId === projectId;
	detailsCache.markStaleWhere(matches);
	versionsCache.markStaleWhere(matches);
	versionHistoryCache.markStaleWhere(matches);
}

function clearModsCatalogCaches(): void {
	searchCache.clear();
	detailsCache.clear();
	versionsCache.clear();
	versionHistoryCache.clear();
	changelogCache.clear();
}

export async function modsOpenCatalog(provider: 'ftb' | 'technic' | 'atlauncher'): Promise<void> {
    return api.invoke('mods_open_catalog', { provider });
}

export async function modsSearch(
	query: string,
	mcVersion: string,
	limit?: number,
	offset?: number,
	contentType?: string,
	sortBy?: string,
	loader?: string,
	category?: string,
	source?: string
): Promise<Array<ModSearchResultItem>> {
	const args = { query, mcVersion, limit, offset, contentType, sortBy, loader, category, source };
	return searchCache.get({ cmd: "mods_search", ...args }, () =>
		api.invoke<ModSearchResultItem[]>("mods_search", args)
	);
}

export async function modsSearchTyped(
	query: string,
	mcVersion: string,
	contentType: string,
	limit?: number,
	offset?: number,
	sortBy?: string,
	loader?: string,
	category?: string,
	source?: string
): Promise<Array<ModSearchResultItem>> {
	const args = { query, mcVersion, contentType, limit, offset, sortBy, loader, category, source };
	return searchCache.get({ cmd: "mods_search_typed", ...args }, () =>
		api.invoke<ModSearchResultItem[]>("mods_search_typed", args)
	);
}

export async function modsVersions(projectId: string, mcVersion: string, source?: string): Promise<ModVersion[]> {
	const args = { projectId, mcVersion, source };
	return versionsCache.get({ cmd: "mods_versions", ...args }, () =>
		api.invoke<ModVersion[]>("mods_versions", args)
	);
}

export async function modsProjectDetails(projectId: string, source?: string): Promise<ModProjectDetails> {
	const args = { projectId, source };
	return detailsCache.get({ cmd: "mods_project_details", ...args }, () =>
		api.invoke<ModProjectDetails>("mods_project_details", args)
	);
}

export async function modsChangelog(projectId: string, versionId: string, source: string): Promise<string> {
	const args = { projectId, versionId, source };
	return changelogCache.get({ cmd: "mods_changelog", ...args }, () =>
		api.invoke<string>("mods_changelog", args)
	);
}

export async function modsVersionHistory(projectId: string, source: string, offset: number): Promise<{ versions: ModVersion[]; nextOffset: number | null }> {
	const args = { projectId, source, offset };
	return versionHistoryCache.get({ cmd: "mods_version_history", ...args }, () =>
		api.invoke<{ versions: ModVersion[]; nextOffset: number | null }>("mods_version_history", args)
	);
}

export async function modsList(profileId: string): Promise<Array<{
	profileId: string;
	projectId: string;
	versionId: string;
	fileName: string;
	sha1: string;
	source: string;
	installedAt: string;
	contentType?: string;
	worldName?: string | null;
}>> {
	return api.invoke("mods_list", { profileId });
}

export async function modsInstall(request: {
	profileId: string;
	projectId: string;
	versionId: string;
	source: string;
	contentType?: string;
    worldName?: string;
    iconUrl?: string | null;
}): Promise<void> {
	await api.invoke("mods_install", { request });
	markProjectStale(request.projectId);
}

export async function modsRemove(profileId: string, projectId: string): Promise<void> {
	await api.invoke("mods_remove", { profileId, projectId });
	markProjectStale(projectId);
}

export interface ModUpdateItem {
	projectId: string;
	projectName?: string;
	projectTitle?: string;
	source: string;
	currentVersionId: string;
	currentVersionNumber?: string;
	latestVersionId: string;
	latestVersionNumber: string;
	downloadUrl?: string;
	fileName?: string;
	contentType: string;
	worldName?: string | null;
}

export async function modsCheckUpdates(profileId: string): Promise<ModUpdateItem[]> {
	return api.invoke("mods_check_updates", { profileId });
}

export async function modsUpdate(projectId: string, versionId: string, profileId: string, contentType?: string, worldName?: string | null): Promise<void> {
	await api.invoke("mods_update", { projectId, versionId, profileId, contentType, worldName });
	markProjectStale(projectId);
}

export async function modsDownloadToTemp(url: string, fileName: string, operationId?:string): Promise<string> {
	return api.invoke("mods_download_to_temp", { url, fileName, operationId });
}

export async function curseforgeStatus(): Promise<boolean> {
	return api.invoke("curseforge_status");
}

export async function curseforgeGetKey(): Promise<string | null> {
	return api.invoke("curseforge_get_key");
}

export async function curseforgeSetKey(key: string): Promise<void> {
	await api.invoke("curseforge_set_key", { key });
	clearModsCatalogCaches();
}

export async function curseforgeRemoveKey(): Promise<void> {
	await api.invoke("curseforge_remove_key");
	clearModsCatalogCaches();
}

export async function curseforgeValidateKey(): Promise<boolean> {
	return api.invoke("curseforge_validate_key");
}

export async function modsResolveNames(profileId: string): Promise<number> {
	return api.invoke("mods_resolve_names", { profileId });
}

export interface DuplicateModFile {
	fileName: string;
	version: string;
	sizeBytes: number;
	modifiedMs: number;
	recommendedKeep: boolean;
}

export interface DuplicateModGroup {
	modId: string;
	files: DuplicateModFile[];
}

export async function modsFindDuplicates(profileId: string): Promise<DuplicateModGroup[]> {
	return api.invoke<DuplicateModGroup[]>("mods_find_duplicates", { profileId });
}

export async function modsResolveDuplicates(profileId: string, keepFiles?: string[]): Promise<string[]> {
	return api.invoke<string[]>("mods_resolve_duplicates", { profileId, keepFiles: keepFiles ?? null });
}

export interface ModRollbackInfo {
	createdAt: string;
	modCount: number;
}

export async function modsRollbackSnapshot(profileId: string): Promise<ModRollbackInfo> {
	return api.invoke<ModRollbackInfo>("mods_rollback_snapshot", { profileId });
}

export async function modsRollbackStatus(profileId: string): Promise<ModRollbackInfo | null> {
	return api.invoke<ModRollbackInfo | null>("mods_rollback_status", { profileId });
}

export async function modsRollbackRestore(profileId: string): Promise<number> {
	return api.invoke<number>("mods_rollback_restore", { profileId });
}

export async function modsResolveIcons(profileId: string): Promise<number> {
	return api.invoke("mods_resolve_icons", { profileId });
}

export async function modsPluginServers(): Promise<PluginServerTarget[]> {
	return api.invoke("mods_plugin_servers");
}
