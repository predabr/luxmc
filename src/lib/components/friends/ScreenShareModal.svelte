<script lang="ts">
	import {
		Monitor,
		AppWindow,
		RefreshCw,
		X,
		Zap,
		Sparkles,
		FileText,
		MonitorUp,
		MonitorOff,
		Check,
		SlidersHorizontal,
		ChevronDown,
		Gamepad2,
		Volume2,
		VolumeX,
		Radio
	} from "lucide-svelte";
	import {
		voiceChat,
		detectScreenPreset,
		type ScreenFps,
		type ScreenResolution,
		type ScreenBitratePreset,
		type ScreenQualityPreset
	} from "$lib/stores/voiceChat.svelte";
	import SegmentedControl from "$lib/components/ui/SegmentedControl.svelte";
	import LuxSwitch from "$lib/components/ui/LuxSwitch.svelte";
	import {
		competitiveScreenFps,
		estimateRefreshRateHz,
		fpsOptionsForRefresh
	} from "$lib/utils/screenShareQuality";
	import { focusTrap } from "$lib/utils/focusTrap";
	import { portal } from "$lib/actions/portal";
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";

	let {
		open = $bindable(false)
	}: {
		open: boolean;
	} = $props();

	let sourceTab = $state<"all" | "window" | "monitor">("all");
	let showAdvanced = $state(false);
	let starting = $state(false);
	let refreshHz = $state<number | null>(null);

	$effect(() => {
		if (open) {
			void voiceChat.refreshCaptureSources();
		}
	});

	$effect(() => {
		if (!open) return;
		let raf = 0;
		const deltas: number[] = [];
		let last = performance.now();
		const startedAt = last;
		const tick = (now: number) => {
			deltas.push(now - last);
			last = now;
			if (deltas.length >= 45 || now - startedAt > 900) {
				const hz = estimateRefreshRateHz(deltas.slice(5));
				if (hz) refreshHz = hz;
				return;
			}
			raf = requestAnimationFrame(tick);
		};
		raf = requestAnimationFrame(tick);
		return () => cancelAnimationFrame(raf);
	});

	const competitiveFps = $derived<ScreenFps>(competitiveScreenFps(refreshHz));

	const filteredSources = $derived.by(() => {
		if (sourceTab === "all") return voiceChat.captureSources;
		return voiceChat.captureSources.filter((s) => s.kind === sourceTab);
	});

	const windowCount = $derived(voiceChat.captureSources.filter((s) => s.kind === "window").length);
	const monitorCount = $derived(voiceChat.captureSources.filter((s) => s.kind === "monitor").length);
	const activePreset = $derived<ScreenQualityPreset>(
		voiceChat.screenSettings.resolution === "720p" &&
			voiceChat.screenSettings.bitrate === "auto" &&
			voiceChat.screenSettings.contentHint === "motion" &&
			voiceChat.screenSettings.fps === competitiveFps
			? "ultra_120"
			: detectScreenPreset(voiceChat.screenSettings)
	);
	const selectedSource = $derived(
		voiceChat.captureSources.find((s) => s.id === voiceChat.selectedSourceId) || voiceChat.captureSources[0] || null
	);
	const supportsBrowserDisplayMedia =
		typeof navigator !== "undefined" && Boolean(navigator.mediaDevices?.getDisplayMedia);

	const presets = $derived<Array<{
		id: Exclude<ScreenQualityPreset, "custom">;
		title: string;
		spec: string;
		desc: string;
		icon: typeof Zap;
	}>>([
		{
			id: "ultra_120",
			title: uiText("socialUi.screenPresetCompetitive"),
			spec: `720p · ${competitiveFps} FPS`,
			desc: uiText("socialUi.screenPresetCompetitiveDesc"),
			icon: Zap
		},
		{
			id: "ultra_fluid",
			title: uiText("socialUi.screenPresetUltraFluid"),
			spec: "720p · 60 FPS",
			desc: uiText("socialUi.screenPresetUltraFluidDesc"),
			icon: Zap
		},
		{
			id: "hd_balanced",
			title: uiText("socialUi.screenPresetFullHd"),
			spec: "1080p · 60 FPS",
			desc: uiText("socialUi.screenPresetFullHdDesc"),
			icon: Sparkles
		},
		{
			id: "sharp_text",
			title: uiText("socialUi.screenPresetSharp"),
			spec: "1080p · 30 FPS",
			desc: uiText("socialUi.screenPresetSharpDesc"),
			icon: FileText
		}
	]);

	const resolutionPills = $derived<Array<{ value: ScreenResolution; label: string }>>([
		{ value: "720p", label: "720p" },
		{ value: "1080p", label: "1080p" },
		{ value: "1440p", label: "1440p" },
		{ value: "source", label: uiText("socialUi.screenNative") }
	]);

	const fpsPills = $derived<Array<{ value: string; label: string }>>(
		[...fpsOptionsForRefresh(refreshHz, voiceChat.screenSettings.fps)]
			.reverse()
			.map((fps) => ({ value: String(fps), label: fps === refreshHz ? `${fps} Hz` : `${fps} FPS` }))
	);

	const sourceTabOptions = $derived([
		{ value: "all", label: `${uiText("socialUi.screenTabAll")} ${voiceChat.captureSources.length}` },
		{ value: "window", label: `${uiText("socialUi.screenTabWindows")} ${windowCount}` },
		{ value: "monitor", label: `${uiText("socialUi.screenTabMonitors")} ${monitorCount}` }
	]);

	const resolutionOptions = $derived(
		resolutionPills.map((opt) => ({ value: opt.value, label: opt.label }))
	);

	function applyPreset(id: Exclude<ScreenQualityPreset, "custom">) {
		if (id === "ultra_120") {
			void voiceChat.updateScreenSettings({
				fps: competitiveFps,
				resolution: "720p",
				bitrate: "auto",
				contentHint: "motion"
			});
		} else {
			void voiceChat.applyScreenPreset(id);
		}
	}

	const bitratePills = $derived<Array<{ value: ScreenBitratePreset; label: string }>>([
		{ value: "auto", label: uiText("socialUi.screenAuto") },
		{ value: "1500", label: "1.5 Mbps" },
		{ value: "3500", label: "3.5 Mbps" },
		{ value: "6000", label: "6 Mbps" },
		{ value: "10000", label: "10 Mbps" }
	]);

	function isGameWindow(name: string): boolean {
		const lower = name.toLowerCase();
		return (
			lower.includes("minecraft") ||
			lower.includes("forge") ||
			lower.includes("fabric") ||
			lower.includes("neoforge")
		);
	}

	async function startOrApply(explicitId?: string) {
		if (starting) return;
		starting = true;
		try {
			const targetId = explicitId || voiceChat.selectedSourceId || undefined;
			await voiceChat.startScreenShare(undefined, targetId);
			open = false;
		} finally {
			starting = false;
		}
	}
