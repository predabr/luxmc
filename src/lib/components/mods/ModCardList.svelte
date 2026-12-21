<script lang="ts">
import { translateUi as uiText, currentUiLocale } from "$lib/i18n/useTranslation.svelte";
	import { Download, Loader2, Check, PackagePlus, Heart, Info, RefreshCw, Plus, ExternalLink, Clock } from "lucide-svelte";
	import LazyImage from "$lib/components/ui/LazyImage.svelte";
	import { button } from "$lib/components/ui/button";
	import SourceBadge from "./SourceBadge.svelte";
	import CatalogTag from "./CatalogTag.svelte";
	import type { ModSearchResultItem } from "$lib/api";
	import { catalogReveal } from '$lib/actions/catalogReveal';
	import { favorites } from '$lib/stores/favorites.svelte';
	import { pointerDrag } from '$lib/actions/pointerDrag';
	import { latestMinecraftVersion } from '$lib/utils/catalogGallery';
	import { popularityLabelKey } from '$lib/utils/contentSource';

	let {
		item,
		isInstalling = false,
		isInstalled = false,
		updateAvailable = false,
		isUpdating = false,
		contentType = "Mod",
		cardSize = "grid",
		featured = false,
		onOpenDetails,
		onInstall,
		onUpdate,
		interactive = false,
		isDragging = false,
		isDropTarget = false,
		catalogItemId,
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
		featured?: boolean;
		onOpenDetails: (item: ModSearchResultItem) => void;
		onInstall: (item: ModSearchResultItem) => void;
		onUpdate?: (item: ModSearchResultItem) => void;
		interactive?: boolean;
		isDragging?: boolean;
		isDropTarget?: boolean;
		catalogItemId?: string;
		onCatalogDragStart?: () => void;
		onCatalogDragOver?: (targetId: string | null) => void;
		onCatalogDrop?: (targetId: string | null) => void;
		onCatalogDragEnd?: () => void;
		onCatalogReorderKeydown?: (event: KeyboardEvent) => void;
	} = $props();

	function formatCount(n: number): string {
		if (n >= 100_000) return new Intl.NumberFormat("en", { notation: "compact", maximumFractionDigits: 2 }).format(n);
		return new Intl.NumberFormat(currentUiLocale()).format(n);
	}

	function formatFollowers(n: number): string {
		return new Intl.NumberFormat(currentUiLocale()).format(n);
	}

	const LOADER_IDS = ["fabric", "forge", "neoforge", "quilt"];
	const LOADER_LABELS: Record<string, string> = { fabric: "Fabric", forge: "Forge", neoforge: "NeoForge", quilt: "Quilt" };
	const GENERIC_TAGS = ["modpack", "mod", "resourcepack", "resource-pack", "datapack", "data-pack", "shader", "world"];
	function tagLabel(category: string): string {
		const translated = uiText(`catalogFilters.categories.${category}`);
		return translated.startsWith("catalogFilters.") ? category : translated;
	}
	const loaders = $derived([...new Set(item.categories.filter(category => LOADER_IDS.includes(category.toLowerCase())))]);
	const allTagCategories = $derived([...new Set(item.categories.filter(category => !LOADER_IDS.includes(category.toLowerCase()) && !GENERIC_TAGS.includes(category.toLowerCase())))]);
	const tagCategories = $derived(allTagCategories.slice(0, 3));
	const hiddenTagCount = $derived(Math.max(0, allTagCategories.length - tagCategories.length) + Math.max(0, loaders.length - 1));
	const isModpack = $derived(contentType === "Modpack");
	const isFavorite = $derived(favorites.has(item.source, item.sourceId));
	const latest = $derived(latestMinecraftVersion(item.versions));

	const envLabel = $derived.by(() => {
		const client = item.clientSide === "required" || item.clientSide === "optional";
		const server = item.serverSide === "required" || item.serverSide === "optional";
		if (client && server) return uiText("catalogFilters.environment.clientAndServer");
		if (client) return uiText("catalogFilters.environment.client");
		if (server) return uiText("catalogFilters.environment.server");
		return null;
	});

	const envKey = $derived(envLabel === uiText("catalogFilters.environment.clientAndServer") ? "both" : envLabel === uiText("catalogFilters.environment.server") ? "server" : "client");

	const sourceUrl = $derived.by(() => {
		if (!item.slug) return null;
		if (item.source === "modrinth") {
			const kind: Record<string, string> = { "Modpack": "modpack", "Mod": "mod", "Resource Pack": "resourcepack", "Data Pack": "datapack", "Shader": "shader" };
			return kind[contentType] ? `https://modrinth.com/${kind[contentType]}/${item.slug}` : null;
		}
		if (item.source === "curseforge") {
			const kind: Record<string, string> = { "Modpack": "modpacks", "Mod": "mc-mods", "Resource Pack": "texture-packs", "Data Pack": "data-packs", "Shader": "shaders", "World": "worlds" };
			return kind[contentType] ? `https://www.curseforge.com/minecraft/${kind[contentType]}/${item.slug}` : null;
		}
		return null;
	});

	const updatedAgo = $derived.by(() => {
		if (!item.updatedAt) return null;
		const then = new Date(item.updatedAt).getTime();
		if (!Number.isFinite(then)) return null;
		const seconds = Math.max(0, Math.floor((Date.now() - then) / 1000));
		const units: Array<[Intl.RelativeTimeFormatUnit, number]> = [["year", 31_536_000], ["month", 2_592_000], ["week", 604_800], ["day", 86_400], ["hour", 3_600], ["minute", 60]];
		const format = new Intl.RelativeTimeFormat(currentUiLocale(), { numeric: "auto", style: "narrow" });
		for (const [unit, size] of units) {
			if (seconds >= size) return format.format(-Math.floor(seconds / size), unit);
		}
		return format.format(0, "minute");
	});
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
	data-catalog-item-id={catalogItemId}
	use:pointerDrag={{ enabled: interactive, targetSelector: '[data-catalog-item-id]', onStart: () => onCatalogDragStart?.(), onOver: (target) => onCatalogDragOver?.(target?.dataset.catalogItemId ?? null), onDrop: (target) => onCatalogDrop?.(target?.dataset.catalogItemId ?? null), onEnd: () => onCatalogDragEnd?.() }}
    aria-label={item.title}
    data-solid-surface
	class="catalog-card catalog-list-card group relative flex h-full items-start gap-6 overflow-hidden rounded-xl border border-border-strong bg-bg-elevated {cardSize === 'compact' ? 'px-5 py-4' : 'px-6 py-5'} cursor-pointer transition-[border-color,transform] duration-150 hover:-translate-y-px hover:border-border-strong {interactive ? 'cursor-grab active:cursor-grabbing' : ''} {isDropTarget ? 'ring-2 ring-brand-400/70' : ''}"
	class:catalog-item-dragging={isDragging}
	class:catalog-list-featured={featured}
