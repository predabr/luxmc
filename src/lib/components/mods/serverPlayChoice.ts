import type { PublicServer } from "$lib/api/catalogServers";
import { serverLoaderCategories } from "$lib/utils/serverCategories";

export interface ServerInstanceCandidate {
	id: string;
	name: string;
	mcVersion: string;
	loader: string;
	favorite?: boolean;
	lastPlayed?: number;
}

export interface ServerPlayContext {
	activeId: string | null;
	lastInstanceId: string | null;
	modpackProjectByProfile: ReadonlyMap<string, string | null | undefined>;
}

export function serverLoaders(server: PublicServer): string[] {
	return server.categories.filter((category) => serverLoaderCategories.includes(category));
}

export function compatibleInstances(
	server: PublicServer,
	profiles: ServerInstanceCandidate[],
	context: Pick<ServerPlayContext, "modpackProjectByProfile">
): ServerInstanceCandidate[] {
	if (server.contentKind === "modpack") {
		if (!server.modpackProjectId) return [];
		return profiles.filter((profile) => context.modpackProjectByProfile.get(profile.id) === server.modpackProjectId);
	}
	return profiles.filter((profile) => !server.gameVersions.length || server.gameVersions.includes(profile.mcVersion));
}

export function instanceScore(server: PublicServer, profile: ServerInstanceCandidate, context: ServerPlayContext): number {
	let score = 0;
	if (profile.id === context.lastInstanceId) score += 100;
	if (profile.id === context.activeId) score += 50;
	if (server.recommendedGameVersion && profile.mcVersion === server.recommendedGameVersion) score += 40;
	const loaders = serverLoaders(server);
	if (loaders.length && loaders.includes(profile.loader)) score += 30;
	if (profile.favorite) score += 10;
	if (profile.lastPlayed) score += Math.min(9, Math.max(0, 9 - Math.floor((Date.now() - profile.lastPlayed) / 86_400_000)));
	return score;
}

export function rankInstances(
	server: PublicServer,
	candidates: ServerInstanceCandidate[],
	context: ServerPlayContext
): ServerInstanceCandidate[] {
	return [...candidates].sort((a, b) => instanceScore(server, b, context) - instanceScore(server, a, context));
}

export function obviousInstance(
	server: PublicServer,
	candidates: ServerInstanceCandidate[],
	context: ServerPlayContext
): ServerInstanceCandidate | null {
	if (!candidates.length) return null;
	if (candidates.length === 1) return candidates[0];
	const lastUsed = candidates.find((profile) => profile.id === context.lastInstanceId);
	if (lastUsed) return lastUsed;
	const active = candidates.find((profile) => profile.id === context.activeId);
	if (active && (!server.recommendedGameVersion || active.mcVersion === server.recommendedGameVersion)) return active;
	if (!active && server.recommendedGameVersion) {
		const loaders = serverLoaders(server);
		const recommended = candidates.filter((profile) =>
			profile.mcVersion === server.recommendedGameVersion &&
			(!loaders.length || loaders.includes(profile.loader)));
		if (recommended.length === 1) return recommended[0];
	}
	return null;
}

export interface ServerAccountLike {
	id: string;
	minecraftToken?: string | null;
}

function isLanAddress(address: string): boolean {
	const host = address.trim().toLowerCase().replace(/^\[|\].*$/g, "").split(":")[0];
	return host === "localhost" || host.endsWith(".local") || /^127\./.test(host) || /^10\./.test(host) || /^192\.168\./.test(host) || /^172\.(1[6-9]|2\d|3[01])\./.test(host);
}

export function needsMicrosoftAccountNotice(server: PublicServer, account: ServerAccountLike | null): boolean {
	if (server.categories.includes("offline-mode") || isLanAddress(server.address)) return false;
	if (!account) return true;
	const token = account.minecraftToken ?? "";
	return !token || token.startsWith("luxmc-") || account.id.startsWith("offline_") || account.id.startsWith("offline-") || account.id.startsWith("luxmc:");
}
