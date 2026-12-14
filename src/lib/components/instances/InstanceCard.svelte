<script lang="ts">
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { onMount } from "svelte";
	import { gamingStats } from "$lib/stores/gamingStats.svelte";
	import InstanceActionsMenu from "./InstanceActionsMenu.svelte";
	import LuxTooltip from "$lib/components/ui/LuxTooltip.svelte";
	import {
		Trash2,
		Check,
		Puzzle,
		Copy,
		FolderOpen,
		Image,
		HeartPulse,
		Star,
		StickyNote,
		Clock,
		Cpu,
		Download,
		Play,
		Pencil,
		SquarePen,
		Loader2,
		Square
	} from "lucide-svelte";
	import { preloadRoute } from "$lib/utils/preloadRoute";
	import { profiles, type Profile } from "$lib/stores/profiles.svelte";
	import { appState } from "$lib/stores/app.svelte";
	import { modpackUpdates } from "$lib/stores/modpackUpdates.svelte";
	import { instanceSetFavorite, stopGame } from "$lib/api";
	import { toast } from "$lib/stores/toasts.svelte";
	import { getIconSrc as defaultGetIconSrc } from "$lib/utils/icons";
	import { resolveProfileBanner } from "$lib/utils/curatedBanners";
	import { startTicker, stopTicker, tickerNow } from "$lib/stores/ticker.svelte";

	interface Props {
		profile: Profile;
		isActive?: boolean;
		tagColor?: string;
		colorOptions?: Array<{ value: string; color: string }>;
		getIconSrc?: (icon?: string) => string;
		formatTimeAgo: (ts: number) => string;
		formatBytes: (bytes: number) => string;
		selectionMode?: boolean;
		isSelected?: boolean;
		launchingInstanceId?: string | null;
		navigatingInstanceId?: string | null;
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
		viewMode?: "grid" | "list";
	}

	let {
		profile,
		isActive = false,
		tagColor,
		colorOptions = [],
		getIconSrc = defaultGetIconSrc,
		formatTimeAgo,
		formatBytes,
		selectionMode = false,
		isSelected = false,
		launchingInstanceId = null,
		navigatingInstanceId = null,
		onSelect,
		onToggleSelect,
		onQuickPlay,
		onEdit,
		onOpenFolder,
		onDelete,
		onDuplicate,
		onScreenshots,
		onNotes,
		onHealthCheck,
		viewMode = "grid"
	}: Props = $props();

	let menuOpen = $state(false);
	let bannerFailed = $state(false);
	let bannerIsLogo = $state(false);

	$effect(() => {
		profile.id;
		profile.banner;
		bannerFailed = false;
		bannerIsLogo = false;
	});

	function handleFavorite(e: MouseEvent) {
		e.stopPropagation();
		const nextFav = !profile.favorite;
		profiles.toggleFavorite(profile.id);
		instanceSetFavorite(profile.id, nextFav).catch((err) => {
			profiles.toggleFavorite(profile.id);
			toast(uiText("ui.350ccac3fb6c3c2b") + String(err), "error");
		});
	}

	onMount(() => {
		startTicker();
		return () => stopTicker();
	});

	const isRunningThis = $derived(appState.isGameRunning && appState.activeGameDetails?.profileId === profile.id);
	const isLaunchingThis = $derived(
		launchingInstanceId === profile.id ||
			(appState.isLaunching &&
				(appState.launchingProfileId === profile.id || appState.activeGameDetails?.profileId === profile.id))
	);
	const isOpening = $derived(navigatingInstanceId === profile.id);
	const lastPlayed = $derived.by(() => {
		tickerNow();
		return isRunningThis
			? uiText("ui.d1122f2d310f1106")
			: profile.lastPlayed
				? formatTimeAgo(profile.lastPlayed)
				: uiText("ui.307a3b6fb9276530");
	});
	const minutes = $derived(gamingStats.profileMinutes(profile.id));
	const playtime = $derived(
		minutes <= 0
			? isRunningThis
				? "< 1 min"
				: "0 min"
			: minutes >= 60
				? `${Math.floor(minutes / 60)}h ${minutes % 60}m`
				: `${minutes} min`
	);
	const banner = $derived(bannerFailed ? "/cinema/forest.webp" : resolveProfileBanner(profile));
	const resolvedIcon = $derived(getIconSrc(profile.icon));
	const isPixelIcon = $derived(
		resolvedIcon === "/grass_block.png" ||
			resolvedIcon === "/bedrock_block.png" ||
			resolvedIcon === "/branding/loaders/fabric.png" ||
			resolvedIcon === "/branding/loaders/neoforge.png"
	);
	const showAvatarIcon = $derived(Boolean(resolvedIcon && resolvedIcon !== "/grass_block.png"));
	const hasUpdate = $derived(Boolean(modpackUpdates.forProfile(profile.id)?.info?.hasUpdate));

	function formatLoaderLabel(loader?: string): string {
		const key = (loader || "").trim().toLowerCase();
		if (!key || key === "vanilla") return "";
		if (key === "fabric") return "Fabric";
		if (key === "forge") return "Forge";
		if (key === "neoforge") return "NeoForge";
		if (key === "quilt") return "Quilt";
		return key.charAt(0).toUpperCase() + key.slice(1);
	}

	function sentenceCase(text: string): string {
		const trimmed = text.trim();
		if (!trimmed) return "";
		return trimmed.charAt(0).toUpperCase() + trimmed.slice(1).toLowerCase();
	}

	const loaderLabel = $derived(formatLoaderLabel(profile.loader));
	const subtitleText = $derived.by(() => {
		const parts = [`Minecraft ${profile.mcVersion}`];
		if (loaderLabel) {
			parts.push(profile.loaderVersion ? `${loaderLabel} ${profile.loaderVersion}` : loaderLabel);
		} else if (profile.loaderVersion) {
			parts.push(profile.loaderVersion);
		}
		return parts.join(" · ");
	});

	const actions = $derived([
		{ label: uiText("ui.4ea489ea6c7e5d1e"), icon: Pencil, onClick: () => onEdit?.(profile) },
		{ label: uiText("screenshots.openFolderBtn"), icon: FolderOpen, onClick: () => onOpenFolder?.(profile.id) },
		{ label: uiText("ui.ac95c6bd19634d35"), icon: Copy, onClick: () => onDuplicate?.(profile.id) },
		{ label: uiText("nav.screenshots"), icon: Image, onClick: () => onScreenshots?.(profile.id) },
		{ label: uiText("ui.9306b6186e54f518"), icon: StickyNote, onClick: () => onNotes?.(profile.id) },
		{ label: uiText("ui.e695eb16e81f3704"), icon: HeartPulse, onClick: () => onHealthCheck?.(profile.id) },
		{
			label: uiText("ui.79ef883cba2c401e"),
			icon: Trash2,
			variant: "danger" as const,
			divider: true,
			onClick: () => onDelete?.(profile)
		}
	]);
