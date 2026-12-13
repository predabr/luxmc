import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
import { wallpaperLocalPath } from "$lib/utils/wallpaperSource";
import { settings } from "./settings.svelte";
export interface ThemeOption {
	id: string;
	name: string;
	bg: string;
	bgElevated: string;
	border: string;
	previewColor: string;
}

export interface AccentOption {
	id: string;
	name: string;
	hex: string;
	rgb: string;
	rgbLight: string;
	rgbDark: string;
}

export interface BackgroundOption {
	id: string;
	name: string;
	preview: string;
	style: string;
}

export const THEMES: Record<string, ThemeOption> = {
	dark: {
		id: "dark",
		name: "Escuro",
		bg: "22 24 28",
		bgElevated: "32 34 38",
		border: "48 52 60",
		previewColor: "#16181c"
	},
	light: {
		id: "light",
		name: "Claro",
		bg: "242 244 247",
		bgElevated: "255 255 255",
		border: "214 220 230",
		previewColor: "#ffffff"
	},
	oled: {
		id: "oled",
		name: "OLED",
		bg: "0 0 0",
		bgElevated: "11 12 14",
		border: "34 36 42",
		previewColor: "#000000"
	},
	system: {
		id: "system",
		name: "Sistema",
		bg: "22 24 28",
		bgElevated: "32 34 38",
		border: "48 52 60",
		previewColor: "#202226"
	}
};

export const ACCENTS: Record<string, AccentOption> = {
	gold: { id: "gold", name: "Ouro", hex: "#e2b86b", rgb: "226 184 107", rgbLight: "242 211 156", rgbDark: "180 139 64" },
	rose: { id: "rose", name: "Rosa", hex: "#f43f5e", rgb: "244 63 94", rgbLight: "251 113 133", rgbDark: "225 29 72" },
	violet: { id: "violet", name: "Violeta", hex: "#8b5cf6", rgb: "139 92 246", rgbLight: "167 139 250", rgbDark: "124 58 237" },
	orange: { id: "orange", name: "Laranja", hex: "#f97316", rgb: "249 115 22", rgbLight: "251 146 60", rgbDark: "234 88 12" },
	blue: {
		id: "blue",
		name: "Azul Diamante",
		hex: "#3b82f6",
		rgb: "59 130 246",
		rgbLight: "96 165 250",
		rgbDark: "37 99 235"
	},
	cyan: {
		id: "cyan",
		name: "Ciano Neon",
		hex: "#06b6d4",
		rgb: "6 182 212",
		rgbLight: "34 211 238",
		rgbDark: "8 145 178"
	},
	emerald: {
		id: "emerald",
		name: "Modrinth Green",
		hex: "#1bd96a",
		rgb: "27 217 106",
		rgbLight: "74 232 140",
		rgbDark: "22 163 74"
	},
	purple: {
		id: "purple",
		name: "Ametista",
		hex: "#a855f7",
		rgb: "168 85 247",
		rgbLight: "192 132 252",
		rgbDark: "147 51 234"
	}
};

