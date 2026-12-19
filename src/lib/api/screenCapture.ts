import { invoke } from "@tauri-apps/api/core";

export interface CaptureSource {
	id: string;
	name: string;
	kind: "monitor" | "window";
	width: number;
	height: number;
	thumbnail: string;
}

export async function listCaptureSources(): Promise<CaptureSource[]> {
	try {
		return await invoke<CaptureSource[]>("screen_capture_sources");
	} catch {
		return [];
	}
}

let cachedCaptureToken = "";

export async function getMediaServerPort(): Promise<number | null> {
	try {
		return await invoke<number | null>("media_server_port");
	} catch {
		return null;
	}
}

export async function getMediaServerToken(): Promise<string> {
	if (cachedCaptureToken) return cachedCaptureToken;
	try {
		cachedCaptureToken = await invoke<string>("media_server_token");
		return cachedCaptureToken;
	} catch {
		return "";
	}
}

export async function hideSharingIndicator(): Promise<number> {
	try {
		return await invoke<number>("screen_capture_hide_indicator");
	} catch {
		return 0;
	}
}
