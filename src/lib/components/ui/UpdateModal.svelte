<script lang="ts">
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { button } from "$lib/components/ui/button";
	import { onMount } from "svelte";
	import { fade, scale } from "svelte/transition";
	import { quintOut } from "svelte/easing";
	import { X, Loader2, ArrowUpRight } from "lucide-svelte";
	import { focusTrap } from "$lib/utils/focusTrap";
	import { updaterStore } from "$lib/stores/updater.svelte";
	import { settings } from "$lib/stores/settings.svelte";

	const sizeLabel = $derived(updaterStore.totalBytes > 0 ? `${(updaterStore.totalBytes / 1048576).toFixed(1)} MB` : "");

	function close() {
		if (!updaterStore.isUpdating) updaterStore.showModal = false;
	}

	onMount(() => {
		const timer = setTimeout(() => {
			if (settings.value.autoCheckUpdates !== false) void updaterStore.check(false);
		}, 3500);
		const interval = setInterval(() => {
			if (settings.value.autoCheckUpdates !== false) void updaterStore.check(false);
		}, 1_800_000);
		return () => {
			clearTimeout(timer);
			clearInterval(interval);
		};
	});
</script>

{#if updaterStore.showModal}
	<div
		class="fixed inset-0 z-[100] flex items-center justify-center bg-bg-overlay/65 p-4"
		role="dialog"
		aria-modal="true"
		aria-labelledby="update-title"
		use:focusTrap
		tabindex="-1"
		onkeydown={(event) => {
			if (event.key === "Escape") {
				event.stopPropagation();
				close();
			}
		}}
		onclick={(event) => {
			if (event.target === event.currentTarget) close();
		}}
		transition:fade={{ duration: settings.value.animations !== false ? 120 : 0 }}
	>
		<section
			class="w-full max-w-sm overflow-hidden rounded-2xl border border-fg/12 bg-bg-elevated p-5 shadow-elevated"
			in:scale={{ start: 0.97, easing: quintOut, duration: settings.value.animations !== false ? 140 : 0 }}
		>
			<div class="flex items-start justify-between gap-3">
				<div class="flex items-center gap-3">
					<span class="grid h-9 w-9 shrink-0 place-items-center rounded-xl border border-brand-400/25 bg-brand-500/12 text-brand-300">
						{#if updaterStore.isUpdating}
							<Loader2 class="h-4 w-4 animate-spin" />
						{:else}
							<ArrowUpRight class="h-4 w-4" />
						{/if}
					</span>
					<div>
						<h2 id="update-title" class="text-sm font-bold tracking-tight text-fg">
							{updaterStore.isUpdating ? "Atualizando Luxmc…" : "Nova atualização disponível"}
						</h2>
						<p class="mt-0.5 font-mono text-[11px] tabular-nums text-fg-muted">
							v{updaterStore.currentVersion} → <span class="font-bold text-brand-300">v{updaterStore.latestVersion}</span>{#if sizeLabel} · {sizeLabel}{/if}
						</p>
					</div>
				</div>
				{#if !updaterStore.isUpdating}
					<button
						type="button"
						class="grid h-7 w-7 cursor-pointer place-items-center rounded-lg text-fg-muted transition-colors hover:bg-fg/10 hover:text-fg"
						aria-label={uiText("common.close")}
						onclick={close}
					>
						<X class="h-4 w-4" />
					</button>
				{/if}
			</div>

			{#if updaterStore.updateError && !updaterStore.isUpdating}
				<div class="mt-3 rounded-xl border border-danger/25 bg-danger/10 px-3 py-2 text-[11.5px] text-danger">
					<p class="font-semibold">Não foi possível concluir a atualização</p>
					<p class="mt-0.5 text-danger/90">{updaterStore.updateError}</p>
				</div>
			{/if}

			{#if updaterStore.isUpdating}
				<div class="mt-4" role="status" aria-live="polite">
					<div class="flex items-center justify-between text-[11.5px] text-fg-muted">
						<span>{updaterStore.statusText}</span>
						<span class="font-mono font-bold tabular-nums text-brand-300">{updaterStore.progressPercent}%</span>
					</div>
					<div
						role="progressbar"
						aria-valuemin="0"
						aria-valuemax="100"
						aria-valuenow={updaterStore.progressPercent}
						class="mt-2 h-1.5 overflow-hidden rounded-full bg-fg/10"
					>
						<div
							class="h-full rounded-full bg-brand-500 transition-[width] duration-150"
							style:width={`${updaterStore.progressPercent}%`}
						></div>
					</div>
				</div>
			{:else}
				<div class="mt-5 flex items-center gap-2">
					<button
						type="button"
						class={button({ variant: "primary", size: "sm", class: "flex-1 rounded-xl" })}
						disabled={!updaterStore.downloadUrl}
						onclick={() => updaterStore.startUpdate()}
					>
						<ArrowUpRight class="h-3.5 w-3.5" />
						{updaterStore.updateError ? "Tentar atualizar novamente" : "Atualizar agora"}
					</button>
					<button
						type="button"
						class={button({ variant: "ghost", size: "sm", class: "rounded-xl" })}
						onclick={close}
					>
						Depois
					</button>
				</div>
			{/if}
		</section>
	</div>
{/if}
