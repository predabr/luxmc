<script lang="ts">
import { translateUi as uiText, currentUiLocale } from "$lib/i18n/useTranslation.svelte";
    import { button as launcherButton } from "$lib/components/ui/button";
	import { openUrl } from "@tauri-apps/plugin-opener";
	import {
		ArrowLeft, CheckCircle2, Download, Loader2, Check, PackagePlus, RefreshCw,
		HelpCircle, MessageSquare, Globe, Heart, FileText, ImageIcon, Layers
	} from "lucide-svelte";
	import LazyImage from "$lib/components/ui/LazyImage.svelte";
	import { pageMotion } from "$lib/actions/pageMotion";
	import SourceBadge from "./SourceBadge.svelte";
	import { projectCompatibility } from "$lib/utils/projectCompatibility";
	import { contentSourceLabel } from "$lib/utils/contentSource";
	import { favorites } from "$lib/stores/favorites.svelte";
	import type { ModSearchResultItem, ModProjectDetails, ModVersion } from "$lib/api";

	let {
		item,
		details = null,
		versions = [],
		loadingDetails = false,
		activeTab = $bindable("overview"),
		isInstalling = false,
		isInstalled = false,
		updateAvailable = false,
		isUpdating = false,
		contentType = "Mod",
		onBack,
		onInstall,
		onUpdate,
		onOpenGuide,
		onInstallVersion,
		onToggleFavorite,
		children
	}: {
		item: ModSearchResultItem;
		details: ModProjectDetails | null;
		versions: ModVersion[];
		loadingDetails?: boolean;
		activeTab?: "overview" | "gallery" | "changelog" | "versions";
		isInstalling?: boolean;
		isInstalled?: boolean;
		updateAvailable?: boolean;
		isUpdating?: boolean;
		contentType?: string;
		onBack: () => void;
		onInstall: () => void;
		onUpdate?: () => void;
		onOpenGuide: () => void;
		onInstallVersion: (versionId: string) => void;
		onToggleFavorite?: () => void;
		children: import("svelte").Snippet;
	} = $props();

	function formatDownloads(n: number): string {
		if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
		if (n >= 1_000) return `${(n / 1_000).toFixed(1)}K`;
		return n.toString();
	}

	function formatDate(d?: string | null): string {
		if (!d) return uiText("modDetail.recent");
		try {
			const date = new Date(d);
			return date.toLocaleDateString(currentUiLocale(), { day: "2-digit", month: "short", year: "numeric" });
		} catch {
			return d;
		}
	}

	const isModpack = $derived(contentType === "Modpack");
	const isFavorite = $derived(favorites.has(item.source, item.sourceId));
	const compatibility = $derived(projectCompatibility(item, details, versions));
	const effectiveLoaders = $derived(compatibility.loaders);
	const effectiveVersions = $derived(compatibility.gameVersions);
	const effectiveCategories = $derived(details?.categories && details.categories.length > 0 ? details.categories : item.categories.filter(c => !['fabric', 'forge', 'neoforge', 'quilt'].includes(c.toLowerCase())));
	const effectiveDownloads = $derived(details?.downloads || item.downloads || 0);
	const coverUrl = $derived(item.bannerUrl || details?.gallery?.[0]?.url || null);
	const iconUrl = $derived(details?.iconUrl || item.iconUrl || null);
	const authorName = $derived(details?.author?.name || item.author || null);
</script>

