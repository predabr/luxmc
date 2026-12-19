import { primeAvatar } from "./avatarCache";

const CUTSCENE_ASSETS = ["/logo-mark.png", "/grass_block.png"];

let primed = false;

export function primeCutsceneAssets(avatarUrl?: string | null): void {
	if (typeof window === "undefined") return;
	if (!primed) {
		primed = true;
		for (const source of CUTSCENE_ASSETS) {
			const image = new Image();
			image.decoding = "async";
			image.src = source;
		}
	}
	if (avatarUrl) void primeAvatar(avatarUrl);
}
