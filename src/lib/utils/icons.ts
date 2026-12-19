import { convertFileSrc } from "@tauri-apps/api/core";

const PRESET_ICONS: Record<string, string> = {
	grass_block: "/grass_block.png",
	"/grass_block": "/grass_block.png",
	grass: "/grass_block.png",
	"/grass": "/grass_block.png",
	modpack_fo: "/modpack_fo_icon.png",
	modpack_better_mc: "/modpack_bmc_icon.webp",
	modpack_cobblemon: "/modpack_cobblemon_icon.png",
	logo: "/logo.png",
	grass_head: "/grass_head.png",
	default: "/grass_block.png"
};

export function getIconSrc(iconStr?: string | null): string {
	if (!iconStr) return "/grass_block.png";
	const trimmed = iconStr.trim();
	if (!trimmed) return "/grass_block.png";

	if (PRESET_ICONS[trimmed]) {
		return PRESET_ICONS[trimmed];
	}

	if (
		trimmed.startsWith("http://") ||
		trimmed.startsWith("https://") ||
		trimmed.startsWith("data:") ||
		trimmed.startsWith("asset:")
	) {
		return trimmed;
	}

	const isLocalSystemPath =
		trimmed.startsWith("/home/") ||
		trimmed.startsWith("/root/") ||
		trimmed.startsWith("/usr/") ||
		trimmed.startsWith("/var/") ||
		trimmed.startsWith("/tmp/") ||
		trimmed.startsWith("/mnt/") ||
		trimmed.startsWith("/media/") ||
		trimmed.includes("/.local/") ||
		trimmed.includes("/.config/") ||
		/^[A-Za-z]:[\\/]/.test(trimmed);

	if (trimmed.startsWith("/") && !isLocalSystemPath && !trimmed.includes("\\")) {
		return trimmed;
	}

	try {
		return convertFileSrc(trimmed);
	} catch {
		return "/grass_block.png";
	}
}

/* ------------------------------------------------------------------ */
/* Icon editor: gradient + symbol composition (stored as PNG data URL) */
/* ------------------------------------------------------------------ */

export interface IconGradient {
	id: string;
	from: string;
	to: string;
	css: string;
}

export const ICON_GRADIENTS: IconGradient[] = [
	{ id: "pink", from: "#ec4899", to: "#be185d", css: "linear-gradient(135deg, #ec4899, #be185d)" },
	{ id: "red", from: "#ef4444", to: "#991b1b", css: "linear-gradient(135deg, #ef4444, #991b1b)" },
	{ id: "orange", from: "#f97316", to: "#c2410c", css: "linear-gradient(135deg, #f97316, #c2410c)" },
	{ id: "yellow", from: "#eab308", to: "#a16207", css: "linear-gradient(135deg, #eab308, #a16207)" },
	{ id: "green", from: "#22c55e", to: "#15803d", css: "linear-gradient(135deg, #22c55e, #15803d)" },
	{ id: "teal", from: "#14b8a6", to: "#0f766e", css: "linear-gradient(135deg, #14b8a6, #0f766e)" },
	{ id: "blue", from: "#3b82f6", to: "#1d4ed8", css: "linear-gradient(135deg, #3b82f6, #1d4ed8)" },
	{ id: "indigo", from: "#6366f1", to: "#3730a3", css: "linear-gradient(135deg, #6366f1, #3730a3)" },
	{ id: "purple", from: "#a855f7", to: "#6b21a8", css: "linear-gradient(135deg, #a855f7, #6b21a8)" },
	{ id: "magenta", from: "#d946ef", to: "#86198f", css: "linear-gradient(135deg, #d946ef, #86198f)" },
	{ id: "slate", from: "#475569", to: "#1e293b", css: "linear-gradient(135deg, #475569, #1e293b)" },
	{ id: "dark", from: "#27272a", to: "#09090b", css: "linear-gradient(135deg, #27272a, #09090b)" }
];

export interface IconSymbol {
	id: string;
	label: string;
	src: string;
}

