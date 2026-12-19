<script lang="ts">
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { button as launcherButton } from "$lib/components/ui/button";
	import { quintOut } from "svelte/easing";
	import { fade, scale } from "svelte/transition";
	import { Portal } from "bits-ui";
	import {
		SlidersHorizontal,
		FileCode2,
		Save,
		X,
		Search,
		AlertTriangle,
		ChevronRight,
		Loader2
	} from "lucide-svelte";
	import {
		instanceOptionsGet,
		instanceOptionsSet,
		instanceConfigList,
		instanceConfigRead,
		instanceConfigWrite
	} from "$lib/api/instances";
	import type { InstanceMinecraftOptions } from "$lib/api/types";
	import { toast } from "$lib/stores/toasts.svelte";
	import { focusTrap } from "$lib/utils/focusTrap";
	import Button from "./Button.svelte";
	import CodeEditor from "./CodeEditor.svelte";
	import LuxSwitch from "./LuxSwitch.svelte";

	type Props = {
		open: boolean;
		profileId: string;
		onClose: () => void;
	};

	let { open, profileId, onClose }: Props = $props();

	let activeTab = $state<"visual" | "raw">("visual");
	let loading = $state(false);
	let saving = $state(false);
	let pressedBackdrop = false;

	let options = $state<InstanceMinecraftOptions>({
		gamma: 1.0,
		fov: 70.0,
		renderDistance: 12,
		simulationDistance: 12,
		maxFps: 120,
		guiScale: 0,
		fullscreen: false,
		vsync: false,
		autoJump: false,
		bobView: true,
		soundMaster: 1.0,
		soundMusic: 0.5
	});

	let rawFilePath = $state("options.txt");
	let rawContent = $state("");
	let configFiles = $state<string[]>([]);
	let configSearch = $state("");
	const filteredConfigFiles = $derived(
		configSearch.trim()
			? configFiles.filter((f) => f.toLowerCase().includes(configSearch.trim().toLowerCase()))
			: configFiles
	);
	const syntaxError = $derived.by(() => {
		if (!rawFilePath.endsWith(".json") || !rawContent.trim()) return "";
		try {
			JSON.parse(rawContent);
			return "";
		} catch (err) {
			return err instanceof Error ? err.message : String(err);
		}
	});

	async function openConfigFile(path: string) {
		rawFilePath = path;
		try {
			const cfg = await instanceConfigRead(profileId, path);
			rawContent = cfg.content;
		} catch (e) {
			toast("Não foi possível abrir " + path + ": " + String(e), "error");
		}
	}

	async function loadOptions() {
		if (!profileId) return;
		loading = true;
		try {
			const [opts, files, cfg] = await Promise.all([
				instanceOptionsGet(profileId),
				instanceConfigList(profileId).catch(() => ["options.txt"]),
				instanceConfigRead(profileId, rawFilePath)
			]);
			options = opts;
			configFiles = files;
			rawContent = cfg.content;
		} catch (e) {
			console.warn("Failed to load options:", e);
		} finally {
			loading = false;
		}
	}

	$effect(() => {
		if (open) {
			activeTab = "visual";
			loadOptions();
		}
	});

	async function handleSaveVisual() {
		saving = true;
		try {
			await instanceOptionsSet(profileId, options);
			onClose();
		} catch (e) {
			toast(uiText("ui.3e3076893c80075e") + String(e), "error");
		} finally {
			saving = false;
		}
	}

	async function handleSaveRaw() {
		saving = true;
		try {
			await instanceConfigWrite(profileId, rawFilePath, rawContent);
			await loadOptions();
		} catch (e) {
			toast(uiText("ui.18e5596b3983ad06") + String(e), "error");
		} finally {
			saving = false;
		}
	}

	function handleKeydown(e: KeyboardEvent) {
		if (open && e.key === "Escape") {
			e.stopPropagation();
			onClose();
		}
	}
</script>

<svelte:window onkeydown={handleKeydown} />

