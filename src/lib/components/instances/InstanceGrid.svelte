<script lang="ts">
	import InstanceCard from "./InstanceCard.svelte";
	import CatalogResults from "$lib/components/mods/CatalogResults.svelte";
	import type { Profile } from "$lib/stores/profiles.svelte";
	import { useTranslation } from "$lib/i18n/useTranslation.svelte";

	const { t } = useTranslation();
	let container = $state<HTMLDivElement | null>(null);
	let columns = $state(1);

	$effect(() => {
		const element = container;
		const mode = viewMode;
		if (!element) return;
		const update = () => {
			columns = mode === "list" ? 1 : element.clientWidth >= 1024 ? 3 : element.clientWidth >= 640 ? 2 : 1;
		};
		update();
		const observer = new ResizeObserver(update);
		observer.observe(element);
		return () => observer.disconnect();
	});

	interface Props {
		instances: Profile[];
		viewMode?: "grid" | "list";
		searchQuery?: string;
		selectionMode?: boolean;
		selectedIds?: Set<string>;
		instanceColors?: Record<string, string>;
		launchingInstanceId?: string | null;
		navigatingInstanceId?: string | null;
		colorOptions?: Array<{ value: string; color: string }>;
		getIconSrc: (icon?: string) => string;
		formatTimeAgo: (ts: number) => string;
		formatBytes: (bytes: number) => string;
		activeId?: string | null;
		onSelect?: (id: string) => void;
		onToggleSelect?: (id: string) => void;
		onQuickPlay?: (p: Profile) => void;
		onEdit?: (p: Profile) => void;
		onOpenFolder?: (id: string) => void;
		onDelete?: (p: Profile) => void;
		onDuplicate?: (id: string) => void;
		onScreenshots?: (id: string) => void;
		onNotes?: (id: string) => void;
		onHealthCheck?: (id: string) => void;
	}

	let {
		instances,
		viewMode = "grid",
		searchQuery = "",
		selectionMode = false,
		selectedIds = new Set(),
		instanceColors = {},
		launchingInstanceId = null,
		navigatingInstanceId = null,
		colorOptions = [],
		getIconSrc,
		formatTimeAgo,
		formatBytes,
		activeId = null,
		onSelect,
		onToggleSelect,
		onQuickPlay,
		onEdit,
		onOpenFolder,
		onDelete,
		onDuplicate,
		onScreenshots,
		onNotes,
		onHealthCheck
	}: Props = $props();
</script>

{#snippet instanceCard(p: Profile, mode: "grid" | "list")}
	<InstanceCard
		profile={p}
		isActive={activeId === p.id}
		tagColor={instanceColors[p.id]}
		{colorOptions}
		{getIconSrc}
		{formatTimeAgo}
		{formatBytes}
		{selectionMode}
		isSelected={selectedIds.has(p.id)}
		{launchingInstanceId}
		{navigatingInstanceId}
		{onSelect}
		{onToggleSelect}
		{onQuickPlay}
		{onEdit}
		{onOpenFolder}
		{onDelete}
		{onDuplicate}
		{onScreenshots}
		{onNotes}
		{onHealthCheck}
		viewMode={mode}
	/>
{/snippet}

{#if instances.length === 0}
	<div class="flex flex-col items-center gap-3 rounded-md border border-dashed border-fg/14 bg-bg/35 py-12 text-center">
		<div class="relative mb-1">
			<div class="mc-creeper-face h-14 w-14"></div>
		</div>
		<p class="text-sm font-medium text-fg-muted">
			{#if searchQuery}
				{t("instances.noInstancesMatch", { query: searchQuery })}
			{:else}
				{t("instances.createFirst")}
			{/if}
		</p>
	</div>
{:else}
	<div bind:this={container} class="w-full">
		<CatalogResults items={instances} columns={viewMode === "grid" ? columns : 1} layout={viewMode === "grid" ? "grid" : "rows"} rowHeight={340} listRowHeight={128}>
			{#snippet children(p)}
				{@render instanceCard(p, viewMode)}
			{/snippet}
		</CatalogResults>
	</div>
{/if}
