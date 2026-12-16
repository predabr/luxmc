<script lang="ts">
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { Search, Check, Sparkles, X, Layers, Database } from "lucide-svelte";
	import { versionsCacheList } from "$lib/api/launch";

	type Version = {
		id: string;
		versionType: string;
		releaseTime: string;
	};

	type Props = {
		versions: Version[];
		value: string;
		loading?: boolean;
		onlySupported?: boolean;
		onChange?: (id: string) => void;
	};

	let {
		versions = [],
		value = $bindable(""),
		loading = false,
		onlySupported = false,
		onChange
	}: Props = $props();

	let search = $state("");
	let cachedVersions = $state(new Map<string, { metadata: boolean; clientJar: boolean }>());
	let typeFilter = $state<"all" | "release" | "snapshot" | "old_beta" | "old_alpha">("release");
	$effect(() => {
		versions.length;
		let active = true;
		void versionsCacheList().then(entries => {
			if (active) cachedVersions = new Map(entries.map(entry => [entry.id, { metadata: entry.metadata, clientJar: entry.clientJar }]));
		}).catch(() => {
			if (active) cachedVersions = new Map();
		});
		return () => { active = false; };
	});
	const activeFilter = $derived(
		onlySupported && !versions.some((version) => version.versionType === typeFilter) ? "all" : typeFilter
	);

	const filtered = $derived(
		versions
			.filter((v) => (activeFilter === "all" ? true : v.versionType === activeFilter))
			.filter((v) => (search.trim() ? v.id.toLowerCase().includes(search.trim().toLowerCase()) : true))
			.toSorted((a, b) => b.releaseTime.localeCompare(a.releaseTime))
	);

	function pick(id: string) {
		value = id;
		onChange?.(id);
	}

	const filterTabs = [
		{ id: "release", label: uiText("ui.1a6f7cae06cc1fc9") },
		{ id: "all", label: uiText("instances.groupAll") },
		{ id: "snapshot", label: uiText("ui.f187f78e07efb26e") },
		{ id: "old_beta", label: uiText("ui.4d1cbbcdc56bb30d") },
		{ id: "old_alpha", label: uiText("instances.oldAlphas") }
	] as const;

	const latestRelease = $derived(
		versions
			.filter((version) => version.versionType === "release")
			.toSorted((a, b) => b.releaseTime.localeCompare(a.releaseTime))[0]?.id
	);

	const popularVersions = $derived(
		[
			{ id: latestRelease || "", label: latestRelease || uiText("common.loading"), tag: "Mais recente" },
			{ id: "1.20.1", label: uiText("ui.774e064308df6c12"), tag: "Modpacks" },
			{ id: "1.16.5", label: uiText("ui.7d92573f62b0facb"), tag: "Forge" },
			{ id: "1.8.9", label: uiText("ui.397b98314838406b"), tag: "PvP" }
		].filter((version) => versions.some((candidate) => candidate.id === version.id))
	);

	function typeBadge(kind: string) {
		if (kind === "release") return { label: "Release", tone: "text-success" };
		if (kind === "snapshot") return { label: "Snapshot", tone: "text-warning" };
		return { label: "Beta", tone: "text-amethyst-400" };
	}
</script>

