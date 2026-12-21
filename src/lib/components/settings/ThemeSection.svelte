<script lang="ts">
import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
    import { button as launcherButton } from "$lib/components/ui/button";
    import { onMount } from "svelte";
	import { Check, Sparkles, Image, Upload, Trash2, Moon, Sun } from "lucide-svelte";
	import WallpaperThumbnail from "./WallpaperThumbnail.svelte";
    import { importWallpaper } from "$lib/api/wallpaper";
	import { themeStore, THEMES, ACCENTS, BACKGROUNDS } from "$lib/stores/theme.svelte";
	import { settings } from "$lib/stores/settings.svelte";
	import { appState } from "$lib/stores/app.svelte";
	import { schedulePersist, persistNow } from "$lib/stores/persistence.svelte";
	import { startSoundscape, stopSoundscape, setSoundscapeVolume } from "$lib/utils/sound";
	import { open } from "@tauri-apps/plugin-dialog";
	import { useTranslation } from "$lib/i18n/useTranslation.svelte";
	import SegmentedControl from "$lib/components/ui/SegmentedControl.svelte";
	import { SEASONAL_THEMES, SEASONAL_THEME_IDS, resolveSeasonalTheme, isSeasonalThemeMode, type SeasonalThemeId, type SeasonalThemeMode } from "$lib/utils/seasonalTheme";

	type Props = {
		onSave?: () => void;
        section?: "all" | "appearance" | "wallpaper";
	};

	let { onSave, section = "all" }: Props = $props();
	const { t } = useTranslation();

	function getThemeName(id: string): string {
		if (id === "dark") return t("settings.appearanceOptions.themeDarkName");
		if (id === "light") return t("settings.appearanceOptions.themeLightName");
		if (id === "oled") return "OLED";
		if (id === "system") return t("settings.appearanceOptions.themeSystemName");
		return THEMES[id]?.name ?? id;
	}

	function getBgName(id: string): string {
		const map: Record<string, string> = {
			obsidian: t("settings.appearanceOptions.bgObsidian"),
			cosmos: t("settings.appearanceOptions.bgCosmos"),
			aurora: t("settings.appearanceOptions.bgAurora"),
			sakura: t("settings.appearanceOptions.bgSakura"),
			lush: t("settings.appearanceOptions.bgLush"),
		};
		return map[id] || BACKGROUNDS[id]?.name || id;
	}

	function getAccentName(id: string): string {
		const map: Record<string, string> = {
			gold: t("settings.appearanceOptions.accentGold"),
			rose: t("settings.appearanceOptions.accentRose"),
			violet: t("settings.appearanceOptions.accentViolet"),
			orange: t("settings.appearanceOptions.accentOrange"),
			blue: t("settings.appearanceOptions.accentBlue"),
			cyan: t("settings.appearanceOptions.accentCyan"),
			emerald: t("settings.appearanceOptions.accentEmerald"),
			purple: t("settings.appearanceOptions.accentPurple"),
		};
		return map[id] || ACCENTS[id]?.name || id;
	}

	let currentTheme = $derived(themeStore.theme);
	let currentAccent = $derived(themeStore.accent);
	let currentBackground = $derived(themeStore.background);

	const blurEffects = $derived(settings.value.blur !== false);
	const liveWallpaper = $derived(settings.value.liveWallpaper !== false);
	const animatedNativeWallpaper = $derived(settings.value.animatedNativeWallpaper !== false);
	const soundscapesEnabled = $derived(settings.value.soundscapesEnabled !== false);
	const soundscapeVolume = $derived(settings.value.soundscapeVolume ?? 0.2);
    let systemReducedMotion = $state(false);
    const motionLimited = $derived(settings.value.animations === false || appState.performanceMode || systemReducedMotion && settings.value.respectReducedMotion !== false);
    onMount(() => {
        const query = matchMedia('(prefers-reduced-motion: reduce)');
        const update = () => { systemReducedMotion = query.matches; };
        update();
        query.addEventListener('change', update);
        return () => query.removeEventListener('change', update);
    });
    function enableMotion() {
        appState.performanceMode = false;
        settings.patch({ animations: true, respectReducedMotion: false, performanceMode: false });
        schedulePersist();
    }

	async function handleImportWallpaper() {
		try {
			const selected = await open({
				multiple: false,
				filters: [
					{
						name: uiText("ui.dd33c7dbf640a6af"),
						extensions: ["mp4", "webm", "gif", "png", "jpg", "jpeg", "webp"]
					}
				]
			});
			if (!selected || typeof selected !== "string") return;
			const isVideo = selected.toLowerCase().endsWith(".mp4") || selected.toLowerCase().endsWith(".webm");
			const managedPath = await importWallpaper(selected);
            themeStore.setCustomWallpaper(managedPath, isVideo ? "video" : "image", selected);
            await persistNow({ throwOnError: true });
			onSave?.();
		} catch (e) {
			console.error(String(e));
		}
	}

	function selectTheme(tId: string) {
		themeStore.setTheme(tId);
		const mapped =
			tId === "light"
				? "default-light"
				: tId === "oled"
					? "oled"
					: tId === "system"
						? "system"
						: "default-dark";
		settings.patch({
			theme: mapped
		});
		schedulePersist();
		onSave?.();
	}

	function selectBackground(bgId: string) {
		themeStore.setBackground(bgId);
		onSave?.();
	}

	function selectWallpaper(url: string) {
		if (!themeStore.selectWallpaper(url)) return;
		onSave?.();
	}

	function removeWallpaper(url: string) {
		themeStore.removeWallpaper(url);
		onSave?.();
	}

	function selectAccent(aId: string) {
		themeStore.setAccent(aId);
		settings.patch({
			accentTheme: aId as import("$lib/stores/settings.svelte").AccentTheme
		});
		schedulePersist();
		onSave?.();
	}

	function toggleLiveWallpaper() {
		settings.patch({ liveWallpaper: !liveWallpaper });
		schedulePersist();
	}

	function toggleAnimatedNativeWallpaper() {
		settings.patch({ animatedNativeWallpaper: !animatedNativeWallpaper });
		schedulePersist();
		onSave?.();
	}

	function toggleSoundscapes() {
		const next = !soundscapesEnabled;
		settings.patch({ soundscapesEnabled: next });
		schedulePersist();
		if (next) {
			startSoundscape("overworld");
		} else {
			stopSoundscape();
		}
	}

	function handleSoundscapeVolumeChange(e: Event) {
		const target = e.target as HTMLInputElement;
		const vol = parseFloat(target.value);
		settings.patch({ soundscapeVolume: vol });
		schedulePersist();
		setSoundscapeVolume(vol);
	}

	const seasonalMode = $derived(isSeasonalThemeMode(settings.value.seasonalThemeMode) ? settings.value.seasonalThemeMode : "off");
	const seasonalSegment = $derived(seasonalMode === "off" ? "off" : seasonalMode === "auto" ? "auto" : "manual");
	const autoSeason = $derived(resolveSeasonalTheme("auto"));

	function getSeasonName(id: SeasonalThemeId): string {
		if (id === "christmas") return t("settings.appearanceOptions.seasonalChristmas");
		if (id === "new-year") return t("settings.appearanceOptions.seasonalNewYear");
		if (id === "easter") return t("settings.appearanceOptions.seasonalEaster");
		if (id === "junina") return t("settings.appearanceOptions.seasonalJunina");
		return t("settings.appearanceOptions.seasonalHalloween");
	}

	function selectSeasonalSegment(value: string) {
		const next: SeasonalThemeMode = value === "manual" ? (autoSeason ?? "christmas") : value === "auto" ? "auto" : "off";
		if (next === seasonalMode) return;
		settings.patch({ seasonalThemeMode: next });
		schedulePersist();
		onSave?.();
	}

	function selectSeason(id: SeasonalThemeId) {
		if (id === seasonalMode) return;
		settings.patch({ seasonalThemeMode: id });
		schedulePersist();
		onSave?.();
	}

	function toggleBlur() {
		settings.patch({ blur: !blurEffects });
		schedulePersist();
	}


