<script lang="ts" module>
	let sharedArtworkObserver: IntersectionObserver | null = null;
	const artworkCallbacks = new Map<Element, () => void>();

	function observeSharedArtwork(node: Element, onVisible: () => void) {
		if (typeof IntersectionObserver === "undefined") {
			onVisible();
			return () => {};
		}
		if (!sharedArtworkObserver) {
			sharedArtworkObserver = new IntersectionObserver(
				(entries) => {
					for (const entry of entries) {
						if (!entry.isIntersecting) continue;
						const cb = artworkCallbacks.get(entry.target);
						if (cb) {
							artworkCallbacks.delete(entry.target);
							sharedArtworkObserver?.unobserve(entry.target);
							cb();
						}
					}
				},
				{ rootMargin: "200px" }
			);
		}
		artworkCallbacks.set(node, onVisible);
		sharedArtworkObserver.observe(node);
		return () => {
			artworkCallbacks.delete(node);
			sharedArtworkObserver?.unobserve(node);
		};
	}
</script>

<script lang="ts">
import { translateUi as uiText, currentUiLocale } from "$lib/i18n/useTranslation.svelte";
	import { Download, Users, Loader2, Check, Box, PackagePlus, Heart, Info, RefreshCw, Plus, Clock } from "lucide-svelte";
	import LazyImage from "$lib/components/ui/LazyImage.svelte";
	import SourceBadge from "./SourceBadge.svelte";
	import CatalogTag from "./CatalogTag.svelte";
    import LoaderBadge from "$lib/components/instances/LoaderBadge.svelte";
	import { button } from "$lib/components/ui/button";
	import type { ModSearchResultItem } from "$lib/api";
    import { catalogReveal } from '$lib/actions/catalogReveal';
	import { untrack } from 'svelte';
	import { catalogGallery, latestMinecraftVersion } from '$lib/utils/catalogGallery';
	import { favorites } from '$lib/stores/favorites.svelte';
	import { pointerDrag } from '$lib/actions/pointerDrag';

	let {
		item,
		isInstalling = false,
		isInstalled = false,
		updateAvailable = false,
		isUpdating = false,
		contentType = "Mod",
		presentation = "square",
		cardSize = "grid",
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
		presentation?: "square" | "row";
		cardSize?: "grid" | "compact" | "large" | "interactive";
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
	const loaders = $derived(item.categories.filter(category => ["fabric", "forge", "neoforge", "quilt"].includes(category.toLowerCase())));
	const downloads = $derived(new Intl.NumberFormat("en", { notation: "compact", maximumFractionDigits: 1 }).format(item.downloads));
	const isModpack = $derived(contentType === "Modpack");
    const latest = $derived(latestMinecraftVersion(item.versions));
	const isFavorite = $derived(favorites.has(item.source, item.sourceId));
	const followers = $derived(item.followers != null ? new Intl.NumberFormat(currentUiLocale()).format(item.followers) : null);
	const tagCategories = $derived([...new Set(item.categories.filter(category => !["fabric", "forge", "neoforge", "quilt", "modpack", "mod", "resourcepack", "resource-pack", "datapack", "data-pack", "shader", "world"].includes(category.toLowerCase())))].slice(0, 3));
	function tagLabel(category: string): string {
		const translated = uiText(`catalogFilters.categories.${category}`);
		return translated.startsWith("catalogFilters.") ? category : translated;
	}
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

	import { catalogBannerCandidates, projectLandscape } from "$lib/utils/curatedBanners";
	import { popularityLabelKey } from "$lib/utils/contentSource";

	let bannerAttempt = $state(0);
    let bannerLoaded = $state(false);
    let bannerAspect = $state(16 / 9);
	let galleryUrls = $state<string[]>([]);
	let galleryRequested = '';
	let nearViewport = $state(false);
	const artworkKey = $derived(`${item.source}:${item.sourceId}:${item.bannerUrl}:${item.iconUrl}`);

	type CoverHandlers = { onLoad: (image: HTMLImageElement) => void; onError: () => void };

	function coverEvents(node: HTMLImageElement, handlers: CoverHandlers) {
		let current = handlers;
		const handleLoad = () => current.onLoad(node);
		const handleError = () => current.onError();
		node.addEventListener('load', handleLoad);
		node.addEventListener('error', handleError);
		return {
			update(next: CoverHandlers) { current = next; },
			destroy() {
				node.removeEventListener('load', handleLoad);
				node.removeEventListener('error', handleError);
			}
		};
	}

	function handleCoverLoad(image: HTMLImageElement) {
		bannerAspect = image.naturalWidth / Math.max(1, image.naturalHeight);
		const isIcon = image.getAttribute('src') === item.iconUrl;
		const needsBetterBanner = isModpack && !isIcon && (image.naturalWidth < 480 || bannerAspect <= 1.2 || bannerAspect >= 4);
		if (needsBetterBanner && bannerAttempt + 1 < bannerCandidates.length) {
			bannerAttempt += 1;
			bannerLoaded = false;
			return;
		}
		bannerLoaded = true;
		if (!isIcon && !logoArtwork && image.naturalWidth < image.clientWidth) requestGallery(true);
	}

	function handleCoverError() {
		bannerAttempt += 1;
		requestGallery(true);
	}


	$effect(() => {
		artworkKey;
		bannerAttempt = 0;
		galleryUrls = [];
		galleryRequested = '';
	});
	function observeArtwork(node: HTMLElement) {
		const stop = observeSharedArtwork(node, () => {
			nearViewport = true;
		});
		return { destroy: stop };
	}

	const bannerCandidates = $derived(catalogBannerCandidates({ ...item, galleryUrls }));
	const candidateBanner = $derived(bannerCandidates[bannerAttempt] ?? null);
	const effectiveBanner = $derived(candidateBanner);
	const iconCover = $derived(Boolean(effectiveBanner && effectiveBanner === item.iconUrl));
	const logoArtwork = $derived(iconCover || bannerAspect <= 1.2);
	const showCatalogLogo = $derived(Boolean(item.iconUrl && effectiveBanner !== item.iconUrl));
    $effect(() => { effectiveBanner; bannerLoaded = false; bannerAspect = 16 / 9; });
	$effect(() => {
		artworkKey;
		if (nearViewport && isModpack && !projectLandscape(item) && (!candidateBanner || candidateBanner === item.iconUrl)) {
			untrack(() => requestGallery());
		}
	});
	function requestGallery(force = false) {
		if (!nearViewport || !isModpack || !force && projectLandscape(item) || galleryRequested === artworkKey) return;
		const key = artworkKey;
		galleryRequested = key;
		void catalogGallery(item.source, item.sourceId).then(urls => {
			if (artworkKey !== key || !urls.length) return;
			const filtered = [...new Set(urls.filter(url => url !== item.iconUrl))];
			if (!filtered.length) return;
			if (bannerLoaded && !logoArtwork && effectiveBanner && effectiveBanner !== item.iconUrl) return;
			galleryUrls = filtered;
			bannerAttempt = 0;
		});
	}
	function toggleFavorite(event: Event) {
		event.stopPropagation();
		favorites.toggle(item, contentType);
	}
	function installItem() {
		onInstall({ ...item, bannerUrl: bannerLoaded && !logoArtwork && effectiveBanner ? effectiveBanner : item.bannerUrl });
	}
</script>

<div
    use:observeArtwork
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
	class="catalog-card catalog-card--{presentation} catalog-size--{cardSize} group relative h-full flex flex-col overflow-hidden rounded-lg border border-border bg-bg-elevated cursor-pointer transition-colors duration-150 hover:border-border-strong {interactive ? 'cursor-grab active:cursor-grabbing' : ''} {isDropTarget ? 'ring-2 ring-brand-400/70' : ''}"
	class:catalog-item-dragging={isDragging}
>
	<div class="catalog-cover-wrap shrink-0"><div class="catalog-cover relative h-56 bg-bg-subtle overflow-hidden">
		{#if effectiveBanner}
			{#key effectiveBanner}
			{@const artworkUrl = effectiveBanner}
			<img
				use:coverEvents={{ onLoad: handleCoverLoad, onError: handleCoverError }}
				src={artworkUrl}
				alt=""
				loading={nearViewport ? "eager" : "lazy"}
				decoding="async"
                referrerpolicy="no-referrer"
				class="catalog-cover-image relative h-full w-full object-cover transition-opacity duration-150"
				class:catalog-cover-icon={iconCover}
                style:object-position="50% 50%"
                style:opacity={bannerLoaded ? 1 : 0}
			/>
			{/key}
		{:else}
			<div class="catalog-cover-fallback absolute inset-0 flex items-center justify-center overflow-hidden" aria-hidden="true">
				{#if item.iconUrl}
					<LazyImage src={item.iconUrl} alt="" loading="eager" class="catalog-cover-fallback-icon absolute inset-0 object-cover" fallback="/grass_block.png" />
				{:else}
					<div class="catalog-cover-mark flex h-20 w-20 items-center justify-center rounded-3xl border border-brand-400/15">
						<Box class="h-9 w-9 text-brand-400/55" />
					</div>
				{/if}
			</div>
		{/if}
		{#if !bannerLoaded && effectiveBanner}<div aria-hidden="true" class="catalog-cover-loading pointer-events-none absolute inset-0"></div>{/if}
		<div class="absolute right-3 top-3 z-10 flex flex-col items-end gap-1.5">
			<SourceBadge source={item.source} />
			<button
				type="button"
				class="favorite-btn"
				aria-pressed={isFavorite}
				aria-label={isFavorite ? uiText("catalogDesign.unfavorite", { title: item.title }) : uiText("catalogDesign.favorite", { title: item.title })}
				onclick={toggleFavorite}
			>
				<Heart class="h-[18px] w-[18px] {isFavorite ? 'filled-heart' : ''}" />
			</button>
		</div>
        {#if !isModpack && loaders.length}<div class="catalog-loaders absolute left-3 top-3 z-10 flex gap-1">{#each loaders.slice(0,2) as loader}<LoaderBadge {loader} />{/each}</div>{/if}
        {#if latest}<span class="catalog-version absolute bottom-3 right-3">MC {latest}</span>{/if}

		{#if showCatalogLogo}
			<div data-catalog-logo class="catalog-logo absolute bottom-3 left-3 z-10 flex h-[76px] w-[76px] items-center justify-center overflow-hidden rounded-xl border border-border-strong bg-bg-elevated p-1">
				<LazyImage src={item.iconUrl ?? ""} alt={item.title} loading="eager" class="h-full w-full rounded-lg object-cover" fallback="/grass_block.png" />
			</div>
		{/if}
	</div></div>
	<div class="flex flex-1 flex-col min-h-0 catalog-card-body gap-2.5 px-6 pb-6 pt-5">
		<h3 title={item.title} class="catalog-card-title line-clamp-2 min-h-[48px] shrink-0 text-[19px] leading-tight font-semibold text-fg group-hover:text-brand-400">
			<span>{item.title}</span>
		</h3>
		<p class="flex min-w-0 items-center gap-1.5 text-[13px] text-fg-muted"><Users class="h-4 w-4 shrink-0" /><span class="truncate">{item.author ? uiText("catalogDesign.byAuthor", { author: item.author }) : item.slug}</span></p>
		<p class="line-clamp-2 min-h-10 shrink-0 text-[13px] leading-relaxed text-fg-muted">{item.description}</p>
		<div class="flex h-[26px] shrink-0 flex-wrap gap-1.5 overflow-hidden">
			{#each tagCategories as category (category)}
				<CatalogTag label={tagLabel(category)} {category} />
			{/each}
		</div>
		<div class="flex shrink-0 items-center justify-end gap-4 text-base font-semibold text-fg">
			{#if item.downloads > 0}
				<span class="inline-flex items-center gap-1.5 tabular-nums" title={uiText("mods.downloads")}><Download class="h-[18px] w-[18px] text-fg-muted" />{downloads}</span>
			{/if}
			{#if followers}
				<span class="inline-flex items-center gap-1.5 tabular-nums" title={uiText(popularityLabelKey(item.source))}><Heart class="h-[18px] w-[18px] text-fg-muted" aria-hidden="true" />{followers}</span>
			{/if}
			{#if updatedAgo}
				<span class="inline-flex items-center gap-1.5 text-sm font-medium text-fg-muted" title={item.updatedAt ? new Date(item.updatedAt).toLocaleDateString(currentUiLocale()) : undefined}><Clock class="h-[18px] w-[18px]" />{updatedAgo}</span>
			{/if}
		</div>

		<div class="mt-auto flex shrink-0 items-center justify-between gap-2 pt-2">
			<button
				type="button"
				class={button({ variant: updateAvailable ? "primary" : isInstalled ? "secondary" : "primary", size: "lg", class: "catalog-install relative z-10 min-w-[136px] justify-center px-6 text-[15px]" })}
				onclick={(e) => { e.stopPropagation(); updateAvailable ? onUpdate?.(item) : installItem(); }}
				disabled={isInstalling || isUpdating}
				aria-label={`${updateAvailable ? uiText("contentInstall.update") : isInstalled ? uiText("contentInstall.chooseAnotherTarget") : uiText("mods.install")}: ${item.title}`}
			>
				{#if isInstalling || isUpdating}<Loader2 class="h-[18px] w-[18px] animate-spin" />{uiText("ui.f4200333ccfd750e")}{:else if updateAvailable}<RefreshCw class="h-[18px] w-[18px]" />{uiText("contentInstall.update")}{:else if isInstalled}<Check class="h-[18px] w-[18px] text-success" /><span class="max-w-36 truncate">{uiText("contentInstall.chooseAnotherTarget")}</span>{:else if isModpack}<PackagePlus class="h-[18px] w-[18px]" />{uiText("catalogDesign.installPack")}{:else}<Download class="h-[18px] w-[18px]" />{uiText("mods.install")}{/if}
			</button>
			{#if updateAvailable && isInstalled}
				<button type="button" class="details-btn" title={uiText("contentInstall.chooseAnotherTarget")} aria-label={uiText("contentInstall.chooseAnotherTarget")} onclick={(e) => { e.stopPropagation(); installItem(); }}>
					<Plus class="h-[18px] w-[18px]" />
				</button>
			{/if}
			<button
				type="button"
				class="details-btn"
				tabindex="-1"
				aria-hidden="true"
				onclick={(e) => { e.stopPropagation(); onOpenDetails(item); }}
			>
				<Info class="h-[18px] w-[18px]" />
				<span>{uiText("catalogDesign.detailsShort")}</span>
			</button>
		</div>
	</div>
</div>

<style>
	.catalog-card { contain: layout; font-family: var(--font-sans, Inter, sans-serif); border-radius: 12px; border-color: rgb(var(--border-strong)); box-shadow: none; }
    .catalog-cover-wrap { padding: 12px 12px 0; background: rgb(var(--bg-elevated)); }
    .catalog-cover { border: 1px solid rgb(var(--border-strong)); border-radius: 10px; box-sizing: border-box; }
    .catalog-logo { box-sizing: border-box; }
    .catalog-logo :global(img) { border-radius: 8px; }
    .catalog-cover-image { display: block; object-fit: cover; }
    .catalog-cover-image.catalog-cover-icon { position: absolute; inset: 0; width: 100%; height: 100%; padding: 0; object-fit: cover; }
    .catalog-cover-fallback-icon :global(img) { width: 100%; height: 100%; border-radius: 0; object-fit: cover; opacity: .8; }
    .catalog-cover-loading { background: linear-gradient(110deg, transparent 20%, rgb(var(--fg) / .04) 42%, transparent 64%); }
    .catalog-loaders { padding: 3px; border-radius: 12px; background: rgb(var(--bg-elevated) / .94); }
    .catalog-cover { background: rgb(var(--bg-subtle)); }
	.catalog-card--square { border-radius:12px; }
	.catalog-cover-image.catalog-cover-portrait { object-fit:contain; }
	.catalog-size--compact .catalog-cover { height:156px; }
	.catalog-size--compact .catalog-card-body { gap:8px; padding:18px; }
	.catalog-size--compact .catalog-card-body h3 { font-size:16px; min-height:40px; }
	.catalog-size--grid .catalog-cover { height:224px; }
	.catalog-size--large .catalog-cover { height:260px; }
	.catalog-size--large .catalog-card-body { gap:12px; padding:26px; }
	.catalog-size--large .catalog-card-body h3 { font-size:21px; }
	.catalog-size--interactive .catalog-cover { height:232px; }
	.catalog-size--interactive .catalog-card-body { padding:20px; }
	.catalog-cover-fallback { background: rgb(var(--bg-subtle)); }
	.catalog-cover-fallback::before, .catalog-cover-fallback::after { display: none; }
	.catalog-cover-mark { position: relative; z-index: 1; background: rgb(var(--bg-elevated)); box-shadow: none; }
    .catalog-version { padding: 5px 8px; border: 1px solid rgb(var(--surface-shine) / .15); border-radius: 10px; background: rgb(var(--shadow-color) / .82); color: rgb(var(--surface-shine)); font-size: 9px; font-weight: 600; }
	.catalog-card-body { background: rgb(var(--bg-elevated)); }
    :global(html.has-custom-wallpaper) .catalog-card { background-color: rgb(var(--bg-elevated)) !important; backdrop-filter: none !important; }
    :global(html.has-custom-wallpaper) .catalog-card-body { background-color: rgb(var(--bg-elevated)) !important; }
    .catalog-card :global(.catalog-install.launcher-button--secondary) { background-color: rgb(var(--bg-subtle)); }
    .catalog-card :global(.catalog-install.launcher-button--secondary:hover) { background-color: color-mix(in srgb, rgb(var(--fg)) 8%, rgb(var(--bg-subtle))); }
	.catalog-card:hover { translate: none; box-shadow: none; }
    .catalog-card:focus-visible { outline: 2px solid rgb(var(--brand-action)); outline-offset: 3px; }
	.favorite-btn {
		display: grid; place-items: center; width: 38px; height: 38px;
		border: 1px solid rgb(var(--border)); border-radius: 6px;
		background: rgb(var(--shadow-color) / .8); color: rgb(var(--surface-shine));
		transition: color 150ms ease, border-color 150ms ease, transform 150ms ease;
	}
	.favorite-btn:hover { color: rgb(var(--danger)); border-color: rgb(var(--danger) / .45); transform: scale(1.06); }
	.favorite-btn:focus-visible { outline: 2px solid rgb(var(--brand-action)); outline-offset: 2px; }
	.favorite-btn :global(.filled-heart) { fill: rgb(var(--danger)); color: rgb(var(--danger)); }
	.details-btn {
		display: inline-flex; align-items: center; gap: 7px;
		min-height: 44px; padding: 8px 14px; border-radius: 9px; border: 1px solid rgb(var(--border));
		background: rgb(var(--bg-subtle)); color: rgb(var(--fg-muted));
		font-size: 13.5px; font-weight: 600;
		opacity: 1; translate: none;
		transition: color 150ms ease, border-color 150ms ease;
	}
	.catalog-card:hover .details-btn, .catalog-card:focus-within .details-btn { opacity: 1; translate: none; }
	.details-btn:hover { color: rgb(var(--fg)); border-color: rgb(var(--brand-400) / .4); }
    :global(.no-ui-motion) .catalog-card, :global(.no-anim) .catalog-card { translate: none; transition: none; }
	:global(.no-ui-motion) .details-btn, :global(.no-anim) .details-btn { opacity: 1; translate: none; transition: none; }
    @media (prefers-reduced-motion: reduce) {
		:global(html:not(.force-ui-motion)) .catalog-card, :global(html:not(.force-ui-motion)) .catalog-card:hover { translate: none; transition: none; }
		:global(html:not(.force-ui-motion)) .details-btn { opacity: 1; translate: none; transition: none; }
	}
</style>
