import { beforeEach, describe, expect, it, vi } from "vitest";

const mock = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("../client", () => ({ api: mock }));

function fakeStorage() {
	const data = new Map<string, string>();
	return {
		data,
		getItem: (key: string) => data.get(key) ?? null,
		setItem: (key: string, value: string) => void data.set(key, value),
		removeItem: (key: string) => void data.delete(key)
	};
}

beforeEach(() => {
	vi.resetModules();
	mock.invoke.mockReset();
	vi.stubGlobal("localStorage", fakeStorage());
});

describe("catalog cache stale-while-revalidate", () => {
	it("returns the stale value instantly, revalidates in background and notifies", async () => {
		const { CatalogCache, onCatalogCacheUpdate } = await import("../catalogCache");
		let now = 1_000_000;
		const cache = new CatalogCache<string[]>({
			namespace: "test-search",
			freshMs: 60_000,
			staleMs: 600_000,
			maxEntries: 8,
			maxBytes: 100_000,
			now: () => now,
			storage: null
		});
		const fetcher = vi.fn()
			.mockResolvedValueOnce(["old"])
			.mockResolvedValueOnce(["new"]);
		await expect(cache.get({ query: "sodium" }, fetcher)).resolves.toEqual(["old"]);
		now += 61_000;
		const updates: unknown[] = [];
		const off = onCatalogCacheUpdate((event) => updates.push(event));
		await expect(cache.get({ query: "sodium" }, fetcher)).resolves.toEqual(["old"]);
		expect(fetcher).toHaveBeenCalledTimes(2);
		await vi.waitFor(() => expect(updates).toHaveLength(1));
		expect(updates[0]).toMatchObject({ namespace: "test-search", value: ["new"] });
		await expect(cache.get({ query: "sodium" }, fetcher)).resolves.toEqual(["new"]);
		expect(fetcher).toHaveBeenCalledTimes(2);
		off();
	});

	it("serves fresh hits without fetching and separates keys by parameters", async () => {
		const { CatalogCache, catalogCacheKey } = await import("../catalogCache");
		expect(catalogCacheKey({ b: 2, a: 1 })).toBe(catalogCacheKey({ a: 1, b: 2 }));
		expect(catalogCacheKey({ a: 1, b: undefined })).toBe(catalogCacheKey({ a: 1 }));
		expect(catalogCacheKey({ offset: 0 })).not.toBe(catalogCacheKey({ offset: 36 }));
		expect(catalogCacheKey({ categories: ["a", "b"] })).not.toBe(catalogCacheKey({ categories: ["b", "a"] }));
		let now = 5_000;
		const cache = new CatalogCache<string>({
			namespace: "test-keys", freshMs: 60_000, staleMs: 600_000,
			maxEntries: 8, maxBytes: 100_000, now: () => now, storage: null
		});
		const fetcher = vi.fn(async () => "value");
		await cache.get({ query: "a", offset: 0 }, fetcher);
		now += 59_000;
		await expect(cache.get({ offset: 0, query: "a" }, fetcher)).resolves.toBe("value");
		expect(fetcher).toHaveBeenCalledTimes(1);
		await cache.get({ query: "a", offset: 36 }, fetcher);
		await cache.get({ query: "b", offset: 0 }, fetcher);
		expect(fetcher).toHaveBeenCalledTimes(3);
	});

	it("waits for the network once past the stale window and drops entries past max age", async () => {
		const { CatalogCache } = await import("../catalogCache");
		let now = 0;
		const cache = new CatalogCache<string>({
			namespace: "test-expiry", freshMs: 1_000, staleMs: 10_000, maxAgeMs: 100_000,
			maxEntries: 8, maxBytes: 100_000, now: () => now, storage: null, serveStaleOnError: true
		});
		const fetcher = vi.fn()
			.mockResolvedValueOnce("v1")
			.mockResolvedValueOnce("v2")
			.mockRejectedValueOnce(new Error("offline"))
			.mockRejectedValueOnce(new Error("offline"));
		await expect(cache.get("k", fetcher)).resolves.toBe("v1");
		now = 20_000;
		await expect(cache.get("k", fetcher)).resolves.toBe("v2");
		now = 40_000;
		await expect(cache.get("k", fetcher)).resolves.toBe("v2");
		now = 200_000;
		await expect(cache.get("k", fetcher)).rejects.toThrow("offline");
		expect(fetcher).toHaveBeenCalledTimes(4);
	});

	it("throws on foreground failure when stale fallback is disabled", async () => {
		const { CatalogCache } = await import("../catalogCache");
		let now = 0;
		const cache = new CatalogCache<string>({
			namespace: "test-strict", freshMs: 1_000, staleMs: 10_000,
			maxEntries: 8, maxBytes: 100_000, now: () => now, storage: null
		});
		const fetcher = vi.fn().mockResolvedValueOnce("v1").mockRejectedValueOnce(new Error("offline"));
		await cache.get("k", fetcher);
		now = 20_000;
		await expect(cache.get("k", fetcher)).rejects.toThrow("offline");
	});

	it("keeps stale data when background revalidation fails and backs off retries", async () => {
		const { CatalogCache } = await import("../catalogCache");
		let now = 0;
		const cache = new CatalogCache<string>({
			namespace: "test-backoff", freshMs: 60_000, staleMs: 600_000,
			maxEntries: 8, maxBytes: 100_000, now: () => now, storage: null
		});
		const fetcher = vi.fn()
			.mockResolvedValueOnce("v1")
			.mockRejectedValueOnce(new Error("offline"))
			.mockResolvedValueOnce("v2");
		await cache.get("k", fetcher);
		now = 61_000;
		await expect(cache.get("k", fetcher)).resolves.toBe("v1");
		await vi.waitFor(() => expect(fetcher).toHaveBeenCalledTimes(2));
		await new Promise((resolve) => setTimeout(resolve, 0));
		now = 70_000;
		await expect(cache.get("k", fetcher)).resolves.toBe("v1");
		expect(fetcher).toHaveBeenCalledTimes(2);
		now = 92_000;
		await expect(cache.get("k", fetcher)).resolves.toBe("v1");
		await vi.waitFor(async () => {
			await expect(cache.get("k", fetcher)).resolves.toBe("v2");
		});
		expect(fetcher).toHaveBeenCalledTimes(3);
	});

	it("shares one in-flight request per key", async () => {
		const { CatalogCache } = await import("../catalogCache");
		const cache = new CatalogCache<string>({
			namespace: "test-dedupe", freshMs: 60_000, staleMs: 600_000,
			maxEntries: 8, maxBytes: 100_000, storage: null
		});
		let resolve!: (value: string) => void;
		const fetcher = vi.fn(() => new Promise<string>((done) => { resolve = done; }));
		const first = cache.get({ q: "a" }, fetcher);
		const second = cache.get({ q: "a" }, fetcher);
		expect(fetcher).toHaveBeenCalledTimes(1);
		resolve("v");
		await expect(first).resolves.toBe("v");
		await expect(second).resolves.toBe("v");
	});

	it("evicts least recently used entries by count and by bytes", async () => {
		const { CatalogCache } = await import("../catalogCache");
		const byCount = new CatalogCache<string>({
			namespace: "test-lru", freshMs: 60_000, staleMs: 600_000,
			maxEntries: 2, maxBytes: 100_000, storage: null
		});
		const fetcher = vi.fn(async () => "v");
		await byCount.get("a", fetcher);
		await byCount.get("b", fetcher);
		await byCount.get("a", fetcher);
		await byCount.get("c", fetcher);
		expect(byCount.size).toBe(2);
		await byCount.get("a", fetcher);
		expect(fetcher).toHaveBeenCalledTimes(3);
		await byCount.get("b", fetcher);
		expect(fetcher).toHaveBeenCalledTimes(4);
		const byBytes = new CatalogCache<string>({
			namespace: "test-bytes", freshMs: 60_000, staleMs: 600_000,
			maxEntries: 100, maxBytes: 30, storage: null
		});
		await byBytes.get("a", async () => "x".repeat(20));
		await byBytes.get("b", async () => "y".repeat(20));
		expect(byBytes.size).toBe(1);
	});

	it("persists entries across instances and prunes expired or corrupt data", async () => {
		const { CatalogCache } = await import("../catalogCache");
		const storage = fakeStorage();
		let now = 1_000_000;
		const options = {
			namespace: "test-persist", freshMs: 60_000, staleMs: 600_000, maxAgeMs: 3_600_000,
			maxEntries: 8, maxBytes: 100_000, persistMaxBytes: 10_000, persistMaxEntryBytes: 5_000,
			now: () => now, storage, serveStaleOnError: true
		};
		const first = new CatalogCache<string[]>(options);
		await first.get({ query: "sodium" }, async () => ["cached"]);
		expect(storage.data.size).toBe(1);
		now += 120_000;
		const reopened = new CatalogCache<string[]>(options);
		const fetcher = vi.fn(async () => ["fresh"]);
		await expect(reopened.get({ query: "sodium" }, fetcher)).resolves.toEqual(["cached"]);
		await vi.waitFor(() => expect(fetcher).toHaveBeenCalledTimes(1));
		await vi.waitFor(async () => {
			await expect(reopened.get({ query: "sodium" }, fetcher)).resolves.toEqual(["fresh"]);
		});
		now += 7_200_000;
		const expired = new CatalogCache<string[]>(options);
		const offline = vi.fn(async () => { throw new Error("offline"); });
		await expect(expired.get({ query: "sodium" }, offline)).rejects.toThrow("offline");
		storage.data.set("luxmc_catalog_cache_v1_test-persist", "{corrupt");
		const corrupt = new CatalogCache<string[]>(options);
		await expect(corrupt.get({ query: "sodium" }, async () => ["ok"])).resolves.toEqual(["ok"]);
	});

	it("does not persist oversized entries", async () => {
		const { CatalogCache } = await import("../catalogCache");
		const storage = fakeStorage();
		const cache = new CatalogCache<string>({
			namespace: "test-oversized", freshMs: 60_000, staleMs: 600_000,
			maxEntries: 8, maxBytes: 1_000_000, persistMaxBytes: 10_000, persistMaxEntryBytes: 100,
			storage
		});
		await cache.get("big", async () => "x".repeat(500));
		expect(storage.data.size).toBe(0);
		await expect(cache.get("big", async () => "other")).resolves.toHaveLength(500);
	});

	it("invalidates and marks stale only matching entries", async () => {
		const { CatalogCache } = await import("../catalogCache");
		let now = 0;
		const cache = new CatalogCache<string>({
			namespace: "test-invalidate", freshMs: 60_000, staleMs: 600_000,
			maxEntries: 8, maxBytes: 100_000, now: () => now, storage: null
		});
		const fetcher = vi.fn(async () => "v1");
		await cache.get({ projectId: "a" }, fetcher);
		await cache.get({ projectId: "b" }, fetcher);
		cache.markStaleWhere((parts) => (parts as { projectId?: string }).projectId === "a");
		fetcher.mockResolvedValue("v2");
		await expect(cache.get({ projectId: "a" }, fetcher)).resolves.toBe("v1");
		await vi.waitFor(async () => {
			await expect(cache.get({ projectId: "a" }, fetcher)).resolves.toBe("v2");
		});
		await expect(cache.get({ projectId: "b" }, fetcher)).resolves.toBe("v1");
		cache.invalidateWhere((parts) => (parts as { projectId?: string }).projectId === "b");
		await expect(cache.get({ projectId: "b" }, fetcher)).resolves.toBe("v2");
	});

	it("does not notify when revalidation returns identical data", async () => {
		const { CatalogCache, onCatalogCacheUpdate } = await import("../catalogCache");
		let now = 0;
		const cache = new CatalogCache<string[]>({
			namespace: "test-identical", freshMs: 1_000, staleMs: 600_000,
			maxEntries: 8, maxBytes: 100_000, now: () => now, storage: null
		});
		const fetcher = vi.fn(async () => ["same"]);
		await cache.get("k", fetcher);
		const updates: unknown[] = [];
		const off = onCatalogCacheUpdate((event) => updates.push(event));
		now = 2_000;
		await cache.get("k", fetcher);
		await vi.waitFor(() => expect(fetcher).toHaveBeenCalledTimes(2));
		await new Promise((resolve) => setTimeout(resolve, 0));
		expect(updates).toHaveLength(0);
		off();
	});
});

