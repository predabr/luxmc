export function isOwnerRole(role?: string | null): boolean {
	return role === "owner";
}

export function resolveRole(role?: "owner" | "member" | null): "owner" | "member" {
	return role === "owner" ? "owner" : "member";
}
