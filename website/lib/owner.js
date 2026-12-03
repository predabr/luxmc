function ownerIds(ownerSocialId) {
  if (!ownerSocialId) return [];
  return ownerSocialId.split(",").map((entry) => entry.trim()).filter(Boolean);
}
function primaryOwnerId(ownerSocialId) {
  return ownerIds(ownerSocialId)[0] ?? null;
}
function isOwnerIdentity(ownerSocialId, userId) {
  if (!ownerSocialId || !userId) return false;
  const normalizedUser = userId.trim().toLowerCase();
  return ownerIds(ownerSocialId).some((entry) => entry.toLowerCase() === normalizedUser);
}
export {
  isOwnerIdentity,
  ownerIds,
  primaryOwnerId
};