describe("catalog api wrappers", () => {
	it("modsSearch returns stale instantly after the fresh window and updates in background", async () => {
		const time = vi.spyOn(Date, "now").mockReturnValue(1_000_000);
		mock.invoke
			.mockResolvedValueOnce([{ sourceId: "old" }])
			.mockResolvedValueOnce([{ sourceId: "new" }]);
		const { modsSearch } = await import("../mods");
		await expect(modsSearch("sodium", "1.21.1", 36, 0, "mod")).resolves.toEqual([{ sourceId: "old" }]);
		time.mockReturnValue(1_000_000 + 3 * 60_000);
		await expect(modsSearch("sodium", "1.21.1", 36, 0, "mod")).resolves.toEqual([{ sourceId: "old" }]);
		expect(mock.invoke).toHaveBeenCalledTimes(2);
		await vi.waitFor(async () => {
			await expect(modsSearch("sodium", "1.21.1", 36, 0, "mod")).resolves.toEqual([{ sourceId: "new" }]);
		});
		time.mockRestore();
	});

	it("modsSearch serves the persisted page instantly on reopen", async () => {
		const time = vi.spyOn(Date, "now").mockReturnValue(2_000_000);
		mock.invoke.mockResolvedValueOnce([{ sourceId: "persisted" }]);
		const first = await import("../mods");
		await first.modsSearch("", "", 36, 0, "modpack");
		vi.resetModules();
		time.mockReturnValue(2_000_000 + 3 * 60_000);
		mock.invoke.mockResolvedValueOnce([{ sourceId: "revalidated" }]);
		const reopened = await import("../mods");
		await expect(reopened.modsSearch("", "", 36, 0, "modpack")).resolves.toEqual([{ sourceId: "persisted" }]);
		expect(mock.invoke).toHaveBeenCalledTimes(2);
		await vi.waitFor(async () => {
			await expect(reopened.modsSearch("", "", 36, 0, "modpack")).resolves.toEqual([{ sourceId: "revalidated" }]);
		});
		time.mockRestore();
	});

	it("keeps modsSearch and modsSearchTyped in separate keys", async () => {
		mock.invoke.mockResolvedValue([{ sourceId: "x" }]);
		const { modsSearch, modsSearchTyped } = await import("../mods");
		await modsSearch("a", "", 10, 0, "mod");
		await modsSearchTyped("a", "", "mod", 10, 0);
		await modsSearch("a", "", 10, 0, "mod");
		await modsSearchTyped("a", "", "mod", 10, 0);
		expect(mock.invoke).toHaveBeenCalledTimes(2);
	});

	it("caches project details and versions, then marks them stale on install", async () => {
		mock.invoke.mockImplementation(async (cmd: string) => {
			if (cmd === "mods_versions") return [{ id: "v1" }];
			if (cmd === "mods_project_details") return { id: "proj" };
			return undefined;
		});
		const { modsVersions, modsProjectDetails, modsInstall } = await import("../mods");
		await modsVersions("proj", "", "modrinth");
		await modsVersions("proj", "", "modrinth");
		await modsProjectDetails("proj", "modrinth");
		await modsProjectDetails("proj", "modrinth");
		expect(mock.invoke).toHaveBeenCalledTimes(2);
		await modsInstall({ profileId: "p1", projectId: "proj", versionId: "v1", source: "modrinth" });
		mock.invoke.mockImplementation(async (cmd: string) => {
			if (cmd === "mods_versions") return [{ id: "v2" }];
			if (cmd === "mods_project_details") return { id: "proj", downloads: 2 };
			return undefined;
		});
		await expect(modsVersions("proj", "", "modrinth")).resolves.toEqual([{ id: "v1" }]);
		await vi.waitFor(async () => {
			await expect(modsVersions("proj", "", "modrinth")).resolves.toEqual([{ id: "v2" }]);
		});
		await expect(modsProjectDetails("proj", "modrinth")).resolves.toMatchObject({ id: "proj" });
		await vi.waitFor(async () => {
			await expect(modsProjectDetails("proj", "modrinth")).resolves.toMatchObject({ downloads: 2 });
		});
	});

	it("clears catalog caches when the CurseForge key changes", async () => {
		mock.invoke
			.mockResolvedValueOnce([{ sourceId: "before" }])
			.mockResolvedValueOnce(undefined)
			.mockResolvedValueOnce([{ sourceId: "after" }]);
		const { modsSearch, curseforgeSetKey } = await import("../mods");
		await expect(modsSearch("a", "")).resolves.toEqual([{ sourceId: "before" }]);
		await curseforgeSetKey("secret");
		await expect(modsSearch("a", "")).resolves.toEqual([{ sourceId: "after" }]);
		expect(mock.invoke).toHaveBeenCalledTimes(3);
	});

	it("catalogServersSearch caches by normalized parameters", async () => {
		mock.invoke.mockResolvedValue({ items: [], totalHits: 0 });
		const { catalogServersSearch } = await import("../catalogServers");
		await catalogServersSearch({ query: "survival" });
		await catalogServersSearch({ query: "survival", limit: 20, offset: 0, sortBy: "relevance", categories: [] });
		expect(mock.invoke).toHaveBeenCalledTimes(1);
		await catalogServersSearch({ query: "survival", offset: 20 });
		await catalogServersSearch({ query: "creative" });
		expect(mock.invoke).toHaveBeenCalledTimes(3);
	});
});

