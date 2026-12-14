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

<div
	data-solid-surface
	class="flex flex-wrap items-center gap-2 rounded-[12px] border border-fg/[0.08] bg-bg-elevated p-2 shadow-[0_4px_16px_rgb(0_0_0/0.24)]"
>
	<div class="relative min-w-52 flex-1">
		<Search class="pointer-events-none absolute left-3 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-fg-subtle" />
		<input
			bind:this={searchInput}
			class="h-9 w-full rounded-[9px] border border-fg/[0.08] bg-bg pl-9 pr-8 text-xs font-medium text-fg outline-none placeholder:text-fg-subtle transition-colors duration-150 hover:border-fg/15 focus:border-brand-400/50"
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
				class="absolute right-2 top-1/2 grid h-5 w-5 -translate-y-1/2 cursor-pointer place-items-center rounded-[6px] text-fg-subtle transition-colors hover:bg-fg/10 hover:text-fg"
			>
				<X class="h-3 w-3" />
			</button>
		{/if}
	</div>

	<div class="relative flex h-9 items-center gap-1.5 rounded-[9px] border border-fg/[0.08] bg-bg pl-3 pr-7 transition-colors duration-150 hover:border-fg/15">
		<ArrowUpDown class="pointer-events-none h-3.5 w-3.5 shrink-0 text-fg-muted" />
		<select
			aria-label={t("instances.sortBy")}
			class="cursor-pointer appearance-none border-0 bg-transparent pr-1 text-xs font-semibold text-fg outline-none"
			bind:value={sortBy}
			onchange={() => onSortChange?.(sortBy)}
		>
			<option value="name" class="bg-bg-elevated">{t("instances.sortName")}</option>
			<option value="version" class="bg-bg-elevated">{t("instances.sortVersion")}</option>
			<option value="date" class="bg-bg-elevated">{t("instances.sortDate")}</option>
			<option value="lastPlayed" class="bg-bg-elevated">{t("instances.sortLastPlayed")}</option>
		</select>
		<ChevronDown class="pointer-events-none absolute right-2.5 top-1/2 h-3 w-3 -translate-y-1/2 text-fg-subtle" />
	</div>

	<div class="relative flex h-9 items-center gap-1.5 rounded-[9px] border border-fg/[0.08] bg-bg pl-3 pr-7 transition-colors duration-150 hover:border-fg/15">
		<Eye class="pointer-events-none h-3.5 w-3.5 shrink-0 text-fg-muted" />
		<select
			aria-label={t("instances.filterGroup")}
			class="cursor-pointer appearance-none border-0 bg-transparent pr-1 text-xs font-semibold text-fg outline-none"
			bind:value={groupFilter}
			onchange={() => onGroupChange?.(groupFilter)}
		>
			{#each groups as g (g)}
				<option value={g} class="bg-bg-elevated">{getGroupLabel(g)}</option>
			{/each}
		</select>
		<ChevronDown class="pointer-events-none absolute right-2.5 top-1/2 h-3 w-3 -translate-y-1/2 text-fg-subtle" />
	</div>

	<div class="flex h-9 items-center gap-0.5 rounded-[9px] border border-fg/[0.08] bg-bg p-0.5">
		<button
			type="button"
			class="grid h-7 w-7 cursor-pointer place-items-center rounded-[7px] transition-colors duration-150 {viewMode === 'grid'
				? 'bg-brand-500/20 text-brand-300'
				: 'text-fg-subtle hover:bg-fg/5 hover:text-fg'}"
			onclick={() => {
				viewMode = "grid";
				onViewChange?.("grid");
			}}
			aria-label={t("instances.gridView")}
		>
			<LayoutGrid class="h-3.5 w-3.5" />
		</button>
		<button
			type="button"
			class="grid h-7 w-7 cursor-pointer place-items-center rounded-[7px] transition-colors duration-150 {viewMode === 'list'
				? 'bg-brand-500/20 text-brand-300'
				: 'text-fg-subtle hover:bg-fg/5 hover:text-fg'}"
			onclick={() => {
				viewMode = "list";
				onViewChange?.("list");
			}}
			aria-label={t("instances.listView")}
		>
			<List class="h-3.5 w-3.5" />
		</button>
	</div>
</div>
