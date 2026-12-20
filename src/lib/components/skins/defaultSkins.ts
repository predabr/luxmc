export type SkinModel = "steve" | "alex";

export interface DefaultSkin {
	id: string;
	name: string;
	model: SkinModel;
}

export const DEFAULT_SKINS: readonly DefaultSkin[] = [
	{ id: "default:steve", name: "Steve", model: "steve" },
	{ id: "default:alex", name: "Alex", model: "alex" },
	{ id: "default:ari", name: "Ari", model: "steve" },
	{ id: "default:efe", name: "Efe", model: "alex" },
	{ id: "default:kai", name: "Kai", model: "steve" },
	{ id: "default:makena", name: "Makena", model: "alex" },
	{ id: "default:noor", name: "Noor", model: "alex" },
	{ id: "default:sunny", name: "Sunny", model: "steve" },
	{ id: "default:zuri", name: "Zuri", model: "steve" }
];

export function isDefaultSkinId(id: string): boolean {
	return DEFAULT_SKINS.some((skin) => skin.id === id);
}

export function defaultSkinById(id: string): DefaultSkin | undefined {
	return DEFAULT_SKINS.find((skin) => skin.id === id);
}

export function defaultSkinUrl(skin: DefaultSkin, model: SkinModel = skin.model): string {
	const slug = skin.id.slice("default:".length);
	return `/skins/default/${slug}-${model === "alex" ? "slim" : "wide"}.png`;
}

export function defaultSkinForUrl(url: string): DefaultSkin | undefined {
	if (url === "/steve.png") return defaultSkinById("default:steve");
	if (url === "/alex.png") return defaultSkinById("default:alex");
	return DEFAULT_SKINS.find(
		(skin) => url === defaultSkinUrl(skin, "steve") || url === defaultSkinUrl(skin, "alex")
	);
}

export function filterDefaultSkins(query: string): DefaultSkin[] {
	const normalized = query
		.normalize("NFD")
		.replace(/[\u0300-\u036f]/g, "")
		.toLocaleLowerCase()
		.trim();
	if (!normalized) return [...DEFAULT_SKINS];
	return DEFAULT_SKINS.filter((skin) => skin.name.toLocaleLowerCase().includes(normalized));
}
