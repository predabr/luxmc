<script lang="ts">
import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { Download, Loader2, Check, PackagePlus, Heart, Info, RefreshCw, Plus } from "lucide-svelte";
	import LazyImage from "$lib/components/ui/LazyImage.svelte";
	import { button } from "$lib/components/ui/button";
	import SourceBadge from "./SourceBadge.svelte";
	import LoaderBadge from "$lib/components/instances/LoaderBadge.svelte";
	import type { ModSearchResultItem } from "$lib/api";
	import { catalogReveal } from '$lib/actions/catalogReveal';
	import { favorites } from '$lib/stores/favorites.svelte';
	import { latestMinecraftVersion } from '$lib/utils/catalogGallery';

	let {
		item,
		isInstalling = false,
		isInstalled = false,
		updateAvailable = false,
		isUpdating = false,
		contentType = "Mod",
		cardSize = "grid",
		onOpenDetails,
		onInstall,
		onUpdate,
		interactive = false,
		isDragging = false,
		onCatalogDragStart,
		onCatalogDragOver,
		onCatalogDrop,
		onCatalogDragEnd,
		onCatalogReorderKeydown
	}: {
		item: ModSearchResultItem;
		isInstalling?: boolean;
		isInstalled?: boolean;
		updateAvailable?: boolean;
		isUpdating?: boolean;
		contentType?: string;
		cardSize?: "grid" | "compact" | "large" | "interactive";
		onOpenDetails: (item: ModSearchResultItem) => void;
		onInstall: (item: ModSearchResultItem) => void;
		onUpdate?: (item: ModSearchResultItem) => void;
		interactive?: boolean;
		isDragging?: boolean;
		onCatalogDragStart?: (event: DragEvent) => void;
		onCatalogDragOver?: (event: DragEvent) => void;
		onCatalogDrop?: (event: DragEvent) => void;
		onCatalogDragEnd?: () => void;
		onCatalogReorderKeydown?: (event: KeyboardEvent) => void;
	} = $props();

	function formatDownloads(n: number): string {
		if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
		if (n >= 1_000) return `${(n / 1_000).toFixed(1)}K`;
		return n.toString();
	}

	const loaders = $derived(item.categories.filter(category => ["fabric", "forge", "neoforge", "quilt"].includes(category.toLowerCase())));
	const isModpack = $derived(contentType === "Modpack");
	const isFavorite = $derived(favorites.has(item.source, item.sourceId));
	const latest = $derived(latestMinecraftVersion(item.versions));
</script>

<div
    use:catalogReveal={`${item.source}:${item.sourceId}`}
    role="button"
    tabindex="0"
    onclick={() => onOpenDetails(item)}
    onkeydown={(e) => {
		if (e.target === e.currentTarget && (e.key === "Enter" || e.key === " ")) { e.preventDefault(); onOpenDetails(item); }
		onCatalogReorderKeydown?.(e);
	}}
	draggable={interactive}
	ondragstart={onCatalogDragStart}
	ondragover={onCatalogDragOver}
	ondrop={onCatalogDrop}
	ondragend={onCatalogDragEnd}
    aria-label={item.title}
    class="catalog-card catalog-list-card group relative flex h-full items-center gap-3.5 overflow-hidden rounded-md border border-border bg-bg-elevated px-4 {cardSize === 'compact' ? 'py-2.5' : 'py-3'} cursor-pointer transition-[border-color,box-shadow,background-color] duration-150 hover:border-brand-400/40 hover:shadow-elevated {interactive ? 'cursor-grab active:cursor-grabbing' : ''}"
	class:catalog-item-dragging={isDragging}
