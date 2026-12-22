import type { NoiseSuppressionMode } from "$lib/utils/noiseSuppressor";
import type { ScreenShareFps } from "$lib/utils/screenShareQuality";

export type { NoiseSuppressionMode };

export const MAX_VOICE_PARTICIPANTS = 10;

export type ScreenFps = ScreenShareFps;
export type ScreenResolution = "720p" | "1080p" | "1440p" | "source";
export type ScreenBitratePreset = "auto" | "1500" | "3500" | "6000" | "10000";
export type ScreenContentHint = "motion" | "detail";
export type ScreenQualityPreset = "ultra_120" | "ultra_fluid" | "hd_balanced" | "sharp_text" | "custom";
export type AudioQualityPreset = "voice" | "studio";
export type VoiceInputMode = "voice_activity" | "push_to_talk";

export interface ScreenShareSettings {
	fps: ScreenFps;
	resolution: ScreenResolution;
	bitrate: ScreenBitratePreset;
	contentHint: ScreenContentHint;
	includeAudio: boolean;
}

export interface AudioSettings {
	deviceId: string;
	outputDeviceId: string;
	quality: AudioQualityPreset;
	echoCancellation: boolean;
	noiseSuppression: boolean;
	autoGainControl: boolean;
	krispMode: NoiseSuppressionMode;
	inputMode: VoiceInputMode;
	inputSensitivity: number;
	pttKey: string;
}

export interface VoiceParticipant {
	id: string;
	username: string;
	displayName?: string | null;
	avatarUrl: string | null;
	banner?: string | null;
	status: "calling" | "connecting" | "connected";
	muted: boolean;
	speaking: boolean;
	screenSharing: boolean;
	volume: number;
	pingMs: number | null;
}

export interface IncomingVoiceInvite {
	id: string;
	roomId: string;
	senderId: string;
	senderName: string;
	senderAvatar: string | null;
	senderBanner?: string | null;
	receivedAt: number;
}

export const RESOLUTION_MAP: Record<Exclude<ScreenResolution, "source">, { width: number; height: number }> = {
	"720p": { width: 1280, height: 720 },
	"1080p": { width: 1920, height: 1080 },
	"1440p": { width: 2560, height: 1440 }
};

export function detectScreenPreset(settings: ScreenShareSettings): ScreenQualityPreset {
	if (settings.fps >= 120 && settings.resolution === "720p" && settings.bitrate === "auto" && settings.contentHint === "motion") {
		return "ultra_120";
	}
	if (settings.fps === 60 && settings.resolution === "720p" && settings.bitrate === "auto" && settings.contentHint === "motion") {
		return "ultra_fluid";
	}
	if (settings.fps === 60 && settings.resolution === "1080p" && settings.bitrate === "auto" && settings.contentHint === "motion") {
		return "hd_balanced";
	}
	if (settings.fps === 30 && settings.resolution === "1080p" && settings.bitrate === "6000" && settings.contentHint === "detail") {
		return "sharp_text";
	}
	return "custom";
}
