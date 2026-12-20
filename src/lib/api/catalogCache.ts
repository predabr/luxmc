export interface CatalogCacheStorage {
	getItem(key: string): string | null;
	setItem(key: string, value: string): void;
	removeItem(key: string): void;
}

export interface CatalogCacheOptions<T = unknown> {
	namespace: string;
	freshMs: number;
	staleMs: number;
	maxAgeMs?: number;
	maxEntries: number;
	maxBytes: number;
	persistMaxBytes?: number;
	persistMaxEntryBytes?: number;
	serveStaleOnError?: boolean;
	shouldCache?: (value: T) => boolean;
	now?: () => number;
	storage?: CatalogCacheStorage | null;
}

export interface CatalogCacheUpdate {
	namespace: string;
	key: string;
	value: unknown;
}

type Listener = (update: CatalogCacheUpdate) => void;

const listeners = new Set<Listener>();

export function onCatalogCacheUpdate(listener: Listener): () => void {
	listeners.add(listener);
	return () => listeners.delete(listener);
}

function notify(update: CatalogCacheUpdate): void {
	for (const listener of listeners) {
		try {
			listener(update);
		} catch {}
	}
}

export function catalogCacheKey(parts: unknown): string {
	if (parts === null || typeof parts !== "object") return JSON.stringify(parts) ?? "null";
	if (Array.isArray(parts)) return `[${parts.map(catalogCacheKey).join(",")}]`;
	const record = parts as Record<string, unknown>;
	const entries = Object.keys(record)
		.filter((key) => record[key] !== undefined)
		.sort()
		.map((key) => `${JSON.stringify(key)}:${catalogCacheKey(record[key])}`);
	return `{${entries.join(",")}}`;
}

interface Entry<T> {
	key: string;
	parts: unknown;
	value: T;
	storedAt: number;
	size: number;
	retryAfter: number;
}

function defaultStorage(): CatalogCacheStorage | null {
	try {
		return typeof localStorage === "undefined" ? null : localStorage;
	} catch {
		return null;
	}
}

export class CatalogCache<T> {
	private readonly options: Required<Omit<CatalogCacheOptions<T>, "now" | "storage" | "shouldCache">>;
	private readonly now: () => number;
	private readonly storage: CatalogCacheStorage | null;
	private readonly shouldCache: (value: T) => boolean;
	private readonly entries = new Map<string, Entry<T>>();
	private readonly pending = new Map<string, Promise<T>>();
	private loaded = false;
	private epoch = 0;
	private totalBytes = 0;

	constructor(options: CatalogCacheOptions<T>) {
		this.options = {
			maxAgeMs: options.staleMs,
			persistMaxBytes: 0,
			persistMaxEntryBytes: 0,
			serveStaleOnError: false,
			...options
		};
		this.now = options.now ?? (() => Date.now());
		this.storage = options.storage === undefined ? defaultStorage() : options.storage;
		this.shouldCache = options.shouldCache ?? (() => true);
	}

	get size(): number {
		this.load();
		return this.entries.size;
	}

	async get(parts: unknown, fetcher: () => Promise<T>): Promise<T> {
		this.load();
		const key = catalogCacheKey(parts);
		const entry = this.entries.get(key);
		const now = this.now();
		if (entry) {
			const age = now - entry.storedAt;
			if (age >= this.options.maxAgeMs) {
				this.drop(key);
			} else {
				this.touch(entry);
				if (age < this.options.freshMs) return entry.value;
				if (age < this.options.staleMs) {
					if (now >= entry.retryAfter) void this.revalidate(key, parts, fetcher).catch(() => {});
					return entry.value;
				}
			}
		}
		try {
			return await this.revalidate(key, parts, fetcher);
		} catch (error) {
			const fallback = this.entries.get(key);
			if (fallback && this.options.serveStaleOnError) return fallback.value;
			throw error;
		}
	}

	invalidateWhere(predicate: (parts: unknown) => boolean): void {
		this.load();
		this.epoch++;
		let changed = false;
		for (const entry of [...this.entries.values()]) {
			if (predicate(entry.parts)) {
				this.drop(entry.key);
				changed = true;
			}
		}
		if (changed) this.persist();
	}

	markStaleWhere(predicate: (parts: unknown) => boolean): void {
		this.load();
		const staleAt = this.now() - this.options.freshMs;
		let changed = false;
		for (const entry of this.entries.values()) {
			if (predicate(entry.parts) && entry.storedAt > staleAt) {
				entry.storedAt = staleAt;
				entry.retryAfter = 0;
				changed = true;
			}
		}
		if (changed) this.persist();
	}

