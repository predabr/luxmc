import { api } from "./client";
import type {
	ModSearchResultItem,
	ModVersion,
	ModProjectDetails,
} from "./types";

const searchCache = new Map<string, { expires: number; items: ModSearchResultItem[] }>();
const pendingSearches = new Map<string, Promise<ModSearchResultItem[]>>();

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
    const key = JSON.stringify(args);
    const cached = searchCache.get(key);
    if (cached && cached.expires > Date.now()) return cached.items;
    if (cached) searchCache.delete(key);
    const pending = pendingSearches.get(key);
    if (pending) return pending;
    const request = api.invoke<ModSearchResultItem[]>("mods_search", args).then(items => {
        if (searchCache.size >= 48) searchCache.delete(searchCache.keys().next().value!);
        searchCache.set(key, { items, expires: Date.now() + 30_000 });
        return items;
    }).finally(() => pendingSearches.delete(key));
    pendingSearches.set(key, request);
    return request;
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
	return api.invoke("mods_search_typed", {
		query,
		mcVersion,
		contentType,
		limit,
		offset,
		sortBy,
		loader,
		category,
		source
	});
}

export async function modsVersions(projectId: string, mcVersion: string, source?: string): Promise<ModVersion[]> {
	return api.invoke("mods_versions", { projectId, mcVersion, source });
}

export async function modsProjectDetails(projectId: string, source?: string): Promise<ModProjectDetails> {
	return api.invoke("mods_project_details", { projectId, source });
}

export async function modsChangelog(projectId: string, versionId: string, source: string): Promise<string> {
    return api.invoke("mods_changelog", { projectId, versionId, source });
}

export async function modsVersionHistory(projectId: string, source: string, offset: number): Promise<{ versions: ModVersion[]; nextOffset: number | null }> {
    return api.invoke('mods_version_history', { projectId, source, offset });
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
	return api.invoke("mods_install", { request });
}

export async function modsRemove(profileId: string, projectId: string): Promise<void> {
	return api.invoke("mods_remove", { profileId, projectId });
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
	return api.invoke("mods_update", { projectId, versionId, profileId, contentType, worldName });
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
	return api.invoke("curseforge_set_key", { key });
}

export async function curseforgeRemoveKey(): Promise<void> {
	return api.invoke("curseforge_remove_key");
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
