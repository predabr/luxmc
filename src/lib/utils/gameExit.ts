export function isCleanGameExit(errorMessage?: string | null): boolean {
	if (!errorMessage) return false;
	return (
		errorMessage.includes("Client shutdown from post-main") ||
		errorMessage.includes("Minecraft could not finish shutting down")
	);
}