<div class="flex-1 flex flex-col min-w-0 h-full overflow-y-auto custom-scrollbar pr-2 space-y-6">

	<div class="flex items-center justify-between shrink-0">
		<button
			type="button"
			class={launcherButton({ variant: "secondary", size: "md", class: "h-11 px-5 text-sm flex items-center gap-2.5 shrink-0" })}
			onclick={onBack}
		>
			<ArrowLeft class="w-[18px] h-[18px]" />
			<span>{uiText("ui.6e6e6985a71399bd")}</span>
		</button>
		<div class="hidden sm:flex items-center gap-2 text-xs text-fg/40 font-mono shrink-0 min-w-0">
			<span>{uiText("ui.0dd6da8d793f9da3")} <strong class="text-fg">{contentSourceLabel(item.source)}</strong></span>
			<span>•</span>
			<span>{uiText("ui.3ea36adcd1e02c94")} {item.sourceId}</span>
		</div>
	</div>

	<!-- Hero Card -->
	<div class="product-header animate-fade-in bg-bg-elevated border border-fg/10 rounded-3xl p-5 sm:p-7 shadow-xl relative overflow-hidden shrink-0">
		{#if coverUrl && coverUrl !== iconUrl}
			<div class="mb-6 h-44 sm:h-56 overflow-hidden rounded-2xl border border-fg/10 bg-bg-subtle">
				<img loading="lazy" decoding="async" src={coverUrl} alt="" class="h-full w-full object-cover" onerror={(e) => { (e.currentTarget as HTMLImageElement).parentElement?.remove(); }} />
			</div>
		{/if}
		<div class="flex flex-col lg:flex-row items-start justify-between gap-7 relative z-10 w-full">
			<div class="flex items-start gap-6 min-w-0 flex-1">
				<div class="w-24 h-24 sm:w-28 sm:h-28 shrink-0 rounded-[20px] bg-bg-subtle border border-fg/15 overflow-hidden shadow-2xl flex items-center justify-center">
					{#if iconUrl || item.bannerUrl}
						<img loading="lazy" decoding="async"
							src={iconUrl || item.bannerUrl || ""}
							alt={item.title}
							class="h-full w-full object-cover"
							onerror={(e) => { (e.currentTarget as HTMLImageElement).src = '/grass_block.png'; (e.currentTarget as HTMLImageElement).className = 'h-full w-full p-2 object-contain'; }}
						/>
					{:else}
						<Layers class="w-12 h-12 text-brand-400" />
					{/if}
				</div>
				<div class="min-w-0 flex-1">
					<div class="flex items-center gap-2 flex-wrap">
						<h1 class="text-3xl font-semibold text-fg tracking-tight break-words leading-tight">{item.title}</h1>
						<SourceBadge source={item.source} />
					</div>
					{#if authorName}<p class="mt-1.5 text-sm font-medium text-brand-400">{uiText("modDetail.byAuthor", { author: authorName })}</p>{/if}
					<p class="text-sm text-fg/65 mt-2 line-clamp-3 max-w-2xl leading-relaxed">
						{item.description || details?.description || uiText("ui.4d8752e14fe79c1f")}
					</p>
					<div class="flex items-center gap-2 flex-wrap mt-4">
						{#each item.categories.slice(0, 4) as cat, catIndex (catIndex)}
							<span class="text-[11px] font-semibold px-3 py-1 rounded-lg bg-fg/5 border border-fg/10 text-fg/70 shrink-0">
								{cat}
							</span>
						{/each}
					</div>
					<div class="mt-5 flex flex-wrap items-stretch gap-2.5" aria-label={uiText("mods.downloads")}>
						{#if effectiveDownloads > 0}<div class="rounded-xl border border-fg/10 bg-fg/[0.03] px-4 py-2.5"><span class="block text-[10px] font-bold uppercase tracking-widest text-fg/40">{uiText("mods.downloads")}</span><span class="mt-0.5 block text-base font-bold tabular-nums text-fg">{formatDownloads(effectiveDownloads)}</span></div>{/if}
						{#if details?.updatedAt || item.updatedAt}<div class="rounded-xl border border-fg/10 bg-fg/[0.03] px-4 py-2.5"><span class="block text-[10px] font-bold uppercase tracking-widest text-fg/40">{uiText("mods.updated")}</span><span class="mt-0.5 block text-base font-bold text-fg">{formatDate(details?.updatedAt || item.updatedAt)}</span></div>{/if}
						{#if versions.length > 0}<div class="rounded-xl border border-fg/10 bg-fg/[0.03] px-4 py-2.5"><span class="block text-[10px] font-bold uppercase tracking-widest text-fg/40">{uiText("settings.catVersions")}</span><span class="mt-0.5 block text-base font-bold tabular-nums text-fg">{versions.length}</span></div>{/if}
						{#if loadingDetails}<div class="flex items-center gap-2.5 rounded-xl border border-brand-400/25 bg-brand-500/10 px-4 py-2.5 text-sm font-semibold text-brand-400" role="status"><Loader2 class="h-[18px] w-[18px] animate-spin motion-reduce:animate-none" />{uiText("common.loading")}</div>{/if}
					</div>
				</div>
			</div>
			<div class="shrink-0 flex flex-wrap items-center gap-3 w-full lg:w-auto justify-end mt-2 lg:mt-0">
				{#if onToggleFavorite}
					<button
						type="button"
						class="detail-favorite"
						aria-pressed={isFavorite}
						aria-label={isFavorite ? uiText("modDetail.removeFavorite", { title: item.title }) : uiText("modDetail.addFavorite", { title: item.title })}
						onclick={() => onToggleFavorite?.()}
					>
						<Heart class="h-[22px] w-[22px] {isFavorite ? 'filled-heart' : ''}" />
						<span>{isFavorite ? uiText("modDetail.favorited") : uiText("modDetail.favorite")}</span>
					</button>
				{/if}
				{#if isInstalled && updateAvailable}
					<button type="button" class={launcherButton({ variant: "secondary", size: "xl", class: "h-12 px-6 text-[15px] rounded-xl w-full sm:w-auto flex items-center justify-center gap-2.5 shrink-0" })} onclick={onInstall} disabled={isInstalling || isUpdating}>
						<PackagePlus class="w-5 h-5" />
						<span>{uiText("contentInstall.chooseAnotherTarget")}</span>
					</button>
				{/if}
				<button
					type="button"
					class={launcherButton({ variant: updateAvailable ? "primary" : isInstalled ? "secondary" : "primary", size: "xl", class: "h-12 min-w-44 px-7 text-[15px] rounded-xl w-full sm:w-auto flex items-center justify-center gap-2.5 disabled:opacity-50 shrink-0" })}
					onclick={updateAvailable ? onUpdate : onInstall}
					disabled={isInstalling || isUpdating}
				>
					{#if isInstalling || isUpdating}
						<Loader2 class="w-4 h-4 animate-spin text-brand-foreground" />
						<span>{uiText("ui.b1e8e68efcbda240")}</span>
					{:else if updateAvailable}
						<RefreshCw class="w-5 h-5" />
						<span>{uiText("contentInstall.update")}</span>
					{:else if isInstalled}
						<Check class="w-4 h-4 text-success" />
						<span>{uiText("contentInstall.chooseAnotherTarget")}</span>
					{:else if isModpack}
						<PackagePlus class="w-5 h-5" />
						<span>{uiText("ui.5c9690515c95c811")}</span>
					{:else}
						<Download class="w-5 h-5" />
						<span>{uiText("ui.9951cba901a50134")}</span>
					{/if}
				</button>
			</div>
		</div>
	</div>

	<!-- Tabs + Actions -->
	<div class="flex flex-col sm:flex-row items-start sm:items-center justify-between gap-4 border-b border-fg/10 pb-3 shrink-0">
		<div role="tablist" class="flex flex-wrap items-center gap-1.5 bg-bg-elevated p-1.5 rounded-2xl border border-fg/10">
			{#each [
				{ key: "overview", label: uiText("ui.f7e888eb3ae0d191"), icon: FileText, count: undefined },
				{ key: "gallery", label: uiText("ui.6660507dd6461e01"), icon: ImageIcon, count: details?.gallery.length },
				{ key: "changelog", label: uiText("modDetail.changelog"), icon: FileText, count: undefined },
				{ key: "versions", label: uiText("settings.catVersions"), icon: Layers, count: versions.length }
			] as const as tab}
				<button
					type="button"
					role="tab" aria-selected={activeTab === tab.key}
					class="detail-tab h-11 px-5 rounded-xl text-sm font-semibold cursor-pointer flex items-center gap-2.5 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 {activeTab === tab.key ? 'bg-brand-400 text-brand-foreground shadow-md' : 'text-fg/60 hover:bg-fg/5 hover:text-fg'}"
					onclick={() => activeTab = tab.key}
				>
					<tab.icon class="w-[18px] h-[18px] shrink-0" />
					<span class="whitespace-nowrap">{tab.label}</span>{#if tab.count !== undefined}<span class="rounded-full px-2 py-0.5 text-[11px] font-bold tabular-nums {activeTab === tab.key ? 'bg-brand-foreground/15' : 'bg-fg/10 text-fg/60'}">{tab.count}</span>{/if}
				</button>
			{/each}
		</div>
		<div class="flex items-center gap-2 flex-wrap text-xs font-bold">
			<button
				type="button"
				class={launcherButton({ variant: "secondary", size: "md", class: "h-11 px-4 text-[13px] flex items-center gap-2" })}
				onclick={onOpenGuide}
			>
				<HelpCircle class="w-4 h-4 text-brand-400" />
				<span>{uiText("ui.0d989c8815c710b0")}</span>
			</button>
			{#if details?.discordUrl}
				<a
					href={details.discordUrl}
					target="_blank"
					rel="noopener noreferrer"
					class="h-11 px-4 rounded-xl bg-bg-subtle text-fg/70 hover:text-fg border border-fg/10 flex items-center gap-2 transition-colors duration-150 motion-reduce:transition-none cursor-pointer focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70"
					onclick={(e) => { e.preventDefault(); if (details?.discordUrl) void openUrl(details.discordUrl); }}
				>
					<MessageSquare class="w-4 h-4 text-indigo-400" />
					<span>Discord</span>
				</a>
			{/if}
			{#if details?.sourceUrl}
				<a
					href={details.sourceUrl}
					target="_blank"
					rel="noopener noreferrer"
					class="h-11 px-4 rounded-xl bg-bg-subtle text-fg/70 hover:text-fg border border-fg/10 flex items-center gap-2 transition-colors duration-150 motion-reduce:transition-none cursor-pointer focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70"
					onclick={(e) => { e.preventDefault(); if (details?.sourceUrl) void openUrl(details.sourceUrl); }}
				>
					<Globe class="w-4 h-4 text-emerald-400" />
					<span>{uiText("ui.283dd78f89984eba")}</span>
				</a>
			{/if}
			{#if details?.donationUrl}
				<a
					href={details.donationUrl}
					target="_blank"
					rel="noopener noreferrer"
					class="h-11 px-4 rounded-xl bg-bg-subtle text-fg/70 hover:text-fg border border-fg/10 flex items-center gap-2 transition-colors duration-150 motion-reduce:transition-none cursor-pointer focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70"
					onclick={(e) => { e.preventDefault(); if (details?.donationUrl) void openUrl(details.donationUrl); }}
				>
					<Heart class="w-4 h-4 text-rose-400" />
					<span>{uiText("ui.0539d1c42300ff8d")}</span>
				</a>
			{/if}
		</div>
	</div>

	<!-- Main Split Content Area -->
	<div class="grid grid-cols-1 lg:grid-cols-3 gap-6 items-start pb-12">
		<div use:pageMotion={activeTab} class="lg:col-span-2 space-y-6">
			{@render children()}
		</div>

		<!-- Right Sidebar: Info Panel -->
		{#if details}
			<aside class="bg-bg-elevated border border-fg/10 rounded-3xl p-6 shadow-xl space-y-6">
				<div class="flex items-center gap-2 text-xs font-bold text-fg uppercase tracking-wider border-b border-fg/5 pb-3">
					<span class="w-4 h-4 text-brand-400 flex items-center justify-center">✓</span>
					<span>{uiText("ui.07156da5279b23ce")}</span>
				</div>
				{#if details.author}
					<div>
						<span class="text-[11px] font-bold text-fg/45 uppercase tracking-widest block mb-2.5">{uiText("ui.b08f360172abfa86")}</span>
						<div class="flex items-center gap-3.5 bg-bg-elevated p-3.5 rounded-2xl border border-fg/10">
							{#if details.author.avatarUrl}
								<img loading="lazy" decoding="async"
									src={details.author.avatarUrl}
									alt={details.author.name}
									class="w-12 h-12 rounded-full object-cover border border-fg/10 shrink-0"
									onerror={(e) => { (e.currentTarget as HTMLImageElement).style.display = 'none'; }}
								/>
							{:else}
								<div class="w-12 h-12 rounded-full bg-bg-subtle flex items-center justify-center text-fg/60 font-black text-xs shrink-0">
									{details.author.name ? details.author.name.slice(0, 2).toUpperCase() : "AU"}
								</div>
							{/if}
							<div class="min-w-0">
								<h4 class="text-sm font-bold text-fg truncate">{details.author.name || uiText("modDetail.unknownAuthor")}</h4>
								<span class="text-xs text-fg/50">{details.author.role || uiText("modDetail.projectCreator")}</span>
							</div>
						</div>
					</div>
				{:else if item.author}
					<div>
						<span class="text-[11px] font-bold text-fg/45 uppercase tracking-widest block mb-2.5">{uiText("ui.b08f360172abfa86")}</span>
						<div class="flex items-center gap-3.5 bg-bg-elevated p-3.5 rounded-2xl border border-fg/10">
							<div class="w-12 h-12 rounded-full bg-bg-subtle flex items-center justify-center text-fg/60 font-black text-xs shrink-0">
								{item.author.slice(0, 2).toUpperCase()}
							</div>
							<div class="min-w-0">
								<h4 class="text-sm font-bold text-fg truncate">{item.author}</h4>
								<span class="text-xs text-fg/50">{uiText("ui.9927daba52e701c4")}</span>
							</div>
						</div>
					</div>
				{/if}
				<div>
					<span class="text-[11px] font-bold text-fg/45 uppercase tracking-widest block mb-2.5">{uiText("ui.21e93777a47faf9a")}</span>
					<div class="bg-bg-elevated rounded-2xl border border-fg/5 divide-y divide-white/5 text-[13px]">
						<div class="px-4 py-3.5 flex items-center justify-between gap-3">
							<span class="text-fg/40">{uiText("ui.1bdb4add5da2415f")}</span>
							<span class="font-bold text-fg">{contentSourceLabel(item.source)}</span>
						</div>
						{#if effectiveDownloads > 0}
							<div class="px-4 py-3.5 flex items-center justify-between gap-3">
								<span class="text-fg/40">{uiText("mods.downloads")}</span>
								<span class="font-bold text-fg font-mono">{formatDownloads(effectiveDownloads)}</span>
							</div>
						{/if}
						{#if details.createdAt}
							<div class="px-4 py-3.5 flex items-center justify-between gap-3">
								<span class="text-fg/40">{uiText("ui.f6d7d1b50677930a")}</span>
								<span class="font-medium text-fg/80">{formatDate(details.createdAt)}</span>
							</div>
						{/if}
						{#if details.updatedAt}
							<div class="px-4 py-3.5 flex items-center justify-between gap-3">
								<span class="text-fg/40">{uiText("mods.updated")}</span>
								<span class="font-medium text-fg/80">{formatDate(details.updatedAt)}</span>
							</div>
						{/if}
					</div>
				</div>
				{#if effectiveLoaders.length > 0}
					<div>
						<span class="text-[11px] font-bold text-fg/45 uppercase tracking-widest block mb-2.5">{uiText("ui.321385b0db5420d2")}</span>
						<div class="flex flex-wrap gap-1.5">
							{#each effectiveLoaders as l, loaderIndex (loaderIndex)}
								<span class="px-3 py-1.5 rounded-xl bg-fg/5 border border-fg/10 text-[13px] font-semibold text-fg/85 capitalize">{l}</span>
							{/each}
						</div>
					</div>
				{/if}
				{#if effectiveVersions.length > 0}
					<div>
						<span class="text-[11px] font-bold text-fg/45 uppercase tracking-widest block mb-2.5">{uiText("ui.ca1f6b638d8a298d")}</span>
						<div class="flex flex-wrap gap-1.5 max-h-36 overflow-y-auto custom-scrollbar pr-1">
							{#each effectiveVersions as v, versionIndex (versionIndex)}
								<span class="px-2.5 py-1 rounded-lg bg-bg-elevated border border-fg/10 text-[11px] font-mono text-fg/65">{v}</span>
							{/each}
						</div>
					</div>
				{/if}
				{#if compatibility.rows.length > 0}
					<div class="space-y-3 border-t border-fg/10 pt-4">
						<h3 class="text-xs font-semibold text-fg">{uiText('compatibility.byFile')}</h3>
						<p class="text-xs leading-relaxed text-fg/50">{uiText('compatibility.scope')}</p>
						<div class="max-h-64 overflow-y-auto custom-scrollbar space-y-2">
							{#each compatibility.rows as row (row.loader)}
								<div class="compatibility-row rounded-xl border border-fg/10 p-3">
									<h4 class="text-xs font-semibold capitalize text-brand-400">{row.loader}</h4>
									<p class="mt-1 text-xs leading-relaxed text-fg/70">{row.gameVersions.length ? row.gameVersions.join(' · ') : uiText('compatibility.moreFiles')}</p>
								</div>
							{/each}
						</div>
						{#if isModpack}<p class="text-xs leading-relaxed text-fg/50">{uiText('compatibility.ports')}</p>{/if}
					</div>
				{/if}
				{#if effectiveCategories.length > 0}
					<div>
						<span class="text-[11px] font-bold text-fg/45 uppercase tracking-widest block mb-2.5">{uiText("ui.3adb5537c59ac03f")}</span>
						<div class="flex flex-wrap gap-1.5">
							{#each effectiveCategories as cat, categoryIndex (categoryIndex)}
								<span class="px-3 py-1 rounded-full bg-brand-400/10 text-brand-400 border border-brand-400/20 text-[11px] font-bold">{cat}</span>
							{/each}
						</div>
					</div>
				{/if}
			</aside>
		{/if}
	</div>
</div>

<style>
	.detail-favorite {
		display: inline-flex; align-items: center; gap: 9px;
		min-height: 48px; padding: 12px 20px; border-radius: 12px;
		border: 1px solid rgb(var(--border));
		background: rgb(var(--fg) / .04); color: rgb(var(--fg-muted));
		font-size: 14px; font-weight: 600; cursor: pointer;
		transition: color 150ms ease, border-color 150ms ease, background-color 150ms ease;
	}
	.detail-favorite:hover { color: rgb(var(--danger)); border-color: rgb(var(--danger) / .4); background: rgb(var(--danger) / .06); }
	.detail-favorite:focus-visible { outline: 2px solid rgb(var(--brand-action)); outline-offset: 2px; }
	.detail-favorite :global(.filled-heart) { fill: rgb(var(--danger)); color: rgb(var(--danger)); }
	.detail-favorite[aria-pressed='true'] { color: rgb(var(--danger)); border-color: rgb(var(--danger) / .35); }
	.detail-favorite:active { transform: scale(.98); }
	.detail-tab { transition: color 150ms ease, background-color 150ms ease, box-shadow 150ms ease, opacity 150ms ease; }
	.detail-tab:active { transform: scale(.98); }
	@media (prefers-reduced-motion: reduce) { .detail-favorite, .detail-tab { transition: none; } .detail-favorite:active, .detail-tab:active { transform: none; } }
</style>
