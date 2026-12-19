import { describe, expect, it } from "vitest";
import { BoundedCache, urlKey } from "./accentCache";

describe("urlKey", () => {
	it("is stable and distinguishes different urls", () => {
		expect(urlKey("https://example.com/a.png")).toBe(urlKey("https://example.com/a.png"));
		expect(urlKey("https://example.com/a.png")).not.toBe(urlKey("https://example.com/b.png"));
	});

	it("keeps a short key for a huge data url instead of retaining it", () => {
		const huge = `data:image/png;base64,${"A".repeat(2_000_000)}`;
		const other = `data:image/png;base64,${"A".repeat(100)}B${"A".repeat(1_999_899)}`;
		expect(urlKey(huge).length).toBeLessThan(40);
		expect(urlKey(huge)).not.toBe(urlKey(other));
	});
});

describe("BoundedCache", () => {
	it("evicts the least recently used entry past the limit", () => {
		const cache = new BoundedCache<number>(2);
		cache.set("a", 1);
		cache.set("b", 2);
		expect(cache.get("a")).toBe(1);
		cache.set("c", 3);
		expect(cache.size).toBe(2);
		expect(cache.get("b")).toBeUndefined();
		expect(cache.get("a")).toBe(1);
		expect(cache.get("c")).toBe(3);
	});
});
