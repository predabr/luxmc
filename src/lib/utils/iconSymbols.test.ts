import { describe, expect, it } from "vitest";
import { TEXTURE_SYMBOLS, filterIconSymbols } from "./iconSymbols";

describe("TEXTURE_SYMBOLS", () => {
	it("has many unique real-texture symbols without Steve or Alex", () => {
		expect(TEXTURE_SYMBOLS.length).toBe(139);
		expect(new Set(TEXTURE_SYMBOLS.map((symbol) => symbol.id)).size).toBe(TEXTURE_SYMBOLS.length);
		for (const symbol of TEXTURE_SYMBOLS) {
			expect(symbol.id).not.toMatch(/steve|alex/);
			expect(symbol.src).toBe(`/icons/minecraft/${symbol.id}.png`);
			expect(symbol.keywords).toMatch(/^[a-z0-9 ]+$/);
		}
	});

	it("does not include removed buggy symbols", () => {
		const ids = new Set(TEXTURE_SYMBOLS.map((symbol) => symbol.id));
		for (const removed of ["shield", "chest", "furnace", "enchanting_table", "dragon_egg", "anvil", "fox", "allay", "creaking", "rabbit", "bat"]) {
			expect(ids.has(removed)).toBe(false);
		}
	});

	it("covers items, blocks and mobs with recognizable Minecraft symbols", () => {
		const ids = TEXTURE_SYMBOLS.map((symbol) => symbol.id);
		for (const expected of [
			"diamond_sword",
			"diamond_pickaxe",
			"creeper",
			"ender_pearl",
			"netherite_ingot",
			"redstone",
			"elytra",
			"totem",
			"tnt"
		]) {
			expect(ids).toContain(expected);
		}
		for (const category of ["items", "blocks", "mobs", "nature", "food"] as const) {
			expect(TEXTURE_SYMBOLS.some((symbol) => symbol.category === category)).toBe(true);
		}
	});

	it("keeps every previously saved symbol id available", () => {
		const ids = new Set(TEXTURE_SYMBOLS.map((symbol) => symbol.id));
		for (const legacy of [
			"diamond_sword", "netherite_sword", "golden_sword", "iron_sword",
			"diamond_pickaxe", "iron_pickaxe", "netherite_pickaxe", "diamond_axe",
			"diamond_shovel", "diamond_hoe", "bow", "crossbow",
			"trident", "ender_pearl", "heart_of_the_sea", "slimeball",
			"nether_star", "diamond", "amethyst_shard", "potion",
			"blaze_rod", "enchanted_book", "compass", "recovery_compass",
			"clock", "water_bucket", "lava_bucket", "fishing_rod",
			"shears", "torch", "elytra",
			"totem", "emerald", "bone", "netherite_ingot",
			"gold_ingot", "iron_ingot", "redstone", "lantern",
			"music_disc", "grass_block_cube", "stone", "oak_log",
			"oak_planks", "obsidian", "diamond_block", "gold_block",
			"netherite_block", "glowstone", "sea_lantern", "amethyst_block",
			"moss_block", "bookshelf", "tnt",
			"ender_chest", "barrel", "crafting_table",
			"beacon", "spawner", "command_block",
			"pumpkin", "jack_o_lantern",
			"creeper", "enderman", "skeleton", "wither_skeleton",
			"slime", "pig", "cow", "sheep",
			"chicken", "wolf", "cat",
			"bee", "spider", "blaze", "wither",
			"ender_dragon", "warden", "villager", "iron_golem",
			"axolotl", "panda", "oak_sapling", "poppy",
			"sunflower", "red_mushroom", "cactus", "bamboo",
			"chorus_flower", "glow_berries", "lily_pad", "honey_bottle",
			"milk_bucket", "golden_apple", "enchanted_golden_apple", "apple",
			"bread", "cookie", "steak", "carrot",
			"melon_slice", "cake",
			"bricks", "cobblestone", "ice", "bedrock",
			"hay_bale", "honey_block", "slime_block", "lapis_block",
			"quartz_block", "copper_block", "magma_block", "sculk",
			"zombie", "ghast", "shulker", "phantom",
			"guardian", "frog", "breeze",
			"piglin",
			"arrow", "mace", "spyglass", "map",
			"name_tag", "firework_rocket", "eye_of_ender", "trial_key",
			"dandelion", "wither_rose", "torchflower", "sugar_cane",
			"sweet_berries", "chorus_fruit", "pumpkin_pie", "mushroom_stew"
		]) {
			expect(ids.has(legacy)).toBe(true);
		}
	});
});

describe("filterIconSymbols", () => {
	const symbols = TEXTURE_SYMBOLS.map((def) => ({
		label: def.label,
		category: def.category,
		keywords: def.keywords
	}));

	it("filters by category", () => {
		const mobs = filterIconSymbols(symbols, "mobs", "");
		expect(mobs.length).toBeGreaterThan(0);
		expect(mobs.every((symbol) => symbol.category === "mobs")).toBe(true);
	});

	it("searches labels and Portuguese keywords, ignoring accents", () => {
		expect(filterIconSymbols(symbols, "all", "espada").map((s) => s.label)).toContain(
			"Diamond Sword"
		);
		expect(filterIconSymbols(symbols, "all", "picareta").map((s) => s.label)).toContain(
			"Diamond Pickaxe"
		);
		expect(filterIconSymbols(symbols, "all", "bússola").map((s) => s.label)).toContain("Compass");
		expect(filterIconSymbols(symbols, "all", "zzzz")).toHaveLength(0);
		expect(filterIconSymbols(symbols, "all", "espada diamante").map((s) => s.label)).toEqual([
			"Diamond Sword"
		]);
		expect(filterIconSymbols(symbols, "food", "maca").length).toBeGreaterThanOrEqual(3);
		expect(filterIconSymbols(symbols, "nature", "flor").length).toBeGreaterThanOrEqual(2);
		expect(filterIconSymbols(symbols, "all", "flecha").map((s) => s.label)).toContain("Arrow");
		expect(filterIconSymbols(symbols, "all", "chave").map((s) => s.label)).toContain("Trial Key");
		expect(filterIconSymbols(symbols, "mobs", "sapo").map((s) => s.label)).toContain("Frog");
		expect(filterIconSymbols(symbols, "blocks", "tijolo").map((s) => s.label)).toContain("Bricks");
		expect(filterIconSymbols(symbols, "nature", "cana").map((s) => s.label)).toContain("Sugar Cane");
		expect(filterIconSymbols(symbols, "food", "torta").map((s) => s.label)).toContain("Pumpkin Pie");
	});
});