<div class="version-deck min-w-0 select-none overflow-hidden rounded-md border border-fg/12 bg-bg-subtle/55">
	<div class="flex flex-col gap-2.5 border-b border-fg/10 bg-bg-elevated/70 p-3 sm:flex-row sm:items-center">
		<div class="relative min-w-0 flex-1">
			<Search class="pointer-events-none absolute left-3 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-fg-subtle" />
			<input
				type="text"
				placeholder={uiText("ui.904237f8de88ff52")}
				bind:value={search}
				aria-label={uiText("ui.904237f8de88ff52")}
				class="h-9 w-full rounded-sm border border-fg/12 bg-bg/80 pl-9 pr-8 text-xs font-medium text-fg outline-none placeholder:text-fg-subtle transition-colors focus:border-brand-400/70 focus:bg-bg"
			/>
			{#if search}
				<button
					type="button"
					class="absolute right-2 top-1/2 grid h-6 w-6 -translate-y-1/2 cursor-pointer place-items-center rounded-xs text-fg-subtle transition-colors hover:bg-fg/10 hover:text-fg"
					onclick={() => (search = "")}
					aria-label={uiText("statusBanner.dismiss")}
				>
					<X class="h-3.5 w-3.5" />
				</button>
			{/if}
		</div>

		<div
			class="version-filters grid shrink-0 grid-cols-5 gap-1 rounded-sm border border-fg/12 bg-bg/70 p-1"
			role="group"
			aria-label={uiText("ui.be772845450077f0")}
		>
			{#each filterTabs as tab}
				{@const active = activeFilter === tab.id}
				<button
					type="button"
					aria-pressed={active}
					class:selection-control={active}
					class="version-filter min-w-0 cursor-pointer rounded-xs px-2.5 py-1.5 text-[11px] font-semibold transition-all {active
						? 'bg-brand-500 text-brand-foreground shadow-sm'
						: 'text-fg-muted hover:bg-fg/6 hover:text-fg'}"
					onclick={() => {
						typeFilter = tab.id;
					}}
				>
					<span>{tab.label}</span>
				</button>
			{/each}
		</div>
	</div>

	<div class="flex flex-wrap items-center justify-between gap-2 border-b border-fg/[0.08] px-3 py-2.5">
		<div class="flex flex-wrap items-center gap-1.5">
			<span class="mr-0.5 inline-flex items-center gap-1 text-[10px] font-bold uppercase tracking-[0.14em] text-fg-subtle">
				<Sparkles class="h-3 w-3 text-brand-400" />
				{uiText("ui.59a8433c136ff3f5")}
			</span>
			{#each popularVersions as pop}
				{@const active = value === pop.id}
				<button
					type="button"
					class="inline-flex cursor-pointer items-center gap-1.5 rounded-xs border px-2.5 py-1 text-[11px] font-semibold transition-all {active
						? 'border-brand-400/70 bg-brand-500/18 text-brand-300'
						: 'border-fg/12 bg-bg-elevated/85 text-fg-muted hover:border-fg/25 hover:text-fg'}"
					onclick={() => pick(pop.id)}
				>
					<span class="font-mono">{pop.label}</span>
					<span class="text-[10px] font-normal opacity-65">{pop.tag}</span>
				</button>
			{/each}
		</div>

		<div class="flex items-center gap-2 text-[11px] text-fg-subtle">
			<span class="inline-flex items-center gap-1 font-medium">
				<Layers class="h-3 w-3 text-brand-400" />
				<span class="font-mono font-bold text-fg">
					{value || (loading ? uiText("app.loading") : uiText("ui.a7114af0c26462f5"))}
				</span>
			</span>
			<span aria-hidden="true" class="opacity-30">·</span>
			<span class="tabular-nums">{filtered.length} {uiText("ui.f8e2c7ea1fb757ee")}</span>
		</div>
	</div>

	<div class="p-2.5">
		<div class="version-grid custom-scrollbar grid gap-1.5 overflow-y-auto">
			{#if loading}
				<div class="col-span-full flex items-center justify-center gap-2 py-8 text-xs text-fg-muted">
					<div class="h-4 w-4 animate-spin rounded-full border-2 border-brand-400 border-t-transparent"></div>
					{uiText("ui.09d2e14e0489a66b")}
				</div>
			{:else if filtered.length === 0}
				<div class="col-span-full py-8 text-center text-xs text-fg-muted">
					{uiText("ui.d3b77524e66dab9d")}{search}".
				</div>
			{:else}
				{#each filtered as v (v.id)}
					{@const isSelected = value === v.id}
					{@const meta = typeBadge(v.versionType)}
					{@const cache = cachedVersions.get(v.id)}
					<button
						type="button"
						class="version-option group relative flex min-w-0 cursor-pointer items-center justify-between gap-2 rounded-sm border px-3 py-2.5 text-left {isSelected
							? 'is-selected border-brand-400/80 bg-brand-500/20 shadow-[inset_0_1px_0_rgb(var(--brand-300)/0.22)]'
							: 'border-fg/[0.09] bg-bg-elevated/75 hover:border-fg/22 hover:bg-bg-elevated'}"
						aria-pressed={isSelected}
						class:selection-control={isSelected}
						onclick={() => pick(v.id)}
					>
						<div class="min-w-0">
							<span class="version-label block font-mono text-xs font-bold tracking-tight {isSelected ? 'text-fg' : 'text-fg/90 group-hover:text-fg'}">
								{v.id}
							</span>
							<div class="mt-0.5 flex flex-wrap items-center gap-1.5">
								<span class="text-[10px] font-semibold uppercase tracking-wider {isSelected ? 'text-brand-300' : meta.tone} opacity-80">{meta.label}</span>
								{#if cache?.metadata || cache?.clientJar}
									<span class="inline-flex items-center gap-1 text-[9px] font-semibold text-success" title={`${cache.metadata ? uiText("health.versionMetadata") : ""}${cache.metadata && cache.clientJar ? " · " : ""}${cache.clientJar ? uiText("health.clientJar") : ""}`}>
										<Database class="h-2.5 w-2.5" />
										{#if cache.metadata}<span>JSON</span>{/if}{#if cache.clientJar}<span>JAR</span>{/if}
									</span>
								{/if}
							</div>
						</div>
						{#if isSelected}
							<span class="grid h-5 w-5 shrink-0 place-items-center rounded-xs bg-brand-500 text-brand-foreground shadow-sm">
								<Check class="h-3 w-3 stroke-[3]" />
							</span>
						{/if}
					</button>
				{/each}
			{/if}
		</div>
	</div>
</div>

<style>
	.version-grid {
		grid-template-columns: repeat(auto-fill, minmax(min(126px, 100%), 1fr));
		max-height: 224px;
		padding: 2px 4px 4px 2px;
		scrollbar-gutter: stable;
	}
	.version-option {
		min-height: 52px;
		transition: border-color 150ms ease, background-color 150ms ease, translate 180ms cubic-bezier(0.16, 1, 0.3, 1);
	}
	.version-option:hover {
		translate: 0 -1px;
	}
	.version-label {
		overflow-wrap: anywhere;
		line-height: 1.25;
	}
	.version-filter[aria-pressed="true"] {
		background-color: rgb(var(--brand-action)) !important;
		color: rgb(var(--brand-foreground)) !important;
	}
	.version-filter[aria-pressed="true"] > span {
		color: rgb(var(--brand-foreground)) !important;
	}
	.version-filter:focus-visible,
	.version-option:focus-visible {
		outline: 2px solid rgb(var(--brand-400));
		outline-offset: 2px;
	}
	:global(html.no-ui-motion) .version-option,
	:global(html.no-anim) .version-option {
		transition: none;
		translate: none;
	}
	@media (prefers-reduced-motion: reduce) {
		:global(html:not(.force-ui-motion)) .version-option {
			transition: none;
			translate: none;
		}
	}
</style>