export const ICON_SYMBOLS: IconSymbol[] = [
	{ id: "grass_block", label: "Grass Block", src: "/grass_block.png" },
	{ id: "grass_head", label: "Steve", src: "/grass_head.png" },
	{ id: "steve", label: "Steve 3D", src: "/steve.png" },
	{ id: "alex", label: "Alex", src: "/alex.png" },
	{ id: "luxmc", label: "LuxMC", src: "/brand/luxmc-mark-512.png" },
	{ id: "logo", label: "LuxMC Logo", src: "/logo.png" },
	{ id: "fabric", label: "Fabric", src: "/branding/loaders/fabric.png" },
	{ id: "neoforge", label: "NeoForge", src: "/branding/loaders/neoforge.png" },
	{ id: "forge", label: "Forge", src: "/branding/loaders/forge.png" },
	{ id: "quilt", label: "Quilt", src: "/branding/loaders/quilt.png" },
	{ id: "modpack_fo", label: "Fabulously Optimized", src: "/modpack_fo_icon.png" },
	{ id: "modpack_better_mc", label: "Better MC", src: "/modpack_bmc_icon.webp" },
	{ id: "modpack_cobblemon", label: "Cobblemon", src: "/modpack_cobblemon_icon.png" },
	{ id: "modpack_vanilla_perfected", label: "Vanilla Perfected", src: "/modpack_vanilla_perfected_icon.webp" }
];

function loadIconImage(src: string): Promise<HTMLImageElement> {
	return new Promise((resolve, reject) => {
		const img = new Image();
		const timer = setTimeout(() => reject(new Error("icon image load timed out")), 8000);
		img.onload = () => {
			clearTimeout(timer);
			resolve(img);
		};
		img.onerror = () => {
			clearTimeout(timer);
			reject(new Error(`failed to load icon symbol: ${src}`));
		};
		img.src = src;
	});
}

/**
 * Compose a 256x256 instance icon: gradient background with the symbol
 * centered (with padding and a subtle shadow). Returns a PNG data URL,
 * which `getIconSrc` passes through and `profiles.icon` stores as-is.
 */
export async function composeIconDataUrl(gradient: IconGradient, symbolSrc: string): Promise<string> {
	const size = 256;
	const canvas = document.createElement("canvas");
	canvas.width = size;
	canvas.height = size;
	const ctx = canvas.getContext("2d");
	if (!ctx) throw new Error("canvas 2d context unavailable");
	const fill = ctx.createLinearGradient(0, 0, size, size);
	fill.addColorStop(0, gradient.from);
	fill.addColorStop(1, gradient.to);
	ctx.fillStyle = fill;
	ctx.fillRect(0, 0, size, size);
	const img = await loadIconImage(symbolSrc);
	const box = 160;
	const scale = Math.min(box / img.naturalWidth, box / img.naturalHeight);
	const width = Math.max(1, Math.round(img.naturalWidth * scale));
	const height = Math.max(1, Math.round(img.naturalHeight * scale));
	ctx.save();
	ctx.shadowColor = "rgb(0 0 0 / 0.35)";
	ctx.shadowBlur = 18;
	ctx.shadowOffsetY = 6;
	ctx.drawImage(img, (size - width) / 2, (size - height) / 2, width, height);
	ctx.restore();
	return canvas.toDataURL("image/png");
}

export function randomIconCombo(exclude?: { gradientId: string; symbolId: string }): {
	gradient: IconGradient;
	symbol: IconSymbol;
} {
	let gradient = ICON_GRADIENTS[Math.floor(Math.random() * ICON_GRADIENTS.length)];
	let symbol = ICON_SYMBOLS[Math.floor(Math.random() * ICON_SYMBOLS.length)];
	if (exclude && gradient.id === exclude.gradientId && symbol.id === exclude.symbolId) {
		gradient = ICON_GRADIENTS[(ICON_GRADIENTS.indexOf(gradient) + 1) % ICON_GRADIENTS.length];
	}
	return { gradient, symbol };
}

export async function randomIconDataUrl(): Promise<string> {
	const { gradient, symbol } = randomIconCombo();
	return composeIconDataUrl(gradient, symbol.src);
}

const ICON_RECENTS_KEY = "luxmc_icon_recents";
const ICON_RECENTS_MAX = 8;

export function loadIconRecents(): string[] {
	try {
		const raw = localStorage.getItem(ICON_RECENTS_KEY);
		const parsed: unknown = raw ? JSON.parse(raw) : [];
		return Array.isArray(parsed)
			? [...new Set(parsed.filter((item): item is string => typeof item === "string" && item.startsWith("data:")))].slice(0, ICON_RECENTS_MAX)
			: [];
	} catch {
		return [];
	}
}

export function pushIconRecent(dataUrl: string): string[] {
	const next = [dataUrl, ...loadIconRecents().filter((item) => item !== dataUrl)].slice(0, ICON_RECENTS_MAX);
	try {
		localStorage.setItem(ICON_RECENTS_KEY, JSON.stringify(next));
	} catch {
		/* storage full/unavailable: recents are best-effort */
	}
	return next;
}