export const BACKGROUNDS: Record<string, BackgroundOption> = {
	obsidian: {
		id: "obsidian",
		name: "Fortaleza de Obsidiana",
		preview: `radial-gradient(90% 60% at 50% -12%, rgb(124 58 237 / .34), transparent 62%), radial-gradient(70% 50% at 10% 108%, rgb(34 211 238 / .16), transparent 66%), radial-gradient(80% 60% at 94% 102%, rgb(192 38 211 / .18), transparent 70%), linear-gradient(180deg, #0b0814, #07050e 58%, #030207)`,
		style: "background: radial-gradient(90% 60% at 50% -12%, rgba(124, 58, 237, 0.34) 0%, transparent 62%), radial-gradient(70% 50% at 10% 108%, rgba(34, 211, 238, 0.16) 0%, transparent 66%), radial-gradient(80% 60% at 94% 102%, rgba(192, 38, 211, 0.18) 0%, transparent 70%), linear-gradient(180deg, #0b0814 0%, #07050e 58%, #030207 100%);"
	},
	cosmos: {
		id: "cosmos",
		name: "Vazio Celestial do The End",
		preview: `radial-gradient(60% 46% at 24% 4%, rgb(139 92 246 / .4), transparent 64%), radial-gradient(52% 42% at 84% 24%, rgb(79 70 229 / .32), transparent 66%), radial-gradient(48% 36% at 62% -8%, rgb(34 211 238 / .18), transparent 62%), radial-gradient(90% 70% at 50% 118%, rgb(49 46 129 / .38), transparent 72%), #05040d`,
		style: "background: radial-gradient(60% 46% at 24% 4%, rgba(139, 92, 246, 0.4) 0%, transparent 64%), radial-gradient(52% 42% at 84% 24%, rgba(79, 70, 229, 0.32) 0%, transparent 66%), radial-gradient(48% 36% at 62% -8%, rgba(34, 211, 238, 0.18) 0%, transparent 62%), radial-gradient(90% 70% at 50% 118%, rgba(49, 46, 129, 0.38) 0%, transparent 72%), #05040d;"
	},
	aurora: {
		id: "aurora",
		name: uiText("settings.appearanceOptions.bgAurora"),
		preview: `radial-gradient(85% 52% at 18% -6%, rgb(52 211 153 / .34), transparent 64%), radial-gradient(72% 46% at 72% 10%, rgb(34 211 238 / .26), transparent 66%), radial-gradient(62% 46% at 96% 64%, rgb(168 85 247 / .16), transparent 72%), radial-gradient(80% 50% at 40% 112%, rgb(13 148 136 / .2), transparent 70%), linear-gradient(180deg, #072838, #04121c 56%, #020810)`,
		style: "background: radial-gradient(85% 52% at 18% -6%, rgba(52, 211, 153, 0.34) 0%, transparent 64%), radial-gradient(72% 46% at 72% 10%, rgba(34, 211, 238, 0.26) 0%, transparent 66%), radial-gradient(62% 46% at 96% 64%, rgba(168, 85, 247, 0.16) 0%, transparent 72%), radial-gradient(80% 50% at 40% 112%, rgba(13, 148, 136, 0.2) 0%, transparent 70%), linear-gradient(180deg, #072838 0%, #04121c 56%, #020810 100%);"
	},
	sakura: {
		id: "sakura",
		name: "Bosque das Cerejeiras",
		preview: `radial-gradient(72% 50% at 74% 2%, rgb(251 113 133 / .3), transparent 64%), radial-gradient(82% 56% at 8% 38%, rgb(190 18 60 / .24), transparent 70%), radial-gradient(70% 60% at 92% 104%, rgb(120 53 99 / .28), transparent 72%), linear-gradient(180deg, #2c1024, #170813 56%, #080410)`,
		style: "background: radial-gradient(72% 50% at 74% 2%, rgba(251, 113, 133, 0.3) 0%, transparent 64%), radial-gradient(82% 56% at 8% 38%, rgba(190, 18, 60, 0.24) 0%, transparent 70%), radial-gradient(70% 60% at 92% 104%, rgba(120, 53, 99, 0.28) 0%, transparent 72%), linear-gradient(180deg, #2c1024 0%, #170813 56%, #080410 100%);"
	},
	lush: {
		id: "lush",
		name: "Cavernas Exuberantes",
		preview: `radial-gradient(88% 54% at 50% -10%, rgb(45 212 191 / .3), transparent 64%), radial-gradient(62% 46% at 10% 82%, rgb(16 185 129 / .24), transparent 70%), radial-gradient(62% 46% at 92% 72%, rgb(52 211 153 / .18), transparent 72%), linear-gradient(180deg, #062117, #04120d 58%, #020806)`,
		style: "background: radial-gradient(88% 54% at 50% -10%, rgba(45, 212, 191, 0.3) 0%, transparent 64%), radial-gradient(62% 46% at 10% 82%, rgba(16, 185, 129, 0.24) 0%, transparent 70%), radial-gradient(62% 46% at 92% 72%, rgba(52, 211, 153, 0.18) 0%, transparent 72%), linear-gradient(180deg, #062117 0%, #04120d 58%, #020806 100%);"
	}
};

let activeTheme = $state("dark");
let activeAccent = $state("emerald");
let activeBackground = $state("obsidian");
let customWallpaperUrl = $state("");
let customWallpaperType = $state<"image" | "video">("image");
export type WallpaperEntry = { url: string; type: "image" | "video"; name: string };
let wallpaperLibrary = $state<WallpaperEntry[]>([]);

function wallpaperName(url: string): string {
	const filename = (wallpaperLocalPath(url) || url).split(/[\\/]/).pop() || "Wallpaper";
	return filename.replace(/\.[^.]+$/, "").replace(/[_-]+/g, " ").trim() || "Wallpaper";
}

function persistWallpaperLibrary(persist = true) {
	if (typeof window !== "undefined") localStorage.setItem("luxmc_wallpaper_library", JSON.stringify(wallpaperLibrary));
	if (persist) settings.patch({ wallpaperLibrary: wallpaperLibrary.map(entry => ({ ...entry })) });
}

