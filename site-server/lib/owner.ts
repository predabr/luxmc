export function ownerIds(ownerSocialId?: string | null): string[] {
	if (!ownerSocialId) return [];
	return ownerSocialId
		.split(',')
		.map((entry) => entry.trim())
		.filter(Boolean);
}

export function primaryOwnerId(ownerSocialId?: string | null): string | null {
	return ownerIds(ownerSocialId)[0] ?? null;
}

export function isOwnerIdentity(ownerSocialId?: string | null, userId?: string | null): boolean {
	if (!ownerSocialId || !userId) return false;
	const normalizedUser = userId.trim().toLowerCase();
	return ownerIds(ownerSocialId).some((entry) => entry.toLowerCase() === normalizedUser);
}
