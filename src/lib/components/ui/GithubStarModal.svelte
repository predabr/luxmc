<script lang="ts">
	import { fade, scale } from "svelte/transition";
	import { cubicOut } from "svelte/easing";
	import { Star, Github, X } from "lucide-svelte";
	import { openUrl } from "@tauri-apps/plugin-opener";
	import { button as launcherButton } from "$lib/components/ui/button";

	const STORAGE_KEY = "luxmc_github_star_prompt_seen_v1";
	const GITHUB_REPO_URL = "https://github.com/predabr/luxmc";

	let { open = false, onClose }: { open?: boolean; onClose?: () => void } = $props();

	function dismissForever() {
		try {
			localStorage.setItem(STORAGE_KEY, "1");
		} catch {}
		onClose?.();
	}

	async function handleStar() {
		dismissForever();
		try {
			await openUrl(GITHUB_REPO_URL);
		} catch {
			window.open(GITHUB_REPO_URL, "_blank");
		}
	}
</script>

{#if open}
	<div
		class="fixed inset-0 z-[110] flex items-center justify-center bg-black/70 p-4"
		role="dialog"
		aria-modal="true"
		aria-label="Apoie o Luxmc no GitHub"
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
				aria-label="Fechar"
				class="absolute right-3.5 top-3.5 grid h-8 w-8 cursor-pointer place-items-center rounded-lg text-fg-subtle transition-colors hover:bg-fg/10 hover:text-fg"
			>
				<X class="h-4 w-4" />
			</button>

			<div class="mx-auto mb-4 flex h-16 w-16 items-center justify-center rounded-2xl border border-amber-400/35 bg-amber-400/12 shadow-[0_0_28px_rgb(251_191_36/0.22)]">
				<Star class="h-8 w-8 fill-amber-400 text-amber-400" />
			</div>

			<h2 class="text-xl font-extrabold tracking-tight text-fg">Apoie o Luxmc no GitHub</h2>
			<p class="mt-2 text-xs leading-relaxed text-fg-muted">
				O Luxmc é gratuito e open-source! Deixe uma estrela no nosso repositório oficial no GitHub para apoiar o projeto e ajudar mais jogadores a descobrirem o launcher.
			</p>

			<div class="mt-6 flex flex-col gap-2.5">
				<button
					type="button"
					onclick={handleStar}
					class={launcherButton({ variant: "primary", size: "lg", block: true, class: "gap-2 font-bold" })}
				>
					<Github class="h-4 w-4" />
					<Star class="h-4 w-4 fill-current" />
					<span>Dar estrela no GitHub</span>
				</button>
				<button
					type="button"
					onclick={dismissForever}
					class={launcherButton({ variant: "ghost", size: "md", block: true })}
				>
					Deixar para depois
				</button>
			</div>
		</div>
	</div>
{/if}
