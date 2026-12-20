<script lang="ts">
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { onMount } from "svelte";
	import { gamingStats } from "$lib/stores/gamingStats.svelte";
	import InstanceActionsMenu from "./InstanceActionsMenu.svelte";
	import LuxTooltip from "$lib/components/ui/LuxTooltip.svelte";
	import Button from "$lib/components/ui/Button.svelte";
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
		entryIndex?: number;
		animateEntry?: boolean;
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
		selectionMode = false,
		isSelected = false,
		launchingInstanceId = null,
		navigatingInstanceId = null,
		entryIndex = 0,
		animateEntry = false,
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
			resolvedIcon === "/branding/loaders/fabric.png" ||
			resolvedIcon === "/branding/loaders/neoforge.png"
	);
	const hasUpdate = $derived(Boolean(modpackUpdates.forProfile(profile.id)?.info?.hasUpdate));

	function formatLoaderLabel(loader?: string): string {
		const key = (loader || "").trim().toLowerCase();
		if (!key || key === "vanilla") return "Vanilla";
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
	const subtitleText = $derived(`${loaderLabel} · ${profile.mcVersion}`);
	const subtitleTitle = $derived(
		profile.loaderVersion && loaderLabel !== "Vanilla"
			? `${loaderLabel} ${profile.loaderVersion} · Minecraft ${profile.mcVersion}`
			: `Minecraft ${profile.mcVersion} · ${loaderLabel}`
	);
	const cardBorder = $derived(
		isOpening
			? "border-brand-500/70"
			: isActive
				? "border-brand-500/45"
				: "border-border hover:border-border-strong"
	);
	const iconButtonClass = $derived(
		`grid h-9 cursor-pointer place-items-center rounded-[10px] border border-border bg-bg-subtle text-fg-muted transition-[background-color,border-color,color,transform] duration-150 hover:border-border-strong hover:bg-bg-elevated hover:text-fg active:scale-[0.97] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 motion-reduce:transition-none motion-reduce:active:scale-100 ${
			viewMode === "grid" ? "w-full" : "w-9 shrink-0"
		}`
	);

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
	aria-label={uiText("library.openInstance", { name: profile.name })}
	style:--entry-index={Math.min(entryIndex, 11)}
	class="instance-library-card group relative cursor-pointer rounded-[18px] border bg-bg-elevated p-3 text-left shadow-none transition-[border-color,box-shadow,transform] duration-200 ease-out hover:-translate-y-0.5 hover:shadow-soft focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 focus-within:z-30 motion-reduce:transform-none motion-reduce:transition-none {cardBorder} {animateEntry
		? 'instance-card-entry'
		: ''} {viewMode === 'grid' ? 'flex h-full flex-col' : 'flex h-full items-center gap-4'}"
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
		<div class="pointer-events-none absolute inset-0 z-30 flex items-center justify-center rounded-[18px] bg-bg-elevated/85">
			<div class="flex items-center gap-2 rounded-[10px] border border-border bg-bg-elevated px-3.5 py-2 text-[13px] font-medium text-fg-muted">
				<Loader2 class="h-4 w-4 animate-spin text-brand-500" />
				{uiText("ui.a89d514549530e6e")}
			</div>
		</div>
	{/if}

	{#if tagColor}
		<span
			class="absolute bottom-4 left-[5px] top-4 z-20 w-1 rounded-full"
			style:background={colorOptions.find((color) => color.value === tagColor)?.color || "rgb(var(--brand-500))"}
		></span>
	{/if}

	{#if viewMode === "grid"}
		<div class="relative grid aspect-[16/10] w-full shrink-0 place-items-center overflow-hidden rounded-[14px] border border-border bg-bg-subtle">
			{#if bannerIsLogo || banner === resolvedIcon}
				<span class="grid aspect-square h-[78%] max-w-[78%] place-items-center overflow-hidden rounded-lg border border-fg/10 bg-bg-elevated/40 shadow-soft">
					<img
						src={banner}
						alt=""
						class="instance-card-artwork instance-card-logo h-full w-full object-contain transition-transform duration-300 ease-out group-hover:scale-[1.03] motion-reduce:transform-none motion-reduce:transition-none {isPixelIcon ? 'instance-icon-pixel' : ''}"
						loading="lazy"
						decoding="async"
						onload={(event) => {
							const image = event.currentTarget as HTMLImageElement;
							if (image.naturalWidth > 0 && image.naturalWidth <= 128 && image.naturalHeight <= 128) image.classList.add("instance-icon-pixel");
						}}
						onerror={() => {
							bannerFailed = true;
						}}
					/>
				</span>
			{:else}
				<img
					src={banner}
					alt=""
					class="instance-card-artwork absolute inset-0 h-full w-full object-cover object-center transition-transform duration-300 ease-out group-hover:scale-[1.03] motion-reduce:transform-none motion-reduce:transition-none"
					style:opacity={1}
					loading="lazy"
					decoding="async"
					onload={(event) => {
						const image = event.currentTarget as HTMLImageElement;
						bannerIsLogo = image.naturalWidth / Math.max(1, image.naturalHeight) <= 1.2;
					}}
					onerror={() => {
						bannerFailed = true;
					}}
				/>
			{/if}
			{#if hasUpdate}
				<button
					type="button"
					class="absolute left-2 top-2 z-10 inline-flex h-8 max-w-[calc(100%-4.5rem)] cursor-pointer items-center gap-1.5 whitespace-nowrap rounded-full border border-brand-500/40 bg-bg-elevated/95 px-2.5 text-xs font-medium text-brand-400 transition-colors duration-150 hover:bg-bg-subtle focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70"
					onclick={() => onSelect?.(profile.id)}
				>
					<Download class="h-3.5 w-3.5 shrink-0" />
					<span class="truncate">{uiText("refinement.packUpdate")}</span>
				</button>
			{/if}
			<div class="absolute right-2 top-2 z-10">{@render selection(true)}</div>
			<div class="absolute bottom-2.5 right-2.5 z-10">{@render playButton(true)}</div>
		</div>
	{:else}
		<div class="grid h-16 w-16 shrink-0 place-items-center overflow-hidden rounded-xl border border-border bg-bg-subtle p-1.5">
			<img
				src={resolvedIcon}
				alt=""
				class="h-full w-full rounded-[11px] {isPixelIcon ? 'instance-icon-pixel object-cover' : 'object-cover'}"
				loading="lazy"
				decoding="async"
				onload={(event) => {
					const image = event.currentTarget as HTMLImageElement;
					if (image.naturalWidth > 0 && image.naturalWidth <= 128 && image.naturalHeight <= 128) image.classList.add("instance-icon-pixel");
				}}
				onerror={(e) => {
					const image = e.currentTarget as HTMLImageElement;
					image.src = "/grass_block.png";
					image.classList.add("instance-icon-pixel");
				}}
			/>
		</div>
	{/if}

	<div class={viewMode === "grid" ? "flex min-w-0 flex-1 flex-col px-0.5 pb-0.5 pt-3.5" : "min-w-0 flex-1"}>
		<div class="flex items-center gap-2">
			<h3 class="min-w-0 flex-1 text-base font-semibold leading-snug text-fg">
				<button
					type="button"
					title={profile.name}
					class="line-clamp-2 max-w-full cursor-pointer break-words text-left focus-visible:underline focus-visible:outline-none"
					onclick={() => (selectionMode ? onToggleSelect?.(profile.id) : onSelect?.(profile.id))}
				>
					{profile.name}
				</button>
			</h3>
			{#if isActive}
				<span class="shrink-0 rounded-full border border-brand-500/35 bg-brand-500/10 px-2 py-0.5 text-[11px] font-medium text-brand-400">
					{sentenceCase(uiText("ui.839d7fbe46b3b4d9"))}
				</span>
			{/if}
		</div>

		<p class="mt-1 truncate text-[13px] text-fg-muted" title={subtitleTitle}>{subtitleText}</p>

		<dl class="mt-2.5 flex flex-wrap items-center gap-x-3.5 gap-y-1 text-xs text-fg-muted">
			<div class="flex items-center gap-1.5">
				<Clock class="h-3.5 w-3.5 text-fg-subtle" />
				<dt class="sr-only">{uiText("ui.173500a0335fc472")}</dt>
				<dd class="font-medium tabular-nums text-fg">{playtime}</dd>
			</div>
			<div class="flex items-center gap-1.5">
				<Puzzle class="h-3.5 w-3.5 text-fg-subtle" />
				<dt class="sr-only">Mods</dt>
				<dd class="tabular-nums">{uiText("instances.modsCount", { count: profile.modCount ?? 0 })}</dd>
			</div>
			<div class="flex min-w-0 items-center gap-1.5">
				<span class="h-1.5 w-1.5 shrink-0 rounded-full {isRunningThis ? 'bg-brand-400' : 'bg-fg-subtle/60'}"></span>
				<dt class="sr-only">{uiText("ui.3e38d7ca2ab89f80")}</dt>
				<dd class="truncate">{uiText("ui.3e38d7ca2ab89f80")} {lastPlayed}</dd>
			</div>
		</dl>

		{#if viewMode === "list" && hasUpdate}
			<button
				type="button"
				class="mt-2 inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-full border border-brand-500/40 bg-brand-500/[0.08] px-2.5 text-xs font-medium text-brand-400 transition-colors duration-150 hover:bg-brand-500/[0.14] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70"
				onclick={() => onSelect?.(profile.id)}
			>
				<Download class="h-3.5 w-3.5" />
				<span class="truncate">{uiText("refinement.packUpdate")}</span>
			</button>
		{/if}

		{#if viewMode === "grid"}
			<div class="instance-card-controls relative z-10 mt-auto pt-3">{@render controls()}</div>
		{/if}
	</div>

	{#if viewMode === "list"}
		<div class="relative z-10 flex shrink-0 items-center gap-2">
			{@render selection(false)}
			{@render controls()}
			{@render playButton(false)}
		</div>
	{/if}
</div>

{#snippet selection(overlay: boolean)}
	{#if selectionMode}
		<button
			type="button"
			role="checkbox"
			aria-checked={isSelected}
			aria-label={uiText("ui.cdcc8c2293d065b1", { arg0: profile.name })}
			class="relative z-10 grid h-9 w-9 cursor-pointer place-items-center rounded-[10px] border transition-[background-color,border-color,color,transform] duration-150 active:scale-[0.97] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 motion-reduce:transition-none {isSelected
				? 'border-brand-500 bg-brand-500 text-brand-foreground'
				: 'border-border bg-bg-elevated/95 text-fg-muted hover:border-border-strong hover:text-fg'}"
			onclick={() => onToggleSelect?.(profile.id)}
		>
			{#if isSelected}<Check class="h-[18px] w-[18px]" />{/if}
		</button>
	{:else}
		<LuxTooltip text={profile.favorite ? uiText("library.removeFavorite") : uiText("library.addFavorite")} side="left">
			<button
				type="button"
				class="relative z-10 grid h-9 w-9 cursor-pointer place-items-center rounded-[10px] border border-border bg-bg-elevated/95 transition-[opacity,background-color,border-color,color,transform] duration-150 hover:border-border-strong hover:bg-bg-subtle active:scale-[0.97] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 motion-reduce:transition-none {profile.favorite
					? 'text-warning opacity-100'
					: overlay
						? 'pointer-events-none text-fg-subtle opacity-0 hover:text-fg focus-visible:pointer-events-auto focus-visible:opacity-100 group-focus-within:pointer-events-auto group-focus-within:opacity-100 group-hover:pointer-events-auto group-hover:opacity-100'
						: 'text-fg-subtle hover:text-fg'}"
				aria-label={`${profile.favorite ? uiText("library.removeFavorite") : uiText("library.addFavorite")}: ${profile.name}`}
				aria-pressed={!!profile.favorite}
				onclick={handleFavorite}
			>
				<Star class="h-[18px] w-[18px] {profile.favorite ? 'fill-warning text-warning' : ''}" />
			</button>
		</LuxTooltip>
	{/if}
{/snippet}

{#snippet controls()}
	<div class={viewMode === "grid" ? "grid grid-cols-4 gap-2" : "flex items-center gap-2"}>
		{#if onDelete}
			<LuxTooltip text={uiText("refinement.removeInstance", { name: profile.name })}>
				<button
					type="button"
					class="{iconButtonClass} hover:border-danger/40 hover:bg-danger/10 hover:text-danger disabled:pointer-events-none disabled:opacity-40"
					aria-label={uiText("refinement.removeInstance", { name: profile.name })}
					disabled={isRunningThis || isLaunchingThis}
					onclick={() => onDelete?.(profile)}
				>
					<Trash2 class="h-[18px] w-[18px]" />
				</button>
			</LuxTooltip>
		{/if}

		<LuxTooltip text={uiText("instances.openPanelTooltip")}>
			<button
				type="button"
				class={iconButtonClass}
				aria-label={`${uiText("instances.openPanelTooltip")}: ${profile.name}`}
				onclick={() => onSelect?.(profile.id)}
			>
				<SquarePen class="h-[18px] w-[18px]" />
			</button>
		</LuxTooltip>

		<LuxTooltip text={uiText("instances.editTooltip")}>
			<button
				type="button"
				class={iconButtonClass}
				aria-label={`${uiText("instances.editTooltip")}: ${profile.name}`}
				onclick={() => onEdit?.(profile)}
			>
				<Pencil class="h-[18px] w-[18px]" />
			</button>
		</LuxTooltip>

		<InstanceActionsMenu bind:isOpen={menuOpen} {actions} triggerClass={viewMode === "grid" ? "h-9 w-full" : "h-9 w-9"} />
	</div>
{/snippet}

{#snippet playButton(overlay: boolean)}
	{#if isRunningThis}
		<Button
			variant="danger"
			size={overlay ? "md" : "lg"}
			data-solid-danger
			disabled={appState.isStopping}
			class={overlay
				? "bg-bg-elevated/95 px-3.5 shadow-soft disabled:opacity-100"
				: "min-w-28 px-4"}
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
			aria-label={uiText("library.stopInstance", { name: profile.name })}
		>
			{#if appState.isStopping}
				<Loader2 class="h-[18px] w-[18px] animate-spin" />
				<span>{sentenceCase(uiText("ui.504e804c01b6e701"))}</span>
			{:else}
				<Square class="h-4 w-4 fill-current" />
				<span>{sentenceCase(uiText("ui.3a74114135495503"))}</span>
			{/if}
		</Button>
	{:else}
		<Button
			variant="play"
			size={overlay ? "md" : "lg"}
			data-solid-cta
			class={overlay
				? `px-3.5 shadow-soft transition-[opacity,transform,background-color] duration-200 ease-out focus-visible:pointer-events-auto focus-visible:translate-y-0 focus-visible:opacity-100 group-focus-within:pointer-events-auto group-focus-within:translate-y-0 group-focus-within:opacity-100 group-hover:pointer-events-auto group-hover:translate-y-0 group-hover:opacity-100 motion-reduce:translate-y-0 motion-reduce:transition-none ${
						isLaunchingThis
							? "translate-y-0 opacity-100 disabled:opacity-100"
							: "pointer-events-none translate-y-1.5 opacity-0 disabled:opacity-0"
					}`
				: "min-w-28 px-4"}
			onclick={() => onQuickPlay?.(profile)}
			disabled={isLaunchingThis || appState.isLaunching}
			aria-label={uiText("ui.1172eaaf58da8c29", { arg0: profile.name })}
		>
			{#if isLaunchingThis}
				<Loader2 class="h-[18px] w-[18px] animate-spin" />
				<span class="max-w-32 truncate">{appState.launchStatusText || uiText("ui.dc0546b3e22c8f9e")}</span>
			{:else}
				<Play class="h-[18px] w-[18px] fill-current" />
				<span>{uiText("instances.play")}</span>
			{/if}
		</Button>
	{/if}
{/snippet}

<style>
	.instance-card-entry {
		animation: instance-card-in 340ms cubic-bezier(0.2, 0, 0, 1) backwards;
		animation-delay: calc(var(--entry-index, 0) * 35ms);
	}

	@keyframes instance-card-in {
		from {
			opacity: 0;
			transform: translateY(10px);
		}
		to {
			opacity: 1;
			transform: translateY(0);
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.instance-card-entry {
			animation: none;
		}
	}
</style>
