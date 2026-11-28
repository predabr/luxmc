export function isOwnerIdentity(ownerSocialId?: string | null, userId?: string | null): boolean {
	return Boolean(ownerSocialId && userId && userId === ownerSocialId);
}
