<script lang="ts">
	import { translateUi as uiText, currentUiLocale } from "$lib/i18n/useTranslation.svelte";
	import { Play, Server, Users, Gauge, Globe2, Package, Star, History } from "lucide-svelte";
	import LazyImage from "$lib/components/ui/LazyImage.svelte";
	import { button } from "$lib/components/ui/button";
	import LoaderLogo from "./LoaderLogo.svelte";
	import type { PublicServer } from "$lib/api/catalogServers";
	import { serverLoaderCategories } from "$lib/utils/serverCategories";

	let { server, index = 0, favorite = false, lastPlayedAt = null, playCount = 0, onPlay, onToggleFavorite }: {
		server: PublicServer;
		index?: number;
		favorite?: boolean;
		lastPlayedAt?: string | null;
		playCount?: number;
		onPlay: (server: PublicServer) => void;
		onToggleFavorite?: (server: PublicServer) => void;
	} = $props();

	const number = (value: number) => new Intl.NumberFormat(currentUiLocale()).format(value);
	const regionLabel = $derived.by(() => {
		if (!server.region) return null;
		const translated = uiText(`catalogServers.region.${server.region}`);
		return translated.startsWith("catalogServers.") ? server.region : translated;
	});
	const loaders = $derived(server.categories.filter((category) => serverLoaderCategories.includes(category)));
	const tags = $derived.by(() => {
		const source = server.displayCategories.length ? server.displayCategories : server.categories;
		return source.filter((category) => !serverLoaderCategories.includes(category)).slice(0, 4);
	});
	const hiddenTags = $derived(Math.max(0, server.categories.filter((category) => !serverLoaderCategories.includes(category)).length - tags.length));
	const latencyTone = $derived(server.latencyMs == null ? "" : server.latencyMs <= 150 ? "latency-good" : server.latencyMs <= 300 ? "latency-mid" : "latency-bad");
	const lastPlayedLabel = $derived.by(() => {
		if (!lastPlayedAt) return null;
		const played = new Date(lastPlayedAt).getTime();
		if (!Number.isFinite(played)) return null;
		const days = Math.floor((Date.now() - played) / 86_400_000);
		const relative = new Intl.RelativeTimeFormat(currentUiLocale(), { numeric: "auto" });
		const when = days <= 0 ? relative.format(0, "day") : days < 30 ? relative.format(-days, "day") : new Intl.DateTimeFormat(currentUiLocale(), { dateStyle: "medium" }).format(played);
		return uiText("catalogServers.library.lastPlayed", { when });
	});
	function categoryLabel(category: string): string {
		const translated = uiText(`catalogServers.categories.${category}`);
		return translated.startsWith("catalogServers.") ? category : translated;
	}
</script>

