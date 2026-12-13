<script lang="ts">
	import { onMount } from "svelte";
	import { ArrowUpRight, Loader2, Copy, Check } from "lucide-svelte";
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { preloadRoute } from "$lib/utils/preloadRoute";
	import { primeAvatar, getCachedAvatar } from "$lib/utils/avatarCache";
	import { updaterStore } from "$lib/stores/updater.svelte";
	import { profiles } from "$lib/stores/profiles.svelte";
	import { friendsState } from "$lib/stores/friends.svelte";
	import { settings } from "$lib/stores/settings.svelte";
	import { modsSearch } from "$lib/api";

	let {
		ready = false,
		greeting = "",
		avatarUrl = "",
		onComplete = () => {}
	}: {
		ready?: boolean;
		greeting?: string;
		avatarUrl?: string;
		onComplete?: () => void;
	} = $props();

	const MIN_DURATION = 650;

	let revealed = $state(false);
	let logoOut = $state(false);
	let leaving = $state(false);
	let minElapsed = $state(false);
	let preloadDone = $state(false);
	let updateRequired = $state(false);
	let exitStarted = $state(false);
	let progress = $state(6);
	let stageLabel = $state("Inicializando Luxmc…");
	let finished = false;

	let revealTimer: ReturnType<typeof setTimeout> | undefined;
	let minTimer: ReturnType<typeof setTimeout> | undefined;
	let holdTimer: ReturnType<typeof setTimeout> | undefined;
	let fadeTimer: ReturnType<typeof setTimeout> | undefined;
	let finishTimer: ReturnType<typeof setTimeout> | undefined;
	let safetyTimer: ReturnType<typeof setTimeout> | undefined;

	const cachedAvatar = $derived(getCachedAvatar(avatarUrl) ?? avatarUrl);
	const transferLabel = $derived(
		updaterStore.totalBytes > 0
			? `${(updaterStore.transferredBytes / 1048576).toFixed(1)} / ${(updaterStore.totalBytes / 1048576).toFixed(1)} MB`
			: ""
	);
	let copiedCommand = $state(false);

	async function copyTerminalCommand() {
		if (!updaterStore.terminalCommand) return;
		try {
			await navigator.clipboard.writeText(updaterStore.terminalCommand);
			copiedCommand = true;
			setTimeout(() => {
				copiedCommand = false;
			}, 1800);
		} catch {}
	}

	$effect(() => {
		if (avatarUrl) void primeAvatar(avatarUrl);
	});

	function beginExit() {
		if (exitStarted || finished || updateRequired) return;
		exitStarted = true;
		progress = 100;
		stageLabel = "Tudo pronto";
		logoOut = true;
		fadeTimer = setTimeout(() => { leaving = true; }, 160);
		finishTimer = setTimeout(() => {
			if (finished) return;
			finished = true;
			onComplete();
		}, 460);
	}

	$effect(() => {
		if (!ready || !minElapsed || !preloadDone || updateRequired) return;
		progress = 100;
		stageLabel = "Tudo pronto";
		holdTimer = setTimeout(beginExit, 180);
		return () => clearTimeout(holdTimer);
	});

	onMount(() => {
		revealTimer = setTimeout(() => { revealed = true; }, 45);
		minTimer = setTimeout(() => { minElapsed = true; }, MIN_DURATION);
		safetyTimer = setTimeout(() => {
			if (updateRequired) return;
			minElapsed = true;
			preloadDone = true;
			beginExit();
		}, 2800);

		let cancelled = false;
		void (async () => {
			const waitReadyStart = Date.now();
			while (!ready && !cancelled && Date.now() - waitReadyStart < 1200) {
				await new Promise((resolve) => setTimeout(resolve, 25));
			}
			if (cancelled) return;

			stageLabel = "Verificando atualizações…";
			progress = 35;

			const updateCheck = settings.value.autoCheckUpdates !== false
				? Promise.race([
						updaterStore.check(false).catch(() => {}),
						new Promise((resolve) => setTimeout(resolve, 1600))
					])
				: Promise.resolve();

			const warmInit = Promise.allSettled([
				profiles.refresh().catch(() => {}),
				friendsState.refresh().catch(() => {})
			]);

			preloadRoute("/", true);
			preloadRoute("/instances", true);
			preloadRoute("/friends", true);

			await updateCheck;
			if (cancelled) return;

			if (updaterStore.updateAvailable && updaterStore.downloadUrl) {
				updaterStore.showModal = false;
				updateRequired = true;
				clearTimeout(safetyTimer);
				stageLabel = "Atualização obrigatória encontrada";
				progress = 100;
				return;
			}

			stageLabel = "Preparando ambiente…";
			progress = 85;
			await Promise.race([warmInit, new Promise((r) => setTimeout(r, 450))]);

			if (!cancelled) {
				preloadDone = true;
				const pageSize = settings.value.catalogPageSize || 36;
				void Promise.allSettled(
					["modpack", "mod"].map((ct) =>
						modsSearch("", "", pageSize, 0, ct, "downloads", undefined, undefined, "all").catch(() => [])
					)
				);
			}
		})();

		return () => {
			cancelled = true;
			clearTimeout(revealTimer);
			clearTimeout(minTimer);
			clearTimeout(holdTimer);
			clearTimeout(fadeTimer);
			clearTimeout(finishTimer);
			clearTimeout(safetyTimer);
		};
	});
