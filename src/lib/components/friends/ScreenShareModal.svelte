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
		Gamepad2
	} from "lucide-svelte";
	import {
		voiceChat,
		detectScreenPreset,
		type ScreenFps,
		type ScreenResolution,
		type ScreenBitratePreset,
		type ScreenQualityPreset
	} from "$lib/stores/voiceChat.svelte";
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

	$effect(() => {
		if (open) {
			void voiceChat.refreshCaptureSources();
		}
	});

	const filteredSources = $derived.by(() => {
		if (sourceTab === "all") return voiceChat.captureSources;
		return voiceChat.captureSources.filter((s) => s.kind === sourceTab);
	});

	const windowCount = $derived(voiceChat.captureSources.filter((s) => s.kind === "window").length);
	const monitorCount = $derived(voiceChat.captureSources.filter((s) => s.kind === "monitor").length);
	const activePreset = $derived<ScreenQualityPreset>(detectScreenPreset(voiceChat.screenSettings));
	const selectedSource = $derived(
		voiceChat.captureSources.find((s) => s.id === voiceChat.selectedSourceId) || voiceChat.captureSources[0] || null
	);
	const supportsBrowserDisplayMedia =
		typeof navigator !== "undefined" && Boolean(navigator.mediaDevices?.getDisplayMedia);

	const presets: Array<{
		id: Exclude<ScreenQualityPreset, "custom">;
		title: string;
		badge: string;
		desc: string;
		icon: typeof Zap;
	}> = [
		{
			id: "ultra_fluid",
			title: "Ultra Fluido",
			badge: "720p · 60 FPS",
			desc: "Zero travamentos no Minecraft",
			icon: Zap
		},
		{
			id: "hd_balanced",
			title: "Full HD",
			badge: "1080p · 60 FPS",
			desc: "Equilíbrio entre imagem e fluidez",
			icon: Sparkles
		},
		{
			id: "sharp_text",
			title: "Nitidez",
			badge: "1080p · 30 FPS",
			desc: "Ideal para leitura e janelas",
			icon: FileText
		}
	];

	const resolutionPills: Array<{ value: ScreenResolution; label: string }> = [
		{ value: "720p", label: "720p" },
		{ value: "1080p", label: "1080p" },
		{ value: "1440p", label: "1440p" },
		{ value: "source", label: "Nativa" }
	];

	const fpsPills: Array<{ value: ScreenFps; label: string }> = [
		{ value: 60, label: "60 FPS" },
		{ value: 30, label: "30 FPS" },
		{ value: 15, label: "15 FPS" }
	];

	const bitratePills: Array<{ value: ScreenBitratePreset; label: string }> = [
		{ value: "auto", label: "Automático" },
		{ value: "1500", label: "1.5 Mbps" },
		{ value: "3500", label: "3.5 Mbps" },
		{ value: "6000", label: "6 Mbps" },
		{ value: "10000", label: "10 Mbps" }
	];

	function isGameWindow(name: string): boolean {
		const lower = name.toLowerCase();
		return lower.includes("minecraft") || lower.includes("forge") || lower.includes("fabric") || lower.includes("neoforge");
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
		class="fixed inset-0 z-[300] grid place-items-center bg-bg-overlay/75 p-3 sm:p-5"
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
			class="flex max-h-[calc(100dvh-2rem)] w-full max-w-3xl flex-col overflow-hidden rounded-md border border-fg/14 bg-bg-elevated/96 text-fg shadow-elevated"
		>
			<header class="flex shrink-0 items-center justify-between gap-3 border-b border-fg/[0.08] bg-bg/25 px-5 py-3.5">
				<div class="flex items-center gap-3">
					<span class="grid h-9 w-9 shrink-0 place-items-center rounded-sm border border-brand-400/30 bg-brand-500/14 text-brand-300">
						<MonitorUp class="h-4 w-4" />
					</span>
					<div>
						<h3 id="screenshare-modal-title" class="text-sm font-bold tracking-tight text-fg">
							{uiText("socialUi.screenModalTitle")}
						</h3>
						<p class="text-[11px] text-fg-muted">
							{uiText("socialUi.screenModalSubtitle")}
						</p>
					</div>
				</div>

				<button
					type="button"
					onclick={() => (open = false)}
					class="grid h-8 w-8 cursor-pointer place-items-center rounded-full border border-fg/12 bg-bg/30 text-fg-muted transition-colors hover:border-fg/25 hover:text-fg"
					aria-label="Fechar"
				>
					<X class="h-4 w-4" />
				</button>
			</header>

			<div class="custom-scrollbar min-h-0 flex-1 space-y-4 overflow-y-auto p-5">
				<div class="space-y-2.5">
					<div class="flex flex-wrap items-center justify-between gap-2">
						<div class="inline-flex rounded-sm border border-fg/12 bg-bg-subtle/60 p-0.5">
							<button
								type="button"
								onclick={() => (sourceTab = "all")}
								class="cursor-pointer rounded-xs px-3 py-1 text-xs font-semibold transition-colors {sourceTab === 'all'
									? 'bg-brand-500 text-brand-foreground'
									: 'text-fg-muted hover:text-fg'}"
							>
								Tudo ({voiceChat.captureSources.length})
							</button>
							<button
								type="button"
								onclick={() => (sourceTab = "window")}
								class="cursor-pointer rounded-xs px-3 py-1 text-xs font-semibold transition-colors {sourceTab === 'window'
									? 'bg-brand-500 text-brand-foreground'
									: 'text-fg-muted hover:text-fg'}"
							>
								Jogos e Janelas ({windowCount})
							</button>
							<button
								type="button"
								onclick={() => (sourceTab = "monitor")}
								class="cursor-pointer rounded-xs px-3 py-1 text-xs font-semibold transition-colors {sourceTab === 'monitor'
									? 'bg-brand-500 text-brand-foreground'
									: 'text-fg-muted hover:text-fg'}"
							>
								Telas ({monitorCount})
							</button>
						</div>

						<button
							type="button"
							onclick={() => void voiceChat.refreshCaptureSources()}
							disabled={voiceChat.loadingSources}
							class="inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-xs border border-fg/12 bg-bg-subtle/70 px-2.5 text-[11px] font-semibold text-fg-muted transition-colors hover:border-brand-400/45 hover:text-fg disabled:opacity-50"
						>
							<RefreshCw class="h-3 w-3 {voiceChat.loadingSources ? 'animate-spin' : ''}" />
							Atualizar
						</button>
					</div>

					{#if filteredSources.length > 0}
						<div class="custom-scrollbar grid max-h-[268px] grid-cols-2 gap-2.5 overflow-y-auto pr-1 sm:grid-cols-3">
							{#each filteredSources as src (src.id)}
								{@const selected = voiceChat.selectedSourceId === src.id}
								{@const game = src.kind === "window" && isGameWindow(src.name)}
								<button
									type="button"
									onclick={() => voiceChat.switchCaptureSource(src.id)}
									ondblclick={() => void startOrApply(src.id)}
									class="group relative flex cursor-pointer flex-col gap-1.5 rounded-sm border p-2 text-left transition-all {selected
										? 'border-brand-400 bg-brand-500/14 shadow-soft'
										: 'border-fg/10 bg-bg-subtle/50 hover:border-fg/25 hover:bg-bg-subtle/80'}"
								>
									<div class="relative aspect-video w-full overflow-hidden rounded-xs bg-bg-overlay">
										{#if src.thumbnail}
											<img src={src.thumbnail} alt="" class="h-full w-full object-cover transition-transform duration-200 group-hover:scale-[1.02]" />
										{/if}
										<span class="absolute left-1.5 top-1.5 inline-flex items-center gap-1 rounded-xs bg-bg/88 px-1.5 py-0.5 text-[9px] font-bold text-fg backdrop-blur-sm">
											{#if src.kind === "monitor"}
												<Monitor class="h-2.5 w-2.5 text-brand-300" />
												Tela
											{:else if game}
												<Gamepad2 class="h-2.5 w-2.5 text-success" />
												Jogo
											{:else}
												<AppWindow class="h-2.5 w-2.5 text-info" />
												Janela
											{/if}
										</span>
										{#if src.width > 0 && src.height > 0}
											<span class="absolute bottom-1.5 right-1.5 rounded-xs bg-bg/85 px-1.5 py-0.5 font-mono text-[9px] text-fg-muted">
												{src.width}×{src.height}
											</span>
										{/if}
										{#if selected}
											<span class="absolute right-1.5 top-1.5 grid h-5 w-5 place-items-center rounded-full bg-brand-500 text-brand-foreground shadow-soft">
												<Check class="h-3 w-3" />
											</span>
										{/if}
									</div>
									<p class="truncate text-xs font-semibold text-fg">{src.name}</p>
								</button>
							{/each}
						</div>
					{:else if voiceChat.loadingSources}
						<div class="grid h-36 place-items-center rounded-sm border border-fg/10 bg-bg-subtle/35 text-xs text-fg-muted">
							Carregando telas e janelas abertas...
						</div>
					{:else if supportsBrowserDisplayMedia}
						<div class="grid h-28 place-items-center rounded-sm border border-brand-400/25 bg-brand-500/[0.06] px-4 text-center text-xs text-fg-muted">
							<div class="space-y-1">
								<p class="font-semibold text-fg">{uiText("socialUi.screenSystemPicker")}</p>
								<p class="text-[11px] text-fg-subtle">{uiText("socialUi.screenSystemHint")}</p>
							</div>
						</div>
					{:else}
						<div class="grid h-28 place-items-center rounded-sm border border-fg/10 bg-bg-subtle/35 text-xs text-fg-muted">
							Nenhuma fonte encontrada nesta categoria.
						</div>
					{/if}
				</div>

				<div class="space-y-2.5 border-t border-fg/[0.08] pt-3.5">
					<div class="flex items-center justify-between">
						<span class="text-[11px] font-bold uppercase tracking-wider text-fg-muted">Perfis Rápidos de Desempenho</span>
						{#if activePreset === "custom"}
							<span class="rounded-xs border border-brand-400/30 bg-brand-500/12 px-2 py-0.5 text-[10px] font-semibold text-brand-300">
								Personalizado
							</span>
						{/if}
					</div>

					<div class="grid gap-2 sm:grid-cols-3">
						{#each presets as preset (preset.id)}
							{@const Icon = preset.icon}
							{@const isActive = activePreset === preset.id}
							<button
								type="button"
								onclick={() => void voiceChat.applyScreenPreset(preset.id)}
								class="flex cursor-pointer items-start gap-2.5 rounded-sm border p-3 text-left transition-all {isActive
									? 'border-brand-400 bg-brand-500/16'
									: 'border-fg/10 bg-bg-subtle/50 hover:border-fg/25'}"
							>
								<span class="mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-xs {isActive ? 'bg-brand-500 text-brand-foreground' : 'bg-bg/70 text-brand-300'}">
									<Icon class="h-3.5 w-3.5" />
								</span>
								<div class="min-w-0 flex-1">
									<div class="flex items-center justify-between gap-1">
										<span class="text-xs font-bold text-fg">{preset.title}</span>
										<span class="font-mono text-[10px] font-semibold text-brand-300">{preset.badge}</span>
									</div>
									<p class="mt-0.5 text-[11px] leading-snug text-fg-muted">{preset.desc}</p>
								</div>
							</button>
						{/each}
					</div>
				</div>

				<div class="flex flex-wrap items-center justify-between gap-3 rounded-sm border border-fg/10 bg-bg-subtle/40 px-3.5 py-2.5">
					<div class="flex flex-wrap items-center gap-4">
						<div class="flex items-center gap-2">
							<span class="text-[11px] font-semibold text-fg-muted">Resolução</span>
							<div class="inline-flex rounded-xs border border-fg/12 bg-bg/60 p-0.5">
								{#each resolutionPills as opt (opt.value)}
									<button
										type="button"
										onclick={() => void voiceChat.updateScreenSettings({ resolution: opt.value })}
										class="cursor-pointer rounded-xs px-2.5 py-1 text-[11px] font-semibold transition-colors {voiceChat.screenSettings.resolution === opt.value
											? 'bg-brand-500 text-brand-foreground'
											: 'text-fg-muted hover:text-fg'}"
									>
										{opt.label}
									</button>
								{/each}
							</div>
						</div>

						<div class="flex items-center gap-2">
							<span class="text-[11px] font-semibold text-fg-muted">Quadros</span>
							<div class="inline-flex rounded-xs border border-fg/12 bg-bg/60 p-0.5">
								{#each fpsPills as opt (opt.value)}
									<button
										type="button"
										onclick={() => void voiceChat.updateScreenSettings({ fps: opt.value })}
										class="cursor-pointer rounded-xs px-2.5 py-1 text-[11px] font-semibold transition-colors {voiceChat.screenSettings.fps === opt.value
											? 'bg-brand-500 text-brand-foreground'
											: 'text-fg-muted hover:text-fg'}"
									>
										{opt.label}
									</button>
								{/each}
							</div>
						</div>
					</div>

					<div class="flex items-center gap-3">
						<button
							type="button"
							role="switch"
							aria-checked={voiceChat.screenSettings.includeAudio}
							onclick={() => void voiceChat.updateScreenSettings({ includeAudio: !voiceChat.screenSettings.includeAudio })}
							class="inline-flex cursor-pointer items-center gap-1.5 rounded-xs border px-2.5 py-1 text-[11px] font-semibold transition-colors {voiceChat.screenSettings.includeAudio
								? 'border-success/45 bg-success/15 text-success'
								: 'border-fg/12 bg-bg/60 text-fg-muted hover:text-fg'}"
						>
							<span class="h-1.5 w-1.5 rounded-full {voiceChat.screenSettings.includeAudio ? 'bg-success' : 'bg-fg-subtle'}"></span>
							{uiText("socialUi.systemAudio")}
						</button>
						<button
							type="button"
							onclick={() => (showAdvanced = !showAdvanced)}
							class="inline-flex cursor-pointer items-center gap-1 text-[11px] font-semibold text-fg-muted transition-colors hover:text-fg"
						>
							<SlidersHorizontal class="h-3 w-3" />
							{uiText("socialUi.advanced")}
							<ChevronDown class="h-3.5 w-3.5 transition-transform {showAdvanced ? 'rotate-180' : ''}" />
						</button>
					</div>
				</div>

				{#if showAdvanced}
					<div class="grid gap-3 rounded-sm border border-fg/10 bg-bg-subtle/35 p-3.5 sm:grid-cols-2">
						<div class="space-y-1.5">
							<span class="block text-[10px] font-bold uppercase tracking-wider text-fg-muted">Taxa de Bits (Bitrate)</span>
							<div class="flex flex-wrap gap-1.5">
								{#each bitratePills as opt (opt.value)}
									<button
										type="button"
										onclick={() => void voiceChat.updateScreenSettings({ bitrate: opt.value })}
										class="cursor-pointer rounded-xs border px-2.5 py-1 text-[11px] font-semibold transition-colors {voiceChat.screenSettings.bitrate === opt.value
											? 'border-brand-400 bg-brand-500/20 text-brand-300'
											: 'border-fg/12 bg-bg/50 text-fg-muted hover:text-fg'}"
									>
										{opt.label}
									</button>
								{/each}
							</div>
						</div>

						<div class="space-y-1.5">
							<span class="block text-[10px] font-bold uppercase tracking-wider text-fg-muted">Prioridade do Codificador</span>
							<div class="grid grid-cols-2 gap-1.5">
								<button
									type="button"
									onclick={() => void voiceChat.updateScreenSettings({ contentHint: "motion" })}
									class="cursor-pointer rounded-xs border px-2.5 py-1.5 text-[11px] font-semibold transition-colors {voiceChat.screenSettings.contentHint === 'motion'
										? 'border-brand-400 bg-brand-500/20 text-brand-300'
										: 'border-fg/12 bg-bg/50 text-fg-muted hover:text-fg'}"
								>
									Priorizar Fluidez (FPS)
								</button>
								<button
									type="button"
									onclick={() => void voiceChat.updateScreenSettings({ contentHint: "detail" })}
									class="cursor-pointer rounded-xs border px-2.5 py-1.5 text-[11px] font-semibold transition-colors {voiceChat.screenSettings.contentHint === 'detail'
										? 'border-brand-400 bg-brand-500/20 text-brand-300'
										: 'border-fg/12 bg-bg/50 text-fg-muted hover:text-fg'}"
								>
									Priorizar Nitidez
								</button>
							</div>
						</div>
					</div>
				{/if}
			</div>

			<footer class="flex shrink-0 flex-wrap items-center justify-between gap-3 border-t border-fg/[0.08] bg-bg/30 px-5 py-3.5">
				<div class="min-w-0 text-xs text-fg-muted">
					{#if selectedSource}
						<p class="truncate font-semibold text-fg">
							{selectedSource.name}
							<span class="ml-1.5 font-mono text-[11px] font-normal text-brand-300">
								· {voiceChat.screenSettings.resolution === "source" ? "Nativa" : voiceChat.screenSettings.resolution} · {voiceChat.screenSettings.fps} FPS
							</span>
						</p>
					{:else if supportsBrowserDisplayMedia}
						<p class="truncate font-semibold text-fg">
							Seletor do sistema
							<span class="ml-1.5 font-mono text-[11px] font-normal text-brand-300">
								· {voiceChat.screenSettings.resolution === "source" ? "Nativa" : voiceChat.screenSettings.resolution} · {voiceChat.screenSettings.fps} FPS
							</span>
						</p>
					{:else}
						<p>Selecione uma tela ou janela acima</p>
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
							class="inline-flex h-9 cursor-pointer items-center gap-1.5 rounded-sm border border-danger/35 bg-danger/15 px-3.5 text-xs font-semibold text-danger transition-colors hover:bg-danger/25"
						>
							<MonitorOff class="h-3.5 w-3.5" />
							{uiText("socialUi.screenStop")}
						</button>
					{/if}
					<button
						type="button"
						onclick={() => (open = false)}
						class="inline-flex h-9 cursor-pointer items-center rounded-sm border border-fg/12 bg-bg-subtle/70 px-3.5 text-xs font-semibold text-fg-muted transition-colors hover:text-fg"
					>
						{voiceChat.screenSharing ? uiText("socialUi.screenClose") : uiText("socialUi.screenCancel")}
					</button>
					<button
						type="button"
						disabled={starting || (!selectedSource && !supportsBrowserDisplayMedia)}
						onclick={() => void startOrApply()}
						class="inline-flex h-9 cursor-pointer items-center gap-2 rounded-sm bg-brand-500 px-4 text-xs font-bold text-brand-foreground shadow-soft transition-colors hover:bg-brand-400 disabled:opacity-45"
					>
						<MonitorUp class="h-3.5 w-3.5" />
						{voiceChat.screenSharing ? uiText("socialUi.screenApply") : uiText("socialUi.screenStart")}
					</button>
				</div>
			</footer>
		</div>
	</div>
{/if}
