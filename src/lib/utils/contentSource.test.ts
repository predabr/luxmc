import { describe, expect, it } from "vitest";
import { catalogProviders, contentSourceLabel, popularityLabelKey, providersForCatalogType } from "./contentSource";

describe("contentSourceLabel", () => {
	it("names every catalog provider in full", () => {
		expect(contentSourceLabel("all")).toBe("all");
		expect(contentSourceLabel("modrinth")).toBe("Modrinth");
		expect(contentSourceLabel("curseforge")).toBe("CurseForge");
		expect(contentSourceLabel("ftb")).toBe("Feed The Beast");
		expect(contentSourceLabel("FTB")).toBe("Feed The Beast");
		expect(contentSourceLabel("atlauncher")).toBe("ATLauncher");
		expect(contentSourceLabel("technic")).toBe("Technic");
		expect(contentSourceLabel("hangar")).toBe("Hangar by PaperMC");
	});

	it("only offers modpack-only providers for modpacks", () => {
		expect(providersForCatalogType("Modpack").map((p) => p.id)).toEqual([
			"modrinth", "curseforge", "ftb", "atlauncher", "technic"
		]);
		expect(providersForCatalogType("Mod").map((p) => p.id)).toEqual(["modrinth", "curseforge"]);
		expect(providersForCatalogType("Shader").map((p) => p.id)).toEqual(["modrinth", "curseforge"]);
		expect(providersForCatalogType("Plugin").map((p) => p.id)).toEqual(["hangar"]);
	});

	it("keeps every provider label in sync with the registry", () => {
		for (const provider of catalogProviders) {
			expect(contentSourceLabel(provider.id)).toBe(provider.fullName);
		}
	});

	it("keeps unknown providers readable instead of guessing", () => {
		expect(contentSourceLabel("custom-hub")).toBe("custom-hub");
		expect(contentSourceLabel(null)).toBe("");
		expect(contentSourceLabel(undefined)).toBe("");
	});
});

describe("popularityLabelKey", () => {
	it("labels each provider metric honestly", () => {
		expect(popularityLabelKey("curseforge")).toBe("mods.likes");
		expect(popularityLabelKey("modrinth")).toBe("mods.followers");
		expect(popularityLabelKey("hangar")).toBe("mods.stars");
	});
});
