import { describe, expect, it } from "vitest";
import {
	groupPaletteItems,
	normalizePaletteText,
	rankPaletteItems,
	scorePaletteItem,
	type PaletteItem
} from "./commandPalette";

const items: PaletteItem[] = [
	{ id: "settings", title: "Configurações", group: "Navegação", keywords: "opções ajustes preferences" },
	{ id: "instances", title: "Instâncias", subtitle: "Suas instâncias de Minecraft", group: "Navegação" },
	{ id: "mods", title: "Mods", subtitle: "Catálogo de mods e modpacks", group: "Conteúdo", keywords: "modrinth baixar" },
	{ id: "survival", title: "Sobrevivência Hardcore", subtitle: "1.21.1 · Fabric", group: "Instâncias", keywords: "jogar play" },
	{ id: "creative", title: "Criativo", subtitle: "1.21.1 · Vanilla", group: "Instâncias", keywords: "jogar play" }
];

const ids = (list: PaletteItem[]) => list.map((item) => item.id);

describe("command palette ranking", () => {
	it("normalizes case, spacing and diacritics", () => {
		expect(normalizePaletteText("  Configurações   GERAIS ")).toBe("configuracoes gerais");
		expect(ids(rankPaletteItems(items, "configuracoes"))).toEqual(["settings"]);
		expect(ids(rankPaletteItems(items, "INSTÂNCIAS"))[0]).toBe("instances");
	});

	it("preserves the original order for an empty query", () => {
		expect(ids(rankPaletteItems(items, ""))).toEqual(ids(items));
		expect(ids(rankPaletteItems(items, "   "))).toEqual(ids(items));
	});

	it("ranks exact and prefix title matches above substring and fuzzy matches", () => {
		const ranked = rankPaletteItems(
			[
				{ id: "fuzzy", title: "Mundo de dados", group: "G" },
				{ id: "substring", title: "Meus mods favoritos", group: "G" },
				{ id: "prefix", title: "Mods instalados", group: "G" },
				{ id: "exact", title: "Mods", group: "G" }
			],
			"mods"
		);
		expect(ids(ranked)).toEqual(["exact", "prefix", "substring", "fuzzy"]);
	});

	it("matches keywords and subtitles below title matches", () => {
		expect(ids(rankPaletteItems(items, "modrinth"))).toEqual(["mods"]);
		expect(ids(rankPaletteItems(items, "catalogo"))).toEqual(["mods"]);
		const titleScore = scorePaletteItem(items[2], "mods")!;
		const keywordScore = scorePaletteItem(
			{ id: "x", title: "Outra coisa", group: "G", keywords: "mods" },
			"mods"
		)!;
		expect(titleScore).toBeGreaterThan(keywordScore);
	});

	it("requires every token to match", () => {
		expect(ids(rankPaletteItems(items, "sobrevivencia fabric"))).toEqual(["survival"]);
		expect(ids(rankPaletteItems(items, "sobrevivencia vanilla"))).toEqual([]);
		expect(scorePaletteItem(items[0], "configuracoes inexistente")).toBeNull();
	});

	it("matches fuzzy subsequences and excludes non-matches", () => {
		expect(ids(rankPaletteItems(items, "sbv"))).toContain("survival");
		expect(ids(rankPaletteItems(items, "zzzz"))).toEqual([]);
	});

	it("keeps the original order on score ties", () => {
		expect(ids(rankPaletteItems(items, "jogar"))).toEqual(["survival", "creative"]);
	});

	it("groups by first appearance while preserving item order", () => {
		const groups = groupPaletteItems(rankPaletteItems(items, ""));
		expect(groups.map((group) => group.group)).toEqual(["Navegação", "Conteúdo", "Instâncias"]);
		expect(ids(groups[2].items)).toEqual(["survival", "creative"]);
	});
});
