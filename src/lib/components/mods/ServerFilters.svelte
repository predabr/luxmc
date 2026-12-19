<script lang="ts">
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { Search, SlidersHorizontal, LayoutGrid, Star, History } from "lucide-svelte";
	import { onMount } from "svelte";
	import { versionsList } from "$lib/api/launch";
	import { profiles } from "$lib/stores/profiles.svelte";
	import type { PublicServerType } from "$lib/api/catalogServers";
	import type { ServerLibraryView } from "./serverLibraryAdapter";
	import { serverFeatureCategories, serverGameplayCategories } from "$lib/utils/serverCategories";

	let {
		selectedVersion = $bindable(""),
		serverType = $bindable("all" as PublicServerType),
		selectedCategories = $bindable([] as string[]),
		libraryView = $bindable("all" as ServerLibraryView),
		favoriteCount = 0,
		historyCount = 0
	}: {
		selectedVersion: string;
		serverType: PublicServerType;
		selectedCategories: string[];
		libraryView: ServerLibraryView;
		favoriteCount?: number;
		historyCount?: number;
	} = $props();

	let releaseVersions = $state<string[]>([]);
	let versionQuery = $state("");
	let versionsExpanded = $state(false);
	const mcVersions = $derived([...new Set([
		...releaseVersions,
		...profiles.list.map((profile) => profile.mcVersion),
		...(selectedVersion ? [selectedVersion] : [])
	])]);
	const filteredVersions = $derived(mcVersions.filter((version) => version.toLowerCase().includes(versionQuery.trim().toLowerCase())));
	const visibleVersions = $derived.by(() => {
		if (versionsExpanded || versionQuery.trim()) return filteredVersions.slice(0, 24);
		const head = filteredVersions.slice(0, 8);
		if (selectedVersion && !head.includes(selectedVersion)) return [...head.slice(0, 7), selectedVersion];
		return head;
	});
	const activeCount = $derived(Number(!!selectedVersion) + Number(serverType !== "all") + selectedCategories.length + Number(libraryView !== "all"));
	const libraryOptions = $derived([
		{ id: "all" as ServerLibraryView, label: uiText("catalogServers.allTypes"), count: null as number | null },
		{ id: "favorites" as ServerLibraryView, label: uiText("mods.favorites"), count: favoriteCount },
		{ id: "history" as ServerLibraryView, label: uiText("catalogServers.library.history"), count: historyCount }
	]);

	onMount(() => {
		let disposed = false;
		void versionsList()
			.then((manifest) => { if (!disposed) releaseVersions = manifest.versions.filter((version) => version.versionType === "release").map((version) => version.id); })
			.catch(() => {});
		return () => { disposed = true; };
	});

	function toggleCategory(category: string) {
		selectedCategories = selectedCategories.includes(category)
			? selectedCategories.filter((entry) => entry !== category)
			: [...selectedCategories, category];
	}
	function categoryLabel(category: string): string {
		const translated = uiText(`catalogServers.categories.${category}`);
		return translated.startsWith("catalogServers.") ? category : translated;
	}
</script>

