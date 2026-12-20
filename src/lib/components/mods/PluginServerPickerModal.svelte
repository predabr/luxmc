<script lang="ts">
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { button as launcherButton } from "$lib/components/ui/button";
	import { focusTrap } from "$lib/utils/focusTrap";
	import { portal } from "$lib/actions/portal";
	import { Check, Download, Plug, Server, X } from "lucide-svelte";
	import type { ModSearchResultItem, PluginServerTarget } from "$lib/api";

	let {
		item,
		servers,
		loading = false,
		error = "",
		chosenServerId = $bindable(""),
		onConfirm,
		onClose
	}: {
		item: ModSearchResultItem;
		servers: PluginServerTarget[];
		loading?: boolean;
		error?: string;
		chosenServerId?: string;
		onConfirm: () => void;
		onClose: () => void;
	} = $props();

	let closing = $state(false);
	function requestClose() {
		if (closing) return;
		closing = true;
		const reduced = typeof matchMedia !== "undefined" && matchMedia("(prefers-reduced-motion: reduce)").matches;
		setTimeout(onClose, reduced ? 0 : 150);
	}
	const chosen = $derived(servers.find((server) => server.id === chosenServerId));
	const canInstall = $derived(!!chosen && !chosen.running);
	function installedVersion(server: PluginServerTarget): string | null {
		return server.installed.find((plugin) => plugin.projectId === item.sourceId)?.versionId ?? null;
	}
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div use:portal class="modal-backdrop fixed inset-0 z-[999999] bg-bg-overlay/80 flex items-center justify-center p-4 sm:p-6 {closing ? 'modal-closing' : ''}" onclick={requestClose}>
	<div role="dialog" aria-modal="true" aria-label={uiText("catalogFilters.pluginInstallTitle")} tabindex="-1" use:focusTrap class="modal-panel bg-bg-elevated border border-fg/10 rounded-3xl p-6 sm:p-7 max-w-lg w-full max-h-[calc(100dvh-2rem)] overflow-y-auto custom-scrollbar shadow-2xl space-y-6" onclick={(event) => event.stopPropagation()} onkeydown={(event) => { if (event.key === "Escape") { event.stopPropagation(); requestClose(); } }}>
		<div class="flex items-center justify-between border-b border-fg/5 pb-3">
			<div class="flex items-center gap-2.5">
				<div class="w-11 h-11 rounded-xl bg-brand-500/10 text-brand-400 flex items-center justify-center shrink-0"><Plug class="w-[22px] h-[22px]" /></div>
				<div>
					<h3 class="text-base font-bold text-fg">{uiText("catalogFilters.pluginInstallTitle")}</h3>
					<p class="mt-0.5 text-xs text-fg/50 font-medium">{uiText("catalogFilters.pluginInstallBody")}</p>
				</div>
			</div>
			<button type="button" class={launcherButton({ variant: "secondary", size: "icon", class: "h-11 w-11 shrink-0" })} aria-label={uiText("common.close")} onclick={requestClose}><X class="w-5 h-5" /></button>
		</div>

		<div class="flex items-center gap-4 bg-bg-elevated p-4 rounded-2xl border border-fg/10">
			<div class="w-14 h-14 rounded-2xl bg-bg-subtle border border-fg/10 overflow-hidden shrink-0 flex items-center justify-center">
				{#if item.iconUrl}<img loading="lazy" decoding="async" src={item.iconUrl} alt={item.title} class="w-full h-full object-contain p-0.5" />{:else}<Plug class="w-7 h-7 text-brand-400" />{/if}
			</div>
			<div class="min-w-0 flex-1">
				<h4 class="text-sm font-bold text-fg truncate" title={item.title}>{item.title}</h4>
				<span class="mt-0.5 block text-xs text-fg/50">{item.author || "Hangar"} • {uiText("catalogFilters.pluginType")}</span>
			</div>
		</div>

		<div class="space-y-2.5 max-h-72 overflow-y-auto custom-scrollbar pr-1">
			{#if loading}
				<p class="rounded-2xl border border-fg/10 bg-bg-subtle p-5 text-center text-sm text-fg/60">{uiText("catalogFilters.pluginServersLoading")}</p>
			{:else if error}
				<p role="alert" class="rounded-2xl border border-danger/30 bg-danger/10 p-5 text-center text-sm leading-relaxed text-danger">{error}</p>
			{:else if servers.length === 0}
				<p class="rounded-2xl border border-fg/10 bg-bg-subtle p-5 text-center text-sm leading-relaxed text-fg/60">{uiText("catalogFilters.pluginNoPaperServer")}</p>
			{/if}
			{#each servers as server (server.id)}
				{@const installed = installedVersion(server)}
				<button type="button" disabled={server.running} class="w-full min-h-16 text-left p-4 rounded-2xl border transition-[color,background-color,border-color,box-shadow] duration-150 motion-reduce:transition-none cursor-pointer disabled:cursor-default disabled:opacity-50 flex items-center justify-between gap-3 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 {chosenServerId === server.id ? 'bg-brand-500/15 border-brand-500 shadow-sm' : 'bg-bg-elevated border-fg/5 hover:border-fg/20'}" onclick={() => chosenServerId = server.id}>
					<div class="flex items-center gap-3 min-w-0">
						<div class="w-11 h-11 rounded-xl bg-fg/5 border border-fg/10 flex items-center justify-center shrink-0"><Server class="w-5 h-5 text-brand-400" /></div>
						<div class="min-w-0">
							<h5 class="text-sm font-bold text-fg truncate" title={server.name}>{server.name}</h5>
							<div class="flex flex-wrap items-center gap-x-2 gap-y-0.5 text-xs text-fg/50 mt-1">
								<span class="font-mono">{server.mcVersion}</span><span>•</span><span class="uppercase font-semibold text-brand-400">Paper</span>
								{#if installed}<span>•</span><span>{uiText("mods.installed")}</span>{/if}
							</div>
							{#if server.running}<p class="mt-1.5 text-xs leading-relaxed text-warning">{uiText("catalogFilters.pluginServerRunning")}</p>{/if}
						</div>
					</div>
					<div class="w-6 h-6 rounded-full border flex items-center justify-center shrink-0 transition-colors duration-150 motion-reduce:transition-none {chosenServerId === server.id ? 'border-brand-500 bg-brand-500 text-fg' : 'border-fg/20 bg-transparent'}">
						{#if chosenServerId === server.id}<Check class="w-3.5 h-3.5 stroke-[3]" />{/if}
					</div>
				</button>
			{/each}
		</div>

		<div class="flex flex-wrap items-center justify-end gap-3 border-t border-fg/10 pt-5">
			<button type="button" class={launcherButton({ variant: "secondary", size: "lg", class: "h-12 px-6 text-sm rounded-xl" })} onclick={requestClose}>{uiText("common.cancel")}</button>
			<button type="button" class={launcherButton({ variant: "primary", size: "xl", class: "h-12 min-w-44 px-7 text-[15px] rounded-xl flex items-center gap-2.5 disabled:opacity-50" })} disabled={!canInstall} onclick={onConfirm}>
				<Download class="w-5 h-5" /><span>{uiText("mods.install")}</span>
			</button>
		</div>
	</div>
</div>

<style>
	.modal-backdrop { animation: detail-backdrop-in 160ms ease-out; }
	.modal-panel { animation: detail-panel-in 180ms cubic-bezier(0.22, 1, 0.36, 1); }
	.modal-closing.modal-backdrop { animation: detail-backdrop-out 150ms ease-in forwards; }
	.modal-closing .modal-panel { animation: detail-panel-out 150ms ease-in forwards; }
	@keyframes detail-backdrop-in { from { opacity: 0; } to { opacity: 1; } }
	@keyframes detail-backdrop-out { from { opacity: 1; } to { opacity: 0; } }
	@keyframes detail-panel-in { from { opacity: 0; transform: translateY(8px) scale(0.97); } to { opacity: 1; transform: translateY(0) scale(1); } }
	@keyframes detail-panel-out { from { opacity: 1; transform: translateY(0) scale(1); } to { opacity: 0; transform: translateY(6px) scale(0.97); } }
	@media (prefers-reduced-motion: reduce) { .modal-backdrop, .modal-panel, .modal-closing.modal-backdrop, .modal-closing .modal-panel { animation: none; } }
</style>
