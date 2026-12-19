import { api } from "./client";
import { CatalogCache, catalogCacheKey } from "./catalogCache";

export interface PublicServer {
	projectId: string;
	slug: string;
	name: string;
	summary: string;
	author: string | null;
	iconUrl: string | null;
	categories: string[];
	displayCategories: string[];
	downloads: number;
	follows: number;
	gameVersions: string[];
	address: string;
	region: string | null;
	country: string | null;
	languages: string[];
	contentKind: "vanilla" | "modpack" | string;
	modpackProjectId: string | null;
	modpackVersionId: string | null;
	modpackName: string | null;
	recommendedGameVersion: string | null;
	playersOnline: number | null;
	playersMax: number | null;
	latencyMs: number | null;
	verifiedPlays2w: number | null;
	pingAt: string | null;
}

export interface PublicServerPage {
	items: PublicServer[];
	totalHits: number;
}

export type PublicServerSort = "relevance" | "downloads" | "follows" | "newest" | "updated";
export type PublicServerType = "all" | "vanilla" | "modded";

const catalogServersCache = new CatalogCache<PublicServerPage>({
	namespace: "catalog-servers",
	freshMs: 30_000,
	staleMs: 5 * 60_000,
	maxAgeMs: 60 * 60_000,
	maxEntries: 32,
	maxBytes: 2_000_000,
	persistMaxBytes: 192_000,
	persistMaxEntryBytes: 96_000,
	serveStaleOnError: true
});

export async function catalogServersSearch(request: {
	query: string;
	gameVersion?: string | null;
	serverType?: PublicServerType;
	categories?: string[];
	limit?: number;
	offset?: number;
	sortBy?: PublicServerSort;
	refresh?: boolean;
}): Promise<PublicServerPage> {
	const args = {
		query: request.query,
		gameVersion: request.gameVersion || null,
		serverType: request.serverType && request.serverType !== "all" ? request.serverType : null,
		categories: request.categories ?? [],
		limit: request.limit ?? 20,
		offset: request.offset ?? 0,
		sortBy: request.sortBy ?? "relevance"
	};
	const parts = { cmd: "catalog_servers_search", ...args };
	if (request.refresh) {
		catalogServersCache.markStaleWhere((entry) => catalogCacheKey(entry) === catalogCacheKey(parts));
	}
	return catalogServersCache.get(parts, () =>
		api.invoke<PublicServerPage>("catalog_servers_search", args)
	);
}