<aside id="catalog-filter-panel" class="server-filters" aria-label={uiText("ui.57ac13ce3d5bedff")}>
	<header class="drawer-head">
		<p class="drawer-title"><SlidersHorizontal class="h-4 w-4" /> {uiText("ui.57ac13ce3d5bedff")}{#if activeCount}<span class="filter-count">{activeCount}</span>{/if}</p>
	</header>
	<div class="drawer-body">
		<div class="filter-grid">
			<div>
				<div class="filter-heading">{uiText("catalogServers.library.title")}</div>
				<div class="library-views" role="group" aria-label={uiText("catalogServers.library.title")}>
					{#each libraryOptions as option (option.id)}
						<button type="button" class="library-view" class:library-view--active={libraryView === option.id} aria-pressed={libraryView === option.id} onclick={() => libraryView = option.id}>
							{#if option.id === "favorites"}<Star class="h-[18px] w-[18px] shrink-0 {libraryView === option.id ? 'fill-current' : ''}" />{:else if option.id === "history"}<History class="h-[18px] w-[18px] shrink-0" />{:else}<LayoutGrid class="h-[18px] w-[18px] shrink-0" />{/if}
							<span class="min-w-0 flex-1 truncate text-left">{option.label}</span>
							{#if option.count != null}<span class="library-count">{option.count}</span>{/if}
						</button>
					{/each}
				</div>
			</div>

			<div>
				<div class="filter-heading">{uiText("catalogFilters.gameVersion")}</div>
				<div class="relative mb-2.5">
					<Search class="pointer-events-none absolute left-3 top-1/2 h-[15px] w-[15px] -translate-y-1/2 text-fg-subtle" strokeWidth={1.9} />
					<input type="search" bind:value={versionQuery} aria-label={uiText("catalogFilters.searchVersion")} placeholder={uiText("catalogFilters.searchVersion")} class="filter-search h-10 w-full rounded-[9px] py-2 pl-9 pr-3 text-[13px] font-medium text-fg placeholder:text-fg-subtle focus:outline-none" />
				</div>
				<div class="flex max-h-52 flex-wrap gap-[6px] overflow-y-auto pr-1" role="group" aria-label={uiText("catalogFilters.gameVersion")}>
					{#each visibleVersions as version (version)}
						<button type="button" aria-pressed={selectedVersion === version} onclick={() => selectedVersion = selectedVersion === version ? "" : version} class="filter-chip" class:filter-chip--included={selectedVersion === version}>{version}</button>
					{/each}
					{#if filteredVersions.length > 8 && !versionQuery.trim()}
						<button type="button" class="filter-chip filter-chip--plain" aria-expanded={versionsExpanded} onclick={() => versionsExpanded = !versionsExpanded}>{versionsExpanded ? uiText("catalogFilters.lessVersions") : uiText("catalogFilters.moreVersions")}</button>
					{/if}
				</div>
			</div>

			<div>
				<div class="filter-heading">{uiText("catalogServers.type")}</div>
				<div class="flex flex-wrap gap-[6px]" role="group" aria-label={uiText("catalogServers.type")}>
					<button type="button" aria-pressed={serverType === "vanilla"} class="filter-chip" class:filter-chip--included={serverType === "vanilla"} onclick={() => serverType = serverType === "vanilla" ? "all" : "vanilla"}>{uiText("catalogServers.vanilla")}</button>
					<button type="button" aria-pressed={serverType === "modded"} class="filter-chip" class:filter-chip--included={serverType === "modded"} onclick={() => serverType = serverType === "modded" ? "all" : "modded"}>{uiText("catalogServers.modded")}</button>
				</div>
			</div>

			<div>
				<div class="filter-heading">{uiText("catalogServers.features")}</div>
				<div class="flex flex-wrap gap-[6px]" role="group" aria-label={uiText("catalogServers.features")}>
					{#each serverFeatureCategories as category (category)}
						<button type="button" aria-pressed={selectedCategories.includes(category)} class="filter-chip" class:filter-chip--included={selectedCategories.includes(category)} onclick={() => toggleCategory(category)}>{categoryLabel(category)}</button>
					{/each}
				</div>
			</div>

			<div>
				<div class="filter-heading">{uiText("catalogServers.gameplay")}</div>
				<div class="flex flex-wrap gap-[6px]" role="group" aria-label={uiText("catalogServers.gameplay")}>
					{#each serverGameplayCategories as category (category)}
						<button type="button" aria-pressed={selectedCategories.includes(category)} class="filter-chip" class:filter-chip--included={selectedCategories.includes(category)} onclick={() => toggleCategory(category)}>{categoryLabel(category)}</button>
					{/each}
				</div>
			</div>
		</div>
	</div>
</aside>

<style>
	.server-filters { min-width: 0; width: 100%; border: 1px solid rgb(var(--border)); border-radius: 14px; background: rgb(var(--bg-elevated)); overflow: hidden; }
	:global(html.has-custom-wallpaper) .server-filters { background: rgb(var(--bg-elevated)) !important; backdrop-filter: none !important; }
	.drawer-head { display: flex; align-items: center; justify-content: space-between; gap: 8px; padding: 11px 14px; border-bottom: 1px solid rgb(var(--fg) / .06); }
	.drawer-title { display: flex; align-items: center; gap: 7px; font-size: 13px; font-weight: 650; color: rgb(var(--fg)); }
	.drawer-body { padding: 14px; }
	.filter-grid { display: grid; grid-template-columns: minmax(0, 1fr); align-items: start; gap: 16px; }
	.filter-grid > div { min-width: 0; }
	.filter-grid > div + div { padding-top: 16px; border-top: 1px solid rgb(var(--fg) / .05); }
	.library-views { display: grid; gap: 4px; padding: 4px; border: 1px solid rgb(var(--fg) / .06); border-radius: 11px; background: rgb(var(--fg) / .03); }
	.library-view {
		display: flex; align-items: center; gap: 9px; min-height: 42px; padding: 8px 12px;
		border: 1px solid transparent; border-radius: 8px; background: transparent;
		color: rgb(var(--fg-muted)); font-size: 13.5px; font-weight: 600; cursor: pointer; text-align: left;
		transition: color 140ms ease, background-color 140ms ease, border-color 140ms ease, transform 120ms ease;
	}
	.library-view:hover { color: rgb(var(--fg)); background: rgb(var(--fg) / .05); }
	.library-view:active { transform: scale(.98); }
	.library-view--active { color: rgb(var(--brand-400)); border-color: rgb(var(--brand-500) / .35); background: rgb(var(--brand-500) / .13); }
	.library-view:focus-visible { outline: 2px solid rgb(var(--brand-action)); outline-offset: 2px; }
	.library-count { padding: 1px 7px; border-radius: 999px; background: rgb(var(--fg) / .07); color: rgb(var(--fg-muted)); font-size: 11px; font-weight: 700; font-variant-numeric: tabular-nums; }
	.library-view--active .library-count { background: rgb(var(--brand-500) / .18); color: rgb(var(--brand-400)); }
	.filter-count { padding: 1px 6px; border-radius: 999px; background: rgb(var(--brand-500) / .14); color: rgb(var(--brand-action)); font-size: 10px; font-weight: 700; font-variant-numeric: tabular-nums; }
	.filter-heading { margin-bottom: 8px; color: rgb(var(--fg-subtle)); font-size: 11px; font-weight: 700; letter-spacing: .08em; text-transform: uppercase; }
	.filter-search { border: 1px solid rgb(var(--fg) / .07); background: rgb(var(--fg) / .04); transition: border-color 140ms ease, background-color 140ms ease; }
	.filter-search:focus { border-color: rgb(var(--brand-400) / .55); background: rgb(var(--fg) / .05); }
	.filter-chip {
		display: inline-flex; align-items: center; gap: 6px; min-height: 34px; padding: 6px 11px;
		border: 1px solid rgb(var(--fg) / .07); border-radius: 9px; background: rgb(var(--fg) / .04);
		color: rgb(var(--fg-muted)); font-size: 12px; font-weight: 550; font-variant-numeric: tabular-nums; cursor: pointer;
		transition: border-color 140ms ease, background-color 140ms ease, color 140ms ease, transform 120ms ease;
	}
	.filter-chip:hover { border-color: rgb(var(--fg) / .14); color: rgb(var(--fg)); }
	.filter-chip:active { transform: scale(.97); }
	.filter-chip--included { border-color: rgb(var(--brand-400) / .5); background: rgb(var(--brand-500) / .14); color: rgb(var(--brand-400)); font-weight: 650; }
	.filter-chip--plain { border-color: transparent; background: transparent; font-weight: 600; }
	.filter-chip:focus-visible { outline: 2px solid rgb(var(--brand-action)); outline-offset: 2px; }
	@media (prefers-reduced-motion: reduce) {
		.filter-chip, .library-view, .filter-search { transition: none; }
		.filter-chip:active, .library-view:active { transform: none; }
	}
</style>
