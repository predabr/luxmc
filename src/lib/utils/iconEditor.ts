import { TEXTURE_SYMBOLS, type IconSymbolCategory } from "./iconSymbols";

export { filterIconSymbols, type IconSymbolCategory } from "./iconSymbols";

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
	category: IconSymbolCategory;
	keywords: string;
}

export const ICON_SYMBOLS: IconSymbol[] = [
	{
		id: "grass_block",
		label: "Grass Block",
		src: "/grass_block.png",
		category: "blocks",
		keywords: "grama terra grass block bloco vanilla"
	},
	...TEXTURE_SYMBOLS.map((def) => ({
		id: def.id,
		label: def.label,
		src: def.src,
		category: def.category,
		keywords: def.keywords
	})),
	{
		id: "luxmc",
		label: "LuxMC",
		src: "/brand/luxmc-mark-512.png",
		category: "logos",
		keywords: "luxmc launcher logo"
	},
	{
		id: "fabric",
		label: "Fabric",
		src: "/branding/loaders/fabric.png",
		category: "logos",
		keywords: "fabric loader mod"
	},
	{
		id: "neoforge",
		label: "NeoForge",
		src: "/branding/loaders/neoforge.png",
		category: "logos",
		keywords: "neoforge loader mod"
	},
	{
		id: "forge",
		label: "Forge",
		src: "/branding/loaders/forge.png",
		category: "logos",
		keywords: "forge loader mod anvil bigorna"
	},
	{
		id: "quilt",
		label: "Quilt",
		src: "/branding/loaders/quilt.png",
		category: "logos",
		keywords: "quilt loader mod"
	},
	{
		id: "modpack_fo",
		label: "Fabulously Optimized",
		src: "/modpack_fo_icon.png",
		category: "logos",
		keywords: "fabulously optimized modpack fo"
	},
	{
		id: "modpack_better_mc",
		label: "Better MC",
		src: "/modpack_bmc_icon.webp",
		category: "logos",
		keywords: "better mc modpack bmc"
	},
	{
		id: "modpack_cobblemon",
		label: "Cobblemon",
		src: "/modpack_cobblemon_icon.png",
		category: "logos",
		keywords: "cobblemon modpack pokemon"
	},
	{
		id: "modpack_vanilla_perfected",
		label: "Vanilla Perfected",
		src: "/modpack_vanilla_perfected_icon.webp",
		category: "logos",
		keywords: "vanilla perfected modpack"
	}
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

export const ICON_CANVAS_SIZE = 256;
export const ICON_CORNER_RADIUS_RATIO = 0.21875;
export const ICON_SYMBOL_RATIO = 0.6875;

export function iconCornerRadius(size: number): number {
	return size * ICON_CORNER_RADIUS_RATIO;
}

export function iconSymbolBox(size: number): number {
	return size * ICON_SYMBOL_RATIO;
}

function traceRoundedRect(
	ctx: CanvasRenderingContext2D,
	x: number,
	y: number,
	width: number,
	height: number,
	radius: number
) {
	const r = Math.min(radius, width / 2, height / 2);
	ctx.beginPath();
	ctx.moveTo(x + r, y);
	ctx.lineTo(x + width - r, y);
	ctx.arcTo(x + width, y, x + width, y + r, r);
	ctx.lineTo(x + width, y + height - r);
	ctx.arcTo(x + width, y + height, x + width - r, y + height, r);
	ctx.lineTo(x + r, y + height);
	ctx.arcTo(x, y + height, x, y + height - r, r);
	ctx.lineTo(x, y + r);
	ctx.arcTo(x, y, x + r, y, r);
	ctx.closePath();
}

/**
 * Compose a 256x256 instance icon: rounded-corner gradient tile with the
 * symbol centered inside a proportional breathing box. Rendered at 2x and
 * downscaled so the corner clip, light and symbol shadow antialias cleanly
 * at the small sizes the home and sidebar actually show. Returns a PNG
 * data URL, which `getIconSrc` passes through and `profiles.icon` stores
 * as-is, so previously saved icons keep working untouched.
 */
export async function composeIconDataUrl(gradient: IconGradient, symbolSrc: string): Promise<string> {
	const size = ICON_CANVAS_SIZE * 2;
	const canvas = document.createElement("canvas");
	canvas.width = size;
	canvas.height = size;
	const ctx = canvas.getContext("2d");
	if (!ctx) throw new Error("canvas 2d context unavailable");
	const img = await loadIconImage(symbolSrc);

	ctx.save();
	traceRoundedRect(ctx, 0, 0, size, size, iconCornerRadius(size));
	ctx.clip();

	const fill = ctx.createLinearGradient(0, 0, size, size);
	fill.addColorStop(0, gradient.from);
	fill.addColorStop(1, gradient.to);
	ctx.fillStyle = fill;
	ctx.fillRect(0, 0, size, size);

	const light = ctx.createRadialGradient(
		size * 0.28,
		size * 0.16,
		0,
		size * 0.28,
		size * 0.16,
		size * 0.85
	);
	light.addColorStop(0, "rgb(255 255 255 / 0.16)");
	light.addColorStop(0.55, "rgb(255 255 255 / 0)");
	ctx.fillStyle = light;
	ctx.fillRect(0, 0, size, size);

	const shade = ctx.createLinearGradient(0, size * 0.55, 0, size);
	shade.addColorStop(0, "rgb(0 0 0 / 0)");
	shade.addColorStop(1, "rgb(0 0 0 / 0.14)");
	ctx.fillStyle = shade;
	ctx.fillRect(0, 0, size, size);

	const box = iconSymbolBox(size);
	const scale = Math.min(box / img.naturalWidth, box / img.naturalHeight);
	const width = Math.max(1, Math.round(img.naturalWidth * scale));
	const height = Math.max(1, Math.round(img.naturalHeight * scale));
	ctx.imageSmoothingEnabled = !symbolSrc.startsWith("/icons/minecraft/");
	ctx.imageSmoothingQuality = "high";
	ctx.shadowColor = "rgb(0 0 0 / 0.3)";
	ctx.shadowBlur = size * 0.055;
	ctx.shadowOffsetY = size * 0.02;
	ctx.drawImage(img, (size - width) / 2, (size - height) / 2, width, height);
	ctx.shadowColor = "rgb(0 0 0 / 0)";
	ctx.shadowBlur = 0;
	ctx.shadowOffsetY = 0;

	const edge = Math.max(1, size * 0.004);
	traceRoundedRect(ctx, edge / 2, edge / 2, size - edge, size - edge, iconCornerRadius(size) - edge / 2);
	ctx.strokeStyle = "rgb(255 255 255 / 0.16)";
	ctx.lineWidth = edge;
	ctx.stroke();
	ctx.restore();

	const output = document.createElement("canvas");
	output.width = ICON_CANVAS_SIZE;
	output.height = ICON_CANVAS_SIZE;
	const outputCtx = output.getContext("2d");
	if (!outputCtx) throw new Error("canvas 2d context unavailable");
	outputCtx.imageSmoothingEnabled = true;
	outputCtx.imageSmoothingQuality = "high";
	outputCtx.drawImage(canvas, 0, 0, ICON_CANVAS_SIZE, ICON_CANVAS_SIZE);
	return output.toDataURL("image/png");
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
