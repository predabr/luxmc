const SAMPLE_LIMIT = 8192;
const SAMPLE_WINDOW = 1024;
const SAMPLE_COUNT = 8;

export function urlKey(url: string): string {
	let fnv = 0x811c9dc5;
	let djb = 5381;
	const mix = (code: number) => {
		fnv = Math.imul(fnv ^ code, 0x01000193);
		djb = (Math.imul(djb, 33) ^ code) | 0;
	};
	if (url.length <= SAMPLE_LIMIT) {
		for (let i = 0; i < url.length; i += 1) mix(url.charCodeAt(i));
	} else {
		for (let w = 0; w < SAMPLE_COUNT; w += 1) {
			const start = Math.floor(((url.length - SAMPLE_WINDOW) * w) / (SAMPLE_COUNT - 1));
			for (let i = start; i < start + SAMPLE_WINDOW; i += 1) mix(url.charCodeAt(i));
		}
	}
	return `${url.length}:${(fnv >>> 0).toString(36)}:${(djb >>> 0).toString(36)}`;
}

export class BoundedCache<V> {
	private entries = new Map<string, V>();

	constructor(private limit: number) {}

	get size(): number {
		return this.entries.size;
	}

	get(key: string): V | undefined {
		const value = this.entries.get(key);
		if (value === undefined) return undefined;
		this.entries.delete(key);
		this.entries.set(key, value);
		return value;
	}

	set(key: string, value: V): void {
		this.entries.delete(key);
		this.entries.set(key, value);
		while (this.entries.size > this.limit) {
			const oldest = this.entries.keys().next().value;
			if (oldest === undefined) break;
			this.entries.delete(oldest);
		}
	}
}