<article class="server-card" data-solid-surface style="--stagger:{Math.min(index, 10) * 35}ms">
	<div class="server-icon">
		{#if server.iconUrl}
			<LazyImage src={server.iconUrl} alt={server.name} loading="lazy" class="h-full w-full object-cover" fallback="/grass_block.png" />
		{:else}
			<Server class="h-9 w-9 text-brand-400" />
		{/if}
	</div>
	<div class="min-w-0 flex-1">
		<div class="flex min-w-0 flex-wrap items-center gap-x-2.5 gap-y-1">
			<h3 class="min-w-0 truncate text-[17px] font-bold tracking-tight text-fg" title={server.name}>{server.name}</h3>
			<span class="server-kind">{server.contentKind === "modpack" ? uiText("catalogServers.modded") : uiText("catalogServers.vanilla")}</span>
			{#if server.gameVersions.length}
				<span class="text-xs font-medium text-fg-muted">MC {server.recommendedGameVersion ?? server.gameVersions[0]}</span>
			{/if}
		</div>
		{#if server.summary}
			<p class="mt-1 line-clamp-2 text-[13px] leading-relaxed text-fg-muted">{server.summary}</p>
		{/if}
		<div class="mt-2.5 flex flex-wrap items-center gap-x-3.5 gap-y-1.5 text-[13px] text-fg-muted">
			{#if server.playersOnline != null}
				<span class="inline-flex items-center gap-1.5 tabular-nums" title={uiText("catalogServers.playersOnline", { count: number(server.playersOnline) })}>
					<span class="online-dot" aria-hidden="true"></span>
					{server.playersMax != null ? uiText("catalogServers.playersOfMax", { online: number(server.playersOnline), max: number(server.playersMax) }) : uiText("catalogServers.playersOnline", { count: number(server.playersOnline) })}
				</span>
			{:else}
				<span class="inline-flex items-center gap-1.5"><span class="offline-dot" aria-hidden="true"></span>{uiText("catalogServers.offline")}</span>
			{/if}
			{#if server.verifiedPlays2w}
				<span class="inline-flex items-center gap-1.5 tabular-nums" title={uiText("catalogServers.verifiedPlays", { count: number(server.verifiedPlays2w) })}><Users class="h-4 w-4" />{number(server.verifiedPlays2w)}</span>
			{/if}
			{#if server.latencyMs != null}
				<span class="latency {latencyTone}"><Gauge class="h-3.5 w-3.5" />{server.latencyMs} ms</span>
			{/if}
			{#if regionLabel}
				<span class="inline-flex items-center gap-1.5"><Globe2 class="h-4 w-4" />{regionLabel}</span>
			{/if}
			{#if lastPlayedLabel}
				<span class="inline-flex items-center gap-1.5 font-semibold text-brand-400"><History class="h-4 w-4" />{lastPlayedLabel}{#if playCount > 1}<span class="font-medium text-fg-muted">· {uiText("catalogServers.library.playsCount", { count: number(playCount) })}</span>{/if}</span>
			{/if}
			{#if server.contentKind === "modpack" && server.modpackName}
				<span class="inline-flex min-w-0 items-center gap-1.5"><Package class="h-4 w-4 shrink-0 text-brand-400" /><span class="truncate">{server.modpackName}</span></span>
			{/if}
		</div>
		{#if tags.length || loaders.length}
			<div class="mt-2.5 flex flex-wrap gap-1.5">
				{#each tags as category (category)}
					<span class="server-tag">{categoryLabel(category)}</span>
				{/each}
				{#each loaders.slice(0, 1) as loader (loader)}
					<span class="server-tag"><LoaderLogo {loader} size={13} />{loader[0].toUpperCase() + loader.slice(1)}</span>
				{/each}
				{#if hiddenTags > 0}<span class="server-tag">+{hiddenTags}</span>{/if}
			</div>
		{/if}
	</div>
	<div class="server-actions">
		{#if onToggleFavorite}
			<button
				type="button"
				class="server-favorite"
				class:server-favorite--active={favorite}
				aria-pressed={favorite}
				aria-label={uiText(favorite ? "catalogServers.library.favoriteRemove" : "catalogServers.library.favoriteAdd", { name: server.name })}
				title={uiText(favorite ? "catalogServers.library.favoriteRemove" : "catalogServers.library.favoriteAdd", { name: server.name })}
				onclick={() => onToggleFavorite(server)}
			>
				<Star class="h-5 w-5 {favorite ? 'fill-current' : ''}" />
			</button>
		{/if}
		<button
			type="button"
			class={button({ variant: "play", size: "xl", class: "server-play px-6 text-[15px]" })}
			onclick={() => onPlay(server)}
			aria-label={`${uiText("catalogServers.play")}: ${server.name}`}
		>
			<Play class="h-5 w-5 fill-current" />{uiText("catalogServers.play")}
		</button>
	</div>
</article>

<style>
	.server-card {
		display: flex; align-items: flex-start; gap: 16px;
		padding: 18px; border: 1px solid rgb(var(--border)); border-radius: 14px;
		background: rgb(var(--bg-elevated));
		animation: server-card-in 320ms cubic-bezier(.16,1,.3,1) both;
		animation-delay: var(--stagger, 0ms);
		transition: border-color 160ms ease, transform 160ms ease, background-color 160ms ease;
	}
	.server-card:hover { border-color: rgb(var(--border-strong)); transform: translateY(-1px); }
	@keyframes server-card-in {
		from { opacity: 0; transform: translateY(10px) scale(.995); }
		to { opacity: 1; transform: translateY(0) scale(1); }
	}
	.server-icon {
		display: grid; place-items: center; flex-shrink: 0;
		width: 96px; height: 96px; overflow: hidden;
		border: 1px solid rgb(var(--border)); border-radius: 12px; background: rgb(var(--bg-subtle));
	}
	.server-kind {
		padding: 2px 9px; border: 1px solid rgb(var(--brand-500) / .4); border-radius: 999px;
		background: rgb(var(--brand-500) / .12); color: rgb(var(--brand-400));
		font-size: 11px; font-weight: 700; line-height: 1.5;
	}
	.online-dot, .offline-dot { width: 8px; height: 8px; border-radius: 999px; flex-shrink: 0; }
	.online-dot { background: rgb(var(--success)); box-shadow: 0 0 0 3px rgb(var(--success) / .18); }
	.offline-dot { background: rgb(var(--fg-subtle)); }
	.latency {
		display: inline-flex; align-items: center; gap: 5px;
		padding: 2px 9px; border: 1px solid rgb(var(--border)); border-radius: 999px;
		font-size: 12px; font-weight: 650; font-variant-numeric: tabular-nums;
	}
	.latency-good { color: rgb(var(--success)); border-color: rgb(var(--success) / .4); background: rgb(var(--success) / .1); }
	.latency-mid { color: rgb(var(--warning)); border-color: rgb(var(--warning) / .4); background: rgb(var(--warning) / .1); }
	.latency-bad { color: rgb(var(--danger)); border-color: rgb(var(--danger) / .4); background: rgb(var(--danger) / .1); }
	.server-tag {
		display: inline-flex; align-items: center; gap: 5px;
		padding: 4px 10px; border: 1px solid rgb(var(--border)); border-radius: 999px;
		background: rgb(var(--bg-subtle)); color: rgb(var(--fg-muted));
		font-size: 11.5px; font-weight: 550; line-height: 1.35; white-space: nowrap;
	}
	.server-actions { display: flex; align-items: stretch; gap: 8px; flex-shrink: 0; align-self: flex-start; }
	.server-favorite {
		display: grid; place-items: center; width: 48px; min-height: 48px;
		border: 1px solid rgb(var(--border)); border-radius: 12px;
		background: rgb(var(--bg-subtle)); color: rgb(var(--fg-muted)); cursor: pointer;
		transition: color 150ms ease, border-color 150ms ease, background-color 150ms ease, transform 150ms cubic-bezier(.16,1,.3,1);
	}
	.server-favorite:hover { color: rgb(var(--brand-400)); border-color: rgb(var(--brand-400) / .55); transform: translateY(-1px); }
	.server-favorite:active { transform: scale(.92); }
	.server-favorite--active { color: rgb(var(--brand-400)); border-color: rgb(var(--brand-400) / .6); background: rgb(var(--brand-500) / .16); animation: server-favorite-pop 260ms cubic-bezier(.16,1,.3,1); }
	.server-favorite:focus-visible { outline: 2px solid rgb(var(--brand-action)); outline-offset: 2px; }
	@keyframes server-favorite-pop {
		0% { transform: scale(.82); }
		55% { transform: scale(1.14); }
		100% { transform: scale(1); }
	}
	:global(html.has-custom-wallpaper) .server-card { background-color: rgb(var(--bg-elevated)) !important; backdrop-filter: none !important; }
	@media (max-width: 640px) {
		.server-card { flex-wrap: wrap; padding: 14px; }
		.server-icon { width: 72px; height: 72px; }
		.server-actions { width: 100%; }
		.server-card :global(.server-play) { flex: 1; }
	}
	@media (prefers-reduced-motion: reduce) {
		.server-card { animation: none; transition: none; }
		.server-card:hover { transform: none; }
		.server-favorite { transition: none; }
		.server-favorite:hover, .server-favorite:active { transform: none; }
		.server-favorite--active { animation: none; }
	}
</style>
