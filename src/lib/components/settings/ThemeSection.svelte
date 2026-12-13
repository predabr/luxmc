<script lang="ts">
import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
    import { button as launcherButton } from "$lib/components/ui/button";
    import { onMount } from "svelte";
	import { Check, Sparkles, Image, Palette, Eye, Upload, Trash2, Moon, Sun } from "lucide-svelte";
	import WallpaperThumbnail from "./WallpaperThumbnail.svelte";
    import { importWallpaper } from "$lib/api/wallpaper";
	import { themeStore, THEMES, ACCENTS, BACKGROUNDS } from "$lib/stores/theme.svelte";
	import { settings } from "$lib/stores/settings.svelte";
	import { appState } from "$lib/stores/app.svelte";
	import { toast } from "$lib/stores/toasts.svelte";
	import { schedulePersist, persistNow } from "$lib/stores/persistence.svelte";
	import { startSoundscape, stopSoundscape, setSoundscapeVolume } from "$lib/utils/sound";
	import { open } from "@tauri-apps/plugin-dialog";
	import { useTranslation } from "$lib/i18n/useTranslation.svelte";

	type Props = {
		onSave?: () => void;
        section?: "all" | "appearance" | "wallpaper";
	};

	let { onSave, section = "all" }: Props = $props();
	const { t } = useTranslation();

	function getThemeName(id: string): string {
		if (id === "dark") return "Escuro";
		if (id === "light") return "Claro";
		if (id === "oled") return "OLED";
		if (id === "system") return "Sistema";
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
	const smoothAnimations = $derived(settings.value.animations !== false);
	const performanceMode = $derived(settings.value.performanceMode ?? false);
	const liveWallpaper = $derived(settings.value.liveWallpaper !== false);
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
			toast(String(e), "error");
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

	function toggleBlur() {
		settings.patch({ blur: !blurEffects });
		schedulePersist();
	}

	function toggleAnimations() {
		const next = !smoothAnimations;
		settings.patch({ animations: next, ...(next ? { respectReducedMotion: false } : {}) });
		schedulePersist();
	}

	function togglePerformanceMode() {
		const next = !performanceMode;
		settings.patch({
			performanceMode: next,
			blur: !next && blurEffects,
			animations: smoothAnimations
		});
		appState.performanceMode = next;
		schedulePersist();
	}
</script>

<div class="space-y-6">
    {#if section !== "wallpaper" && motionLimited}
        <div class="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-border bg-bg-subtle p-4">
            <div><p class="text-sm font-semibold">{uiText('refinement.motionTitle')}</p><p class="mt-1 text-xs text-fg-muted">{uiText('refinement.motionHelp')}</p></div>
            <button type="button" class={launcherButton({variant:'secondary',size:'sm'})} onclick={enableMotion}><Sparkles class="h-4 w-4" />{uiText('refinement.motionEnable')}</button>
        </div>
    {/if}
    {#if section !== "wallpaper"}
	<div>
		<h3 class="text-[15px] font-bold tracking-tight text-fg">Tema de cores</h3>
		<p class="mt-0.5 text-xs text-fg-muted">Escolha o tema visual preferido para todo o Luxmc.</p>
		<div class="mt-3.5 grid grid-cols-2 gap-3 sm:grid-cols-4">
			{#each Object.values(THEMES) as th (th.id)}
				{@const selected = currentTheme === th.id}
				{@const isLightCard = th.id === "light"}
				{@const isOledCard = th.id === "oled"}
				<button
					type="button"
					onclick={() => selectTheme(th.id)}
					class="group flex cursor-pointer flex-col overflow-hidden rounded-2xl border text-left transition-all active:scale-[0.985] {selected
						? 'border-brand-500 ring-1 ring-brand-500/40'
						: 'border-fg/[0.1] hover:border-fg/[0.24]'}"
				>
					<div
						class="flex h-[82px] w-full items-center justify-center p-3"
						style="background-color: {isLightCard ? '#f4f6f9' : isOledCard ? '#000000' : '#16181c'};"
					>
						<div
							class="flex w-full items-center gap-2.5 rounded-xl border p-2.5"
							style="background-color: {isLightCard ? '#ffffff' : isOledCard ? '#0d0e11' : '#23262c'}; border-color: {isLightCard ? 'rgba(15,23,42,0.08)' : 'rgba(255,255,255,0.07)'};"
						>
							<div
								class="h-6 w-6 shrink-0 rounded-md"
								style="background-color: {isLightCard ? '#e5e9f0' : isOledCard ? '#1b1d22' : '#32363f'};"
							></div>
							<div class="flex flex-1 flex-col gap-1.5">
								<div
									class="h-1.5 w-4/5 rounded-full"
									style="background-color: {isLightCard ? '#334155' : '#cbd5e1'};"
								></div>
								<div
									class="h-1.5 w-3/5 rounded-full"
									style="background-color: {isLightCard ? '#64748b' : '#64748b'};"
								></div>
							</div>
						</div>
					</div>
					<div class="flex items-center gap-2 border-t border-fg/[0.08] bg-bg-subtle/90 px-3 py-2.5">
						<span
							class="grid h-3.5 w-3.5 shrink-0 place-items-center rounded-full border {selected
								? 'border-brand-500 bg-brand-500/20'
								: 'border-fg/30 bg-transparent'}"
						>
							{#if selected}
								<span class="h-1.5 w-1.5 rounded-full bg-brand-500"></span>
							{/if}
						</span>
						<span class="truncate text-xs font-semibold text-fg">{getThemeName(th.id)}</span>
						{#if th.id === "dark"}
							<Moon class="h-3 w-3 shrink-0 text-fg-muted" />
						{:else if th.id === "light"}
							<Sun class="h-3 w-3 shrink-0 text-fg-muted" />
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
				class="p-3 rounded-2xl border flex flex-col items-center gap-2 transition-[color,background-color,border-color,box-shadow,transform,opacity] active:scale-[0.98] cursor-pointer border-dashed border-fg/20 bg-bg-subtle/50 hover:border-brand-500/50 hover:bg-bg-subtle"
				onclick={handleImportWallpaper}
				title={t("settings.appearanceOptions.importWallpaperTooltip")}
			>
				<div class="w-full aspect-video rounded-xl border border-fg/10 bg-fg/[0.04] shadow-inner flex items-center justify-center relative overflow-hidden text-brand-500">
					<Upload class="w-5 h-5 stroke-[2]" />
				</div>
				<span class="block min-w-0 w-full text-[11px] font-bold text-fg/90 truncate">{t("settings.appearanceOptions.importWallpaper")}</span>
			</button>

            {#each themeStore.wallpaperLibrary as wallpaper (wallpaper.url)}
				<div class="relative min-w-0" title={wallpaper.url}>
					<button
						type="button"
						class="w-full p-3 rounded-2xl border flex flex-col items-center gap-2 transition-[color,background-color,border-color,box-shadow,transform,opacity] active:scale-[0.98] cursor-pointer {currentBackground === 'custom' && themeStore.customWallpaperUrl === wallpaper.url ? 'border-brand-500 bg-bg-subtle shadow-lg ring-2 ring-brand-500/30' : 'border-fg/5 bg-bg-subtle hover:border-fg/20'}"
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
						<span class="w-full text-[11px] font-bold text-fg/90 truncate">{wallpaper.name}</span>
					</button>
					<button type="button" class={launcherButton({ variant: "danger", size: "icon", class: "absolute top-2 right-2 h-8 w-8 rounded-full" })} onclick={() => removeWallpaper(wallpaper.url)} aria-label={uiText("ui.b4732d72f959f8b2", {arg0: (wallpaper.name)})} title={uiText("ui.965aaaed9892ba29")}>
						<Trash2 class="w-3.5 h-3.5" />
					</button>
				</div>
			{/each}

			{#each Object.values(BACKGROUNDS) as bg}
				<button
					type="button"
					class="p-3 rounded-2xl border flex flex-col items-center gap-2 transition-[color,background-color,border-color,box-shadow,transform,opacity] active:scale-[0.98] cursor-pointer {currentBackground === bg.id ? 'border-brand-500 bg-bg-subtle shadow-lg ring-2 ring-brand-500/30' : 'border-fg/5 bg-bg-subtle hover:border-fg/20'}"
					onclick={() => selectBackground(bg.id)}
				>
					<div class="w-full aspect-video rounded-xl border border-fg/10 shadow-inner flex items-center justify-center relative overflow-hidden bg-cover bg-center" style="background: {bg.preview};">
						{#if currentBackground === bg.id}
							<div class="w-6 h-6 rounded-full bg-brand-500 text-brand-foreground flex items-center justify-center shadow-md">
								<Check class="w-3.5 h-3.5 stroke-[3]" />
							</div>
						{/if}
					</div>
					<span class="block min-w-0 w-full text-[11px] font-bold text-fg/90 truncate">{getBgName(bg.id)}</span>
				</button>
			{/each}
		</div>
	</div>

    {/if}
    {#if section !== "wallpaper"}
	<!-- Destaque Azul & Acentos -->
	<div>
		<div class="flex items-center gap-2 mb-2.5">
			<Sparkles class="w-4 h-4 text-brand-500" />
			<span class="text-xs font-bold text-fg uppercase tracking-wider">{t("settings.appearanceOptions.accentColor")}</span>
		</div>
		<div class="grid grid-cols-2 sm:grid-cols-4 gap-2.5">
			{#each Object.values(ACCENTS) as ac}
				<button
					type="button"
					class="p-3 rounded-2xl border flex items-center gap-2.5 transition-[color,background-color,border-color,box-shadow,transform,opacity] cursor-pointer {currentAccent === ac.id ? 'border-brand-500 bg-bg-subtle shadow-md ring-2 ring-brand-500/40' : 'border-fg/5 bg-bg-subtle hover:border-fg/20'}"
					onclick={() => selectAccent(ac.id)}
				>
					<div class="w-4 h-4 rounded-full shadow-md shrink-0 flex items-center justify-center" style="background-color: {ac.hex};"></div>
					<span class="text-xs font-bold text-fg/90 truncate">{getAccentName(ac.id)}</span>
					{#if currentAccent === ac.id}
						<Check class="w-3.5 h-3.5 text-brand-500 stroke-[3] ml-auto" />
					{/if}
				</button>
			{/each}
		</div>
	</div>

	<!-- Efeitos & Otimizações Visuais -->
	<div class="space-y-2 pt-2 border-t border-fg/5">
		{#each [
			{ title: t("settings.appearanceOptions.liveWallpaper"), desc: t("settings.appearanceOptions.liveWallpaperDesc"), val: liveWallpaper, toggle: toggleLiveWallpaper },
			{ title: t("settings.appearanceOptions.soundscapes"), desc: t("settings.appearanceOptions.soundscapesDesc"), val: soundscapesEnabled, toggle: toggleSoundscapes },
			{ title: t("settings.appearanceOptions.blur"), desc: t("settings.appearanceOptions.blurDesc"), val: blurEffects, toggle: toggleBlur },
			{ title: t("settings.appearanceOptions.animations"), desc: t("settings.appearanceOptions.animationsDesc"), val: smoothAnimations, toggle: toggleAnimations },
			{ title: t("settings.appearanceOptions.perfMode"), desc: t("settings.appearanceOptions.perfModeDesc"), val: performanceMode, toggle: togglePerformanceMode }
		] as opt}
			<div class="bg-bg-subtle border border-fg/5 rounded-2xl p-3.5 flex items-center justify-between hover:border-fg/10 transition-[color,background-color,border-color,box-shadow,transform,opacity]">
				<div>
					<div class="text-xs font-bold text-fg">{opt.title}</div>
					<div class="text-[10px] text-fg/40">{opt.desc}</div>
				</div>
				<button
					type="button"
					role="switch"
					aria-label={opt.title}
					aria-checked={opt.val}
					class="w-11 h-6 rounded-full transition-colors duration-200 relative flex items-center px-0.5 cursor-pointer shrink-0 {opt.val ? 'bg-brand-500 shadow-md shadow-brand-500/40' : 'bg-bg-subtle'}"
					onclick={opt.toggle}
				>
					<span class="w-5 h-5 rounded-full transition-transform duration-200 shadow-md {opt.val ? 'translate-x-5 bg-bg-overlay' : 'translate-x-0 bg-fg'}"></span>
				</button>
			</div>
		{/each}

		{#if soundscapesEnabled}
			<div class="bg-bg-subtle border border-fg/5 rounded-2xl p-3.5 flex items-center justify-between hover:border-fg/10 transition-[color,background-color,border-color,box-shadow,transform,opacity]">
				<div>
					<div class="text-xs font-bold text-fg">{t("settings.appearanceOptions.soundscapeVolume")}</div>
					<div class="text-[10px] text-fg/40">{t("settings.appearanceOptions.soundscapeVolumeDesc")} ({Math.round(soundscapeVolume * 100)}%)</div>
				</div>
				<input
					type="range"
					min="0.05"
					max="1"
					step="0.05"
					value={soundscapeVolume}
					oninput={handleSoundscapeVolumeChange}
					class="w-32 accent-brand-500 cursor-pointer"
				/>
			</div>
		{/if}
	</div>
    {/if}
</div>
