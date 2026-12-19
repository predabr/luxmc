import { describe, expect, it } from "vitest";
import { projectLandscape, resolveProfileBanner } from "./curatedBanners";

describe("resolveProfileBanner", () => {
	it("prioritizes dedicated custom banner when provided", () => {
		const banner = resolveProfileBanner({
			name: "Kimetsu no Yaiba",
			banner: "https://example.com/custom.png"
		});
		expect(banner).toBe("https://example.com/custom.png");
	});

	it("does not infer a project cover from its name: Kimetsu no Yaiba / Demon Slayer", () => {
		const banner = resolveProfileBanner({
			name: "Kimetsu no Yaiba (Demon-Slayer)"
		});
		expect(banner).toBe("/cinema/forest.webp");
	});

	it("does not infer a project cover from its name: Vulkan Optimized", () => {
		const banner = resolveProfileBanner({
			name: "Vulkan Optimized"
		});
		expect(banner).toBe("/cinema/forest.webp");
	});

	it("does not infer a project cover from its name: Sunlit Valley", () => {
		const banner = resolveProfileBanner({
			name: "Society: Sunlit Valley"
		});
		expect(banner).toBe("/cinema/forest.webp");
	});

	it("does not infer a project cover from its name: RLCraft", () => {
		const banner = resolveProfileBanner({
			name: "RLCraft"
		});
		expect(banner).toBe("/cinema/forest.webp");
	});

	it("resolves preset modpack banners", () => {
		expect(resolveProfileBanner({ name: "My FO Pack", icon: "modpack_fo" })).toBe("https://cdn.modrinth.com/data/1KVo5zza/images/044a5b9cb85394be95656a1ebcfe135466420da9.png");
		expect(resolveProfileBanner({ name: "My Cobblemon", icon: "modpack_cobblemon" })).toBe("/modpack_cobblemon.webp");
		expect(resolveProfileBanner({ name: "My Better MC", icon: "modpack_better_mc" })).toBe("/modpack_better_mc.webp");
		expect(resolveProfileBanner({ name: "Renamed Vanilla Perfected", icon: "/modpack_vanilla_perfected_icon.webp" })).toBe("/modpack_vanilla_perfected.png");
	});

	it("uses a locally imported instance icon as the cover", () => {
		expect(resolveProfileBanner({ name: "Pacote importado", icon: "data:image/png;base64,iVBORw0KGgo=" })).toBe("data:image/png;base64,iVBORw0KGgo=");
	});

	it("falls back to remote icon URL if no banner matches", () => {
		expect(resolveProfileBanner({ name: "Custom Pack", icon: "https://example.com/pack.png" })).toBe("https://example.com/pack.png");
	});

	it("resolves loader banners for vanilla and modded instances", () => {
		expect(resolveProfileBanner({ name: "Survival", loader: "vanilla" })).toBe("/vanilla_banner.png");
		expect(resolveProfileBanner({ name: "Forge Pack", loader: "forge" })).toBe("/cinema/city.webp");
		expect(resolveProfileBanner({ name: "NeoForge Pack", loader: "neoforge" })).toBe("/cinema/cherry.webp");
		expect(resolveProfileBanner({ name: "Quilt Pack", loader: "quilt" })).toBe("/cinema/cherry.webp");
	});

	it("does not assign a named modpack cover without provider metadata", () => {
		expect(resolveProfileBanner({ name: "Vanilla Perfected", loader: "fabric", icon: "grass_block" })).toBe("/cinema/forest.webp");
	});

	it("maps ATM11 provider artwork to a landscape instead of its catalog avatar", () => {
		const atmAvatar = "https://media.forgecdn.net/avatars/1182/438/638755918649288941.png";
		expect(projectLandscape({ source: "curseforge", sourceId: "1148445" })).toBe("https://www.bisecthosting.com/images/CF/All_the_Mods_10/BH_ATM10_Header.webp");
		expect(projectLandscape({ iconUrl: atmAvatar })).toBe("https://www.bisecthosting.com/images/CF/All_the_Mods_10/BH_ATM10_Header.webp");
		expect(resolveProfileBanner({ name: "ATM11", icon: atmAvatar, loader: "fabric" })).toBe("https://www.bisecthosting.com/images/CF/All_the_Mods_10/BH_ATM10_Header.webp");
		expect(resolveProfileBanner({ name: "ATM11", banner: atmAvatar, icon: atmAvatar, loader: "fabric" })).toBe("https://www.bisecthosting.com/images/CF/All_the_Mods_10/BH_ATM10_Header.webp");
		expect(resolveProfileBanner({ name: "Outro Pack", icon: "https://media.forgecdn.net/avatars/999/999/pack.png", loader: "fabric" })).toBe("/cinema/forest.webp");
	});

	it("preserves artwork for modpacks whose names contain vanilla", () => {
		expect(resolveProfileBanner({ name: "Vanilla Adventure", loader: "fabric", icon: "https://example.com/pack.webp" })).toBe("https://example.com/pack.webp");
		expect(resolveProfileBanner({ name: "Vanilla Adventure", loader: "fabric" })).toBe("/cinema/forest.webp");
	});

	it("defaults to widescreen cinema banner when nothing is specified", () => {
		expect(resolveProfileBanner(null)).toBe("/cinema/forest.webp");
		expect(resolveProfileBanner({ name: "Unknown" })).toBe("/cinema/forest.webp");
		expect(resolveProfileBanner({ name: "Forge adventure pack" })).toBe("/cinema/forest.webp");
	});
});
