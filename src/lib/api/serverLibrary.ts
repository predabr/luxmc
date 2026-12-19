import type { PublicServer } from "./catalogServers";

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

const STORAGE_KEY = "luxmc_server_library_v1";
const MAX_FAVORITES = 300;
const MAX_HISTORY = 100;

function storage(): Storage | null {
	try {
		return typeof localStorage === "undefined" ? null : localStorage;
	} catch {
		return null;
	}
}

function normalizeAddress(address: string): string {
	let value = address.trim().toLowerCase().replace(/^[a-z][a-z0-9+.-]*:\/\//, "").replace(/\/+$/, "");
	if (value.endsWith(":25565")) value = value.slice(0, -":25565".length);
	if (value.endsWith(".")) value = value.slice(0, -1);
	return value;
}

function text(value: unknown): string {
	return typeof value === "string" ? value : "";
}

function nullableText(value: unknown): string | null {
	return typeof value === "string" && value.trim() ? value : null;
}

function textList(value: unknown): string[] {
	if (!Array.isArray(value)) return [];
	return [...new Set(value.filter((item): item is string => typeof item === "string" && item.trim().length > 0))];
}

function isoDate(value: unknown): string | null {
	if (typeof value !== "string" || !value.trim()) return null;
	const parsed = Date.parse(value);
	return Number.isNaN(parsed) ? null : new Date(parsed).toISOString();
}

function sanitize(value: unknown): ServerLibraryEntry | null {
	if (!value || typeof value !== "object") return null;
	const raw = value as Record<string, unknown>;
	const projectId = text(raw.projectId).trim();
	const address = text(raw.address).trim();
	if (!projectId || !address) return null;
	const lastPlayedAt = isoDate(raw.lastPlayedAt);
	const playCount = typeof raw.playCount === "number" && Number.isFinite(raw.playCount)
		? Math.max(0, Math.floor(raw.playCount))
		: 0;
	return {
		projectId,
		slug: text(raw.slug),
		name: text(raw.name),
		summary: text(raw.summary),
		iconUrl: nullableText(raw.iconUrl),
		address,
		categories: textList(raw.categories),
		gameVersions: textList(raw.gameVersions),
		contentKind: text(raw.contentKind) || "vanilla",
		modpackProjectId: nullableText(raw.modpackProjectId),
		modpackVersionId: nullableText(raw.modpackVersionId),
		modpackName: nullableText(raw.modpackName),
		recommendedGameVersion: nullableText(raw.recommendedGameVersion),
		favorite: raw.favorite === true,
		lastPlayedAt,
		playCount: lastPlayedAt ? Math.max(playCount, 1) : playCount,
		lastInstanceId: nullableText(raw.lastInstanceId),
		addedAt: isoDate(raw.addedAt) ?? lastPlayedAt ?? new Date(0).toISOString()
	};
}

function recency(entry: ServerLibraryEntry): string {
	return entry.lastPlayedAt ?? entry.addedAt;
}

function mergeEntries(entries: ServerLibraryEntry[], snapshot: ServerLibraryEntry): ServerLibraryEntry {
	const latest = [...entries].sort((a, b) => recency(b).localeCompare(recency(a)))[0];
	const lastPlayedAt = entries
		.map((entry) => entry.lastPlayedAt)
		.filter((value): value is string => value !== null)
		.sort()
		.at(-1) ?? null;
	const lastInstanceId = entries
		.filter((entry) => entry.lastPlayedAt === lastPlayedAt && entry.lastInstanceId)
		.at(-1)?.lastInstanceId ?? latest?.lastInstanceId ?? null;
	return {
		...snapshot,
		favorite: snapshot.favorite || entries.some((entry) => entry.favorite),
		lastPlayedAt: snapshot.lastPlayedAt && (!lastPlayedAt || snapshot.lastPlayedAt > lastPlayedAt)
			? snapshot.lastPlayedAt
			: lastPlayedAt,
		playCount: entries.reduce((total, entry) => total + entry.playCount, 0) + snapshot.playCount,
		lastInstanceId: snapshot.lastInstanceId ?? lastInstanceId,
		addedAt: entries.map((entry) => entry.addedAt).sort()[0] ?? snapshot.addedAt
	};
}

function dedupe(entries: ServerLibraryEntry[]): ServerLibraryEntry[] {
	const result: ServerLibraryEntry[] = [];
	for (const entry of entries) {
		const matches = result.filter((item) =>
			item.projectId === entry.projectId || normalizeAddress(item.address) === normalizeAddress(entry.address)
		);
		if (matches.length === 0) {
			result.push(entry);
			continue;
		}
		const merged = mergeEntries(matches, { ...entry, favorite: false, lastPlayedAt: null, playCount: 0, lastInstanceId: null });
		const restored: ServerLibraryEntry = {
			...merged,
			favorite: merged.favorite || entry.favorite,
			lastPlayedAt: entry.lastPlayedAt && (!merged.lastPlayedAt || entry.lastPlayedAt > merged.lastPlayedAt)
				? entry.lastPlayedAt
				: merged.lastPlayedAt,
			playCount: merged.playCount + entry.playCount,
			lastInstanceId: entry.lastInstanceId ?? merged.lastInstanceId,
			addedAt: [merged.addedAt, entry.addedAt].sort()[0]
		};
		for (const match of matches) result.splice(result.indexOf(match), 1);
		result.push(restored);
	}
	return result;
}

function prune(entries: ServerLibraryEntry[], maxHistory = MAX_HISTORY): ServerLibraryEntry[] {
	const favorites = entries
		.filter((entry) => entry.favorite)
		.sort((a, b) => b.addedAt.localeCompare(a.addedAt))
		.slice(0, MAX_FAVORITES);
	const history = entries
		.filter((entry) => !entry.favorite && entry.lastPlayedAt !== null)
		.sort((a, b) => (b.lastPlayedAt ?? "").localeCompare(a.lastPlayedAt ?? ""))
		.slice(0, maxHistory);
	return [...favorites, ...history].sort((a, b) =>
		recency(b).localeCompare(recency(a)) || a.name.localeCompare(b.name)
	);
}

function load(): ServerLibraryEntry[] {
	const store = storage();
	if (!store) return [];
	try {
		const raw = store.getItem(STORAGE_KEY);
		if (!raw) return [];
		const parsed: unknown = JSON.parse(raw);
		const list = Array.isArray(parsed)
			? parsed
			: parsed && typeof parsed === "object" && Array.isArray((parsed as Record<string, unknown>).entries)
				? (parsed as Record<string, unknown>).entries as unknown[]
				: [];
		return prune(dedupe(list.map(sanitize).filter((entry): entry is ServerLibraryEntry => entry !== null)));
	} catch {
		return [];
	}
}

function persist(entries: ServerLibraryEntry[]): ServerLibraryEntry[] {
	const store = storage();
	const pruned = prune(entries);
	if (!store) return pruned;
	try {
		store.setItem(STORAGE_KEY, JSON.stringify({ version: 1, entries: pruned }));
		return pruned;
	} catch (error) {
		const reduced = prune(entries, Math.floor(MAX_HISTORY / 2));
		try {
			store.setItem(STORAGE_KEY, JSON.stringify({ version: 1, entries: reduced }));
			return reduced;
		} catch {
			throw error;
		}
	}
}

function clone(entry: ServerLibraryEntry): ServerLibraryEntry {
	return { ...entry, categories: [...entry.categories], gameVersions: [...entry.gameVersions] };
}

function snapshotFromServer(server: PublicServer, now: string): ServerLibraryEntry {
	const projectId = server.projectId?.trim() ?? "";
	const address = server.address?.trim() ?? "";
	if (!projectId || !address) throw new Error("Server projectId and address are required");
	return {
		projectId,
		slug: server.slug ?? "",
		name: server.name ?? "",
		summary: server.summary ?? "",
		iconUrl: server.iconUrl ?? null,
		address,
		categories: textList(server.categories),
		gameVersions: textList(server.gameVersions),
		contentKind: server.contentKind || "vanilla",
		modpackProjectId: server.modpackProjectId ?? null,
		modpackVersionId: server.modpackVersionId ?? null,
		modpackName: server.modpackName ?? null,
		recommendedGameVersion: server.recommendedGameVersion ?? null,
		favorite: false,
		lastPlayedAt: null,
		playCount: 0,
		lastInstanceId: null,
		addedAt: now
	};
}

function upsert(
	server: PublicServer,
	apply: (entry: ServerLibraryEntry, now: string) => ServerLibraryEntry
): ServerLibraryEntry {
	const now = new Date().toISOString();
	const snapshot = snapshotFromServer(server, now);
	const entries = load();
	const matches = entries.filter((entry) =>
		entry.projectId === snapshot.projectId || normalizeAddress(entry.address) === normalizeAddress(snapshot.address)
	);
	const merged = matches.length > 0 ? mergeEntries(matches, snapshot) : snapshot;
	const updated = apply(merged, now);
	const rest = entries.filter((entry) => !matches.includes(entry));
	const keep = updated.favorite || updated.lastPlayedAt !== null;
	persist(keep ? [...rest, updated] : rest);
	return clone(updated);
}

export async function serverLibraryList(): Promise<ServerLibraryEntry[]> {
	return load().map(clone);
}

export async function serverLibrarySetFavorite(
	server: PublicServer,
	favorite: boolean
): Promise<ServerLibraryEntry> {
	return upsert(server, (entry) => ({ ...entry, favorite }));
}

export async function serverLibraryRecordPlay(
	server: PublicServer,
	instanceId: string | null
): Promise<ServerLibraryEntry> {
	return upsert(server, (entry, now) => ({
		...entry,
		lastPlayedAt: now,
		playCount: entry.playCount + 1,
		lastInstanceId: instanceId?.trim() ? instanceId : entry.lastInstanceId
	}));
}

export async function serverLibraryRemove(projectIdOrAddress: string): Promise<boolean> {
	const identifier = projectIdOrAddress.trim();
	if (!identifier) return false;
	const entries = load();
	const kept = entries.filter((entry) =>
		entry.projectId !== identifier && normalizeAddress(entry.address) !== normalizeAddress(identifier)
	);
	if (kept.length === entries.length) return false;
	persist(kept);
	return true;
}

export async function serverLibraryClearHistory(): Promise<void> {
	persist(load()
		.filter((entry) => entry.favorite)
		.map((entry) => ({ ...entry, lastPlayedAt: null, playCount: 0, lastInstanceId: null })));
}

export async function serverLibraryClear(): Promise<void> {
	const store = storage();
	if (store) store.removeItem(STORAGE_KEY);
}