	clear(): void {
		this.epoch++;
		this.entries.clear();
		this.totalBytes = 0;
		this.loaded = true;
		try {
			this.storage?.removeItem(this.storageKey());
		} catch {}
	}

	private storageKey(): string {
		return `luxmc_catalog_cache_v1_${this.options.namespace}`;
	}

	private touch(entry: Entry<T>): void {
		this.entries.delete(entry.key);
		this.entries.set(entry.key, entry);
	}

	private drop(key: string): void {
		const entry = this.entries.get(key);
		if (!entry) return;
		this.entries.delete(key);
		this.totalBytes -= entry.size;
	}

	private revalidate(key: string, parts: unknown, fetcher: () => Promise<T>): Promise<T> {
		const pending = this.pending.get(key);
		if (pending) return pending;
		const epoch = this.epoch;
		const request = (async () => {
			try {
				const value = await fetcher();
				if (epoch === this.epoch) this.store(key, parts, value);
				return value;
			} catch (error) {
				const entry = this.entries.get(key);
				if (entry) entry.retryAfter = this.now() + Math.min(30_000, this.options.freshMs);
				throw error;
			} finally {
				this.pending.delete(key);
			}
		})();
		this.pending.set(key, request);
		return request;
	}

	private store(key: string, parts: unknown, value: T): void {
		if (!this.shouldCache(value)) { if (this.entries.has(key)) { this.drop(key); this.persist(); } return; }
		const previous = this.entries.get(key);
		const serialized = JSON.stringify(value) ?? "null";
		const entry: Entry<T> = {
			key,
			parts,
			value,
			storedAt: this.now(),
			size: serialized.length,
			retryAfter: 0
		};
		if (previous) this.totalBytes -= previous.size;
		this.entries.delete(key);
		this.entries.set(key, entry);
		this.totalBytes += entry.size;
		while (
			this.entries.size > 1 &&
			(this.entries.size > this.options.maxEntries || this.totalBytes > this.options.maxBytes)
		) {
			this.drop(this.entries.keys().next().value as string);
		}
		this.persist();
		if (previous && JSON.stringify(previous.value) !== serialized) {
			notify({ namespace: this.options.namespace, key, value });
		}
	}

	private load(): void {
		if (this.loaded) return;
		this.loaded = true;
		if (!this.storage || this.options.persistMaxBytes <= 0) return;
		let parsed: unknown;
		try {
			parsed = JSON.parse(this.storage.getItem(this.storageKey()) || "null");
		} catch {
			return;
		}
		if (!parsed || typeof parsed !== "object") return;
		const list = (parsed as { entries?: unknown }).entries;
		if (!Array.isArray(list)) return;
		const now = this.now();
		for (const item of list) {
			if (!item || typeof item !== "object") continue;
			const { k, p, value, storedAt } = item as Record<string, unknown>;
			if (typeof k !== "string" || typeof storedAt !== "number" || !Number.isFinite(storedAt)) continue;
			if (storedAt > now || now - storedAt >= this.options.maxAgeMs) continue;
			if (k !== catalogCacheKey(p)) continue;
			if (!this.shouldCache(value as T)) continue;
			const size = (JSON.stringify(value) ?? "null").length;
			const previous = this.entries.get(k);
			if (previous) this.totalBytes -= previous.size;
			this.entries.delete(k);
			this.entries.set(k, { key: k, parts: p, value: value as T, storedAt, size, retryAfter: 0 });
			this.totalBytes += size;
		}
		while (
			this.entries.size > 1 &&
			(this.entries.size > this.options.maxEntries || this.totalBytes > this.options.maxBytes)
		) {
			this.drop(this.entries.keys().next().value as string);
		}
	}

	private persist(): void {
		if (!this.storage || this.options.persistMaxBytes <= 0) return;
		const kept: Array<{ k: string; p: unknown; value: T; storedAt: number }> = [];
		let bytes = 0;
		for (const entry of [...this.entries.values()].reverse()) {
			if (entry.size > this.options.persistMaxEntryBytes) continue;
			if (bytes + entry.size > this.options.persistMaxBytes) continue;
			bytes += entry.size;
			kept.unshift({ k: entry.key, p: entry.parts, value: entry.value, storedAt: entry.storedAt });
		}
		try {
			if (kept.length) this.storage.setItem(this.storageKey(), JSON.stringify({ v: 1, entries: kept }));
			else this.storage.removeItem(this.storageKey());
		} catch {
			try {
				this.storage.removeItem(this.storageKey());
			} catch {}
		}
	}
}
