<script lang="ts">
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { onMount, tick } from "svelte";
	import { quintOut } from "svelte/easing";
	import { slide } from "svelte/transition";
	import { versionsCacheList } from "$lib/api/launch";
	import { Search, Check, Sparkles, X, ChevronDown, Database } from "lucide-svelte";

	type Version = { id: string; versionType: string; releaseTime: string };
	type Props = { versions: Version[]; value: string; loading?: boolean; onlySupported?: boolean; onChange?: (id: string) => void };
	let { versions = [], value = $bindable(""), loading = false, onlySupported = false, onChange }: Props = $props();
	let open = $state(false);
	let search = $state("");
	let cachedVersions = $state(new Map<string, { metadata: boolean; clientJar: boolean }>());
	let typeFilter = $state<"all" | "release" | "snapshot" | "old_beta" | "old_alpha">("release");
	let root: HTMLDivElement;
	let trigger: HTMLButtonElement;
	let panel = $state<HTMLDivElement | undefined>(undefined);
	let searchInput = $state<HTMLInputElement | undefined>(undefined);
	let focusSearchOnOpen = false;
	let revealTimer: ReturnType<typeof setTimeout> | undefined;

	function motionReduced() {
		if (typeof window === "undefined") return true;
		const rootEl = document.documentElement;
		if (rootEl.classList.contains("no-ui-motion") || rootEl.classList.contains("no-anim")) return true;
		return window.matchMedia("(prefers-reduced-motion: reduce)").matches && !rootEl.classList.contains("force-ui-motion");
	}
	const activeFilter = $derived(onlySupported && !versions.some(version => version.versionType === typeFilter) ? "all" : typeFilter);
	const filtered = $derived(versions.filter(version => activeFilter === "all" || version.versionType === activeFilter).filter(version => !search.trim() || version.id.toLowerCase().includes(search.trim().toLowerCase())).toSorted((a, b) => b.releaseTime.localeCompare(a.releaseTime)));
	const latestRelease = $derived(versions.filter(version => version.versionType === "release").toSorted((a, b) => b.releaseTime.localeCompare(a.releaseTime))[0]?.id || "");
	const popularVersions = $derived.by(() => {
		const seen = new Set<string>();
		return [
			{ id: latestRelease, tag: uiText("versionSelect.latest") },
			{ id: "1.20.1", tag: "Modpacks" },
			{ id: "1.16.5", tag: "Forge" },
			{ id: "1.8.9", tag: "PvP" }
		].filter(item => {
			if (!item.id || seen.has(item.id) || !versions.some(version => version.id === item.id)) return false;
			seen.add(item.id);
			return true;
		});
	});
	const filterTabs = $derived([
		{ id: "release", label: uiText("ui.1a6f7cae06cc1fc9") },
		{ id: "all", label: uiText("instances.groupAll") },
		{ id: "snapshot", label: uiText("ui.f187f78e07efb26e") },
		{ id: "old_beta", label: uiText("ui.4d1cbbcdc56bb30d") },
		{ id: "old_alpha", label: uiText("instances.oldAlphas") }
	] as const);

	function choose(id: string) {
		value = id;
		search = "";
		open = false;
		onChange?.(id);
		trigger?.focus();
	}

	function openAndFocusSearch() {
		if (open) {
			searchInput?.focus();
			return;
		}
		focusSearchOnOpen = true;
		open = true;
	}

	function closeAndRestoreFocus() {
		focusSearchOnOpen = false;
		open = false;
		trigger?.focus();
	}

	function typeLabel(versionType: string) {
		if (versionType === "release") return { label: "Release", tone: "text-success" };
		if (versionType === "snapshot") return { label: "Snapshot", tone: "text-warning" };
		if (versionType === "old_alpha") return { label: uiText("compatibility.alpha"), tone: "text-amethyst-400" };
		if (versionType === "old_beta") return { label: uiText("compatibility.beta"), tone: "text-amethyst-400" };
		return { label: versionType, tone: "text-amethyst-400" };
	}

	$effect(() => {
		versions.length;
		let active = true;
		void versionsCacheList().then(entries => {
			if (active) cachedVersions = new Map(entries.map(entry => [entry.id, { metadata: entry.metadata, clientJar: entry.clientJar }]));
		}).catch(() => { if (active) cachedVersions = new Map(); });
		return () => { active = false; };
	});

	$effect(() => {
		if (!open) {
			focusSearchOnOpen = false;
			if (revealTimer) clearTimeout(revealTimer);
			return;
		}
		void tick().then(() => {
			if (!open) return;
			if (focusSearchOnOpen) {
				focusSearchOnOpen = false;
				searchInput?.focus();
			}
			if (revealTimer) clearTimeout(revealTimer);
			revealTimer = setTimeout(() => {
				if (open) panel?.scrollIntoView({ block: "nearest", behavior: motionReduced() ? "auto" : "smooth" });
			}, motionReduced() ? 0 : 250);
		});
	});

	onMount(() => {
		const escape = (event: KeyboardEvent) => {
			if (!open || event.key !== "Escape") return;
			event.preventDefault();
			event.stopPropagation();
			closeAndRestoreFocus();
		};
		const outside = (event: PointerEvent) => {
			const target = event.target;
			if (target instanceof Node && !root.contains(target)) open = false;
		};
		document.addEventListener("pointerdown", outside);
		window.addEventListener("keydown", escape, true);
		return () => {
			document.removeEventListener("pointerdown", outside);
			window.removeEventListener("keydown", escape, true);
			if (revealTimer) clearTimeout(revealTimer);
		};
	});
