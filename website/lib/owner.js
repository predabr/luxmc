function isOwnerIdentity(ownerSocialId, userId) {
  return Boolean(ownerSocialId && userId && userId === ownerSocialId);
}
export {
  isOwnerIdentity
};