</script>

<div
	role="button"
	tabindex="0"
	data-solid-surface
	class="instance-library-card group relative cursor-pointer overflow-hidden rounded-[14px] border bg-bg-elevated shadow-[0_10px_28px_rgb(0_0_0/0.35)] transition-[transform,border-color,box-shadow] duration-150 hover:-translate-y-0.5 hover:shadow-[0_16px_36px_rgb(0_0_0/0.48)] {isActive
		? 'border-brand-400/50 ring-1 ring-brand-400/20'
		: 'border-fg/[0.08] hover:border-fg/20'} {viewMode === 'grid'
		? 'flex flex-col'
		: 'flex flex-wrap items-center gap-3.5 px-4 py-3'} {isOpening
		? 'border-brand-400 ring-2 ring-brand-400 brightness-105'
		: ''}"
	onpointerenter={() => preloadRoute("/instances/" + profile.id)}
	onpointerdown={(event) => {
		if (
			event.target instanceof Element &&
			event.target.closest('button, a, input, select, textarea, [role="checkbox"], [role="menu"]')
		) {
			return;
		}
		preloadRoute("/instances/" + profile.id, true);
	}}
	onclick={(e) => {
		const target = e.target as HTMLElement | null;
		if (target?.closest('button, a, input, select, textarea, [role="checkbox"], [role="menu"]')) return;
		if (selectionMode) onToggleSelect?.(profile.id);
		else onSelect?.(profile.id);
	}}
	onkeydown={(e) => {
		if (e.key === "Enter" || e.key === " ") {
			const target = e.target as HTMLElement | null;
			if (target?.closest('button, a, input, select, textarea, [role="checkbox"], [role="menu"]')) return;
			e.preventDefault();
			if (selectionMode) onToggleSelect?.(profile.id);
			else onSelect?.(profile.id);
		}
	}}
