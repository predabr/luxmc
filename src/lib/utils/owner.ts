const OWNER_USERNAMES = new Set(["spect3rbw"]);
const OWNER_SOCIAL_IDS = new Set([
	"c92226ee-89f7-47c1-83f4-48874455aea6",
	"eb8ae030-9372-4403-a612-64fb73104826",
	"ce6f69e9-2c88-4e92-bf8c-8ee2207fe47c"
]);

export type OwnerIdentityHint = {
	id?: string | null;
	username?: string | null;
} | null | undefined;

function matchesOwnerIdentity(identity?: OwnerIdentityHint): boolean {
	if (!identity) return false;
	const normalizedId = identity.id?.trim().toLowerCase();
	if (normalizedId && OWNER_SOCIAL_IDS.has(normalizedId)) return true;
	const normalizedUsername = identity.username?.trim().toLowerCase();
	return Boolean(normalizedUsername && OWNER_USERNAMES.has(normalizedUsername));
}

export function isOwnerRole(role?: string | null, identity?: OwnerIdentityHint): boolean {
	return role === "owner" || matchesOwnerIdentity(identity);
}

export function resolveRole(role?: "owner" | "member" | null, identity?: OwnerIdentityHint): "owner" | "member" {
	return isOwnerRole(role, identity) ? "owner" : "member";
}
