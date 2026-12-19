<script lang="ts">
import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { Search, SlidersHorizontal, Check, Globe, Ban, ChevronDown, Monitor, Server, Compass, Zap, Swords, Boxes, Feather, Sparkles, Users, Gauge, BookOpen, Cpu, Tag, Wrench, Globe2, Shield, Apple, Package, TrainFront } from "lucide-svelte";
	import LuxSwitch from "$lib/components/ui/LuxSwitch.svelte";
	import LoaderLogo from "$lib/components/mods/LoaderLogo.svelte";
	import ProviderLogo from "./ProviderLogo.svelte";
	import { catalogTypes } from "$lib/utils/catalogTypes";
	import { profiles } from "$lib/stores/profiles.svelte";
	import { onMount } from "svelte";
	import { versionsList } from "$lib/api/launch";

	let {
		selectedType = $bindable("Modpack"),
		selectedSource = $bindable("all"),
		selectedVersion = $bindable("Qualquer Versão"),
		selectedLoader = $bindable(null),
		selectedCategory = $bindable(null),
		selectedCompatibility = $bindable("all"),
		hideAlreadyInstalled = $bindable(false),
		selectedEnvironment = $bindable("all"),
		excludedLoaders = $bindable([]),
		excludedCategories = $bindable([]),
		targetProfileId = ""
	}: {
		selectedType: string;
		selectedSource: "all" | "modrinth" | "curseforge" | "ftb" | "atlauncher" | "technic";
		selectedVersion: string;
		selectedLoader: string | null;
		selectedCategory: string | null;
		selectedCompatibility: "all" | "compatible";
		hideAlreadyInstalled?: boolean;
		selectedEnvironment?: "all" | "client" | "server";
		excludedLoaders?: string[];
		excludedCategories?: string[];
		targetProfileId?: string;
	} = $props();

    const sources = $derived<Array<{ id: "all" | "modrinth" | "curseforge" | "ftb" | "atlauncher" | "technic"; label: string; title?: string; icon?: typeof Globe }>>([
        { id: 'all', label: uiText('ui.8a0108a42be96e26'), icon: Globe },
        { id: 'modrinth', label: 'Modrinth' },
        { id: 'curseforge', label: 'CurseForge' },
        ...(selectedType === 'Modpack'
			? [
				{ id: 'ftb' as const, label: 'FTB', title: 'Feed The Beast' },
				{ id: 'atlauncher' as const, label: 'ATLauncher' },
				{ id: 'technic' as const, label: 'Technic' }
			]
			: [])
    ]);
	const activeCount = $derived(Number(selectedSource !== 'all') + Number(selectedVersion !== 'Qualquer Versão') + Number(!!selectedLoader) + Number(!!selectedCategory) + Number(selectedCompatibility === 'compatible') + Number(hideAlreadyInstalled) + Number(selectedEnvironment !== 'all') + excludedLoaders.length + excludedCategories.length);
	const targetProfile = $derived(profiles.list.find(profile => profile.id === targetProfileId));
	const showLoaders = $derived(selectedType === 'Mod' || selectedType === 'Modpack');
	const showCategories = $derived(selectedType === 'Modpack' || selectedType === 'Mod');

	const modLoaders = [
		{ name: "Fabric" },
		{ name: "Forge" },
		{ name: "NeoForge" },
		{ name: "Quilt" }
	];

	const modpackCategories = [
		{ id: "Adventure", label: "Aventura" }, { id: "Challenging", label: "Desafiante" },
		{ id: "Combat", label: "Combate" }, { id: "Kitchen-Sink", label: "Kitchen-Sink" },
		{ id: "Lightweight", label: "Leve" }, { id: "Magic", label: "Magia" },
		{ id: "Multiplayer", label: "Multijogador" }, { id: "Optimization", label: "Otimização" },
		{ id: "Quests", label: "Missões" }, { id: "Technology", label: "Tecnologia" }
	];

	const modCategories = [
		{ id: "adventure", label: "Aventura" }, { id: "technology", label: "Tecnologia" },
		{ id: "magic", label: "Magia" }, { id: "utility", label: "Utilidades" },
		{ id: "optimization", label: "Otimização" }, { id: "worldgen", label: "Geração de mundo" },
		{ id: "equipment", label: "Equipamentos" }, { id: "food", label: "Comida" },
		{ id: "storage", label: "Armazenamento" }, { id: "transportation", label: "Transporte" }
	];

	const categories = $derived(selectedType === 'Mod' ? modCategories : modpackCategories);

	let releaseVersions = $state<string[]>([]);
	const mcVersions = $derived([...new Set([
		...releaseVersions,
		...profiles.list.map(profile => profile.mcVersion),
		...(selectedVersion !== "Qualquer Versão" ? [selectedVersion] : [])
	])]);
	let versionsUnavailable = $state(false);
	let versionQuery = $state("");
	const filteredVersions = $derived(mcVersions.filter(version => version.toLowerCase().includes(versionQuery.trim().toLowerCase())));
	let versionsExpanded = $state(false);
	const visibleVersions = $derived.by(() => {
		if (versionsExpanded || versionQuery.trim()) return filteredVersions;
		const head = filteredVersions.slice(0, 7);
		if (selectedVersion !== "Qualquer Versão" && !head.includes(selectedVersion)) return [...head.slice(0, 6), selectedVersion];
		return head;
	});
	const categoryIcons: Record<string, typeof Tag> = {
		adventure: Compass, challenging: Zap, combat: Swords, "kitchen-sink": Boxes,
		lightweight: Feather, magic: Sparkles, multiplayer: Users, optimization: Gauge,
		quests: BookOpen, technology: Cpu, utility: Wrench, worldgen: Globe2,
		equipment: Shield, food: Apple, storage: Package, transportation: TrainFront
	};
	function toggleExcluded(list: string[], value: string): string[] {
		return list.some(entry => entry.toLowerCase() === value.toLowerCase())
			? list.filter(entry => entry.toLowerCase() !== value.toLowerCase())
			: [...list, value];
	}
	function isExcluded(list: string[], value: string): boolean {
		return list.some(entry => entry.toLowerCase() === value.toLowerCase());
	}

	onMount(() => {
		let disposed = false;
		void versionsList().then(manifest => {
			if (!disposed) releaseVersions = manifest.versions.filter(version => version.versionType === "release").map(version => version.id);
		}).catch(() => { if (!disposed) versionsUnavailable = true; });
		return () => { disposed = true; };
	});

