import { api } from "./client";
import type { DiscordActivityOptions } from "./types";
import { settings } from "$lib/stores/settings.svelte";

export const LUXMC_DISCORD_LOGO_URL = "https://luxmc-official-3.sldz.shop/assets/logo.png?v=4.1.8";
export const LUXMC_DISCORD_BUTTONS = [
	{ label: "Baixar Luxmc", url: "https://luxmc-official-3.sldz.shop" },
	{ label: "Discord Oficial", url: "https://discord.gg/8EJyMWg59e" }
] as const;

function sanitizeDiscordButtons(buttons?: Array<{ label: string; url: string }>) {
	if (!buttons || buttons.length === 0) return undefined;
	const seenLabels = new Set<string>();
	const seenUrls = new Set<string>();
	const out: Array<{ label: string; url: string }> = [];
	for (const btn of buttons) {
		const label = (btn.label || "").trim();
		const url = (btn.url || "").trim();
		if (!label || !url) continue;
		const lKey = label.toLowerCase();
		const uKey = url.toLowerCase();
		if (seenLabels.has(lKey) || seenUrls.has(uKey)) continue;
		seenLabels.add(lKey);
		seenUrls.add(uKey);
		out.push({ label, url });
		if (out.length >= 2) break;
	}
	return out.length > 0 ? out : undefined;
}

let revision = 0;
let queue: Promise<unknown> = Promise.resolve();
function enqueue<T>(action: () => Promise<T>): Promise<T> {
    const result = queue.then(action, action);
    queue = result.catch(() => {});
    return result;
}

export async function discordSetActivity(
	detailsOrOptions?: string | DiscordActivityOptions,
	state?: string,
	largeText?: string,
	largeImage?: string
): Promise<boolean> {
	const current = ++revision;
	if (settings.value.discordRpc === false) return false;
	if (typeof detailsOrOptions === "object" && detailsOrOptions !== null) {
		return enqueue(() => current !== revision || settings.value.discordRpc === false ? Promise.resolve(false) : api.invoke<boolean>("discord_set_activity", {
			details: detailsOrOptions.details,
			state: detailsOrOptions.state,
			largeText: detailsOrOptions.largeText,
			largeImage: detailsOrOptions.largeImage,
			smallText: detailsOrOptions.smallText,
			smallImage: detailsOrOptions.smallImage,
			startTime: detailsOrOptions.startTime,
			inGame: detailsOrOptions.inGame,
			clientId: detailsOrOptions.clientId,
			buttons: sanitizeDiscordButtons(detailsOrOptions.buttons)
		}));
	}
	return enqueue(() => current !== revision || settings.value.discordRpc === false ? Promise.resolve(false) : api.invoke<boolean>("discord_set_activity", { details: detailsOrOptions, state, largeText, largeImage }));
}

export async function discordClearActivity(): Promise<void> {
	revision++;
	return enqueue(() => api.invoke("discord_clear_activity"));
}
