export type ScreenShareResolution = "720p" | "1080p" | "1440p" | "source";
export type ScreenShareBitratePreset = "auto" | "1500" | "3500" | "6000" | "10000";
export type ScreenShareContentHint = "motion" | "detail";

export interface ScreenShareQualitySettings {
	fps: number;
	resolution: ScreenShareResolution;
	bitrate: ScreenShareBitratePreset;
	contentHint: ScreenShareContentHint;
}

const AUTO_BASE_BITRATE: Record<ScreenShareResolution, number> = {
	"720p": 2_800_000,
	"1080p": 4_500_000,
	"1440p": 6_500_000,
	source: 6_500_000
};

export function screenAutoBitrate(resolution: ScreenShareResolution, fps: number): number {
	const factor = fps >= 120 ? 1.6 : fps >= 60 ? 1.25 : fps >= 30 ? 1.0 : 0.6;
	return Math.round(AUTO_BASE_BITRATE[resolution] * factor);
}

export function resolveScreenSenderBitrate(
	settings: ScreenShareQualitySettings,
	peerCount: number
): number {
	const requested =
		settings.bitrate === "auto"
			? screenAutoBitrate(settings.resolution, settings.fps)
			: Number(settings.bitrate) * 1000;
	const peers = Math.max(1, Math.floor(peerCount) || 1);
	if (peers === 1) return requested;
	const totalBudget = settings.bitrate === "auto" ? 10_000_000 : 16_000_000;
	return Math.max(1_200_000, Math.min(requested, Math.floor(totalBudget / peers)));
}

export function screenDegradationPreference(
	contentHint: ScreenShareContentHint
): "maintain-framerate" | "maintain-resolution" {
	return contentHint === "detail" ? "maintain-resolution" : "maintain-framerate";
}

export function screenJpegQuality(settings: ScreenShareQualitySettings): number {
	switch (settings.bitrate) {
		case "1500":
			return 54;
		case "3500":
			return 62;
		case "6000":
			return 70;
		case "10000":
			return 78;
		default:
			return settings.contentHint === "detail" ? 74 : 66;
	}
}

export function effectiveNativeCapture(
	dims: { w: number; h: number },
	fps: number,
	options: { hasP2pPeer: boolean; hasRelayOnlyPeer: boolean }
): { w: number; h: number; fps: number } {
	if (options.hasP2pPeer || !options.hasRelayOnlyPeer) {
		return { w: dims.w, h: dims.h, fps };
	}
	const scale = Math.min(1, 1280 / Math.max(1, dims.w), 720 / Math.max(1, dims.h));
	return {
		w: Math.max(2, Math.round(dims.w * scale)),
		h: Math.max(2, Math.round(dims.h * scale)),
		fps: Math.min(fps, 30)
	};
}

export const RELAY_SCREEN_MAX_FRAME_BYTES = 245_000;
const RELAY_MIN_BUDGET_BPS = 1_200_000;
const RELAY_MAX_BUDGET_BPS = 9_000_000;
const RELAY_START_BUDGET_BPS = 5_000_000;
const RELAY_BUFFERED_HIGH = 192_000;
const RELAY_BUFFERED_LOW = 32_000;

export class RelayScreenPacer {
	private budgetBps = RELAY_START_BUDGET_BPS;
	private nextAllowedAtMs = 0;
	private lastIncreaseAtMs = 0;
	private lastDecreaseAtMs = -Infinity;

	get currentBudgetBps(): number {
		return this.budgetBps;
	}

	reset(): void {
		this.budgetBps = RELAY_START_BUDGET_BPS;
		this.nextAllowedAtMs = 0;
		this.lastIncreaseAtMs = 0;
		this.lastDecreaseAtMs = -Infinity;
	}

	shouldSend(nowMs: number, frameBytes: number, bufferedAmount: number): boolean {
		if (frameBytes <= 0 || frameBytes > RELAY_SCREEN_MAX_FRAME_BYTES) return false;
		if (bufferedAmount > RELAY_BUFFERED_HIGH) {
			if (nowMs - this.lastDecreaseAtMs >= 500) {
				this.budgetBps = Math.max(RELAY_MIN_BUDGET_BPS, Math.floor(this.budgetBps * 0.6));
				this.lastDecreaseAtMs = nowMs;
			}
			return false;
		}
		if (nowMs < this.nextAllowedAtMs) return false;
		if (
			bufferedAmount <= RELAY_BUFFERED_LOW &&
			nowMs - this.lastIncreaseAtMs >= 2000 &&
			nowMs - this.lastDecreaseAtMs >= 2000
		) {
			this.budgetBps = Math.min(RELAY_MAX_BUDGET_BPS, Math.ceil(this.budgetBps * 1.15));
			this.lastIncreaseAtMs = nowMs;
		}
		return true;
	}

	noteSent(nowMs: number, frameBytes: number): void {
		const minIntervalMs = 1000 / 30;
		const byteIntervalMs = (frameBytes * 8 * 1000) / this.budgetBps;
		this.nextAllowedAtMs = nowMs + Math.max(minIntervalMs, byteIntervalMs);
	}
}