</script>

<aside id="catalog-filter-panel" class="catalog-filters" aria-label={uiText('ui.57ac13ce3d5bedff')}>
	<header class="drawer-head">
		<p class="drawer-title"><SlidersHorizontal class="h-4 w-4" /> {uiText('ui.57ac13ce3d5bedff')}{#if activeCount}<span class="filter-count">{activeCount}</span>{/if}</p>
	</header>
	<div class="drawer-body">
		<div class="filter-grid">

			<div class="flex items-center justify-between gap-3">
				<label for="catalog-hide-installed" class="cursor-pointer text-[13px] font-semibold text-fg">{uiText("catalogFilters.hideInstalled")}</label>
				<LuxSwitch id="catalog-hide-installed" bind:checked={hideAlreadyInstalled} />
			</div>

			<div>
				<div class="filter-heading">{uiText("catalogFilters.gameVersion")}</div>
				<div class="relative mb-2">
					<Search class="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-fg-subtle" />
					<input type="search" bind:value={versionQuery} aria-label={uiText("catalogFilters.searchVersion")} placeholder={uiText("catalogFilters.searchVersion")} class="h-11 w-full rounded-[10px] border border-border bg-bg-subtle py-2 pl-10 pr-3 text-[13px] font-medium text-fg placeholder:text-fg-subtle focus:border-brand-500 focus:outline-none" />
				</div>
				<div class="flex max-h-44 flex-wrap gap-1.5 overflow-y-auto pr-1" role="group" aria-label={uiText("catalogFilters.gameVersion")}>
					{#each visibleVersions as ver (ver)}
						<button type="button" aria-pressed={selectedVersion === ver} onclick={() => selectedVersion = selectedVersion === ver ? "Qualquer Versão" : ver} class="min-h-9 rounded-lg border px-3.5 py-2 text-xs font-medium transition-[background-color,border-color,color,transform] duration-150 active:scale-95 {selectedVersion === ver ? 'border-brand-400/50 bg-brand-500/15 font-bold text-brand-400' : 'border-border bg-bg-subtle text-fg-muted hover:border-border-strong hover:text-fg'}">{ver}</button>
					{/each}
					{#if filteredVersions.length > 7 && !versionQuery.trim()}
						<button type="button" class="min-h-9 rounded-lg px-3.5 py-2 text-xs font-semibold text-fg-muted transition-colors hover:text-fg" aria-expanded={versionsExpanded} onclick={() => versionsExpanded = !versionsExpanded}>{versionsExpanded ? uiText("catalogFilters.lessVersions") : uiText("catalogFilters.moreVersions")}</button>
					{/if}
				</div>
				{#if versionsUnavailable}<p class="mt-2 text-xs text-fg-muted">{uiText("ui.939284277cae2162")}</p>{/if}
			</div>

			{#if showLoaders}
				<div>
					<div class="filter-heading">{uiText("catalogFilters.loader")}</div>
					<div class="flex flex-wrap gap-1.5">
						{#each modLoaders as loader (loader.name)}
							{@const included = selectedLoader?.toLowerCase() === loader.name.toLowerCase()}
							{@const excluded = isExcluded(excludedLoaders, loader.name)}
							<div class="filter-pill" class:filter-pill--included={included} class:filter-pill--excluded={excluded}>
								<button type="button" aria-pressed={included} class="filter-pill-main" onclick={() => { selectedLoader = included ? null : loader.name.toLowerCase(); if (!included && excluded) excludedLoaders = toggleExcluded(excludedLoaders, loader.name); }}>
									<LoaderLogo loader={loader.name} size={14} /><span>{loader.name}</span>
								</button>
								<button type="button" aria-pressed={excluded} aria-label={uiText("catalogFilters.exclude", { name: loader.name })} title={uiText("catalogFilters.exclude", { name: loader.name })} class="filter-pill-exclude" onclick={() => { excludedLoaders = toggleExcluded(excludedLoaders, loader.name); if (!excluded && included) selectedLoader = null; }}>
									<Ban class="h-3.5 w-3.5" />
								</button>
							</div>
						{/each}
					</div>
				</div>
			{/if}

			<div>
				<div class="filter-heading">{uiText("catalogFilters.environmentTitle")}</div>
				<div class="flex flex-wrap gap-1.5" role="group" aria-label={uiText("catalogFilters.environmentTitle")}>
					<button type="button" aria-pressed={selectedEnvironment === "client"} class="filter-chip" class:filter-chip--included={selectedEnvironment === "client"} onclick={() => selectedEnvironment = selectedEnvironment === "client" ? "all" : "client"}><Monitor class="h-3.5 w-3.5" />{uiText("catalogFilters.environment.client")}</button>
					<button type="button" aria-pressed={selectedEnvironment === "server"} class="filter-chip" class:filter-chip--included={selectedEnvironment === "server"} onclick={() => selectedEnvironment = selectedEnvironment === "server" ? "all" : "server"}><Server class="h-3.5 w-3.5" />{uiText("catalogFilters.environment.server")}</button>
				</div>
			</div>

			{#if showCategories}
				<div class="categories">
					<div class="filter-heading">{uiText("catalogFilters.categoryTitle")}</div>
					<div class="flex flex-wrap gap-1.5">
						{#each categories as cat (cat.id)}
							{@const rawCat = uiText(`catalogFilters.categories.${cat.id}`)}
							{@const rawLabel = uiText(`catalogFilters.categories.${cat.label}`)}
							{@const label = !rawCat.startsWith("catalogFilters.") ? rawCat : !rawLabel.startsWith("catalogFilters.") ? rawLabel : cat.label}
							{@const CategoryIcon = categoryIcons[cat.id.toLowerCase()] ?? Tag}
							{@const included = selectedCategory === cat.id}
							{@const excluded = isExcluded(excludedCategories, cat.id)}
							<div class="filter-pill" class:filter-pill--included={included} class:filter-pill--excluded={excluded}>
								<button type="button" aria-pressed={included} class="filter-pill-main" onclick={() => { selectedCategory = included ? null : cat.id; if (!included && excluded) excludedCategories = toggleExcluded(excludedCategories, cat.id); }}>
									<CategoryIcon class="h-3.5 w-3.5 shrink-0" /><span>{label}</span>
								</button>
								<button type="button" aria-pressed={excluded} aria-label={uiText("catalogFilters.exclude", { name: label })} title={uiText("catalogFilters.exclude", { name: label })} class="filter-pill-exclude" onclick={() => { excludedCategories = toggleExcluded(excludedCategories, cat.id); if (!excluded && included) selectedCategory = null; }}>
									<Ban class="h-3.5 w-3.5" />
								</button>
							</div>
						{/each}
					</div>
				</div>
			{/if}

			<fieldset class="catalog-provider-row">
				<legend class="filter-heading">{uiText('catalogFilters.source')}</legend>
				{#each sources as source (source.id)}
					<button
						type="button"
						class:provider-all={source.id === 'all'}
						title={source.title}
						aria-pressed={selectedSource === source.id}
						onclick={() => selectedSource = source.id}
					>
						<span class="provider-symbol" class:provider-modrinth={source.id === 'modrinth'} class:provider-curseforge={source.id === 'curseforge'} class:provider-ftb={source.id === 'ftb'} class:provider-atlauncher={source.id === 'atlauncher'} class:provider-technic={source.id === 'technic'}>
							{#if source.id === 'all'}<Globe class="h-3.5 w-3.5" />{:else}<ProviderLogo source={source.id} class="h-3.5 w-3.5" />{/if}
						</span><span class="provider-name">{source.label}</span>{#if selectedSource === source.id}<Check class="ml-auto h-3 w-3 shrink-0" />{/if}
					</button>
				{/each}
			</fieldset>
			{#if selectedType === 'World' && selectedSource === 'modrinth'}
				<p class="provider-note">A Modrinth não publica mundos nesta categoria. Selecione CurseForge ou Todos os Provedores para encontrar worlds.</p>
			{/if}

			{#if targetProfile}
				<div>
					<div class="filter-heading">{uiText("catalogFilters.compatibility")}</div>
					<div class="grid grid-cols-2 gap-2">
						<button type="button" aria-pressed={selectedCompatibility === 'all'} class="filter-choice px-2.5 py-2 rounded-md text-xs font-semibold transition-[color,background-color,border-color] cursor-pointer border {selectedCompatibility === 'all' ? 'bg-brand-500/15 text-brand-400 border-brand-400/50 font-bold' : 'bg-bg-elevated text-fg/80 border-fg/15 hover:border-fg/30 hover:text-fg'}" onclick={() => selectedCompatibility = 'all'}>{uiText("catalogFilters.allItems")}</button>
						<button type="button" aria-pressed={selectedCompatibility === 'compatible'} class="filter-choice px-2.5 py-2 rounded-md text-xs font-semibold transition-[color,background-color,border-color] cursor-pointer border {selectedCompatibility === 'compatible' ? 'bg-brand-500/15 text-brand-400 border-brand-400/50 font-bold' : 'bg-bg-elevated text-fg/80 border-fg/15 hover:border-fg/30 hover:text-fg'}" onclick={() => selectedCompatibility = 'compatible'}>{uiText("catalogFilters.compatibleWith", { instance: targetProfile.name })}</button>
					</div>
				</div>
			{/if}
		</div>
		<p class="filter-help">{uiText("ui.c7984fbe61202b7f")}</p>
	</div>
</aside>

<style>
	.catalog-filters { min-width: 0; width: 100%; border: 1px solid rgb(var(--border)); border-radius: 12px; background: rgb(var(--bg-elevated)); overflow: hidden; }
	:global(html.has-custom-wallpaper) .catalog-filters { background: rgb(var(--bg-elevated)) !important; backdrop-filter: none !important; }
	.drawer-head { display: flex; align-items: center; justify-content: space-between; gap: 8px; padding: 12px 14px; border-bottom: 1px solid rgb(var(--border)); }
	.drawer-title { display: flex; align-items: center; gap: 8px; font-size: 13px; font-weight: 700; color: rgb(var(--fg)); }
	.drawer-body { padding: 14px; }
	.filter-grid { display: grid; grid-template-columns: minmax(0, 1fr); align-items: start; gap: 18px; }
	.filter-grid > div { min-width: 0; }
	.filter-count { padding: 1px 6px; border-radius: 6px; background: rgb(var(--brand-500) / .14); color: rgb(var(--brand-action)); font-size: 10px; font-weight: 700; }
	.catalog-provider-row { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 6px; min-width: 0; border: 0; padding: 0; margin: 0; }
	.catalog-provider-row button { display: flex; align-items: center; justify-content: flex-start; gap: 6px; min-width: 0; width: 100%; min-height: 44px; padding: 8px 10px; border: 1px solid rgb(var(--border)); border-radius: 8px; color: rgb(var(--fg-muted)); background: rgb(var(--bg-elevated) / .92); font-size: 12.5px; font-weight: 650; text-align: left; cursor: pointer; transition: background-color 180ms ease, border-color 180ms ease, color 180ms ease; }
	.catalog-provider-row button.provider-all { grid-column: 1 / -1; }
	.catalog-provider-row button:hover { color: rgb(var(--fg)); background: rgb(var(--bg-elevated) / .98); }
	.catalog-provider-row button[aria-pressed='true'] { color: rgb(var(--brand-action)); border-color: rgb(var(--brand-400) / .45); background: rgb(var(--brand-500) / .15); }
	.provider-symbol { display: grid; place-items: center; width: 22px; height: 22px; flex-shrink: 0; border-radius: 7px; background: rgb(var(--fg) / .07); }
	.provider-name { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
	.provider-modrinth { color: rgb(var(--success)); background: rgb(var(--success) / .12); }
	.provider-curseforge { color: rgb(var(--warning)); background: rgb(var(--warning) / .14); }
	.provider-ftb { color: rgb(var(--danger)); background: rgb(var(--danger) / .14); }
	.provider-atlauncher { color: rgb(var(--info)); background: rgb(var(--info) / .14); }
	.provider-technic { color: rgb(var(--brand-400)); background: rgb(var(--brand-500) / .14); }
	.provider-note { margin: -4px 0 2px; color: rgb(var(--warning)); font-size: 10px; line-height: 1.45; }
	.filter-choice { min-height: 40px; }
	.categories > div:last-child { max-height: 150px; overflow-y: auto; overscroll-behavior: contain; scrollbar-width: thin; scrollbar-color: rgb(var(--border)) transparent; padding: 1px 2px 4px 0; gap: 8px; }
	.filter-choice:focus-visible, .catalog-provider-row button:focus-visible { outline: 2px solid rgb(var(--brand-action)); outline-offset: 2px; }
	:global(html.has-custom-wallpaper) .catalog-provider-row button[aria-pressed='true'],
	:global(html.has-custom-wallpaper) .filter-choice[aria-pressed='true'] { background-color: color-mix(in srgb, rgb(var(--brand-500)) 16%, rgb(var(--bg-elevated))) !important; }
	.filter-help { margin-top: 10px; padding-top: 9px; border-top: 1px solid rgb(var(--border)); color: rgb(var(--fg-muted)); font-size: 10px; line-height: 1.5; }

	.filter-heading { margin-bottom: 9px; color: rgb(var(--fg)); font-size: 14px; font-weight: 650; }
	.filter-pill { display: inline-flex; align-items: stretch; overflow: hidden; border: 1px solid rgb(var(--border)); border-radius: 8px; background: rgb(var(--bg-subtle)); color: rgb(var(--fg-muted)); transition: border-color 140ms ease, background-color 140ms ease, color 140ms ease; }
	.filter-pill:hover { border-color: rgb(var(--border-strong)); color: rgb(var(--fg)); }
	.filter-pill--included { border-color: rgb(var(--brand-400) / .55); background: rgb(var(--brand-500) / .15); color: rgb(var(--brand-400)); }
	.filter-pill--excluded { border-color: rgb(var(--danger) / .5); background: rgb(var(--danger) / .1); color: rgb(var(--danger)); }
	.filter-pill-main { display: inline-flex; align-items: center; gap: 7px; min-height: 38px; padding: 7px 4px 7px 12px; font-size: 12.5px; font-weight: 600; cursor: pointer; }
	.filter-pill-exclude { display: grid; place-items: center; width: 32px; color: rgb(var(--fg-subtle)); cursor: pointer; transition: color 140ms ease, background-color 140ms ease; }
	.filter-pill-exclude:hover { color: rgb(var(--danger)); background: rgb(var(--danger) / .12); }
	.filter-pill--excluded .filter-pill-exclude { color: rgb(var(--danger)); }
	.filter-pill-main:focus-visible, .filter-pill-exclude:focus-visible, .filter-chip:focus-visible { outline: 2px solid rgb(var(--brand-action)); outline-offset: -2px; }
	.filter-chip { display: inline-flex; align-items: center; gap: 7px; min-height: 38px; padding: 7px 13px; border: 1px solid rgb(var(--border)); border-radius: 8px; background: rgb(var(--bg-subtle)); color: rgb(var(--fg-muted)); font-size: 12.5px; font-weight: 600; cursor: pointer; transition: border-color 150ms ease, background-color 150ms ease, color 150ms ease, transform 120ms ease; }
	.filter-chip:active { transform: scale(.97); }
	.filter-chip:hover { border-color: rgb(var(--border-strong)); color: rgb(var(--fg)); }
	.filter-chip--included { border-color: rgb(var(--brand-400) / .55); background: rgb(var(--brand-500) / .15); color: rgb(var(--brand-400)); }
	@media (prefers-reduced-motion: reduce) {
		.filter-chip, .filter-pill, .catalog-provider-row button { transition: none; }
		.filter-chip:active { transform: none; }
	}
</style>