function resolveEffectiveTheme(tId: string): "dark" | "light" | "oled" {
	if (tId === "light") return "light";
	if (tId === "oled") return "oled";
	if (tId === "system") {
		if (typeof window !== "undefined" && window.matchMedia?.("(prefers-color-scheme: light)").matches) {
			return "light";
		}
		return "dark";
	}
	return "dark";
}

let systemThemeMediaBound = false;

function bindSystemThemeListener() {
	if (systemThemeMediaBound || typeof window === "undefined" || !window.matchMedia) return;
	systemThemeMediaBound = true;
	const mq = window.matchMedia("(prefers-color-scheme: light)");
	const onChange = () => {
		if (activeTheme === "system") {
			applyThemeVariables(activeTheme, activeAccent, activeBackground);
		}
	};
	if (typeof mq.addEventListener === "function") {
		mq.addEventListener("change", onChange);
	}
}

function applyThemeVariables(tId: string, aId: string, bgId: string) {
	if (typeof document === "undefined") return;
	bindSystemThemeListener();
	const root = document.documentElement;

	const effective = resolveEffectiveTheme(tId);
	const t = THEMES[effective] || THEMES.dark;
	const a = ACCENTS[aId] || ACCENTS.emerald;

	root.style.setProperty("--bg", t.bg);
	root.style.setProperty("--bg-elevated", t.bgElevated);
	root.style.setProperty("--border", t.border);

	if (effective === "light") {
		root.style.setProperty("--bg-subtle", "232 236 242");
		root.style.setProperty("--bg-overlay", "15 23 42");
		root.style.setProperty("--fg", "24 28 34");
		root.style.setProperty("--fg-muted", "75 85 99");
		root.style.setProperty("--fg-subtle", "107 114 128");
		root.classList.add("light");
		root.classList.remove("dark", "oled");
		root.style.colorScheme = "light";
	} else if (effective === "oled") {
		root.style.setProperty("--bg-subtle", "20 22 26");
		root.style.setProperty("--bg-overlay", "0 0 0");
		root.style.setProperty("--fg", "240 243 248");
		root.style.setProperty("--fg-muted", "156 164 178");
		root.style.setProperty("--fg-subtle", "108 116 130");
		root.classList.add("dark", "oled");
		root.classList.remove("light");
		root.style.colorScheme = "dark";
	} else {
		root.style.setProperty("--bg-subtle", "38 41 47");
		root.style.setProperty("--bg-overlay", "12 13 16");
		root.style.setProperty("--fg", "236 240 245");
		root.style.setProperty("--fg-muted", "158 166 180");
		root.style.setProperty("--fg-subtle", "112 120 134");
		root.classList.add("dark");
		root.classList.remove("light", "oled");
		root.style.colorScheme = "dark";
	}

    const base = a.rgb.split(" ").map(Number);
    let action = a.rgbDark.split(" ").map(Number);
    const luminance = (channels: number[]) => channels.map(channel => channel / 255).map(channel => channel <= 0.04045 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4).reduce((sum, channel, index) => sum + channel * [0.2126, 0.7152, 0.0722][index], 0);
    const brandFg = luminance(base) > 0.34 ? "10 20 14" : "255 255 255";
    root.style.setProperty("--brand-foreground", brandFg);
    while (luminance(action) > 0.18) action = action.map(channel => Math.floor(channel * 0.92));
    root.style.setProperty("--brand-action", action.join(" "));
    for (const [shade, amount] of [[50, 0.95], [100, 0.88], [200, 0.72], [300, 0.48]] as const) {
        root.style.setProperty(`--brand-${shade}`, base.map(channel => Math.round(channel + (255 - channel) * amount)).join(" "));
    }
    for (const [shade, amount] of [[700, 0.76], [800, 0.6], [900, 0.42], [950, 0.26]] as const) {
        root.style.setProperty(`--brand-${shade}`, base.map(channel => Math.round(channel * amount)).join(" "));
    }
	root.style.setProperty("--brand-500", a.rgb);
	root.style.setProperty("--brand-400", effective === "light" ? a.rgbDark : a.rgbLight);
	root.style.setProperty("--brand-600", a.rgbDark);
	root.style.setProperty("--accent-color", a.hex);

	Object.keys(ACCENTS).forEach((k) => root.classList.remove(`accent-${k}`));
	root.classList.add(`accent-${a.id}`);

	const hasCustomWp = Boolean(customWallpaperUrl && bgId === "custom");
	root.classList.toggle("has-custom-wallpaper", hasCustomWp);
}

