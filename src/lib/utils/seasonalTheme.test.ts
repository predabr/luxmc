import { describe, expect, it } from "vitest";
import {
	SEASONAL_THEME_IDS,
	SEASONAL_THEMES,
	easterSunday,
	isSeasonalThemeMode,
	resolveSeasonalTheme,
	seasonalThemeForDate
} from "./seasonalTheme";

const at = (year: number, month: number, day: number) => new Date(year, month - 1, day, 12);

describe("seasonalThemeForDate", () => {
	it("ativa o Natal em dezembro e entrega a virada ao Ano Novo", () => {
		expect(seasonalThemeForDate(at(2026, 11, 30))).toBeNull();
		expect(seasonalThemeForDate(at(2026, 12, 1))).toBe("christmas");
		expect(seasonalThemeForDate(at(2026, 12, 20))).toBe("christmas");
		expect(seasonalThemeForDate(at(2026, 12, 26))).toBe("christmas");
		expect(seasonalThemeForDate(at(2026, 12, 27))).toBe("new-year");
		expect(seasonalThemeForDate(at(2027, 1, 2))).toBe("new-year");
		expect(seasonalThemeForDate(at(2027, 1, 3))).toBeNull();
	});

	it("ativa Halloween e Festa Junina só nas janelas curtas", () => {
		expect(seasonalThemeForDate(at(2026, 10, 23))).toBeNull();
		expect(seasonalThemeForDate(at(2026, 10, 24))).toBe("halloween");
		expect(seasonalThemeForDate(at(2026, 10, 31))).toBe("halloween");
		expect(seasonalThemeForDate(at(2026, 11, 1))).toBeNull();
		expect(seasonalThemeForDate(at(2026, 6, 9))).toBeNull();
		expect(seasonalThemeForDate(at(2026, 6, 10))).toBe("junina");
		expect(seasonalThemeForDate(at(2026, 6, 30))).toBe("junina");
		expect(seasonalThemeForDate(at(2026, 7, 1))).toBeNull();
	});

	it("calcula a Páscoa e a janela ao redor dela", () => {
		const ymd = (date: Date) => [date.getFullYear(), date.getMonth() + 1, date.getDate()];
		expect(ymd(easterSunday(2025))).toEqual([2025, 4, 20]);
		expect(ymd(easterSunday(2026))).toEqual([2026, 4, 5]);
		expect(ymd(easterSunday(2027))).toEqual([2027, 3, 28]);
		expect(seasonalThemeForDate(at(2026, 3, 29))).toBeNull();
		expect(seasonalThemeForDate(at(2026, 3, 30))).toBe("easter");
		expect(seasonalThemeForDate(at(2026, 4, 5))).toBe("easter");
		expect(seasonalThemeForDate(at(2026, 4, 6))).toBe("easter");
		expect(seasonalThemeForDate(at(2026, 4, 7))).toBeNull();
	});

	it("fica sem tema fora de época e com data inválida", () => {
		expect(seasonalThemeForDate(at(2026, 2, 14))).toBeNull();
		expect(seasonalThemeForDate(at(2026, 8, 15))).toBeNull();
		expect(seasonalThemeForDate(new Date(Number.NaN))).toBeNull();
	});
});

describe("resolveSeasonalTheme", () => {
	it("desligado é o padrão seguro: nunca mostra tema", () => {
		expect(resolveSeasonalTheme("off", at(2026, 12, 20))).toBeNull();
		expect(resolveSeasonalTheme(undefined, at(2026, 12, 20))).toBeNull();
		expect(resolveSeasonalTheme(null, at(2026, 12, 20))).toBeNull();
	});

	it("automático segue o calendário", () => {
		expect(resolveSeasonalTheme("auto", at(2026, 12, 20))).toBe("christmas");
		expect(resolveSeasonalTheme("auto", at(2026, 2, 14))).toBeNull();
	});

	it("manual força o tema escolhido fora da época", () => {
		expect(resolveSeasonalTheme("halloween", at(2026, 2, 14))).toBe("halloween");
		expect(resolveSeasonalTheme("junina", at(2026, 12, 20))).toBe("junina");
	});

	it("rejeita valor salvo desconhecido em vez de quebrar", () => {
		expect(resolveSeasonalTheme("carnaval" as never, at(2026, 12, 20))).toBeNull();
		expect(isSeasonalThemeMode("off")).toBe(true);
		expect(isSeasonalThemeMode("auto")).toBe(true);
		expect(isSeasonalThemeMode("christmas")).toBe(true);
		expect(isSeasonalThemeMode("carnaval")).toBe(false);
		expect(isSeasonalThemeMode(undefined)).toBe(false);
	});
});

describe("SEASONAL_THEMES", () => {
	it("tem metadados completos para todo tema, ancorados no dourado", () => {
		expect(Object.keys(SEASONAL_THEMES).sort()).toEqual([...SEASONAL_THEME_IDS].sort());
		for (const id of SEASONAL_THEME_IDS) {
			const theme = SEASONAL_THEMES[id];
			expect(theme.id).toBe(id);
			for (const triplet of [theme.veil, theme.glow, theme.particle]) {
				expect(triplet).toMatch(/^\d{1,3} \d{1,3} \d{1,3}$/);
			}
			expect(theme.preview).toContain("gradient");
		}
	});
});