</script>

<div class="space-y-6">
    {#if section !== "wallpaper" && motionLimited}
        <div class="flex flex-wrap items-center justify-between gap-6 border-t border-border/60 py-4 text-left">
            <div><p class="text-sm font-semibold">{uiText('refinement.motionTitle')}</p><p class="mt-1 text-xs text-fg-muted">{uiText('refinement.motionHelp')}</p></div>
            <button type="button" class={launcherButton({variant:'secondary',size:'md'})} onclick={enableMotion}><Sparkles class="h-4 w-4" />{uiText('refinement.motionEnable')}</button>
        </div>
    {/if}
    {#if section !== "wallpaper"}
	<div>
		<div class="flex items-baseline justify-between gap-3">
			<div>
				<h3 class="text-[15px] font-semibold tracking-[-0.01em] text-fg">{t("settings.appearanceOptions.colorTheme")}</h3>
				<p class="mt-0.5 text-[13px] text-fg-muted">{t("settings.appearanceOptions.colorThemeDesc")}</p>
			</div>
		</div>
		<div class="mt-3.5 grid grid-cols-2 gap-3 sm:grid-cols-4" role="radiogroup" aria-label={t("settings.appearanceOptions.colorTheme")}>
			{#each Object.values(THEMES) as th (th.id)}
				{@const selected = currentTheme === th.id}
				{@const isLightCard = th.id === "light"}
				{@const isOledCard = th.id === "oled"}
				{@const isSystemCard = th.id === "system"}
				<button
					type="button"
					role="radio"
					aria-checked={selected}
					onclick={() => selectTheme(th.id)}
					class="group flex cursor-pointer flex-col overflow-hidden rounded-[13px] border text-left transition-[border-color,background-color,transform] duration-150 active:scale-[0.985] {selected
						? 'border-brand-400 bg-brand-500/[0.09] ring-2 ring-brand-400/45'
						: 'border-fg/[0.09] bg-bg-subtle/40 hover:-translate-y-px hover:border-fg/[0.24]'}"
				>
					<!-- Authentic mini Luxmc shell preview -->
					<div
						class="relative flex h-[92px] w-full overflow-hidden p-2.5"
						style="background-color: {isLightCard ? '#eef1f6' : isOledCard ? '#000000' : isSystemCard ? '#14171d' : '#13151a'};"
					>
						{#if isSystemCard}
							<div class="pointer-events-none absolute inset-y-0 right-0 w-1/2 bg-[#eef1f6]/90"></div>
						{/if}
						<div class="relative z-10 flex h-full w-full gap-1.5">
							<!-- Mini Sidebar -->
							<div
								class="flex w-5 shrink-0 flex-col items-center gap-1 rounded-[5px] py-1.5"
								style="background-color: {isLightCard ? '#dfe4ed' : isOledCard ? '#0a0b0d' : '#1b1e25'};"
							>
								<span class="h-1.5 w-2.5 rounded-full bg-brand-400"></span>
								<span class="h-1 w-2.5 rounded-full" style="background-color: {isLightCard ? '#94a3b8' : 'rgba(255,255,255,0.22)'};"></span>
								<span class="h-1 w-2.5 rounded-full" style="background-color: {isLightCard ? '#cbd5e1' : 'rgba(255,255,255,0.14)'};"></span>
							</div>
							<!-- Mini Recessed Stage -->
							<div
								class="flex flex-1 flex-col justify-between rounded-[6px] border p-2"
								style="background-color: {isLightCard ? '#ffffff' : isOledCard ? '#0d0e11' : '#1f232b'}; border-color: {isLightCard ? 'rgba(15,23,42,0.08)' : 'rgba(255,255,255,0.07)'};"
							>
								<div class="flex items-center justify-between gap-1.5">
									<div class="h-1.5 w-1/2 rounded-full" style="background-color: {isLightCard ? '#334155' : 'rgba(255,255,255,0.72)'};"></div>
									<div class="h-2.5 w-6 rounded-[4px] bg-brand-400/90"></div>
								</div>
								<div class="space-y-1">
									<div class="h-1.5 w-4/5 rounded-full" style="background-color: {isLightCard ? '#cbd5e1' : 'rgba(255,255,255,0.18)'};"></div>
									<div class="h-1.5 w-3/5 rounded-full" style="background-color: {isLightCard ? '#e2e8f0' : 'rgba(255,255,255,0.1)'};"></div>
								</div>
							</div>
						</div>
					</div>
					<div class="flex items-center justify-between gap-2 border-t border-fg/[0.07] bg-bg-subtle/75 px-3.5 py-3">
						<div class="flex min-w-0 items-center gap-2.5">
							<span
								class="grid h-4 w-4 shrink-0 place-items-center rounded-full border transition-colors {selected
									? 'border-brand-400 bg-brand-500/20'
									: 'border-fg/25 bg-transparent'}"
							>
								{#if selected}
									<span class="h-1.5 w-1.5 rounded-full bg-brand-400"></span>
								{/if}
							</span>
							<span class="truncate text-sm font-semibold text-fg">{getThemeName(th.id)}</span>
						</div>
						{#if th.id === "dark"}
							<Moon class="h-3 w-3 shrink-0 text-fg-subtle" />
						{:else if th.id === "light"}
							<Sun class="h-3 w-3 shrink-0 text-fg-subtle" />
						{/if}
					</div>
				</button>
			{/each}
		</div>
	</div>
    {/if}
    {#if section !== "appearance"}
	<!-- Personalização de Fundo / Wallpaper -->
	<div>
		<div class="flex items-center gap-2 mb-2.5">
			<Image class="w-4 h-4 text-brand-500" />
			<span class="text-xs font-bold text-fg uppercase tracking-wider">{t("settings.appearanceOptions.launcherBg")}</span>
		</div>
		<div class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-2.5">
			<!-- Botão Importar Wallpaper Personalizado -->
			<button
				type="button"
				class="flex cursor-pointer flex-col items-center gap-2 rounded-xl border border-dashed border-border bg-bg-elevated p-3 transition-[border-color,background-color,transform] duration-150 hover:border-brand-400/60 hover:bg-brand-500/[0.06] active:scale-[0.985]"
				onclick={handleImportWallpaper}
				title={t("settings.appearanceOptions.importWallpaperTooltip")}
			>
				<div class="w-full aspect-video rounded-xl border border-fg/10 bg-fg/[0.04] shadow-inner flex items-center justify-center relative overflow-hidden text-brand-500">
					<Upload class="w-5 h-5 stroke-[2]" />
				</div>
				<span class="block min-w-0 w-full text-[12.5px] font-semibold text-fg/90 truncate">{t("settings.appearanceOptions.importWallpaper")}</span>
			</button>

            {#each themeStore.wallpaperLibrary as wallpaper (wallpaper.url)}
				<div class="relative min-w-0" title={wallpaper.url}>
					<button
						type="button"
						class="flex w-full cursor-pointer flex-col items-center gap-2 rounded-lg border bg-bg-elevated p-3 transition-colors duration-150 {currentBackground === 'custom' && themeStore.customWallpaperUrl === wallpaper.url ? 'border-brand-400 ring-2 ring-brand-400/40' : 'border-border hover:border-border-strong'}"
						onclick={() => selectWallpaper(wallpaper.url)}
						aria-label={uiText("ui.fa331a451c4e16e1", {arg0: (wallpaper.name)})}
					>
						<div class="w-full aspect-video rounded-xl border border-fg/10 flex items-center justify-center relative overflow-hidden bg-bg">
							<WallpaperThumbnail url={wallpaper.url} type={wallpaper.type} />
							{#if currentBackground === "custom" && themeStore.customWallpaperUrl === wallpaper.url}
								<div class="absolute inset-0 bg-black/30 flex items-center justify-center">
									<div class="w-6 h-6 rounded-full bg-brand-500 text-brand-foreground flex items-center justify-center shadow-md">
										<Check class="w-3.5 h-3.5 stroke-[3]" />
									</div>
								</div>
							{/if}
						</div>
						<span class="w-full text-[12.5px] font-semibold text-fg/90 truncate">{wallpaper.name}</span>
					</button>
					<button type="button" class={launcherButton({ variant: "danger", size: "icon", class: "absolute top-2 right-2 h-8 w-8 rounded-full" })} onclick={() => removeWallpaper(wallpaper.url)} aria-label={uiText("ui.b4732d72f959f8b2", {arg0: (wallpaper.name)})} title={uiText("ui.965aaaed9892ba29")}>
						<Trash2 class="w-3.5 h-3.5" />
					</button>
				</div>
			{/each}

			{#each Object.values(BACKGROUNDS) as bg}
				<button
					type="button"
					class="flex cursor-pointer flex-col items-center gap-2 rounded-lg border bg-bg-elevated p-3 transition-colors duration-150 {currentBackground === bg.id ? 'border-brand-400 ring-2 ring-brand-400/40' : 'border-border hover:border-border-strong'}"
					onclick={() => selectBackground(bg.id)}
				>
					<div class="w-full aspect-video rounded-xl border border-fg/10 shadow-inner flex items-center justify-center relative overflow-hidden bg-cover bg-center" style="background: {bg.preview};">
						{#if currentBackground === bg.id}
							<div class="w-6 h-6 rounded-full bg-brand-500 text-brand-foreground flex items-center justify-center shadow-md">
								<Check class="w-3.5 h-3.5 stroke-[3]" />
							</div>
						{/if}
					</div>
					<span class="block min-w-0 w-full text-[12.5px] font-semibold text-fg/90 truncate">{getBgName(bg.id)}</span>
				</button>
			{/each}
		</div>

		{#if section === "wallpaper"}
			<div class="mt-4 flex items-center justify-between gap-6 border-t border-border/60 py-4 text-left">
				<div class="min-w-0 flex-1 space-y-0.5">
					<div class="text-[13px] font-semibold text-fg">{t("settings.appearanceOptions.animateNativeWallpaper")}</div>
					<div class="text-xs leading-relaxed text-fg-muted">{t("settings.appearanceOptions.animateNativeWallpaperDesc")}</div>
				</div>
				<button
					type="button"
					role="switch"
					aria-label={t("settings.appearanceOptions.animateNativeWallpaper")}
					aria-checked={animatedNativeWallpaper}
					class="relative h-6 w-11 shrink-0 cursor-pointer rounded-full transition-colors duration-150 {animatedNativeWallpaper ? 'bg-brand-500' : 'bg-fg/15'}"
					onclick={toggleAnimatedNativeWallpaper}
				>
					<span class="block h-5 w-5 rounded-full transition-transform duration-150 {animatedNativeWallpaper ? 'translate-x-5 bg-bg-overlay' : 'translate-x-0 bg-fg'}"></span>
				</button>
			</div>
			<div class="flex items-center justify-between gap-6 border-t border-border/60 py-4 text-left">
				<div class="min-w-0 flex-1 space-y-0.5">
					<div class="text-[13px] font-semibold text-fg">{t("settings.appearanceOptions.liveWallpaper")}</div>
					<div class="text-xs leading-relaxed text-fg-muted">{t("settings.appearanceOptions.liveWallpaperDesc")}</div>
				</div>
				<button
					type="button"
					role="switch"
					aria-label={t("settings.appearanceOptions.liveWallpaper")}
					aria-checked={liveWallpaper}
					class="relative h-6 w-11 shrink-0 cursor-pointer rounded-full transition-colors duration-150 {liveWallpaper ? 'bg-brand-500' : 'bg-fg/15'}"
					onclick={toggleLiveWallpaper}
				>
					<span class="block h-5 w-5 rounded-full transition-transform duration-150 {liveWallpaper ? 'translate-x-5 bg-bg-overlay' : 'translate-x-0 bg-fg'}"></span>
				</button>
			</div>
		{/if}
	</div>

    {/if}
    {#if section !== "wallpaper"}
	<!-- Destaque & Acentos -->
	<div>
		<div class="mb-2.5 flex items-center justify-between gap-2">
			<h3 class="text-[13.5px] font-semibold tracking-[-0.01em] text-fg">{t("settings.appearanceOptions.accentColor")}</h3>
		</div>
		<div class="grid grid-cols-2 gap-2 sm:grid-cols-4">
			{#each Object.values(ACCENTS) as ac}
				{@const isSelected = currentAccent === ac.id}
				<button
					type="button"
					class="flex h-[42px] cursor-pointer items-center gap-2.5 rounded-[11px] border px-3.5 transition-[color,background-color,border-color,transform] duration-140 active:scale-[0.985] {isSelected
						? 'border-brand-400/70 bg-brand-500/[0.16] text-fg ring-1 ring-brand-400/40'
						: 'border-fg/[0.08] bg-bg-subtle/45 text-fg-muted hover:border-fg/[0.18] hover:bg-bg-subtle/75 hover:text-fg'}"
					onclick={() => selectAccent(ac.id)}
				>
					<span
						class="h-4 w-4 shrink-0 rounded-full ring-2 ring-white/15"
						style="background-color: {ac.hex};"
					></span>
					<span class="min-w-0 flex-1 truncate text-left text-[13px] font-semibold">{getAccentName(ac.id)}</span>
					{#if isSelected}
						<Check class="h-4 w-4 shrink-0 text-brand-300" strokeWidth={2.6} />
					{/if}
				</button>
			{/each}
		</div>
	</div>

	<div>
		<div class="mb-2.5">
			<h3 class="text-[13.5px] font-semibold tracking-[-0.01em] text-fg">{t("settings.appearanceOptions.seasonalTitle")}</h3>
			<p class="mt-0.5 text-[12.5px] leading-relaxed text-fg-muted">{t("settings.appearanceOptions.seasonalDesc")}</p>
		</div>
		<SegmentedControl
			value={seasonalSegment}
			ariaLabel={t("settings.appearanceOptions.seasonalTitle")}
			options={[
				{ value: "off", label: t("settings.appearanceOptions.seasonalOff") },
				{ value: "auto", label: t("settings.appearanceOptions.seasonalAuto") },
				{ value: "manual", label: t("settings.appearanceOptions.seasonalManual") }
			]}
			onChange={selectSeasonalSegment}
		/>
		{#if seasonalMode === "auto"}
			<p class="mt-2.5 text-[12.5px] text-fg-muted" role="status">
				{autoSeason ? t("settings.appearanceOptions.seasonalAutoActive", { season: getSeasonName(autoSeason) }) : t("settings.appearanceOptions.seasonalAutoNone")}
			</p>
		{:else if seasonalSegment === "manual"}
			<p class="mt-2.5 text-[12.5px] text-fg-muted">{t("settings.appearanceOptions.seasonalManualHint")}</p>
			<div class="mt-2.5 grid grid-cols-2 gap-2 sm:grid-cols-3" role="radiogroup" aria-label={t("settings.appearanceOptions.seasonalTitle")}>
				{#each SEASONAL_THEME_IDS as id (id)}
					{@const selected = seasonalMode === id}
					<button
						type="button"
						role="radio"
						aria-checked={selected}
						onclick={() => selectSeason(id)}
						class="flex h-[42px] cursor-pointer items-center gap-2.5 rounded-[11px] border px-3 transition-[color,background-color,border-color,transform] duration-140 active:scale-[0.985] {selected
							? 'border-brand-400/70 bg-brand-500/[0.16] text-fg ring-1 ring-brand-400/40'
							: 'border-fg/[0.08] bg-bg-subtle/45 text-fg-muted hover:border-fg/[0.18] hover:bg-bg-subtle/75 hover:text-fg'}"
					>
						<span class="h-5 w-8 shrink-0 rounded-md border border-fg/10" style="background: {SEASONAL_THEMES[id].preview};"></span>
						<span class="min-w-0 flex-1 truncate text-left text-[13px] font-semibold">{getSeasonName(id)}</span>
						{#if selected}
							<Check class="h-4 w-4 shrink-0 text-brand-300" strokeWidth={2.6} />
						{/if}
					</button>
				{/each}
			</div>
		{/if}
	</div>

	<!-- Efeitos & Otimizações Visuais -->
	<div class="divide-y divide-border/60 overflow-hidden rounded-xl border border-border bg-bg-elevated">
		{#each [
			{ title: t("settings.appearanceOptions.soundscapes"), desc: t("settings.appearanceOptions.soundscapesDesc"), val: soundscapesEnabled, toggle: toggleSoundscapes },
			{ title: t("settings.appearanceOptions.blur"), desc: t("settings.appearanceOptions.blurDesc"), val: blurEffects, toggle: toggleBlur }
		] as opt}
			<div class="flex items-center justify-between gap-4 px-5 py-4 transition-colors hover:bg-fg/[0.03]">
				<div class="min-w-0 flex-1">
					<div class="text-[13.5px] font-semibold leading-snug text-fg">{opt.title}</div>
					<div class="mt-0.5 text-[12.5px] leading-relaxed text-fg-muted">{opt.desc}</div>
				</div>
				<button
					type="button"
					role="switch"
					aria-label={opt.title}
					aria-checked={opt.val}
					class="relative flex h-[22px] w-10 shrink-0 cursor-pointer items-center rounded-full border p-0.5 transition-colors duration-150 {opt.val ? 'border-brand-400/50 bg-brand-500' : 'border-fg/[0.14] bg-fg/[0.14] hover:bg-fg/[0.22]'}"
					onclick={opt.toggle}
				>
					<span class="block h-4 w-4 rounded-full bg-white shadow-sm transition-transform duration-150 {opt.val ? 'translate-x-[18px]' : 'translate-x-0'}"></span>
				</button>
			</div>
		{/each}

		{#if soundscapesEnabled}
			<div class="flex items-center justify-between gap-4 px-4 py-3">
				<div class="min-w-0 flex-1">
					<div class="text-[13px] font-semibold text-fg">{t("settings.appearanceOptions.soundscapeVolume")}</div>
					<div class="mt-0.5 text-[11.5px] text-fg-muted">{t("settings.appearanceOptions.soundscapeVolumeDesc")} ({Math.round(soundscapeVolume * 100)}%)</div>
				</div>
				<input
					type="range"
					min="0.05"
					max="1"
					step="0.05"
					value={soundscapeVolume}
					oninput={handleSoundscapeVolumeChange}
					class="w-32 cursor-pointer accent-brand-500"
				/>
			</div>
		{/if}
	</div>
    {/if}
</div>