>
	<div class="flex shrink-0 items-center gap-2.5">
		<button
			type="button"
			class="relative z-10 grid h-8 w-8 shrink-0 cursor-pointer place-items-center rounded-sm border border-fg/20 bg-bg-elevated/85 text-fg-muted transition-colors hover:border-danger/45 hover:text-danger"
			aria-pressed={isFavorite}
			aria-label={isFavorite ? `Remover dos favoritos: ${item.title}` : `Favoritar: ${item.title}`}
			onclick={(e) => { e.stopPropagation(); favorites.toggle(item, contentType); }}
		>
			<Heart class="h-4 w-4 {isFavorite ? 'fill-danger text-danger' : ''}" />
		</button>
		<div class="flex h-12 w-12 shrink-0 items-center justify-center overflow-hidden rounded-[12px] border border-fg/12 bg-bg-subtle">
			{#if item.iconUrl}
				<LazyImage src={item.iconUrl} alt={item.title} loading="eager" class="h-full w-full object-cover" fallback="/grass_block.png" />
			{:else}
				<PackagePlus class="h-6 w-6 text-brand-400" />
			{/if}
		</div>
	</div>

	<div class="min-w-0 flex-1">
		<div class="flex min-w-0 items-center gap-2">
			<h3 title={item.title} class="min-w-0 truncate text-[15px] font-bold tracking-tight text-fg group-hover:text-brand-400">
				<span>{item.title}</span>
			</h3>
			<SourceBadge source={item.source} />
		</div>
		<p class="mt-0.5 truncate text-xs text-fg-muted">{item.description}</p>
	</div>

	<div class="relative z-10 flex shrink-0 items-center gap-2.5">
		<div class="hidden flex-col items-end text-right text-xs md:flex">
			{#if item.downloads > 0}
				<span class="inline-flex items-center gap-1 rounded-xs border border-brand-400/25 bg-brand-500/10 px-2 py-0.5 font-mono text-xs font-bold text-brand-300">
					<Download class="h-3 w-3 text-brand-400" />
					{formatDownloads(item.downloads)}
				</span>
			{/if}
			<span class="{item.downloads > 0 ? 'mt-1' : ''} max-w-44 truncate text-[10px] text-fg-subtle">
				{item.author || item.slug}{#if latest} · MC {latest}{/if}
			</span>
		</div>

		{#if !isModpack && loaders.length}
			<div class="hidden items-center gap-1 xl:flex">
				{#each loaders.slice(0, 2) as loader}
					<LoaderBadge {loader} />
				{/each}
			</div>
		{/if}

		<button
			type="button"
			class="grid h-9 w-9 shrink-0 cursor-pointer place-items-center rounded-sm border border-fg/20 bg-fg/[0.08] text-fg/85 transition-colors hover:border-fg/35 hover:bg-fg/[0.14] hover:text-fg"
			onclick={(e) => { e.stopPropagation(); onOpenDetails(item); }}
			aria-label={`Detalhes: ${item.title}`}
		>
			<Info class="h-4 w-4" />
		</button>
		{#if updateAvailable && isInstalled}
			<button type="button" class="grid h-9 w-9 shrink-0 cursor-pointer place-items-center rounded-sm border border-fg/20 bg-fg/[0.08] text-fg/85 transition-colors hover:border-fg/35 hover:bg-fg/[0.14] hover:text-fg" title={uiText("contentInstall.chooseAnotherTarget")} aria-label={uiText("contentInstall.chooseAnotherTarget")} onclick={(e) => { e.stopPropagation(); onInstall(item); }}>
				<Plus class="h-4 w-4" />
			</button>
		{/if}

		<button
			type="button"
			class={button({ variant: updateAvailable ? "primary" : isInstalled ? "secondary" : "primary", size: "sm", class: "catalog-install relative z-10 shrink-0" })}
			onclick={(e) => { e.stopPropagation(); updateAvailable ? onUpdate?.(item) : onInstall(item); }}
			disabled={isInstalling || isUpdating}
			aria-busy={isInstalling}
			aria-label={`${updateAvailable ? uiText("contentInstall.update") : isInstalled ? uiText("contentInstall.chooseAnotherTarget") : uiText("mods.install")}: ${item.title}`}
		>
			{#if isInstalling || isUpdating}<Loader2 class="h-3.5 w-3.5 animate-spin" />{uiText("ui.f4200333ccfd750e")}{:else if updateAvailable}<RefreshCw class="h-3.5 w-3.5" />{uiText("contentInstall.update")}{:else if isInstalled}<Check class="h-3.5 w-3.5 text-success" />{uiText("contentInstall.chooseAnotherTarget")}{:else if isModpack}<PackagePlus class="h-3.5 w-3.5" />{uiText("catalogDesign.installPack")}{:else}<Download class="h-3.5 w-3.5" />{uiText("mods.install")}{/if}
		</button>
	</div>
</div>
