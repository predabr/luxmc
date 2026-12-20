export type ContentSourceId = "modrinth" | "curseforge" | "ftb" | "atlauncher" | "technic" | "hangar";

export interface CatalogProvider {
	id: ContentSourceId;
	label: string;
	fullName: string;
	modpackOnly: boolean;
	pluginOnly?: boolean;
}

export const catalogProviders: readonly CatalogProvider[] = [
	{ id: "modrinth", label: "Modrinth", fullName: "Modrinth", modpackOnly: false },
	{ id: "curseforge", label: "CurseForge", fullName: "CurseForge", modpackOnly: false },
	{ id: "ftb", label: "FTB", fullName: "Feed The Beast", modpackOnly: true },
	{ id: "atlauncher", label: "ATLauncher", fullName: "ATLauncher", modpackOnly: true },
	{ id: "technic", label: "Technic", fullName: "Technic", modpackOnly: true },
	{ id: "hangar", label: "Hangar", fullName: "Hangar by PaperMC", modpackOnly: false, pluginOnly: true }
];

export function providersForCatalogType(catalogType: string): CatalogProvider[] {
	return catalogProviders.filter((provider) => catalogType === "Plugin" ? provider.pluginOnly : !provider.pluginOnly && (!provider.modpackOnly || catalogType === "Modpack"));
}

export function contentSourceLabel(source: string | null | undefined): string {
	const normalized = (source ?? "").trim().toLowerCase();
	const provider = catalogProviders.find((entry) => entry.id === normalized);
	if (provider) return provider.fullName;
	return source ?? "";
}