</script>

<div
	data-cutscene
	class="cutscene fixed inset-0 z-[99999] select-none overflow-hidden text-brand-50 transition-opacity duration-200 ease-out"
	class:opacity-0={leaving}
	class:pointer-events-none={leaving}
	role="status"
	aria-busy={!ready && !updateRequired}
	aria-label={uiText("ui.6b516b49d3d1f7a3")}
>
	<div class="relative z-10 flex h-full w-full flex-col items-center justify-center px-6">
		<div
			class="flex flex-col items-center transition-[opacity,transform] duration-200 ease-out"
			class:opacity-0={logoOut}
			class:scale-95={logoOut}
		>
			<div
				class="flex flex-col items-center transition-[opacity,transform] duration-300 ease-[cubic-bezier(0.16,1,0.3,1)]"
				class:opacity-0={!revealed}
				class:translate-y-3={!revealed}
				class:scale-95={!revealed}
			>
				<div class="cutscene-emblem">
					<img src="/logo.png" alt="Luxmc" fetchpriority="high" class="cutscene-logo" />
				</div>

				<h1 class="cutscene-wordmark">LUXMC</h1>

				{#if greeting}
					<div class="cutscene-user">
						{#if avatarUrl}
							<img src={cachedAvatar} alt="" class="cutscene-avatar" decoding="sync" fetchpriority="high" />
						{/if}
						<span class="cutscene-name">{greeting}</span>
					</div>
				{/if}

				{#if updateRequired}
					<div class="cutscene-update-box">
						{#if updaterStore.isUpdating || updaterStore.isRestarting}
							<div class="flex items-center justify-between text-xs font-semibold text-fg">
								<span class="flex items-center gap-2 truncate">
									<Loader2 class="h-4 w-4 shrink-0 animate-spin text-brand-300" />
									<span class="truncate">
										{updaterStore.isRestarting ? "Reiniciando Luxmc…" : updaterStore.statusText || "Baixando atualização…"}
									</span>
								</span>
								<span class="ml-2 shrink-0 font-mono tabular-nums text-brand-300">{updaterStore.progressPercent}%</span>
							</div>
							<div class="cutscene-bar mt-3">
								<div class="cutscene-bar-fill" style:transform={`scaleX(${Math.max(0, Math.min(100, updaterStore.progressPercent)) / 100})`}></div>
							</div>
							{#if transferLabel}
								<p class="mt-2 text-center font-mono text-[11px] tabular-nums text-fg-muted">{transferLabel}</p>
							{/if}
						{:else if updaterStore.updatePhase === "terminal" && updaterStore.terminalCommand}
							<p class="text-center text-xs font-semibold text-fg">Conclua a atualização pelo terminal</p>
							<div class="mt-2.5 flex items-center gap-2 rounded-xl border border-fg/12 bg-fg/[0.04] px-3 py-2">
								<code class="flex-1 overflow-x-auto font-mono text-[11px] text-fg whitespace-nowrap">
									{updaterStore.terminalCommand}
								</code>
								<button
									type="button"
									class="inline-flex shrink-0 cursor-pointer items-center gap-1 rounded-lg border border-fg/12 bg-bg-elevated px-2 py-1 text-[11px] font-medium text-fg"
									onclick={copyTerminalCommand}
								>
									{#if copiedCommand}
										<Check class="h-3 w-3 text-success" />
										<span>Copiado</span>
									{:else}
										<Copy class="h-3 w-3" />
										<span>Copiar</span>
									{/if}
								</button>
							</div>
						{:else}
							<p class="text-center text-sm font-bold text-fg">Nova atualização disponível</p>
							<p class="mt-1 text-center font-mono text-xs text-fg-muted">
								v{updaterStore.currentVersion} → <span class="font-bold text-brand-300">v{updaterStore.latestVersion}</span>
							</p>
							{#if updaterStore.updateError}
								<p class="mt-3 rounded-xl border border-danger/30 bg-danger/10 px-3 py-2 text-center text-xs text-danger">
									{updaterStore.updateError}
								</p>
							{/if}
							<button
								type="button"
								class="cutscene-update-btn mt-4"
								onclick={() => updaterStore.startUpdate()}
							>
								<ArrowUpRight class="h-4 w-4" />
								<span>{updaterStore.updateError ? "Tentar atualizar novamente" : "Atualizar launcher"}</span>
							</button>
						{/if}
					</div>
				{:else}
					<div class="cutscene-loader">
						<div class="cutscene-bar">
							<div class="cutscene-bar-fill" style:transform={`scaleX(${Math.max(0, Math.min(100, progress)) / 100})`}></div>
						</div>
						<div class="mt-3 flex items-center justify-between text-xs font-medium text-fg-muted/85">
							<span>{stageLabel}</span>
							<span class="font-mono tabular-nums text-brand-300">{progress}%</span>
						</div>
					</div>
				{/if}
			</div>
		</div>
	</div>
</div>

<style>
	.cutscene {
		background:
			radial-gradient(ellipse 68% 52% at 50% 34%, rgb(var(--brand-500) / 0.22) 0%, transparent 66%),
			radial-gradient(ellipse 52% 42% at 78% 82%, rgb(56 189 248 / 0.1) 0%, transparent 68%),
			linear-gradient(155deg, #060b1a 0%, #091024 48%, #050814 100%);
		contain: strict;
	}

	.cutscene-emblem {
		position: relative;
		display: grid;
		place-items: center;
		width: 11.5rem;
		height: 11.5rem;
		border-radius: 2.75rem;
		border: 1px solid rgb(255 255 255 / 0.14);
		background: linear-gradient(155deg, rgb(255 255 255 / 0.09), rgb(255 255 255 / 0.02));
		box-shadow: 0 18px 42px rgb(0 0 0 / 0.48), inset 0 1px 0 rgb(255 255 255 / 0.16);
		padding: 1.5rem;
		transform: translateZ(0);
	}

	.cutscene-logo {
		width: 100%;
		height: 100%;
		object-fit: contain;
		border-radius: 1.4rem;
	}

	.cutscene-wordmark {
		margin-top: 1.85rem;
		font-size: 2.35rem;
		font-weight: 800;
		letter-spacing: 0.36em;
		padding-left: 0.36em;
		color: rgb(248 250 255 / 0.98);
	}

	.cutscene-user {
		display: inline-flex;
		align-items: center;
		gap: 0.7rem;
		margin-top: 1.2rem;
		padding: 0.45rem 1.1rem 0.45rem 0.52rem;
		border-radius: 9999px;
		border: 1px solid rgb(255 255 255 / 0.12);
		background: rgb(255 255 255 / 0.06);
	}

	.cutscene-avatar {
		width: 2.05rem;
		height: 2.05rem;
		border-radius: 9999px;
		object-fit: cover;
		image-rendering: pixelated;
	}

	.cutscene-name {
		font-size: 0.9rem;
		font-weight: 700;
		color: rgb(241 245 249 / 0.94);
	}

	.cutscene-loader {
		margin-top: 2.25rem;
		width: min(23rem, 78vw);
	}

	.cutscene-bar {
		position: relative;
		width: 100%;
		height: 6px;
		border-radius: 9999px;
		background: rgb(255 255 255 / 0.1);
		overflow: hidden;
	}
	.cutscene-bar-fill {
		width: 100%;
		height: 100%;
		border-radius: 9999px;
		transform-origin: left center;
		background: linear-gradient(90deg, rgb(var(--brand-500)), rgb(56 189 248));
		transition: transform 220ms cubic-bezier(0.22, 1, 0.36, 1);
		will-change: transform;
	}

	.cutscene-update-box {
		margin-top: 2rem;
		width: min(23rem, 84vw);
		border-radius: 1.25rem;
		border: 1px solid rgb(var(--brand-400) / 0.3);
		background: rgb(var(--bg-elevated) / 0.94);
		padding: 1.25rem 1.35rem;
		box-shadow: 0 18px 40px rgb(0 0 0 / 0.45);
	}

	.cutscene-update-btn {
		display: flex;
		width: 100%;
		align-items: center;
		justify-content: center;
		gap: 0.5rem;
		height: 2.75rem;
		border-radius: 0.85rem;
		background: rgb(var(--brand-500));
		color: rgb(var(--brand-foreground));
		font-size: 0.875rem;
		font-weight: 700;
		cursor: pointer;
		transition: background-color 120ms ease, transform 100ms ease;
	}
	.cutscene-update-btn:hover {
		background: rgb(var(--brand-400));
	}
	.cutscene-update-btn:active {
		transform: scale(0.985);
	}
</style>