describe("catalog cache invalidation race", () => {
	it("does not resurrect entries cleared while a request is in flight", async () => {
		const { CatalogCache } = await import("../catalogCache");
		const cache = new CatalogCache<string>({
			namespace: "test-race", freshMs: 60_000, staleMs: 600_000,
			maxEntries: 8, maxBytes: 100_000, storage: null
		});
		let resolve!: (value: string) => void;
		const pending = cache.get("k", () => new Promise<string>((done) => { resolve = done; }));
		cache.clear();
		resolve("late");
		await expect(pending).resolves.toBe("late");
		expect(cache.size).toBe(0);
		const fetcher = vi.fn(async () => "fresh");
		await expect(cache.get("k", fetcher)).resolves.toBe("fresh");
		expect(fetcher).toHaveBeenCalledTimes(1);
	});
});

describe("catalog search empty results", () => {
	it("never caches an empty search result, so a transient provider failure recovers", async () => {
		mock.invoke
			.mockResolvedValueOnce([])
			.mockResolvedValueOnce([{ sourceId: "shader-1" }]);
		const { modsSearch } = await import("../mods");
		await expect(modsSearch("", "", 24, 0, "shader", "downloads", undefined, undefined, "all")).resolves.toEqual([]);
		await expect(modsSearch("", "", 24, 0, "shader", "downloads", undefined, undefined, "all")).resolves.toEqual([{ sourceId: "shader-1" }]);
		expect(mock.invoke).toHaveBeenCalledTimes(2);
	});
});