</script>

<div class="relative min-w-0" bind:this={root}>
	<button bind:this={trigger} type="button" aria-haspopup="listbox" aria-expanded={open} aria-label={uiText("ui.be772845450077f0")} class="flex h-10 w-full items-center justify-between gap-3 rounded-md border bg-bg-subtle px-3.5 text-left transition-[border-color,background-color,transform] duration-150 ease-out hover:border-border-strong hover:bg-fg/[0.04] active:translate-y-px focus-visible:outline-2 focus-visible:outline-brand-400 {open ? 'border-brand-400/70' : 'border-border'}" onclick={() => open = !open} onkeydown={event => { if (event.key === "Escape" && open) { event.preventDefault(); event.stopPropagation(); closeAndRestoreFocus(); } if (event.key === "ArrowDown") { event.preventDefault(); openAndFocusSearch(); } }}>
		<span class="flex min-w-0 items-baseline gap-2">
			<span class="truncate font-mono text-[13px] font-semibold text-fg">{value || (loading ? uiText("app.loading") : uiText("ui.a7114af0c26462f5"))}</span>
			<span class="hidden shrink-0 truncate text-[11px] text-fg-subtle sm:block">{uiText("versionSelect.versionsAvailable", { count: versions.length })}</span>
		</span>
		<ChevronDown class="h-4 w-4 shrink-0 text-fg-muted transition-transform duration-200 ease-out {open ? 'rotate-180' : ''}" />
	</button>
	{#if open}
		<div bind:this={panel} role="group" aria-label={uiText("ui.be772845450077f0")} transition:slide={{ easing: quintOut, duration: motionReduced() ? 0 : 240 }} class="version-select-panel mt-2 overflow-hidden rounded-lg border border-border bg-bg-elevated">
				<div class="version-select-panel-inner flex flex-col">
					<div class="flex flex-col gap-2 border-b border-border p-2.5">
						<label class="relative min-w-0 flex-1">
							<Search class="pointer-events-none absolute left-3 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-fg-subtle" />
							<input bind:this={searchInput} type="search" bind:value={search} placeholder={uiText("ui.904237f8de88ff52")} aria-label={uiText("ui.904237f8de88ff52")} class="h-9 w-full rounded-sm border border-border bg-bg px-3 pl-9 pr-8 text-xs text-fg outline-none placeholder:text-fg-subtle focus:border-brand-400" />
							{#if search}<button type="button" class="absolute right-1 top-1 grid h-7 w-7 place-items-center rounded-sm text-fg-subtle transition-[background-color,color,transform] duration-150 ease-out hover:bg-bg-subtle hover:text-fg active:scale-90" aria-label={uiText("statusBanner.dismiss")} onclick={() => search = ""}><X class="h-3.5 w-3.5" /></button>{/if}
						</label>
						<div class="flex gap-0.5 overflow-x-auto rounded-sm border border-border bg-bg p-0.5 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden" role="group" aria-label={uiText("ui.be772845450077f0")}>
							{#each filterTabs as tab}
								{@const active = activeFilter === tab.id}
								<button type="button" aria-pressed={active} class="version-filter-tab shrink-0 whitespace-nowrap rounded-xs px-2.5 py-1.5 text-[11px] font-semibold transition-[background-color,color,transform] duration-150 ease-out active:scale-[0.96] {active ? 'is-active bg-brand-500/[0.16] font-semibold text-brand-400' : 'text-fg-muted hover:bg-fg/[0.05] hover:text-fg'}" onclick={() => typeFilter = tab.id}>{tab.label}</button>
							{/each}
						</div>
					</div>
					{#if popularVersions.length > 0 && !search}
						<div class="flex flex-wrap items-center gap-1.5 border-b border-border px-3 py-2">
							<span class="mr-1 inline-flex items-center gap-1 text-[10px] font-bold uppercase tracking-wide text-fg-subtle"><Sparkles class="h-3 w-3 text-brand-400" />{uiText("versionSelect.popular")}</span>
							{#each popularVersions as item (item.id)}<button type="button" class="whitespace-nowrap rounded-sm border px-2 py-1 text-[10px] font-semibold transition-[border-color,background-color,color,transform] duration-150 ease-out hover:-translate-y-px active:translate-y-0 active:scale-[0.97] {value === item.id ? 'border-brand-400 bg-brand-500/15 text-brand-300' : 'border-border bg-bg-subtle text-fg-muted hover:border-border-strong hover:text-fg'}" onclick={() => choose(item.id)}><span class="font-mono">{item.id}</span><span class="ml-1 opacity-70">{item.tag}</span></button>{/each}
						</div>
					{/if}
					<div class="max-h-[216px] overflow-y-auto overscroll-contain p-1.5 custom-scrollbar" role="listbox" aria-label={uiText("ui.be772845450077f0")}>
						<div class="flex flex-col">
							{#if loading && versions.length === 0}
								<p class="py-8 text-center text-xs text-fg-muted">{uiText("ui.09d2e14e0489a66b")}</p>
							{:else if filtered.length === 0}
								<p class="py-8 text-center text-xs text-fg-muted">{uiText("ui.d3b77524e66dab9d")}{search}".</p>
							{:else}
								{#each filtered as version (version.id)}
									{@const selected = value === version.id}
									{@const type = typeLabel(version.versionType)}
									{@const cache = cachedVersions.get(version.id)}
									<button type="button" role="option" aria-selected={selected} class="flex w-full min-w-0 items-center justify-between gap-3 rounded-md px-3 py-2 text-left transition-[background-color,transform] duration-150 ease-out active:scale-[0.995] {selected ? 'bg-brand-500/15' : 'hover:bg-fg/[0.04]'}" onclick={() => choose(version.id)}>
										<span class="min-w-0 truncate font-mono text-[13px] {selected ? 'font-semibold text-brand-400' : 'font-medium text-fg'}">{version.id}</span><span class="ml-auto flex shrink-0 items-center gap-2"><span class="text-[10px] font-semibold uppercase tracking-wide {type.tone}">{type.label}</span>{#if cache?.metadata || cache?.clientJar}<span class="inline-flex items-center gap-1 text-success"><Database class="h-3 w-3" />{#if cache.metadata}<span class="rounded-xs bg-success/10 px-1 py-px text-[9px] font-bold tracking-wide">JSON</span>{/if}{#if cache.clientJar}<span class="rounded-xs bg-success/10 px-1 py-px text-[9px] font-bold tracking-wide">JAR</span>{/if}</span>{/if}{#if selected}<Check class="version-check h-4 w-4 shrink-0 text-brand-400" />{/if}</span>
									</button>
								{/each}
							{/if}
						</div>
					</div>
					<div class="flex items-center justify-between gap-3 border-t border-border px-3 py-2 text-[11px] text-fg-subtle">
						<button type="button" class="shrink-0 font-semibold text-brand-400 transition-[color,transform] duration-150 ease-out hover:text-brand-300 active:scale-[0.97] disabled:cursor-default disabled:text-fg-subtle" disabled={activeFilter === "all"} onclick={() => typeFilter = "all"}>{uiText("versionSelect.showAllVersions")}</button>
						<span class="truncate">{uiText("versionSelect.versionsCount", { count: filtered.length })}<span class="mx-1.5 opacity-40">·</span><span class="font-mono">{value || "—"}</span></span>
					</div>
				</div>
		</div>
	{/if}
</div>

<style>
	.version-select-panel-inner { animation: version-select-reveal 220ms cubic-bezier(0.16, 1, 0.3, 1); }
	@keyframes version-select-reveal { from { opacity: 0; transform: translateY(-6px); } to { opacity: 1; transform: translateY(0); } }
	.version-filter-tab.is-active { animation: version-tab-active 180ms cubic-bezier(0.16, 1, 0.3, 1); }
	@keyframes version-tab-active { from { opacity: 0.55; transform: scale(0.94); } to { opacity: 1; transform: scale(1); } }
	.version-check { animation: version-check-in 160ms cubic-bezier(0.16, 1, 0.3, 1); }
	@keyframes version-check-in { from { opacity: 0; transform: scale(0.6); } to { opacity: 1; transform: scale(1); } }
	:global(.no-ui-motion) .version-select-panel-inner,
	:global(.no-anim) .version-select-panel-inner,
	:global(.no-ui-motion) .version-filter-tab.is-active,
	:global(.no-anim) .version-filter-tab.is-active,
	:global(.no-ui-motion) .version-check,
	:global(.no-anim) .version-check { animation: none; }
	@media (prefers-reduced-motion: reduce) {
		:global(html:not(.force-ui-motion)) .version-select-panel-inner,
		:global(html:not(.force-ui-motion)) .version-filter-tab.is-active,
		:global(html:not(.force-ui-motion)) .version-check { animation: none; }
	}
</style>
