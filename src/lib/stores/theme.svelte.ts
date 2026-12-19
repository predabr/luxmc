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
		bgElevated: "38 41 47",
		border: "52 56 64",
		previewColor: "#16181c"
	},
	light: {
		id: "light",
		name: "Claro",
		bg: "246 247 249",
		bgElevated: "255 255 255",
		border: "227 230 234",
		previewColor: "#ffffff"
	},
	oled: {
		id: "oled",
		name: "OLED",
		bg: "0 0 0",
		bgElevated: "17 19 23",
		border: "38 41 48",
		previewColor: "#000000"
	},
	system: {
		id: "system",
		name: "Sistema",
		bg: "22 24 28",
		bgElevated: "38 41 47",
		border: "52 56 64",
		previewColor: "#202226"
	}
};

export const ACCENTS: Record<string, AccentOption> = {
	emerald: {
		id: "emerald",
		name: "Verde",
		hex: "#1bd96a",
		rgb: "27 217 106",
		rgbLight: "74 232 140",
		rgbDark: "22 163 74"
	},
	blue: {
		id: "blue",
		name: "Azul",
		hex: "#4a8df0",
		rgb: "74 141 240",
		rgbLight: "109 170 250",
		rgbDark: "44 111 208"
	},
	violet: {
		id: "violet",
		name: "Violeta",
		hex: "#8a7cf0",
		rgb: "138 124 240",
		rgbLight: "164 152 250",
		rgbDark: "110 96 208"
	},
	purple: {
		id: "purple",
		name: "Púrpura",
		hex: "#a26bf2",
		rgb: "162 107 242",
		rgbLight: "187 142 252",
		rgbDark: "134 81 214"
	},
	rose: {
		id: "rose",
		name: "Rosé",
		hex: "#ef6b8b",
		rgb: "239 107 139",
		rgbLight: "250 143 170",
		rgbDark: "207 77 110"
	},
	orange: {
		id: "orange",
		name: "Âmbar",
		hex: "#e08a45",
		rgb: "224 138 69",
		rgbLight: "240 166 105",
		rgbDark: "190 110 47"
	},
	gold: {
		id: "gold",
		name: "Areia",
		hex: "#cba64f",
		rgb: "203 166 79",
		rgbLight: "222 190 113",
		rgbDark: "170 134 55"
	},
	cyan: {
		id: "cyan",
		name: "Turquesa",
		hex: "#21b8a6",
		rgb: "33 184 166",
		rgbLight: "69 206 188",
		rgbDark: "17 148 133"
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
let activeAccent = $state("gold");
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
	const a = ACCENTS[aId] || ACCENTS.gold;

	root.style.setProperty("--bg", t.bg);
	root.style.setProperty("--bg-elevated", t.bgElevated);
	root.style.setProperty("--border", t.border);

	if (effective === "light") {
		root.style.setProperty("--bg-subtle", "239 241 244");
		root.style.setProperty("--bg-overlay", "22 24 28");
		root.style.setProperty("--fg", "24 27 33");
		root.style.setProperty("--fg-muted", "90 97 110");
		root.style.setProperty("--fg-subtle", "130 138 150");
		root.classList.add("light");
		root.classList.remove("dark", "oled");
		root.style.colorScheme = "light";
	} else if (effective === "oled") {
		root.style.setProperty("--bg-subtle", "12 13 16");
		root.style.setProperty("--bg-overlay", "0 0 0");
		root.style.setProperty("--fg", "231 234 239");
		root.style.setProperty("--fg-muted", "154 161 173");
		root.style.setProperty("--fg-subtle", "118 126 138");
		root.classList.add("dark", "oled");
		root.classList.remove("light");
		root.style.colorScheme = "dark";
	} else {
		root.style.setProperty("--bg-subtle", "30 33 39");
		root.style.setProperty("--bg-overlay", "12 13 16");
		root.style.setProperty("--fg", "231 234 239");
		root.style.setProperty("--fg-muted", "154 161 173");
		root.style.setProperty("--fg-subtle", "118 126 138");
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

let themeTransitionInFlight = false;

function runThemeTransition(update: () => void) {
	if (typeof window === "undefined" || typeof document === "undefined") {
		update();
		return;
	}
	const root = document.documentElement;
	const reduced = window.matchMedia?.("(prefers-reduced-motion: reduce)").matches === true;
	if ((reduced && !root.classList.contains("force-ui-motion")) || root.classList.contains("no-anim") || root.classList.contains("no-ui-motion")) {
		update();
		return;
	}
	const host = document as Document & {
		startViewTransition?: (callback: () => void) => { finished?: Promise<unknown> };
	};
	if (!root.classList.contains("platform-linux") && typeof host.startViewTransition === "function" && !themeTransitionInFlight) {
		try {
			themeTransitionInFlight = true;
			const transition = host.startViewTransition(() => update());
			Promise.resolve(transition?.finished)
				.catch(() => {})
				.finally(() => { themeTransitionInFlight = false; });
			return;
		} catch {
			themeTransitionInFlight = false;
			update();
			return;
		}
	}
	root.classList.add("theme-transitioning");
	update();
	window.clearTimeout((window as any).__themeTransitionTimer);
	(window as any).__themeTransitionTimer = window.setTimeout(() => {
		root.classList.remove("theme-transitioning");
	}, root.classList.contains("platform-linux") ? 160 : 220);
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
			return "background-color: #f6f7f9;";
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
			}
			runThemeTransition(() => applyThemeVariables(activeTheme, activeAccent, activeBackground));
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
			}
			runThemeTransition(() => applyThemeVariables(activeTheme, activeAccent, activeBackground));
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
			else if (savedTheme === "oled") activeTheme = "oled";
			else if (savedTheme === "system") activeTheme = "system";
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
