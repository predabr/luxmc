<script lang="ts">
	import { fade, scale } from "svelte/transition";
	import { cubicOut } from "svelte/easing";
	import { ExternalLink, X } from "lucide-svelte";
	import { openUrl } from "@tauri-apps/plugin-opener";
	import { button as launcherButton } from "$lib/components/ui/button";
	import { useTranslation } from "$lib/i18n/useTranslation.svelte";

	const { t } = useTranslation();

	const STORAGE_KEY = "luxmc_discord_invite_prompt_seen_v1";
	const DISCORD_INVITE_URL = "https://discord.gg/MYd7HspVYv";

	let { open = false, onClose }: { open?: boolean; onClose?: () => void } = $props();

	function dismissForever() {
		try {
			localStorage.setItem(STORAGE_KEY, "1");
		} catch {}
		onClose?.();
	}

	async function handleJoinDiscord() {
		dismissForever();
		try {
			await openUrl(DISCORD_INVITE_URL);
		} catch {
			window.open(DISCORD_INVITE_URL, "_blank");
		}
	}
</script>

{#if open}
	<div
		class="fixed inset-0 z-[115] flex items-center justify-center bg-black/70 p-4"
		role="dialog"
		aria-modal="true"
		aria-label={t("discordInvite.title")}
		tabindex="-1"
		transition:fade={{ duration: 180 }}
		onclick={(e) => {
			if (e.target === e.currentTarget) dismissForever();
		}}
		onkeydown={(e) => {
			if (e.key === "Escape") dismissForever();
		}}
	>
		<div
			class="relative w-full max-w-[420px] overflow-hidden rounded-2xl border border-fg/[0.14] bg-bg-elevated p-6 text-center shadow-[0_28px_70px_rgb(0_0_0/0.6)]"
			transition:scale={{ start: 0.94, duration: 200, easing: cubicOut }}
		>
			<button
				type="button"
				onclick={dismissForever}
				aria-label={t("common.close")}
				class="absolute right-3.5 top-3.5 grid h-8 w-8 cursor-pointer place-items-center rounded-lg text-fg-subtle transition-colors hover:bg-fg/10 hover:text-fg"
			>
				<X class="h-4 w-4" />
			</button>

			<div class="mx-auto mb-4 flex h-16 w-16 items-center justify-center rounded-2xl border border-indigo-400/35 bg-indigo-500/15 shadow-[0_0_28px_rgb(88_101_242/0.28)]">
				<svg class="h-8 w-8 text-indigo-400" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
					<path d="M20.317 4.37a19.791 19.791 0 0 0-4.885-1.515.074.074 0 0 0-.079.037c-.21.375-.444.864-.608 1.25a18.27 18.27 0 0 0-5.487 0 12.64 12.64 0 0 0-.617-1.25.077.077 0 0 0-.079-.037A19.736 19.736 0 0 0 3.677 4.37a.07.07 0 0 0-.032.027C.533 9.046-.32 13.58.099 18.057a.082.082 0 0 0 .031.057 19.9 19.9 0 0 0 5.993 3.03.078.078 0 0 0 .084-.028 14.09 14.09 0 0 0 1.226-1.994.076.076 0 0 0-.041-.106 13.107 13.107 0 0 1-1.872-.892.077.077 0 0 1-.008-.128 10.2 10.2 0 0 0 .372-.292.074.074 0 0 1 .077-.01c3.928 1.793 8.18 1.793 12.062 0a.074.074 0 0 1 .078.01c.12.098.246.198.373.292a.077.077 0 0 1-.006.127 12.299 12.299 0 0 1-1.873.892.077.077 0 0 0-.041.107c.36.698.772 1.362 1.225 1.993a.076.076 0 0 0 .084.028 19.839 19.839 0 0 0 6.002-3.03.077.077 0 0 0 .032-.054c.5-5.177-.838-9.674-3.549-13.66a.061.061 0 0 0-.031-.028zM8.02 15.33c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.956-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.956 2.418-2.157 2.418zm7.975 0c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.955-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.946 2.418-2.157 2.418z" />
				</svg>
			</div>

			<h2 class="text-xl font-extrabold tracking-tight text-fg">{t("discordInvite.title")}</h2>
			<p class="mt-2 text-xs leading-relaxed text-fg-muted">
				{t("discordInvite.description")}
			</p>

			<div class="mt-6 flex flex-col gap-2.5">
				<button
					type="button"
					onclick={handleJoinDiscord}
					class={launcherButton({ variant: "primary", size: "lg", block: true, class: "gap-2 font-bold" })}
				>
					<span>{t("discordInvite.joinButton")}</span>
					<ExternalLink class="h-4 w-4" />
				</button>
				<button
					type="button"
					onclick={dismissForever}
					class={launcherButton({ variant: "ghost", size: "md", block: true })}
				>
					{t("discordInvite.laterButton")}
				</button>
			</div>
		</div>
	</div>
{/if}
