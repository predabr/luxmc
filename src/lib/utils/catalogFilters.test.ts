import { describe, expect, it } from "vitest";
import type { ModSearchResultItem } from "$lib/api";
import { itemHasExcludedTag, itemMatchesEnvironment, normalizeCatalogTag } from "./catalogFilters";

const item: ModSearchResultItem = {
	slug: "example",
	title: "Example",
	description: "Example pack",
	downloads: 10,
	iconUrl: null,
	bannerUrl: null,
	author: "LuxMC",
	categories: ["Adventure and RPG", "fabric", "kitchen-sink"],
	versions: ["1.21.1"],
	source: "modrinth",
	sourceId: "example",
	clientSide: "required",
	serverSide: "unsupported"
};

describe("catalog filters", () => {
	it("normalizes category spelling variants", () => {
		expect(normalizeCatalogTag("Kitchen Sink")).toBe(normalizeCatalogTag("kitchen-sink"));
		expect(itemHasExcludedTag(item, ["Kitchen Sink"])).toBe(true);
		expect(itemHasExcludedTag(item, ["magic"])).toBe(false);
	});

	it("matches the requested environment from provider metadata", () => {
		expect(itemMatchesEnvironment(item, "all")).toBe(true);
		expect(itemMatchesEnvironment(item, "client")).toBe(true);
		expect(itemMatchesEnvironment(item, "server")).toBe(false);
		expect(itemMatchesEnvironment({ ...item, clientSide: null }, "client")).toBe(true);
	});
});