{#snippet sliderRow(label: string, value: string, min: number, max: number, step: number, bind: () => number, set: (v: number) => void)}
	<div class="py-4">
		<div class="mb-2.5 flex items-center justify-between gap-4">
			<span class="text-sm font-semibold text-fg">{label}</span>
			<span class="shrink-0 font-mono text-sm font-bold text-brand-400">{value}</span>
		</div>
		<input
			type="range"
			{min}
			{max}
			{step}
			value={bind()}
			aria-label={label}
			oninput={(e) => set(Number(e.currentTarget.value))}
			class="w-full cursor-pointer accent-brand-500"
		/>
	</div>
{/snippet}

{#snippet toggleRow(label: string, checked: boolean, set: (v: boolean) => void)}
	<div class="flex min-h-14 items-center justify-between gap-4 py-2">
		<span class="text-sm font-semibold text-fg">{label}</span>
		<LuxSwitch {checked} onchange={set} />
	</div>
{/snippet}

{#if open}
	<Portal to="body">
		<!-- svelte-ignore a11y_click_events_have_key_events -->
		<!-- svelte-ignore a11y_no_static_element_interactions -->
		<div
			class="fixed inset-0 z-[1000] flex items-center justify-center bg-bg-overlay/75 p-4 backdrop-blur-md"
			role="dialog"
			aria-modal="true"
			aria-label={uiText("ui.c413474b7c94a819")}
			use:focusTrap
			tabindex="-1"
			transition:fade={{ easing: quintOut, duration: 200 }}
			onpointerdown={(e) => { pressedBackdrop = e.target === e.currentTarget; }}
			onclick={(e) => { if (pressedBackdrop && e.target === e.currentTarget) onClose(); pressedBackdrop = false; }}
		>
			<section
				class="flex max-h-[calc(100dvh-2rem)] w-full max-w-3xl flex-col overflow-hidden rounded-2xl border border-fg/[0.11] bg-bg-elevated shadow-[0_24px_70px_rgb(0_0_0/0.65)]"
				transition:scale={{ easing: quintOut, start: 0.97, duration: 220 }}
			>
				<header class="flex shrink-0 items-center gap-3 border-b border-fg/[0.08] bg-bg-subtle px-6 py-4">
					<nav class="flex min-w-0 flex-1 items-center gap-2 text-[17px]" aria-label={uiText("ui.c413474b7c94a819")}>
						<span class="truncate font-semibold text-fg-muted">{uiText("socialUi.screenKindGame")}</span>
						<ChevronRight class="h-5 w-5 shrink-0 text-fg-subtle" />
						<h2 class="truncate font-bold tracking-tight text-fg">{uiText("ui.c413474b7c94a819")}</h2>
					</nav>
					<button
						type="button"
						class={launcherButton({ variant: "secondary", size: "icon", class: "rounded-full" })}
						onclick={onClose}
						aria-label={uiText("common.close")}
						title={uiText("common.close")}
					>
						<X class="h-5 w-5" />
					</button>
				</header>

				<div class="grid min-h-0 flex-1 grid-cols-1 sm:grid-cols-[208px_minmax(0,1fr)]">
					<nav class="flex shrink-0 gap-1 overflow-x-auto border-b border-fg/[0.08] bg-bg-subtle/60 px-3 py-3 sm:flex-col sm:overflow-visible sm:border-b-0 sm:border-r" aria-label={uiText("ui.c413474b7c94a819")}>
						<p class="hidden px-3 pb-1.5 pt-1 text-[11px] font-semibold uppercase tracking-wide text-fg-subtle sm:block">{uiText("socialUi.screenKindGame")}</p>
						<button
							type="button"
							aria-pressed={activeTab === "visual"}
							class="flex h-11 shrink-0 items-center gap-2.5 rounded-[10px] px-3.5 text-left text-sm transition-colors duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 {activeTab === 'visual' ? 'bg-brand-500/[0.18] font-semibold text-brand-300' : 'font-medium text-fg-muted hover:bg-fg/[0.06] hover:text-fg'}"
							onclick={() => activeTab = "visual"}
						>
							<SlidersHorizontal class="h-5 w-5 shrink-0" />
							<span class="truncate">{uiText("ui.3261315c5dadc284")}</span>
						</button>
						<button
							type="button"
							aria-pressed={activeTab === "raw"}
							class="flex h-11 shrink-0 items-center gap-2.5 rounded-[10px] px-3.5 text-left text-sm transition-colors duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 {activeTab === 'raw' ? 'bg-brand-500/[0.18] font-semibold text-brand-300' : 'font-medium text-fg-muted hover:bg-fg/[0.06] hover:text-fg'}"
							onclick={() => activeTab = "raw"}
						>
							<FileCode2 class="h-5 w-5 shrink-0" />
							<span class="truncate">{uiText("ui.a6a595254b1a6116")}</span>
						</button>
					</nav>

					<div class="min-h-0 min-w-0 overflow-y-auto px-6 py-2 custom-scrollbar">
						{#if loading}
							<div class="flex items-center gap-3 py-10 text-sm font-medium text-fg-muted" role="status">
								<Loader2 class="h-5 w-5 animate-spin text-brand-400" />
								{uiText("ui.70e98e057b908a14")}
							</div>
						{:else if activeTab === "visual"}
							<div class="divide-y divide-fg/[0.07]">
								<div>
									{@render sliderRow(
										uiText("ui.96b4515b74367912"),
										options.gamma <= 1.0 ? `${Math.round(options.gamma * 100)}%` : `Fullbright (${options.gamma.toFixed(1)}x)`,
										0, 5, 0.05,
										() => options.gamma,
										(v) => options.gamma = v
									)}
									<div class="-mt-2 flex justify-between pb-4 text-[11px] font-semibold text-fg-subtle">
										<span>{uiText("ui.c252c21da8d87d15")}</span>
										<span>{uiText("ui.99999c1d39dd8a47")}</span>
										<span>{uiText("ui.b005cdf77aace500")}</span>
									</div>
								</div>
								{@render sliderRow(
									uiText("ui.c07fe1f006f7c60c"),
									`${Math.round(options.fov)}°${options.fov >= 110 ? " (Quake Pro)" : ""}`,
									30, 110, 1,
									() => options.fov,
									(v) => options.fov = v
								)}
								{@render sliderRow(
									uiText("ui.ea44d3e6ef8894c6"),
									`${options.renderDistance} ${uiText("ui.903998a13c261114")}`,
									2, 32, 1,
									() => options.renderDistance,
									(v) => options.renderDistance = v
								)}
								{@render sliderRow(
									uiText("serverPanel.simulation"),
									`${options.simulationDistance} ${uiText("ui.903998a13c261114")}`,
									2, 32, 1,
									() => options.simulationDistance,
									(v) => options.simulationDistance = v
								)}
								{@render sliderRow(
									uiText("ui.fcc9fc31dffb9b3c"),
									options.maxFps >= 260 ? "Ilimitado" : `${options.maxFps} FPS`,
									30, 260, 10,
									() => options.maxFps,
									(v) => options.maxFps = v
								)}
								<div class="py-2">
									{@render toggleRow(uiText("settings.resolutionFullscreen"), options.fullscreen, (v) => options.fullscreen = v)}
									{@render toggleRow(uiText("ui.052810dae19607f5"), options.vsync, (v) => options.vsync = v)}
									{@render toggleRow(uiText("ui.27bf6498eb09e210"), options.autoJump, (v) => options.autoJump = v)}
									{@render toggleRow(uiText("ui.8ab9e76c3c0c8e2b"), options.bobView, (v) => options.bobView = v)}
								</div>
							</div>
						{:else}
							<div class="flex h-full min-h-[380px] flex-col gap-3 py-4">
								<div class="flex flex-wrap items-center gap-2">
									<div class="relative min-w-[180px] flex-1">
										<Search class="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-fg-subtle" />
										<input
											type="text"
											bind:value={configSearch}
											placeholder="Filtrar arquivos em config/..."
											class="h-11 w-full rounded-[10px] border border-fg/10 bg-bg-subtle pl-10 pr-3 text-sm text-fg outline-none focus:border-brand-400"
										/>
									</div>
									<select
										aria-label="Selecionar arquivo de configuração"
										value={rawFilePath}
										onchange={(e) => void openConfigFile(e.currentTarget.value)}
										class="h-11 max-w-[260px] rounded-[10px] border border-fg/10 bg-bg-subtle px-3 font-mono text-sm text-fg outline-none focus:border-brand-400"
									>
										{#if !filteredConfigFiles.includes(rawFilePath)}
											<option value={rawFilePath}>{rawFilePath}</option>
										{/if}
										{#each filteredConfigFiles as file}
											<option value={file}>{file}</option>
										{/each}
									</select>
									<Button variant="secondary" size="md" onclick={() => void openConfigFile(rawFilePath)}>
										<FileCode2 class="h-4 w-4" />
										{uiText("ui.9b6bb68d29b191b4")}
									</Button>
								</div>

								{#if syntaxError}
									<div role="alert" class="flex items-center gap-2 rounded-[10px] border border-danger/35 bg-danger/10 px-3 py-2.5 text-xs text-danger">
										<AlertTriangle class="h-4 w-4 shrink-0" />
										<span class="truncate">JSON inválido: {syntaxError}</span>
									</div>
								{/if}

								<div class="min-h-[280px] w-full flex-1 overflow-hidden">
									<CodeEditor bind:value={rawContent} />
								</div>
							</div>
						{/if}
					</div>
				</div>

				<footer class="flex shrink-0 flex-wrap items-center justify-end gap-3 border-t border-fg/[0.08] px-6 py-4">
					<Button variant="secondary" size="md" onclick={onClose}>
						{uiText("common.cancel")}
					</Button>
					{#if activeTab === "visual"}
						<Button variant="primary" size="md" disabled={saving || loading} onclick={handleSaveVisual}>
							<Save class="h-4 w-4" />
							{saving ? "Salvando..." : uiText("ui.f28b2e26db4dcbd8")}
						</Button>
					{:else}
						<Button variant="primary" size="md" disabled={saving || loading || Boolean(syntaxError)} onclick={handleSaveRaw}>
							<Save class="h-4 w-4" />
							{saving ? "Gravando..." : "Gravar Arquivo"}
						</Button>
					{/if}
				</footer>
			</section>
		</div>
	</Portal>
{/if}