>
	{#if isOpening}
		<div class="pointer-events-none absolute inset-0 z-30 flex items-center justify-center rounded-[14px] bg-bg-elevated/80">
			<div class="flex items-center gap-2 rounded-[10px] border border-brand-400/40 bg-bg-elevated px-3 py-1.5 text-xs font-bold text-brand-300 shadow-lg">
				<Loader2 class="h-3.5 w-3.5 animate-spin text-brand-400" />
				{uiText("ui.a89d514549530e6e")}
			</div>
		</div>
	{/if}

	{#if tagColor}
		<span
			class="absolute bottom-3 left-0 top-3 z-20 w-0.5 rounded-full"
			style:background={colorOptions.find((color) => color.value === tagColor)?.color || "rgb(var(--brand-500))"}
		></span>
	{/if}

	{#if viewMode === "grid"}
		<div class="relative h-40 overflow-hidden bg-bg-subtle/60">
			<img
				src={banner}
				alt=""
				class="instance-card-artwork h-full w-full transition-transform duration-200 group-hover:scale-[1.03] {bannerIsLogo || banner === resolvedIcon
					? 'bg-bg-subtle/80 object-contain p-4'
					: 'object-cover object-center'}"
				class:instance-card-logo={bannerIsLogo || banner === resolvedIcon}
				style:opacity={1}
				loading="eager"
				decoding="async"
				onload={(event) => {
					const image = event.currentTarget as HTMLImageElement;
					bannerIsLogo = image.naturalWidth / Math.max(1, image.naturalHeight) <= 1.2;
				}}
				onerror={() => {
					bannerFailed = true;
				}}
			/>
			<div class="pointer-events-none absolute inset-x-0 bottom-0 h-24 bg-gradient-to-t from-bg-elevated via-bg-elevated/40 to-transparent"></div>
			<div class="absolute right-3 top-3 z-10">{@render selection()}</div>
			{#if showAvatarIcon}
				<div class="absolute bottom-2.5 left-3.5 z-10 h-12 w-12 overflow-hidden rounded-[11px] border border-fg/15 bg-bg-elevated shadow-[0_6px_16px_rgb(0_0_0/0.45)]">
					<img
						src={resolvedIcon}
						alt={profile.name}
						class="h-full w-full {isPixelIcon ? 'p-1.5 object-contain [image-rendering:pixelated]' : 'object-cover'}"
						loading="eager"
						decoding="async"
						onerror={(e) => {
							(e.currentTarget as HTMLImageElement).src = "/grass_block.png";
							(e.currentTarget as HTMLImageElement).className = "h-full w-full p-1.5 object-contain [image-rendering:pixelated]";
						}}
					/>
				</div>
			{/if}
		</div>
	{:else}
		{@render selection()}
		<div class="h-12 w-12 shrink-0 overflow-hidden rounded-[11px] border border-fg/[0.08] bg-bg">
			<img
				src={resolvedIcon}
				alt={profile.name}
				class="h-full w-full {isPixelIcon ? 'p-1.5 object-contain [image-rendering:pixelated]' : 'object-cover'}"
				loading="eager"
				decoding="async"
				onerror={(e) => {
					(e.currentTarget as HTMLImageElement).src = "/grass_block.png";
					(e.currentTarget as HTMLImageElement).className = "h-full w-full p-1.5 object-contain [image-rendering:pixelated]";
				}}
			/>
		</div>
	{/if}

	<div class={viewMode === "grid" ? "flex flex-1 flex-col p-4 pt-3" : "min-w-32 flex-1"}>
		<div class="flex items-center gap-2">
			<h3 class="min-w-0 flex-1 truncate text-[15px] font-bold tracking-[-0.015em] text-fg">
				<button
					type="button"
					class="max-w-full cursor-pointer truncate text-left transition-colors duration-150 hover:text-brand-300 focus-visible:underline focus-visible:outline-none"
					onclick={() => (selectionMode ? onToggleSelect?.(profile.id) : onSelect?.(profile.id))}
				>
					{profile.name}
				</button>
			</h3>
			{#if isActive}
				<span class="shrink-0 rounded-[6px] border border-brand-400/30 bg-brand-500/15 px-2 py-0.5 text-[10px] font-semibold text-brand-300">
					{sentenceCase(uiText("ui.839d7fbe46b3b4d9"))}
				</span>
			{/if}
		</div>

		<p class="mt-0.5 truncate text-xs text-fg-muted">
			{subtitleText}
		</p>

		{#if viewMode === "grid"}
			<div class="mb-3.5">
				<dl class="mt-3.5 flex flex-wrap items-center gap-x-3.5 gap-y-1.5 text-[11px] text-fg-muted">
					<div class="flex items-center gap-1.5">
						<Clock class="h-3.5 w-3.5 text-fg-subtle" />
						<dt class="sr-only">{uiText("ui.173500a0335fc472")}</dt>
						<dd class="font-semibold tabular-nums text-fg">{playtime}</dd>
					</div>
					<div class="flex items-center gap-1.5">
						<Puzzle class="h-3.5 w-3.5 text-fg-subtle" />
						<dt class="sr-only">Mods</dt>
						<dd class="tabular-nums"><span class="font-semibold text-fg">{profile.modCount ?? 0}</span> mods</dd>
					</div>
					<div class="flex items-center gap-1.5">
						<Cpu class="h-3.5 w-3.5 text-fg-subtle" />
						<dt class="sr-only">RAM alocada</dt>
						<dd class="tabular-nums"><span class="font-semibold text-fg">{((profile.ramMb || 4096) / 1024).toFixed(1)}</span> GB</dd>
					</div>
				</dl>

				<div class="mt-2.5 flex items-center justify-between gap-2 text-[11px] text-fg-subtle">
					<span class="flex min-w-0 items-center gap-1.5 truncate">
						<span class="h-1.5 w-1.5 shrink-0 rounded-full {isRunningThis ? 'bg-success ring-2 ring-success/30' : 'bg-brand-400/70'}"></span>
						<span class="truncate">{uiText("ui.3e38d7ca2ab89f80")} {lastPlayed}</span>
					</span>
					{#if profile.diskUsage}
						<span class="shrink-0 font-mono text-[10px] tabular-nums">{formatBytes(profile.diskUsage)}</span>
					{/if}
				</div>

				{#if hasUpdate}
					<button
						type="button"
						class="mt-3 inline-flex h-7 w-full cursor-pointer items-center justify-center gap-1.5 rounded-[8px] border border-brand-400/30 bg-brand-500/15 px-2.5 text-[11px] font-semibold text-brand-300 transition-colors duration-150 hover:bg-brand-500/20"
						onclick={() => onSelect?.(profile.id)}
					>
						<Download class="h-3.5 w-3.5" />
						<span class="truncate">{uiText("refinement.packUpdate")}</span>
					</button>
				{/if}
			</div>

			<div class="instance-card-controls relative z-10 mt-auto flex flex-wrap items-center justify-between gap-2 border-t border-fg/[0.08] pt-3.5">
				{@render controls()}
			</div>
		{/if}
	</div>

	{#if viewMode === "list"}
		<div class="hidden flex-col items-end text-right text-xs lg:flex">
			<span class="inline-flex items-center gap-1.5 rounded-[8px] border border-brand-400/25 bg-brand-500/10 px-2 py-0.5 font-mono text-xs font-bold tabular-nums text-brand-300">
				<Clock class="h-3 w-3 text-brand-400" />
				{playtime}
			</span>
			<span class="mt-1 text-[11px] tabular-nums text-fg-subtle">
				{profile.modCount || 0} mods · {lastPlayed}
			</span>
		</div>
		<div class="instance-card-controls relative z-10 flex flex-wrap items-center gap-2">{@render controls()}</div>
	{/if}
</div>

{#snippet selection()}
	{#if selectionMode}
		<button
			type="button"
			role="checkbox"
			aria-checked={isSelected}
			aria-label={uiText("ui.cdcc8c2293d065b1", { arg0: profile.name })}
			class="relative z-10 grid h-8 w-8 cursor-pointer place-items-center rounded-[8px] border transition-colors duration-150 {isSelected
				? 'border-brand-400 bg-brand-500 text-brand-foreground'
				: viewMode === 'grid'
					? 'border-white/20 bg-black/60 text-white hover:bg-black/80'
					: 'border-fg/20 bg-bg text-fg hover:border-fg/30'}"
			onclick={() => onToggleSelect?.(profile.id)}
		>
			{#if isSelected}<Check class="h-4 w-4" />{/if}
		</button>
	{:else}
		<LuxTooltip text={profile.favorite ? uiText("ui.9033705b99bcc5eb") : uiText("ui.5eb5aff51b27df3d")} side="left">
			<button
				type="button"
				class="relative z-10 grid h-8 w-8 cursor-pointer place-items-center rounded-[8px] border transition-colors duration-150 {viewMode === 'grid'
					? 'border-white/10 bg-black/60 text-white/80 hover:bg-black/80 hover:text-white'
					: 'border-fg/[0.08] bg-bg text-fg-muted hover:bg-fg/10 hover:text-fg'}"
				aria-label={`Favoritar ${profile.name}`}
				aria-pressed={!!profile.favorite}
				onclick={handleFavorite}
			>
				<Star class="h-4 w-4 {profile.favorite ? 'fill-warning text-warning' : ''}" />
			</button>
		</LuxTooltip>
	{/if}
{/snippet}

{#snippet controls()}
	<div class="flex items-center gap-1">
		{#if onDelete}
			<LuxTooltip text={uiText("refinement.removeInstance", { name: profile.name })}>
				<button
					type="button"
					class="grid h-8 w-8 cursor-pointer place-items-center rounded-[8px] bg-transparent text-fg-muted transition-colors duration-150 hover:bg-danger/15 hover:text-danger disabled:opacity-40"
					aria-label={uiText("refinement.removeInstance", { name: profile.name })}
					disabled={isRunningThis || isLaunchingThis}
					onclick={() => onDelete?.(profile)}
				>
					<Trash2 class="h-4 w-4" />
				</button>
			</LuxTooltip>
		{/if}

		<LuxTooltip text={uiText("instances.openPanelTooltip")}>
			<button
				type="button"
				class="grid h-8 w-8 cursor-pointer place-items-center rounded-[8px] bg-transparent text-fg-muted transition-colors duration-150 hover:bg-fg/10 hover:text-fg"
				aria-label={`Gerenciar ${profile.name}`}
				onclick={() => onSelect?.(profile.id)}
			>
				<SquarePen class="h-4 w-4" />
			</button>
		</LuxTooltip>

		<LuxTooltip text={uiText("ui.6c5b8d86c6726795")}>
			<button
				type="button"
				class="grid h-8 w-8 cursor-pointer place-items-center rounded-[8px] bg-transparent text-fg-muted transition-colors duration-150 hover:bg-fg/10 hover:text-fg"
				aria-label={`Configurar ${profile.name}`}
				onclick={() => onEdit?.(profile)}
			>
				<Pencil class="h-4 w-4" />
			</button>
		</LuxTooltip>

		<InstanceActionsMenu bind:isOpen={menuOpen} {actions} />
	</div>

	{#if isRunningThis}
		<button
			type="button"
			data-solid-danger
			disabled={appState.isStopping}
			class="inline-flex h-9 min-w-[7rem] cursor-pointer items-center justify-center gap-1.5 rounded-[9px] bg-danger px-4 text-xs font-bold text-white shadow-[0_4px_14px_rgb(var(--danger)/0.3)] transition-[background-color,opacity,transform] duration-150 hover:opacity-90 active:scale-[0.98] disabled:opacity-50"
			onclick={async () => {
				try {
					appState.isStopping = true;
					appState.wasManuallyTerminated = true;
					await stopGame();
					appState.isGameRunning = false;
					gamingStats.onGameExit();
				} catch (e) {
					toast(uiText("ui.f635cd0acfe6def9") + String(e), "error");
				} finally {
					appState.isStopping = false;
				}
			}}
			aria-label={`Parar ${profile.name}`}
		>
			{#if appState.isStopping}
				<Loader2 class="h-4 w-4 animate-spin" />
				<span>{sentenceCase(uiText("ui.504e804c01b6e701"))}</span>
			{:else}
				<Square class="h-3.5 w-3.5 fill-current" />
				<span>{sentenceCase(uiText("ui.3a74114135495503"))}</span>
			{/if}
		</button>
	{:else}
		<button
			type="button"
			data-solid-cta
			class="inline-flex h-9 min-w-[7rem] cursor-pointer items-center justify-center gap-1.5 rounded-[9px] bg-brand-500 px-4 text-xs font-bold text-brand-foreground shadow-[0_4px_14px_rgb(var(--brand-500)/0.25)] transition-[background-color,transform] duration-150 hover:bg-brand-400 active:scale-[0.98] disabled:opacity-50"
			onclick={() => onQuickPlay?.(profile)}
			disabled={isLaunchingThis || appState.isLaunching}
			aria-label={uiText("ui.1172eaaf58da8c29", { arg0: profile.name })}
		>
			{#if isLaunchingThis}
				<Loader2 class="h-4 w-4 animate-spin" />
				<span class="max-w-28 truncate">{appState.launchStatusText || uiText("ui.dc0546b3e22c8f9e")}</span>
			{:else}
				<Play class="h-3.5 w-3.5 fill-current" />
				<span>{sentenceCase(uiText("home.play"))}</span>
			{/if}
		</button>
	{/if}
{/snippet}
