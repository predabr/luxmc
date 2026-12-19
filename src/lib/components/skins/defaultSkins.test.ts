import { describe, expect, it } from "vitest";
import {
	DEFAULT_SKINS,
	defaultSkinById,
	defaultSkinForUrl,
	defaultSkinUrl,
	filterDefaultSkins,
	isDefaultSkinId
} from "./defaultSkins";

describe("defaultSkins", () => {
	it("lists the nine official default characters", () => {
		expect(DEFAULT_SKINS.map((skin) => skin.name)).toEqual([
			"Steve",
			"Alex",
			"Ari",
			"Efe",
			"Kai",
			"Makena",
			"Noor",
			"Sunny",
			"Zuri"
		]);
	});

	it("uses the official default arm model per character", () => {
		const slim = DEFAULT_SKINS.filter((skin) => skin.model === "alex").map((skin) => skin.name);
		expect(slim).toEqual(["Alex", "Efe", "Makena", "Noor"]);
	});

	it("builds wide and slim texture paths", () => {
		const steve = defaultSkinById("default:steve")!;
		expect(defaultSkinUrl(steve)).toBe("/skins/default/steve-wide.png");
		expect(defaultSkinUrl(steve, "alex")).toBe("/skins/default/steve-slim.png");
	});

	it("recognizes legacy and bundled default urls", () => {
		expect(defaultSkinForUrl("/steve.png")?.name).toBe("Steve");
		expect(defaultSkinForUrl("/alex.png")?.name).toBe("Alex");
		expect(defaultSkinForUrl("/skins/default/noor-slim.png")?.name).toBe("Noor");
		expect(defaultSkinForUrl("https://example.com/skin.png")).toBeUndefined();
	});

	it("filters by name and validates ids", () => {
		expect(filterDefaultSkins("mak").map((skin) => skin.name)).toEqual(["Makena"]);
		expect(filterDefaultSkins("")).toHaveLength(9);
		expect(isDefaultSkinId("default:zuri")).toBe(true);
		expect(isDefaultSkinId("saved-123")).toBe(false);
	});
});
