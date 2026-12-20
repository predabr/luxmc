<script lang="ts">
	import InstanceCard from "./InstanceCard.svelte";
	import CatalogResults from "$lib/components/mods/CatalogResults.svelte";
	import type { Profile } from "$lib/stores/profiles.svelte";
	import { modpackUpdates } from "$lib/stores/modpackUpdates.svelte";
	import { useTranslation } from "$lib/i18n/useTranslation.svelte";

	const { t } = useTranslation();
	let container = $state<HTMLDivElement | null>(null);
	let containerWidth = $state(0);
	const enteredIds = new Set<string>();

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

	const columns = $derived(
		viewMode === "list" ? 1 : Math.max(1, Math.min(5, Math.floor((containerWidth + 16) / 304) || 1))
	);
	const cardWidth = $derived(
		columns > 0 && containerWidth > 0 ? (containerWidth - (columns - 1) * 16) / columns : 304
	);
	const gridRowHeight = $derived(Math.ceil((cardWidth - 24) * 0.625 + 196));
	const listRowHeight = $derived(
		instances.some((p) => modpackUpdates.forProfile(p.id)?.info?.hasUpdate) ? 168 : 128
	);

	$effect(() => {
		const element = container;
		if (!element) return;
		const update = () => {
			containerWidth = element.clientWidth;
		};
		update();
		const observer = new ResizeObserver(update);
		observer.observe(element);
		return () => observer.disconnect();
	});

	function claimEntry(id: string): boolean {
		if (enteredIds.has(id)) return false;
		queueMicrotask(() => enteredIds.add(id));
		return true;
	}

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
		entryIndex={instances.indexOf(p)}
		animateEntry={claimEntry(p.id)}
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
	<div
		data-solid-surface
		class="flex flex-col items-center gap-3 rounded-[18px] border border-dashed border-border bg-bg-elevated px-6 py-16 text-center"
	>
		<div class="relative mb-1">
			<div class="mc-creeper-face h-14 w-14"></div>
		</div>
		<p class="max-w-md text-sm font-medium text-fg-muted">
			{#if searchQuery}
				{t("instances.noInstancesMatch", { query: searchQuery })}
			{:else}
				{t("instances.createFirst")}
			{/if}
		</p>
	</div>
{:else}
	<div bind:this={container} class="w-full">
		<CatalogResults
			items={instances}
			columns={viewMode === "grid" ? columns : 1}
			layout={viewMode === "grid" ? "grid" : "rows"}
			rowHeight={gridRowHeight}
			{listRowHeight}
		>
			{#snippet children(p)}
				{@render instanceCard(p, viewMode)}
			{/snippet}
		</CatalogResults>
	</div>
{/if}
