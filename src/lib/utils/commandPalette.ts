export interface PaletteItem {
	id: string;
	title: string;
	subtitle?: string;
	group: string;
	keywords?: string;
	icon?: string;
}

export interface PaletteGroup {
	group: string;
	items: PaletteItem[];
}

export function normalizePaletteText(value: string): string {
	return value
		.normalize("NFD")
		.replace(/[\u0300-\u036f]/g, "")
		.toLowerCase()
		.trim()
		.replace(/\s+/g, " ");
}

function subsequenceScore(text: string, token: string): number | null {
	let textIndex = 0;
	let firstMatch = -1;
	let lastMatch = -1;
	let consecutive = 0;
	let longestRun = 0;
	for (const char of token) {
		let found = -1;
		for (let i = textIndex; i < text.length; i++) {
			if (text[i] === char) {
				found = i;
				break;
			}
		}
		if (found === -1) return null;
		if (firstMatch === -1) firstMatch = found;
		consecutive = found === lastMatch + 1 ? consecutive + 1 : 1;
		longestRun = Math.max(longestRun, consecutive);
		lastMatch = found;
		textIndex = found + 1;
	}
	const span = lastMatch - firstMatch + 1;
	const tightness = token.length / span;
	return Math.round(tightness * 18 + longestRun * 2 - Math.min(firstMatch, 10));
}

function fieldScore(text: string, token: string, weight: number): number | null {
	if (!text) return null;
	if (text === token) return weight + 40;
	if (text.startsWith(token)) return weight + 32;
	if (text.split(/[\s\-_/]+/).some((word) => word.startsWith(token))) return weight + 26;
	const index = text.indexOf(token);
	if (index !== -1) return weight + 18 - Math.min(index, 10);
	const fuzzy = subsequenceScore(text, token);
	return fuzzy === null ? null : weight + fuzzy;
}

export function scorePaletteItem(item: PaletteItem, query: string): number | null {
	const normalizedQuery = normalizePaletteText(query);
	if (!normalizedQuery) return 0;
	const title = normalizePaletteText(item.title);
	const fields: Array<[string, number]> = [
		[title, 100],
		[normalizePaletteText(item.keywords ?? ""), 60],
		[normalizePaletteText(item.subtitle ?? ""), 45],
		[normalizePaletteText(item.group), 25]
	];
	let total = 0;
	for (const token of normalizedQuery.split(" ")) {
		let best: number | null = null;
		for (const [text, weight] of fields) {
			const score = fieldScore(text, token, weight);
			if (score !== null && (best === null || score > best)) best = score;
		}
		if (best === null) return null;
		total += best;
	}
	if (title === normalizedQuery) total += 60;
	else if (title.startsWith(normalizedQuery)) total += 40;
	else if (title.includes(normalizedQuery)) total += 24;
	return total;
}

export function rankPaletteItems(items: PaletteItem[], query: string): PaletteItem[] {
	if (!normalizePaletteText(query)) return [...items];
	return items
		.map((item, index) => ({ item, index, score: scorePaletteItem(item, query) }))
		.filter((entry): entry is { item: PaletteItem; index: number; score: number } => entry.score !== null)
		.sort((a, b) => b.score - a.score || a.index - b.index)
		.map((entry) => entry.item);
}

export function groupPaletteItems(items: PaletteItem[]): PaletteGroup[] {
	const groups: PaletteGroup[] = [];
	const byName = new Map<string, PaletteGroup>();
	for (const item of items) {
		let group = byName.get(item.group);
		if (!group) {
			group = { group: item.group, items: [] };
			byName.set(item.group, group);
			groups.push(group);
		}
		group.items.push(item);
	}
	return groups;
}
