import { playSound } from "$lib/utils/sound";
import { settings } from "$lib/stores/settings.svelte";

function uiAudioAllowed(): boolean {
	return Boolean(settings.value.uiSoundsEnabled);
}

export function playClick() {
	if (uiAudioAllowed()) playSound("click");
}

export function playSuccess() {
	if (uiAudioAllowed()) playSound("chime");
}

export function playError() {
	if (uiAudioAllowed()) playSound("warning");
}

export function playHover() {
	// Intentionally silent on hover to keep navigation calm and zero-overhead.
}

export function playLaunch() {
	if (uiAudioAllowed()) playSound("launch");
}