>
	<div class="catalog-list-icon relative z-10 flex {cardSize === 'compact' ? 'h-[84px] w-[84px]' : 'h-[112px] w-[112px]'} shrink-0 self-center items-center justify-center overflow-hidden rounded-xl border border-border-strong bg-bg-subtle p-1">
		{#if item.iconUrl}
			<LazyImage src={item.iconUrl} alt={item.title} loading="eager" class="h-full w-full rounded-lg object-cover" fallback="/grass_block.png" />
		{:else}
			<PackagePlus class="h-9 w-9 text-brand-400" />
		{/if}
	</div>

	<div class="relative z-10 min-w-0 flex-1">
		<div class="flex min-w-0 items-center gap-2">
			<h3 title={item.title} class="min-w-0 truncate text-[20px] font-semibold leading-7 tracking-tight text-fg">
				<span>{item.title}</span>
			</h3>
			{#if item.author}<span class="shrink-0 truncate text-[13px] text-fg-muted">{uiText("catalogDesign.byAuthor", { author: item.author })}</span>{/if}
			<SourceBadge source={item.source} />
			{#if sourceUrl}
				<button
					type="button"
					class="relative z-10 grid h-6 w-6 shrink-0 cursor-pointer place-items-center rounded-sm text-fg-subtle transition-colors hover:text-fg"
					aria-label={`${item.title} — ${item.source}`}
					title={sourceUrl}
					onclick={(e) => { e.stopPropagation(); if (sourceUrl) void import("@tauri-apps/plugin-opener").then(m => m.openUrl(sourceUrl!)); }}
				>
					<ExternalLink class="h-3.5 w-3.5" />
				</button>
			{/if}
		</div>
		<p class="mt-1.5 line-clamp-2 min-h-[44px] text-sm leading-[1.55] text-fg-muted">{item.description}</p>
		{#if envLabel || loaders.length || tagCategories.length || latest}
			<div class="mt-3 flex h-[26px] flex-wrap gap-1.5 overflow-hidden">
				{#if envLabel}
					<CatalogTag label={envLabel} category={envKey} tone="environment" />
				{/if}
				{#each tagCategories as category (category)}
					<CatalogTag label={tagLabel(category)} {category} />
				{/each}
				{#each loaders.slice(0, 1) as loader (loader)}
					<CatalogTag label={LOADER_LABELS[loader.toLowerCase()] ?? loader} {loader} tone="loader" />
				{/each}
				{#if latest && !loaders.length}
					<CatalogTag label={`MC ${latest}`} tone="version" />
				{/if}
				{#if hiddenTagCount > 0}
					<CatalogTag label={`+${hiddenTagCount}`} tone="more" title={[...allTagCategories.slice(3), ...loaders.slice(1)].join(", ")} />
				{/if}
			</div>
		{/if}
	</div>

	<div class="relative z-10 flex min-w-[176px] shrink-0 flex-col items-end justify-between gap-2 self-stretch">
		<div class="flex items-center gap-1.5">
			<button
				type="button"
				class="grid h-11 w-10 shrink-0 cursor-pointer place-items-center rounded-lg transition-[background-color,color,transform] duration-150 active:scale-95 text-fg-muted transition-colors hover:bg-fg/[0.06] hover:text-danger"
				aria-pressed={isFavorite}
				aria-label={isFavorite ? uiText("catalogDesign.unfavorite", { title: item.title }) : uiText("catalogDesign.favorite", { title: item.title })}
				onclick={(e) => { e.stopPropagation(); favorites.toggle(item, contentType); }}
			>
				<Heart class="h-4 w-4 {isFavorite ? 'fill-danger text-danger' : ''}" />
			</button>
			<button
				type="button"
				class="grid h-11 w-10 shrink-0 cursor-pointer place-items-center rounded-lg transition-[background-color,color,transform] duration-150 active:scale-95 text-fg-muted transition-colors hover:bg-fg/[0.06] hover:text-fg"
				onclick={(e) => { e.stopPropagation(); onOpenDetails(item); }}
				aria-label={uiText("catalogDesign.details", { title: item.title })}
			>
				<Info class="h-4 w-4" />
			</button>
			{#if updateAvailable && isInstalled}
				<button type="button" class="grid h-11 w-10 shrink-0 cursor-pointer place-items-center rounded-lg transition-[background-color,color,transform] duration-150 active:scale-95 text-fg-muted transition-colors hover:bg-fg/[0.06] hover:text-fg" title={uiText("contentInstall.chooseAnotherTarget")} aria-label={uiText("contentInstall.chooseAnotherTarget")} onclick={(e) => { e.stopPropagation(); onInstall(item); }}>
					<Plus class="h-4 w-4" />
				</button>
			{/if}
			<button
				type="button"
				class={button({ variant: updateAvailable ? "primary" : isInstalled ? "secondary" : "brandOutline", size: "lg", class: "catalog-install relative z-10 min-w-[136px] shrink-0 justify-center px-6 text-[15px]" })}
				onclick={(e) => { e.stopPropagation(); updateAvailable ? onUpdate?.(item) : onInstall(item); }}
				disabled={isInstalling || isUpdating}
				aria-busy={isInstalling}
				aria-label={`${updateAvailable ? uiText("contentInstall.update") : isInstalled ? uiText("contentInstall.chooseAnotherTarget") : uiText("mods.install")}: ${item.title}`}
			>
				{#if isInstalling || isUpdating}<Loader2 class="h-[18px] w-[18px] animate-spin" />{uiText("ui.f4200333ccfd750e")}{:else if updateAvailable}<RefreshCw class="h-[18px] w-[18px]" />{uiText("contentInstall.update")}{:else if isInstalled}<Check class="h-[18px] w-[18px] text-success" />{uiText("contentInstall.chooseAnotherTarget")}{:else if isModpack}<Plus class="h-[18px] w-[18px]" />{uiText("catalogDesign.installPack")}{:else}<Plus class="h-[18px] w-[18px]" />{uiText("mods.install")}{/if}
			</button>
		</div>
		<div class="flex flex-col items-end gap-1.5">
			<div class="flex items-center justify-end gap-4 text-base font-semibold text-fg">
				{#if item.downloads > 0}
					<span class="inline-flex items-center gap-1.5 tabular-nums" title={uiText("mods.downloads")}><Download class="h-[18px] w-[18px] text-fg-muted" />{formatCount(item.downloads)}</span>
				{/if}
				{#if item.followers != null}
					<span class="inline-flex items-center gap-1.5 tabular-nums" title={uiText(popularityLabelKey(item.source))}><Heart class="h-[18px] w-[18px] text-fg-muted" aria-hidden="true" />{formatFollowers(item.followers)}</span>
				{/if}
			</div>
			{#if updatedAgo}
				<span class="inline-flex items-center gap-1.5 text-sm font-medium text-fg-muted" title={item.updatedAt ? new Date(item.updatedAt).toLocaleDateString(currentUiLocale()) : undefined}><Clock class="h-[18px] w-[18px]" />{updatedAgo}</span>
			{/if}
		</div>
	</div>
</div>

<style>
	.catalog-list-card { background-color: rgb(var(--bg-elevated)); backdrop-filter: none; box-shadow: none; }
	.catalog-list-icon { box-sizing: border-box; }
	.catalog-list-icon :global(img) { border-radius: 8px; }
	:global(html.has-custom-wallpaper) .catalog-list-card { background-color: rgb(var(--bg-elevated)) !important; backdrop-filter: none !important; }
	.catalog-list-card :global(.catalog-install.launcher-button--brand-outline) { background-color: color-mix(in srgb, rgb(var(--brand-500)) 12%, rgb(var(--bg-elevated))); }
	.catalog-list-card :global(.catalog-install.launcher-button--brand-outline:hover) { background-color: color-mix(in srgb, rgb(var(--brand-500)) 20%, rgb(var(--bg-elevated))); }
	.catalog-list-card :global(.catalog-install.launcher-button--secondary) { background-color: rgb(var(--bg-subtle)); }
	.catalog-list-card :global(.catalog-install.launcher-button--secondary:hover) { background-color: color-mix(in srgb, rgb(var(--fg)) 8%, rgb(var(--bg-subtle))); }
	.catalog-list-featured { border-color: rgb(var(--brand-500) / .28); }
	@media (prefers-reduced-motion: reduce) {
		.catalog-list-card { transition: none; }
		.catalog-list-card:hover { transform: none; }
	}
</style>
