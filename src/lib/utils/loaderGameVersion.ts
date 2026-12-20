export interface GameVersionOption {
	id: string;
	releaseTime: string;
}

export function resolveLoaderGameVersion(
	currentVersion: string,
	supportedGameVersions: readonly string[] | null | undefined,
	gameVersions: readonly GameVersionOption[]
): string | null {
	if (!supportedGameVersions?.length) return null;
	if (supportedGameVersions.includes(currentVersion)) return null;
	const supported = new Set(supportedGameVersions);
	const latestSupported = gameVersions
		.filter((version) => supported.has(version.id))
		.toSorted((a, b) => b.releaseTime.localeCompare(a.releaseTime))[0];
	return latestSupported?.id ?? null;
}
