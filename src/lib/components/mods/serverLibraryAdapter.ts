import type { PublicServer } from "$lib/api/catalogServers";
import {
	serverLibraryList,
	serverLibraryRecordPlay,
	serverLibrarySetFavorite,
	type ServerLibraryEntry as ApiServerLibraryEntry
} from "$lib/api/serverLibrary";

export type ServerLibraryView = "all" | "favorites" | "history";

export interface ServerLibraryEntry {
	projectId: string;
	slug: string;
	name: string;
	summary: string;
	iconUrl: string | null;
	address: string;
	categories: string[];
	gameVersions: string[];
	contentKind: string;
	modpackProjectId: string | null;
	modpackVersionId: string | null;
	modpackName: string | null;
	recommendedGameVersion: string | null;
	favorite: boolean;
	lastPlayedAt: string | null;
	playCount: number;
	lastInstanceId: string | null;
	addedAt: string;
}

function normalize(entry: ApiServerLibraryEntry): ServerLibraryEntry {
	return {
		projectId: entry.projectId,
		slug: entry.slug ?? "",
		name: entry.name ?? "",
		summary: entry.summary ?? "",
		iconUrl: entry.iconUrl ?? null,
		address: entry.address ?? "",
		categories: entry.categories ?? [],
		gameVersions: entry.gameVersions ?? [],
		contentKind: entry.contentKind ?? "vanilla",
		modpackProjectId: entry.modpackProjectId ?? null,
		modpackVersionId: entry.modpackVersionId ?? null,
		modpackName: entry.modpackName ?? null,
		recommendedGameVersion: entry.recommendedGameVersion ?? null,
		favorite: entry.favorite === true,
		lastPlayedAt: entry.lastPlayedAt ?? null,
		playCount: entry.playCount ?? 0,
		lastInstanceId: entry.lastInstanceId ?? null,
		addedAt: entry.addedAt ?? ""
	};
}

export function entryFromServer(server: PublicServer, patch: Partial<ServerLibraryEntry> = {}): ServerLibraryEntry {
	return {
		projectId: server.projectId,
		slug: server.slug,
		name: server.name,
		summary: server.summary,
		iconUrl: server.iconUrl,
		address: server.address,
		categories: server.categories,
		gameVersions: server.gameVersions,
		contentKind: server.contentKind,
		modpackProjectId: server.modpackProjectId,
		modpackVersionId: server.modpackVersionId,
		modpackName: server.modpackName,
		recommendedGameVersion: server.recommendedGameVersion,
		favorite: false,
		lastPlayedAt: null,
		playCount: 0,
		lastInstanceId: null,
		addedAt: new Date().toISOString(),
		...patch
	};
}

export function serverFromEntry(entry: ServerLibraryEntry): PublicServer {
	return {
		projectId: entry.projectId,
		slug: entry.slug,
		name: entry.name,
		summary: entry.summary,
		author: null,
		iconUrl: entry.iconUrl,
		categories: entry.categories,
		displayCategories: entry.categories,
		downloads: 0,
		follows: 0,
		gameVersions: entry.gameVersions,
		address: entry.address,
		region: null,
		country: null,
		languages: [],
		contentKind: entry.contentKind,
		modpackProjectId: entry.modpackProjectId,
		modpackVersionId: entry.modpackVersionId,
		modpackName: entry.modpackName,
		recommendedGameVersion: entry.recommendedGameVersion,
		playersOnline: null,
		playersMax: null,
		latencyMs: null,
		verifiedPlays2w: null,
		pingAt: null
	};
}

export async function loadServerLibrary(): Promise<ServerLibraryEntry[]> {
	const entries = await serverLibraryList();
	return (entries ?? []).map(normalize);
}

export async function setServerFavorite(server: PublicServer, favorite: boolean): Promise<ServerLibraryEntry> {
	return normalize(await serverLibrarySetFavorite(server, favorite));
}

export async function recordServerPlay(server: PublicServer, instanceId: string | null): Promise<ServerLibraryEntry> {
	return normalize(await serverLibraryRecordPlay(server, instanceId));
}

export function upsertLibraryEntry(entries: ServerLibraryEntry[], entry: ServerLibraryEntry): ServerLibraryEntry[] {
	const index = entries.findIndex((item) => item.projectId === entry.projectId);
	if (index === -1) return [entry, ...entries];
	return entries.map((item, position) => (position === index ? entry : item));
}
