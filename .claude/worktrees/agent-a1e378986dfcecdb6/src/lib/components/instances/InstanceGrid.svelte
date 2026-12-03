<script lang="ts">
	import InstanceCard from "./InstanceCard.svelte";
	import type { Profile } from "$lib/stores/profiles.svelte";
	import { useTranslation } from "$lib/i18n/useTranslation.svelte";

	const { t } = useTranslation();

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
{:else if viewMode === "grid"}
	<div class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
		{#each instances as p (p.id)}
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
				viewMode="grid"
			/>
		{/each}
	</div>
{:else}
	<div class="flex flex-col gap-2.5">
		{#each instances as p (p.id)}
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
				viewMode="list"
			/>
		{/each}
	</div>
{/if}
