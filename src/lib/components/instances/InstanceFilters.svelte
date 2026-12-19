<script lang="ts">
	import {
		Search,
		ArrowUpDown,
		LayoutGrid,
		List,
		Eye,
		ChevronDown,
		X
	} from "lucide-svelte";
	import { useTranslation } from "$lib/i18n/useTranslation.svelte";

	const { t } = useTranslation();

	interface Props {
		searchQuery?: string;
		sortBy?: "name" | "version" | "date" | "lastPlayed";
		groupFilter?: string;
		viewMode?: "grid" | "list";
		groups?: string[];
		searchInput?: HTMLInputElement | null;
		onSearchChange?: (value: string) => void;
		onSortChange?: (value: string) => void;
		onGroupChange?: (value: string) => void;
		onViewChange?: (mode: "grid" | "list") => void;
	}

	let {
		searchQuery = $bindable(""),
		sortBy = $bindable("name"),
		groupFilter = $bindable("all"),
		viewMode = $bindable("grid"),
		groups = ["all", "Modded", "Vanilla", "Servers", "Favorites"],
		searchInput = $bindable(null),
		onSearchChange,
		onSortChange,
		onGroupChange,
		onViewChange
	}: Props = $props();

	function getGroupLabel(g: string): string {
		if (g === "all") return t("instances.groupAll");
		if (g === "Modded") return t("instances.groupModded");
		if (g === "Vanilla") return t("instances.groupVanilla");
		if (g === "Servers") return t("instances.groupServers");
		if (g === "Favorites") return t("instances.groupFavorites");
		return g;
	}
</script>

<div class="flex flex-wrap items-center gap-2.5">
	<div data-solid-surface class="relative h-11 min-w-60 flex-1">
		<Search class="pointer-events-none absolute left-3.5 top-1/2 h-[18px] w-[18px] -translate-y-1/2 text-fg-subtle" />
		<input
			bind:this={searchInput}
			class="h-11 w-full rounded-[10px] border border-border bg-bg-subtle pl-11 pr-11 text-sm text-fg outline-none transition-[border-color,box-shadow] duration-150 placeholder:text-fg-subtle hover:border-border-strong focus:border-brand-500/70 focus:ring-2 focus:ring-brand-400/30 motion-reduce:transition-none"
			placeholder={t("instances.searchPlaceholder")}
			bind:value={searchQuery}
			oninput={() => onSearchChange?.(searchQuery)}
		/>
		{#if searchQuery}
			<button
				type="button"
				onclick={() => {
					searchQuery = "";
					onSearchChange?.("");
				}}
				aria-label={t("instances.clearSearch")}
				class="absolute right-2 top-1/2 grid h-7 w-7 -translate-y-1/2 cursor-pointer place-items-center rounded-md text-fg-subtle transition-colors duration-150 hover:bg-fg/10 hover:text-fg focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70"
			>
				<X class="h-4 w-4" />
			</button>
		{/if}
	</div>

	<div
		data-solid-surface
		class="relative flex h-11 items-center gap-2 rounded-[10px] border border-border bg-bg-subtle pl-3.5 pr-9 transition-[border-color,box-shadow] duration-150 hover:border-border-strong focus-within:border-brand-500/70 focus-within:ring-2 focus-within:ring-brand-400/30 motion-reduce:transition-none"
	>
		<ArrowUpDown class="pointer-events-none h-[18px] w-[18px] shrink-0 text-fg-subtle" />
		<select
			aria-label={t("instances.sortBy")}
			class="h-full min-w-32 cursor-pointer appearance-none border-0 bg-transparent pr-1 text-sm font-medium text-fg outline-none"
			bind:value={sortBy}
			onchange={() => onSortChange?.(sortBy)}
		>
			<option value="name" class="bg-bg-elevated">{t("instances.sortName")}</option>
			<option value="version" class="bg-bg-elevated">{t("instances.sortVersion")}</option>
			<option value="date" class="bg-bg-elevated">{t("instances.sortDate")}</option>
			<option value="lastPlayed" class="bg-bg-elevated">{t("instances.sortLastPlayed")}</option>
		</select>
		<ChevronDown class="pointer-events-none absolute right-3 top-1/2 h-4 w-4 -translate-y-1/2 text-fg-subtle" />
	</div>

	<div
		data-solid-surface
		class="relative flex h-11 items-center gap-2 rounded-[10px] border border-border bg-bg-subtle pl-3.5 pr-9 transition-[border-color,box-shadow] duration-150 hover:border-border-strong focus-within:border-brand-500/70 focus-within:ring-2 focus-within:ring-brand-400/30 motion-reduce:transition-none"
	>
		<Eye class="pointer-events-none h-[18px] w-[18px] shrink-0 text-fg-subtle" />
		<select
			aria-label={t("instances.filterGroup")}
			class="h-full min-w-28 cursor-pointer appearance-none border-0 bg-transparent pr-1 text-sm font-medium text-fg outline-none"
			bind:value={groupFilter}
			onchange={() => onGroupChange?.(groupFilter)}
		>
			{#each groups as g (g)}
				<option value={g} class="bg-bg-elevated">{getGroupLabel(g)}</option>
			{/each}
		</select>
		<ChevronDown class="pointer-events-none absolute right-3 top-1/2 h-4 w-4 -translate-y-1/2 text-fg-subtle" />
	</div>

	<div data-solid-surface class="flex h-11 items-center gap-1 rounded-[10px] border border-border bg-bg-subtle p-1">
		<button
			type="button"
			aria-pressed={viewMode === "grid"}
			class="grid h-9 w-11 cursor-pointer place-items-center rounded-lg transition-[background-color,color,transform] duration-150 active:scale-[0.97] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 motion-reduce:transition-none {viewMode === 'grid'
				? 'bg-bg-elevated text-fg shadow-sm'
				: 'text-fg-muted hover:text-fg'}"
			onclick={() => {
				viewMode = "grid";
				onViewChange?.("grid");
			}}
			aria-label={t("instances.gridView")}
		>
			<LayoutGrid class="h-[18px] w-[18px]" />
		</button>
		<button
			type="button"
			aria-pressed={viewMode === "list"}
			class="grid h-9 w-11 cursor-pointer place-items-center rounded-lg transition-[background-color,color,transform] duration-150 active:scale-[0.97] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 motion-reduce:transition-none {viewMode === 'list'
				? 'bg-bg-elevated text-fg shadow-sm'
				: 'text-fg-muted hover:text-fg'}"
			onclick={() => {
				viewMode = "list";
				onViewChange?.("list");
			}}
			aria-label={t("instances.listView")}
		>
			<List class="h-[18px] w-[18px]" />
		</button>
	</div>
</div>
