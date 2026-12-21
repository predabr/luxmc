export type SeasonalThemeId = "new-year" | "easter" | "junina" | "halloween" | "christmas";

export type SeasonalThemeMode = "off" | "auto" | SeasonalThemeId;

export interface SeasonalTheme {
	id: SeasonalThemeId;
	veil: string;
	glow: string;
	particle: string;
	preview: string;
}

export const SEASONAL_THEME_IDS: SeasonalThemeId[] = ["new-year", "easter", "junina", "halloween", "christmas"];

export const SEASONAL_THEMES: Record<SeasonalThemeId, SeasonalTheme> = {
	"new-year": {
		id: "new-year",
		veil: "58 48 28",
		glow: "222 190 113",
		particle: "245 203 118",
		preview: "radial-gradient(80% 90% at 50% -10%, rgb(222 190 113 / .5), transparent 62%), radial-gradient(70% 80% at 90% 110%, rgb(58 48 28 / .9), transparent 70%), linear-gradient(180deg, #1a1710, #100e0a)"
	},
	easter: {
		id: "easter",
		veil: "74 48 56",
		glow: "222 190 113",
		particle: "234 208 150",
		preview: "radial-gradient(80% 90% at 50% -10%, rgb(222 190 113 / .42), transparent 62%), radial-gradient(70% 80% at 90% 110%, rgb(74 48 56 / .9), transparent 70%), linear-gradient(180deg, #1c1418, #100b0e)"
	},
	junina: {
		id: "junina",
		veil: "84 48 30",
		glow: "228 149 99",
		particle: "245 203 118",
		preview: "radial-gradient(80% 90% at 50% -10%, rgb(228 149 99 / .46), transparent 62%), radial-gradient(70% 80% at 90% 110%, rgb(84 48 30 / .9), transparent 70%), linear-gradient(180deg, #1d130c, #110b07)"
	},
	halloween: {
		id: "halloween",
		veil: "52 40 72",
		glow: "224 138 69",
		particle: "228 149 99",
		preview: "radial-gradient(80% 90% at 50% -10%, rgb(224 138 69 / .4), transparent 62%), radial-gradient(70% 80% at 90% 110%, rgb(52 40 72 / .92), transparent 70%), linear-gradient(180deg, #16121f, #0d0a13)"
	},
	christmas: {
		id: "christmas",
		veil: "38 64 52",
		glow: "203 166 79",
		particle: "234 208 150",
		preview: "radial-gradient(80% 90% at 50% -10%, rgb(203 166 79 / .46), transparent 62%), radial-gradient(70% 80% at 90% 110%, rgb(38 64 52 / .92), transparent 70%), linear-gradient(180deg, #121a16, #0a100d)"
	}
};

export function isSeasonalThemeId(value: unknown): value is SeasonalThemeId {
	return typeof value === "string" && (SEASONAL_THEME_IDS as string[]).includes(value);
}

export function isSeasonalThemeMode(value: unknown): value is SeasonalThemeMode {
	return value === "off" || value === "auto" || isSeasonalThemeId(value);
}

export function easterSunday(year: number): Date {
	const a = year % 19;
	const b = Math.floor(year / 100);
	const c = year % 100;
	const d = Math.floor(b / 4);
	const e = b % 4;
	const f = Math.floor((b + 8) / 25);
	const g = Math.floor((b - f + 1) / 3);
	const h = (19 * a + b - d - g + 15) % 30;
	const i = Math.floor(c / 4);
	const k = c % 4;
	const l = (32 + 2 * e + 2 * i - h - k) % 7;
	const m = Math.floor((a + 11 * h + 22 * l) / 451);
	const month = Math.floor((h + l - 7 * m + 114) / 31);
	const day = ((h + l - 7 * m + 114) % 31) + 1;
	return new Date(year, month - 1, day);
}

function dayStamp(date: Date): number {
	return new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime();
}

export function seasonalThemeForDate(date: Date): SeasonalThemeId | null {
	if (Number.isNaN(date.getTime())) return null;
	const month = date.getMonth() + 1;
	const day = date.getDate();
	if ((month === 12 && day >= 27) || (month === 1 && day <= 2)) return "new-year";
	if (month === 12 && day >= 1 && day <= 26) return "christmas";
	if (month === 10 && day >= 24) return "halloween";
	if (month === 6 && day >= 10) return "junina";
	const easter = easterSunday(date.getFullYear()).getTime();
	const stamp = dayStamp(date);
	const dayMs = 24 * 60 * 60 * 1000;
	if (stamp >= easter - 6 * dayMs && stamp <= easter + dayMs) return "easter";
	return null;
}

export function resolveSeasonalTheme(mode: SeasonalThemeMode | null | undefined, date: Date = new Date()): SeasonalThemeId | null {
	if (mode === "auto") return seasonalThemeForDate(date);
	if (isSeasonalThemeId(mode)) return mode;
	return null;
}