</script>

{#if open}
	<div
		use:portal
		class="fixed inset-0 z-[300] grid place-items-center bg-black/80 p-3 sm:p-5"
		role="presentation"
		onclick={(e) => {
			if (e.target === e.currentTarget) open = false;
		}}
		onkeydown={(e) => {
			if (e.key === "Escape") {
				e.stopPropagation();
				open = false;
			}
		}}
	>
		<div
			use:focusTrap
			role="dialog"
			aria-modal="true"
			aria-labelledby="screenshare-modal-title"
			tabindex="-1"
			class="flex max-h-[calc(100dvh-2rem)] w-full max-w-5xl flex-col overflow-hidden rounded-2xl border border-fg/15 bg-bg-elevated text-fg shadow-2xl"
			style="background-color: rgb(var(--bg-elevated));"
		>
			<!-- Console Header -->
			<header class="flex shrink-0 items-center justify-between gap-3 border-b border-fg/[0.08] bg-bg-frame/60 px-6 py-4">
				<div class="flex items-center gap-3.5">
					<span class="grid h-10 w-10 shrink-0 place-items-center rounded-xl border border-brand-400/35 bg-brand-500/15 text-brand-300">
						<MonitorUp class="h-5 w-5" />
					</span>
					<div>
						<div class="flex items-center gap-2">
							<h3 id="screenshare-modal-title" class="text-[15px] font-bold tracking-tight text-fg">
								{uiText("socialUi.screenModalTitle")}
							</h3>
							{#if voiceChat.screenSharing}
								<span class="inline-flex items-center gap-1.5 rounded-full border border-danger/35 bg-danger/15 px-2 py-0.5 text-[10px] font-semibold text-danger">
									<Radio class="h-2.5 w-2.5" />
									{uiText("socialUi.liveBadge")}
								</span>
							{/if}
						</div>
						<p class="mt-0.5 text-xs text-fg-muted">
							{uiText("socialUi.screenModalSubtitle")}
						</p>
					</div>
				</div>

				<div class="flex items-center gap-2">
					<button
						type="button"
						onclick={() => void voiceChat.refreshCaptureSources()}
						disabled={voiceChat.loadingSources}
						class="inline-flex h-9 cursor-pointer items-center gap-1.5 rounded-lg border border-fg/12 bg-bg-subtle/80 px-3.5 text-[13px] font-semibold text-fg-muted transition-colors hover:border-brand-400/45 hover:text-fg disabled:opacity-50"
					>
						<RefreshCw class="h-3.5 w-3.5 {voiceChat.loadingSources ? 'animate-spin' : ''}" />
						{uiText("socialUi.screenRefresh")}
					</button>
					<button
						type="button"
						onclick={() => (open = false)}
						class="grid h-9 w-9 cursor-pointer place-items-center rounded-lg border border-fg/10 bg-bg-subtle/60 text-fg-muted transition-colors hover:border-fg/25 hover:text-fg"
						aria-label={uiText("socialUi.screenClose")}
					>
						<X class="h-4 w-4" />
					</button>
				</div>
			</header>

			<!-- Two-Column Broadcast Studio Body -->
			<div class="grid min-h-0 flex-1 grid-cols-1 divide-y divide-fg/[0.08] overflow-hidden lg:grid-cols-[1.3fr_1fr] lg:divide-x lg:divide-y-0">
				<!-- Left Column: Source Stage -->
				<div class="flex min-h-0 flex-col bg-bg-canvas/45">
					<div class="flex shrink-0 items-center justify-between gap-2 border-b border-fg/[0.06] px-5 py-3">
						<div class="w-[400px] max-w-full">
							<SegmentedControl
								options={sourceTabOptions}
								value={sourceTab}
								ariaLabel={uiText("socialUi.screenModalTitle")}
								onChange={(value) => (sourceTab = value as typeof sourceTab)}
							/>
						</div>

						<span class="hidden text-[11px] text-fg-subtle sm:inline">
							{uiText("socialUi.screenDoubleClickHint")}
						</span>
					</div>

					<div class="custom-scrollbar min-h-0 flex-1 overflow-y-auto p-5">
						{#if filteredSources.length > 0}
							<div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
								{#each filteredSources as src (src.id)}
									{@const selected = voiceChat.selectedSourceId === src.id}
									{@const game = src.kind === "window" && isGameWindow(src.name)}
									<button
										type="button"
										onclick={() => voiceChat.switchCaptureSource(src.id)}
										ondblclick={() => void startOrApply(src.id)}
										class="group relative flex cursor-pointer flex-col overflow-hidden rounded-xl border text-left transition-all {selected
											? 'border-brand-400 bg-brand-500/[0.12] ring-1 ring-brand-400/40'
											: 'border-fg/10 bg-bg-subtle/75 hover:border-fg/25 hover:bg-bg-subtle'}"
									>
										<div class="relative aspect-video w-full overflow-hidden bg-bg-overlay">
											{#if src.thumbnail}
												<img
													src={src.thumbnail}
													alt=""
													class="h-full w-full object-cover transition-transform duration-200 group-hover:scale-[1.02]"
												/>
											{:else}
												<div class="grid h-full w-full place-items-center text-fg-subtle">
													{#if src.kind === "monitor"}
														<Monitor class="h-8 w-8 opacity-40" />
													{:else}
														<AppWindow class="h-8 w-8 opacity-40" />
													{/if}
												</div>
											{/if}

											<div class="pointer-events-none absolute inset-x-0 bottom-0 h-12 bg-gradient-to-t from-black/80 via-black/35 to-transparent"></div>

											<span class="absolute left-2 top-2 inline-flex items-center gap-1 rounded-md border border-white/10 bg-black/75 px-2 py-0.5 text-[10px] font-semibold text-white">
												{#if src.kind === "monitor"}
													<Monitor class="h-3 w-3 text-brand-300" />
													{uiText("socialUi.screenKindMonitor")}
												{:else if game}
													<Gamepad2 class="h-3 w-3 text-brand-300" />
													{uiText("socialUi.screenKindGame")}
												{:else}
													<AppWindow class="h-3 w-3 text-info" />
													{uiText("socialUi.screenKindWindow")}
												{/if}
											</span>

											{#if src.width > 0 && src.height > 0}
												<span class="absolute bottom-2 right-2 rounded-md bg-black/75 px-1.5 py-0.5 font-mono text-[10px] tabular-nums text-white/85">
													{src.width}×{src.height}
												</span>
											{/if}

											{#if selected}
												<span class="absolute right-2 top-2 grid h-6 w-6 place-items-center rounded-full bg-brand-500 text-brand-foreground shadow-md">
													<Check class="h-3.5 w-3.5 stroke-[2.5]" />
												</span>
											{/if}
										</div>

										<div class="flex items-center justify-between gap-2 px-3 py-2.5">
											<p class="truncate text-xs font-semibold {selected ? 'text-brand-200' : 'text-fg'}">
												{src.name}
											</p>
										</div>
									</button>
								{/each}
							</div>
						{:else if voiceChat.loadingSources}
							<div class="grid h-56 place-items-center rounded-xl border border-fg/10 bg-bg-subtle/40 text-xs text-fg-muted">
								<div class="flex flex-col items-center gap-2.5">
									<RefreshCw class="h-5 w-5 animate-spin text-brand-400" />
									<span>{uiText("socialUi.screenLoadingSources")}</span>
								</div>
							</div>
						{:else if supportsBrowserDisplayMedia}
							<div class="grid h-56 place-items-center rounded-xl border border-brand-400/25 bg-brand-500/[0.06] px-6 text-center text-xs text-fg-muted">
								<div class="space-y-1.5">
									<MonitorUp class="mx-auto h-7 w-7 text-brand-300" />
									<p class="text-sm font-semibold text-fg">{uiText("socialUi.screenSystemPicker")}</p>
									<p class="text-xs text-fg-subtle">{uiText("socialUi.screenSystemHint")}</p>
								</div>
							</div>
						{:else}
							<div class="grid h-56 place-items-center rounded-xl border border-fg/10 bg-bg-subtle/40 px-4 text-center text-xs text-fg-muted">
								{uiText("socialUi.screenNoSources")}
							</div>
						{/if}
					</div>
				</div>

				<!-- Right Column: Broadcast Deck -->
				<div class="custom-scrollbar flex min-h-0 flex-col gap-4 overflow-y-auto p-5">
					<!-- Quality Presets (clean 2x2 grid — zero cramped text wrapping) -->
					<div class="space-y-2.5">
						<div class="flex items-center justify-between">
							<span class="text-xs font-semibold text-fg">{uiText("socialUi.screenPresetsTitle")}</span>
							{#if activePreset === "custom"}
								<span class="rounded-md border border-brand-400/30 bg-brand-500/15 px-2 py-0.5 text-[10px] font-semibold text-brand-300">
									{uiText("socialUi.screenPresetCustom")}
								</span>
							{/if}
						</div>

						<div class="grid grid-cols-2 gap-2">
							{#each presets as preset (preset.id)}
								{@const Icon = preset.icon}
								{@const isActive = activePreset === preset.id}
								<button
									type="button"
									onclick={() => applyPreset(preset.id)}
									class="flex cursor-pointer flex-col gap-2 rounded-xl border p-3 text-left transition-all {isActive
										? 'border-brand-400 bg-brand-500/[0.14] shadow-xs ring-1 ring-brand-400/35'
										: 'border-fg/10 bg-bg-subtle/70 hover:border-fg/25 hover:bg-bg-subtle'}"
								>
									<div class="flex items-center gap-2">
										<span class="grid h-7 w-7 shrink-0 place-items-center rounded-lg {isActive ? 'bg-brand-500 text-brand-foreground' : 'bg-bg/70 text-brand-300'}">
											<Icon class="h-3.5 w-3.5" />
										</span>
										<div class="min-w-0">
											<p class="truncate text-xs font-bold text-fg">{preset.title}</p>
											<p class="font-mono text-[10px] font-semibold tabular-nums text-brand-300">{preset.spec}</p>
										</div>
									</div>
									<p class="text-[11px] leading-snug text-fg-muted">{preset.desc}</p>
								</button>
							{/each}
						</div>
					</div>

					<!-- Resolution & FPS Segmented Rails -->
					<div class="space-y-3 rounded-xl border border-fg/10 bg-bg-subtle/55 p-3.5">
						<div class="space-y-1.5">
							<span class="block text-xs font-semibold text-fg-muted">{uiText("socialUi.screenResolution")}</span>
							<SegmentedControl
								options={resolutionOptions}
								value={voiceChat.screenSettings.resolution}
								ariaLabel={uiText("socialUi.screenResolution")}
								onChange={(value) =>
									void voiceChat.updateScreenSettings({ resolution: value as ScreenResolution })}
							/>
						</div>

						<div class="space-y-1.5">
							<div class="flex items-center justify-between gap-2">
								<span class="text-xs font-semibold text-fg-muted">{uiText("socialUi.screenFrames")}</span>
								{#if refreshHz}
									<span class="font-mono text-[11px] font-semibold tabular-nums text-brand-300">
										{uiText("socialUi.screenMonitorHz", { hz: refreshHz })}
									</span>
								{/if}
							</div>
							<SegmentedControl
								options={fpsPills}
								value={String(voiceChat.screenSettings.fps)}
								ariaLabel={uiText("socialUi.screenFrames")}
								onChange={(value) =>
									void voiceChat.updateScreenSettings({ fps: Number(value) as ScreenFps })}
							/>
						</div>
					</div>

					<!-- Dedicated Audio Capture Row (clean standalone role="switch" pill) -->
					<div class="flex items-center justify-between gap-3 rounded-xl border p-3.5 transition-colors {voiceChat.screenSettings.includeAudio
						? 'border-brand-400/35 bg-brand-500/[0.08]'
						: 'border-fg/10 bg-bg-subtle/55'}">
						<div class="flex min-w-0 items-center gap-3">
							<span class="grid h-9 w-9 shrink-0 place-items-center rounded-lg {voiceChat.screenSettings.includeAudio
								? 'bg-brand-500/20 text-brand-300'
								: 'bg-bg/70 text-fg-muted'}">
								{#if voiceChat.screenSettings.includeAudio}
									<Volume2 class="h-4 w-4" />
								{:else}
									<VolumeX class="h-4 w-4" />
								{/if}
							</span>
							<div class="min-w-0">
								<p class="text-xs font-bold text-fg">{uiText("socialUi.systemAudio")}</p>
								<p class="truncate text-[11px] text-fg-muted">
									{selectedSource?.kind === "window"
										? uiText("socialUi.screenAudioWindowDesc")
										: uiText("socialUi.screenAudioSystemDesc")}
								</p>
							</div>
						</div>

						<LuxSwitch
							checked={voiceChat.screenSettings.includeAudio}
							onchange={(value) => void voiceChat.updateScreenSettings({ includeAudio: value })}
						/>
					</div>

					<!-- Collapsible Advanced Encoder Controls -->
					<div class="rounded-xl border border-fg/10 bg-bg-subtle/45">
						<button
							type="button"
							onclick={() => (showAdvanced = !showAdvanced)}
							class="flex w-full cursor-pointer items-center justify-between px-3.5 py-2.5 text-xs font-semibold text-fg-muted transition-colors hover:text-fg"
						>
							<span class="inline-flex items-center gap-2">
								<SlidersHorizontal class="h-3.5 w-3.5 text-brand-300" />
								{uiText("socialUi.advanced")}
							</span>
							<ChevronDown class="h-4 w-4 transition-transform {showAdvanced ? 'rotate-180' : ''}" />
						</button>

						{#if showAdvanced}
							<div class="space-y-3 border-t border-fg/[0.08] p-3.5">
								<div class="space-y-1.5">
									<span class="block text-[11px] font-semibold text-fg-muted">{uiText("socialUi.screenBitrate")}</span>
									<div class="grid grid-cols-3 gap-1.5">
										{#each bitratePills as opt (opt.value)}
											<button
												type="button"
												onclick={() => void voiceChat.updateScreenSettings({ bitrate: opt.value })}
												class="cursor-pointer rounded-lg border px-2 py-2 text-center text-xs font-semibold transition-colors {voiceChat.screenSettings.bitrate === opt.value
													? 'border-brand-400 bg-brand-500/20 text-brand-200'
													: 'border-fg/10 bg-bg/60 text-fg-muted hover:text-fg'}"
											>
												{opt.label}
											</button>
										{/each}
									</div>
								</div>

								<div class="space-y-1.5">
									<span class="block text-[11px] font-semibold text-fg-muted">{uiText("socialUi.screenEncoderPriority")}</span>
									<div class="grid grid-cols-2 gap-1.5">
										<button
											type="button"
											onclick={() => void voiceChat.updateScreenSettings({ contentHint: "motion" })}
											class="cursor-pointer rounded-lg border px-2.5 py-2 text-[13px] font-semibold transition-colors {voiceChat.screenSettings.contentHint === 'motion'
												? 'border-brand-400 bg-brand-500/20 text-brand-200'
												: 'border-fg/10 bg-bg/60 text-fg-muted hover:text-fg'}"
										>
											{uiText("socialUi.screenPrioritizeFps")}
										</button>
										<button
											type="button"
											onclick={() => void voiceChat.updateScreenSettings({ contentHint: "detail" })}
											class="cursor-pointer rounded-lg border px-2.5 py-2 text-[13px] font-semibold transition-colors {voiceChat.screenSettings.contentHint === 'detail'
												? 'border-brand-400 bg-brand-500/20 text-brand-200'
												: 'border-fg/10 bg-bg/60 text-fg-muted hover:text-fg'}"
										>
											{uiText("socialUi.screenPrioritizeSharp")}
										</button>
									</div>
								</div>
							</div>
						{/if}
					</div>
				</div>
			</div>

			<!-- Broadcast Footer -->
			<footer class="flex shrink-0 flex-wrap items-center justify-between gap-3 border-t border-fg/[0.08] bg-bg-frame/70 px-6 py-3.5">
				<div class="flex min-w-0 items-center gap-2.5 text-xs text-fg-muted">
					{#if selectedSource}
						<span class="h-2 w-2 shrink-0 rounded-full {voiceChat.screenSharing ? 'bg-danger' : 'bg-brand-400'}"></span>
						<span class="truncate font-semibold text-fg">{selectedSource.name}</span>
						<span class="shrink-0 rounded-md border border-fg/10 bg-bg-subtle/80 px-2 py-0.5 font-mono text-[11px] tabular-nums text-brand-300">
							{voiceChat.screenSettings.resolution === "source" ? uiText("socialUi.screenNative") : voiceChat.screenSettings.resolution} · {voiceChat.screenSettings.fps} FPS
						</span>
						{#if voiceChat.screenSettings.includeAudio}
							<span class="hidden shrink-0 items-center gap-1 rounded-md border border-brand-400/30 bg-brand-500/10 px-2 py-0.5 text-[11px] font-semibold text-brand-300 sm:inline-flex">
								<Volume2 class="h-3 w-3" />
								{uiText("socialUi.screenAudioShort")}
							</span>
						{/if}
						{#if voiceChat.screenSharing && voiceChat.activeStreamStats?.fps}
							<span class="shrink-0 font-mono text-[11px] font-semibold tabular-nums text-brand-300">
								({uiText("socialUi.screenRealFps", { fps: voiceChat.activeStreamStats.fps })})
							</span>
						{/if}
					{:else if supportsBrowserDisplayMedia}
						<span class="truncate font-semibold text-fg">{uiText("socialUi.screenSystemPickerShort")}</span>
					{:else}
						<span>{uiText("socialUi.screenSelectAbove")}</span>
					{/if}
				</div>

				<div class="flex flex-wrap items-center gap-2">
					{#if voiceChat.screenSharing}
						<button
							type="button"
							onclick={() => {
								voiceChat.stopScreenShare();
								open = false;
							}}
							class="inline-flex h-10 cursor-pointer items-center gap-1.5 rounded-lg border border-danger/35 bg-danger/15 px-4 text-[13px] font-semibold text-danger transition-colors hover:bg-danger/25"
						>
							<MonitorOff class="h-3.5 w-3.5" />
							{uiText("socialUi.screenStop")}
						</button>
					{/if}
					<button
						type="button"
						onclick={() => (open = false)}
						class="inline-flex h-10 cursor-pointer items-center rounded-lg border border-fg/12 bg-bg-subtle/80 px-5 text-[13px] font-semibold text-fg-muted transition-colors hover:text-fg"
					>
						{voiceChat.screenSharing ? uiText("socialUi.screenClose") : uiText("socialUi.screenCancel")}
					</button>
					<button
						type="button"
						disabled={starting || (!selectedSource && !supportsBrowserDisplayMedia)}
						onclick={() => void startOrApply()}
						data-solid-cta
						class="inline-flex h-10 cursor-pointer items-center gap-2 rounded-lg bg-brand-500 px-6 text-[13px] font-bold text-brand-foreground shadow-soft transition-colors hover:bg-brand-400 disabled:opacity-45"
					>
						<MonitorUp class="h-4 w-4" />
						{voiceChat.screenSharing ? uiText("socialUi.screenApply") : uiText("socialUi.screenStart")}
					</button>
				</div>
			</footer>
		</div>
	</div>
{/if}
