import type { ModSearchResultItem } from "$lib/api";

export type CatalogEnvironment = "all" | "client" | "server";

export function normalizeCatalogTag(tag: string): string {
	return tag.toLowerCase().replace(/[\s_-]+/g, "");
}

export function itemMatchesEnvironment(item: ModSearchResultItem, environment: CatalogEnvironment): boolean {
	if (environment === "all") return true;
	const side = environment === "client" ? item.clientSide : item.serverSide;
	return side == null || side === "required" || side === "optional";
}

export function itemHasExcludedTag(item: ModSearchResultItem, excludedTags: string[]): boolean {
	if (!excludedTags.length) return false;
	const excluded = new Set(excludedTags.map(normalizeCatalogTag));
	return item.categories.some((category) => excluded.has(normalizeCatalogTag(category)));
}