function triggerThemeTransition() {
	if (typeof window === "undefined" || !document?.documentElement) return;
	document.documentElement.classList.add("theme-transitioning");
	window.clearTimeout((window as any).__themeTransitionTimer);
	(window as any).__themeTransitionTimer = window.setTimeout(() => {
		document.documentElement.classList.remove("theme-transitioning");
	}, 350);
}

export const themeStore = {
	get theme() { return activeTheme; },
	get accent() { return activeAccent; },
	get background() { return activeBackground; },
	get customWallpaperUrl() { return customWallpaperUrl; },
	get customWallpaperType() { return customWallpaperType; },
	get wallpaperLibrary() { return wallpaperLibrary; },

	get currentAccentData() {
		return ACCENTS[activeAccent] || ACCENTS.blue;
	},

	get currentBackgroundStyle() {
		const effective = resolveEffectiveTheme(activeTheme);
		if (effective === "light") {
			return "background-color: #f2f4f7;";
		}
		if (effective === "oled") {
			return "background-color: #000000;";
		}
		if (activeBackground === "custom") {
			return "background-color: #16181c;";
		}
		return BACKGROUNDS[activeBackground]?.style || "background-color: #16181c;";
	},

	setTheme(tId: string, persist = true) {
		let resolved: string | null = null;
		if (tId === "dark" || tId === "default-dark") resolved = "dark";
		else if (tId === "light" || tId === "default-light") resolved = "light";
		else if (tId === "oled") resolved = "oled";
		else if (tId === "system") resolved = "system";

		if (resolved) {
			activeTheme = resolved;
			if (typeof window !== "undefined") {
				localStorage.setItem("luxmc_theme", resolved);
				triggerThemeTransition();
			}
			applyThemeVariables(activeTheme, activeAccent, activeBackground);
			if (persist) {
				import("./settings.svelte").then(({ settings }) => {
					const mapped =
						resolved === "light"
							? "default-light"
							: resolved === "oled"
								? "oled"
								: resolved === "system"
									? "system"
									: "default-dark";
					settings.patch({ theme: mapped });
				}).catch(() => {});
			}
		}
	},

	setAccent(aId: string, persist = true) {
		if (ACCENTS[aId]) {
			activeAccent = aId;
			if (typeof window !== "undefined") {
				localStorage.setItem("luxmc_accent", aId);
				triggerThemeTransition();
			}
			applyThemeVariables(activeTheme, activeAccent, activeBackground);
			if (persist) {
				import("./settings.svelte").then(({ settings }) => {
					settings.patch({ accentTheme: aId as import("./settings.svelte").AccentTheme });
				}).catch(() => {});
			}
		}
	},

	setBackground(bgId: string, persist = true) {
		if (bgId === "custom" || BACKGROUNDS[bgId]) {
			activeBackground = bgId;
			if (typeof window !== "undefined") {
				localStorage.setItem("luxmc_background", bgId);
			}
			applyThemeVariables(activeTheme, activeAccent, activeBackground);
			if (persist) {
				settings.patch({ customBackground: bgId });
			}
		}
	},

	setCustomWallpaper(url: string, type: "image" | "video" = "image", name?: string, persist = true) {
		const normalized = wallpaperLocalPath(url) || url;
		if (!normalized) return;
		const existing = wallpaperLibrary.find(item => item.url === normalized);
		wallpaperLibrary = [existing ? { ...existing, type } : { url: normalized, type, name: wallpaperName(name || normalized) }, ...wallpaperLibrary.filter(item => item.url !== normalized)];
		persistWallpaperLibrary(persist);
		customWallpaperUrl = normalized;
		customWallpaperType = type;
		activeBackground = "custom";
		if (typeof window !== "undefined") {
			localStorage.setItem("luxmc_custom_wallpaper", customWallpaperUrl);
			localStorage.setItem("luxmc_custom_wallpaper_type", type);
			localStorage.setItem("luxmc_background", "custom");
		}
		applyThemeVariables(activeTheme, activeAccent, "custom");
		if (persist) settings.patch({ customBackground: "custom", customWallpaperUrl, customWallpaperType, wallpaperLibrary: wallpaperLibrary.map(entry => ({ ...entry })) });
	},

    replaceWallpaper(source: string, destination: string) {
        if (source === destination) return;
        wallpaperLibrary = wallpaperLibrary.map(entry => entry.url === source ? { ...entry, url: destination } : entry).filter((entry, index, entries) => entries.findIndex(item => item.url === entry.url) === index);
        persistWallpaperLibrary();
        if (customWallpaperUrl === source) {
            customWallpaperUrl = destination;
            localStorage.setItem("luxmc_custom_wallpaper", destination);
            settings.patch({ customWallpaperUrl: destination });
        }
    },

	selectWallpaper(url: string) {
		const entry = wallpaperLibrary.find(item => item.url === url);
		if (!entry) return false;
		this.setCustomWallpaper(entry.url, entry.type);
		return true;
	},

	removeWallpaper(url: string) {
		wallpaperLibrary = wallpaperLibrary.filter(item => item.url !== url);
		persistWallpaperLibrary();
		if (customWallpaperUrl !== url) return;
		if (wallpaperLibrary[0]) this.setCustomWallpaper(wallpaperLibrary[0].url, wallpaperLibrary[0].type);
		else this.clearCustomWallpaper();
	},

	clearCustomWallpaper(persist = true) {
		customWallpaperUrl = "";
		activeBackground = "obsidian";
		if (typeof window !== "undefined") {
			localStorage.removeItem("luxmc_custom_wallpaper");
			localStorage.removeItem("luxmc_custom_wallpaper_type");
			localStorage.setItem("luxmc_background", "obsidian");
		}
		applyThemeVariables(activeTheme, activeAccent, "obsidian");
		if (persist) settings.patch({ customBackground: "obsidian", customWallpaperUrl: "", customWallpaperType: "image" });
	},

	restoreWallpaperLibrary(entries: WallpaperEntry[]) {
		wallpaperLibrary = entries.filter(item => item && typeof item.url === "string" && item.url.length > 0 && item.url.length < 4096 && item.url !== "luxmc-wallpaper:cherry" && (item.type === "image" || item.type === "video") && typeof item.name === "string").slice(0, 100);
		persistWallpaperLibrary(false);
	},

	async importSavedWallpapers() {
		const originals = [...new Set([customWallpaperUrl, ...wallpaperLibrary.map(entry => entry.url)].filter(Boolean))];
		await import("$lib/api/wallpaper").then(async ({ importWallpaper }) => {
			for (const original of originals) {
				const path = wallpaperLocalPath(original);
				if (!path) continue;
				try { this.replaceWallpaper(original, await importWallpaper(path)); } catch {}
			}
		}).catch(() => {});
	},

	init() {
		if (typeof window === "undefined") return;
		const savedTheme = localStorage.getItem("luxmc_theme");
		const savedAccent = localStorage.getItem("luxmc_accent");
		const savedBg = localStorage.getItem("luxmc_background");
		let savedCustomWp = localStorage.getItem("luxmc_custom_wallpaper");
        if (savedCustomWp === "luxmc-wallpaper:cherry") { savedCustomWp = null; localStorage.removeItem("luxmc_custom_wallpaper"); localStorage.removeItem("luxmc_custom_wallpaper_type"); localStorage.setItem("luxmc_background", "cosmos"); }
		const savedCustomType = localStorage.getItem("luxmc_custom_wallpaper_type") as "image" | "video" | null;
		try {
			const parsed: unknown = JSON.parse(localStorage.getItem("luxmc_wallpaper_library") || "[]");
			if (Array.isArray(parsed)) {
				wallpaperLibrary = parsed.filter((item): item is WallpaperEntry => item && typeof item.url === "string" && item.url.length > 0 && item.url !== "luxmc-wallpaper:cherry" && item.url.length < 4096 && (item.type === "image" || item.type === "video") && typeof item.name === "string").slice(0, 100);
			}
		} catch {}
        persistWallpaperLibrary(false);
		if (savedTheme) {
			if (savedTheme === "light" || savedTheme === "default-light") activeTheme = "light";
			else if (savedTheme === "dark" || savedTheme === "default-dark") activeTheme = "dark";
		}
		if (savedAccent && ACCENTS[savedAccent]) activeAccent = savedAccent;
		if (savedCustomWp) {
			customWallpaperUrl = wallpaperLocalPath(savedCustomWp) || savedCustomWp;
            localStorage.setItem("luxmc_custom_wallpaper", customWallpaperUrl);
			customWallpaperType = savedCustomType === "video" ? "video" : "image";
            if (!wallpaperLibrary.some(item => item.url === customWallpaperUrl)) {
                wallpaperLibrary = [{ url: customWallpaperUrl, type: customWallpaperType, name: wallpaperName(customWallpaperUrl) }, ...wallpaperLibrary];
                persistWallpaperLibrary(false);
            }
            if (!savedBg || savedBg === "custom") activeBackground = "custom";
		}
        if (savedBg && BACKGROUNDS[savedBg]) {
			activeBackground = savedBg;
		}
        applyThemeVariables(activeTheme, activeAccent, activeBackground);
    }
};
