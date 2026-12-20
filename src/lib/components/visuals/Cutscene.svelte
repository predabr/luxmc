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

	const MIN_DURATION = 900;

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
		revealTimer = setTimeout(() => { revealed = true; }, 40);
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
	<!-- Celestial Sky Crown & Volumetric Sunbeams Falling From Above (pure GPU transform/opacity) -->
	<div class="cs-sky-crown" aria-hidden="true"></div>
	<div class="cs-rays-stage" class:is-revealed={revealed} aria-hidden="true">
		<span class="cs-ray cs-ray-1"></span>
		<span class="cs-ray cs-ray-2"></span>
		<span class="cs-ray cs-ray-3"></span>
		<span class="cs-ray cs-ray-4"></span>
		<span class="cs-ray cs-ray-5"></span>
		<span class="cs-ray cs-ray-6"></span>
	</div>
	<div class="cs-motes" aria-hidden="true">
		<span class="cs-mote cs-mote-1"></span>
		<span class="cs-mote cs-mote-2"></span>
		<span class="cs-mote cs-mote-3"></span>
		<span class="cs-mote cs-mote-4"></span>
		<span class="cs-mote cs-mote-5"></span>
		<span class="cs-mote cs-mote-6"></span>
		<span class="cs-mote cs-mote-7"></span>
		<span class="cs-mote cs-mote-8"></span>
	</div>

	<div class="relative z-10 flex h-full w-full flex-col items-center justify-center px-6">
		<div
			class="flex flex-col items-center transition-[opacity,transform] duration-200 ease-out"
			class:opacity-0={logoOut}
			class:scale-95={logoOut}
		>
			<div
				class="flex flex-col items-center transition-[opacity,transform] duration-500 ease-[cubic-bezier(0.16,1,0.3,1)]"
				class:opacity-0={!revealed}
				class:translate-y-4={!revealed}
				class:scale-95={!revealed}
			>
				<div class="cutscene-emblem">
					<span class="cutscene-emblem-halo" aria-hidden="true"></span>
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
			radial-gradient(ellipse 84% 46% at 50% -6%, rgb(255 224 166 / 0.09) 0%, rgb(var(--brand-400) / 0.05) 36%, transparent 72%),
			radial-gradient(ellipse 58% 42% at 50% 42%, rgb(var(--brand-500) / 0.05) 0%, transparent 66%),
			linear-gradient(180deg, #080a0f 0%, #07090d 52%, #05070a 100%);
		contain: strict;
	}

	.cs-sky-crown {
		position: absolute;
		top: -18%;
		left: 50%;
		width: min(72rem, 115vw);
		height: 52vh;
		transform: translate3d(-50%, 0, 0);
		pointer-events: none;
		background: radial-gradient(
			ellipse at 50% 24%,
			rgb(255 243 214 / 0.13) 0%,
			rgb(var(--brand-300) / 0.08) 26%,
			rgb(var(--brand-500) / 0.03) 54%,
			transparent 76%
		);
		animation: csCrownPulse 6.5s ease-in-out infinite alternate;
		will-change: transform, opacity;
	}

	/* Volumetric diagonal god-rays falling from the sky — pure GPU composited, zero blur filters */
	.cs-rays-stage {
		position: absolute;
		inset: -12% -10% 0 -10%;
		pointer-events: none;
		overflow: hidden;
		opacity: 0;
		transform: translate3d(0, -14px, 0);
		transition: opacity 620ms cubic-bezier(0.16, 1, 0.3, 1), transform 700ms cubic-bezier(0.16, 1, 0.3, 1);
		-webkit-mask-image: linear-gradient(to bottom, rgb(0 0 0 / 0.55) 0%, rgb(0 0 0 / 0.38) 52%, transparent 92%);
		mask-image: linear-gradient(to bottom, rgb(0 0 0 / 0.55) 0%, rgb(0 0 0 / 0.38) 52%, transparent 92%);
	}
	.cs-rays-stage.is-revealed {
		opacity: 1;
		transform: translate3d(0, 0, 0);
	}

	.cs-ray {
		position: absolute;
		top: -18%;
		height: 132%;
		transform-origin: top center;
		pointer-events: none;
		will-change: transform, opacity;
		background: linear-gradient(
			90deg,
			transparent 0%,
			rgb(var(--brand-400) / 0.015) 18%,
			rgb(255 236 196 / 0.06) 46%,
			rgb(255 248 228 / 0.09) 50%,
			rgb(255 236 196 / 0.06) 54%,
			rgb(var(--brand-400) / 0.015) 82%,
			transparent 100%
		);
	}

	.cs-ray-1 {
		left: 8%;
		width: 14vw;
		opacity: 0.34;
		animation: csRayDriftA 8.5s ease-in-out infinite alternate;
	}
	.cs-ray-2 {
		left: 22%;
		width: 22vw;
		opacity: 0.42;
		animation: csRayDriftB 10.2s ease-in-out infinite alternate;
	}
	.cs-ray-3 {
		left: 39%;
		width: 18vw;
		opacity: 0.46;
		animation: csRayDriftC 7.8s ease-in-out infinite alternate;
	}
	.cs-ray-4 {
		left: 52%;
		width: 24vw;
		opacity: 0.4;
		animation: csRayDriftD 9.4s ease-in-out infinite alternate;
	}
	.cs-ray-5 {
		left: 69%;
		width: 15vw;
		opacity: 0.32;
		animation: csRayDriftE 11s ease-in-out infinite alternate;
	}
	.cs-ray-6 {
		left: 31%;
		width: 10vw;
		opacity: 0.36;
		background: linear-gradient(
			90deg,
			transparent 0%,
			rgb(255 245 220 / 0.09) 50%,
			transparent 100%
		);
		animation: csRayDriftC 6.8s ease-in-out infinite alternate-reverse;
	}

	/* Floating golden sunlight dust motes */
	.cs-motes {
		position: absolute;
		inset: 0;
		pointer-events: none;
		overflow: hidden;
	}
	.cs-mote {
		position: absolute;
		border-radius: 9999px;
		background: rgb(255 244 214 / 0.32);
		box-shadow: 0 0 6px rgb(var(--brand-300) / 0.22);
		will-change: transform, opacity;
	}
	.cs-mote-1 { left: 26%; top: 22%; width: 3px; height: 3px; animation: csMoteFloat 5.2s ease-in-out infinite alternate; }
	.cs-mote-2 { left: 38%; top: 34%; width: 2.5px; height: 2.5px; animation: csMoteFloat 6.4s ease-in-out 0.4s infinite alternate-reverse; }
	.cs-mote-3 { left: 54%; top: 18%; width: 3.5px; height: 3.5px; animation: csMoteFloat 5.8s ease-in-out 0.8s infinite alternate; }
	.cs-mote-4 { left: 64%; top: 38%; width: 2px; height: 2px; animation: csMoteFloat 4.9s ease-in-out 0.2s infinite alternate-reverse; }
	.cs-mote-5 { left: 45%; top: 58%; width: 3px; height: 3px; animation: csMoteFloat 6.8s ease-in-out 1.1s infinite alternate; }
	.cs-mote-6 { left: 31%; top: 64%; width: 2px; height: 2px; animation: csMoteFloat 5.5s ease-in-out 0.6s infinite alternate-reverse; }
	.cs-mote-7 { left: 61%; top: 62%; width: 2.5px; height: 2.5px; animation: csMoteFloat 6.1s ease-in-out 0.3s infinite alternate; }
	.cs-mote-8 { left: 49%; top: 28%; width: 2px; height: 2px; animation: csMoteFloat 4.6s ease-in-out 0.9s infinite alternate-reverse; }

	@keyframes csCrownPulse {
		0%   { opacity: 0.35; transform: translate3d(-50%, 0, 0) scale(0.98); }
		100% { opacity: 0.45;    transform: translate3d(-50%, 6px, 0) scale(1.04); }
	}
	@keyframes csRayDriftA {
		0%   { transform: rotate(-16deg) translate3d(-14px, 0, 0); opacity: 0.23; }
		100% { transform: rotate(-11deg) translate3d(14px, 0, 0);  opacity: 0.38; }
	}
	@keyframes csRayDriftB {
		0%   { transform: rotate(-9deg) translate3d(-10px, 0, 0); opacity: 0.32; }
		100% { transform: rotate(-4deg) translate3d(16px, 0, 0);  opacity: 0.44; }
	}
	@keyframes csRayDriftC {
		0%   { transform: rotate(-3deg) translate3d(-12px, 0, 0); opacity: 0.37; }
		100% { transform: rotate(3deg) translate3d(12px, 0, 0);   opacity: 0.45; }
	}
	@keyframes csRayDriftD {
		0%   { transform: rotate(5deg) translate3d(12px, 0, 0);  opacity: 0.32; }
		100% { transform: rotate(10deg) translate3d(-14px, 0, 0); opacity: 0.42; }
	}
	@keyframes csRayDriftE {
		0%   { transform: rotate(12deg) translate3d(10px, 0, 0);  opacity: 0.22; }
		100% { transform: rotate(17deg) translate3d(-12px, 0, 0); opacity: 0.35; }
	}
	@keyframes csMoteFloat {
		0%   { transform: translate3d(-8px, -10px, 0); opacity: 0.11; }
		50%  { opacity: 0.38; }
		100% { transform: translate3d(10px, 14px, 0);  opacity: 0.16; }
	}

	.cutscene-emblem {
		position: relative;
		display: grid;
		place-items: center;
		width: 9.75rem;
		height: 9.75rem;
		border-radius: 2.25rem;
		border: 1px solid rgb(255 242 214 / 0.1);
		background: linear-gradient(160deg, rgb(255 248 232 / 0.05), rgb(255 255 255 / 0.012));
		box-shadow:
			0 24px 52px -12px rgb(0 0 0 / 0.42),
			inset 0 1px 0 rgb(255 244 218 / 0.14);
		padding: 1.35rem;
		transform: translateZ(0);
	}

	.cutscene-emblem-halo {
		position: absolute;
		inset: -22%;
		border-radius: 9999px;
		pointer-events: none;
		background: radial-gradient(circle, rgb(var(--brand-300) / 0.09) 0%, transparent 66%);
		z-index: -1;
	}

	.cutscene-logo {
		width: 100%;
		height: 100%;
		object-fit: contain;
		border-radius: 1.2rem;
	}

	.cutscene-wordmark {
		margin-top: 1.65rem;
		font-size: 2.2rem;
		font-weight: 800;
		letter-spacing: 0.38em;
		padding-left: 0.38em;
		background: linear-gradient(180deg, #fffdf8 0%, rgb(255 236 196 / 0.92) 100%);
		-webkit-background-clip: text;
		background-clip: text;
		color: transparent;
	}

	.cutscene-user {
		display: inline-flex;
		align-items: center;
		gap: 0.65rem;
		margin-top: 1.1rem;
		padding: 0.38rem 1rem 0.38rem 0.42rem;
		border-radius: 9999px;
		border: 1px solid rgb(255 242 214 / 0.08);
		background: rgb(15 18 26 / 0.38);
	}

	.cutscene-avatar {
		width: 1.9rem;
		height: 1.9rem;
		border-radius: 0.55rem;
		object-fit: cover;
		image-rendering: pixelated;
	}

	.cutscene-name {
		font-size: 0.875rem;
		font-weight: 700;
		color: rgb(248 250 252 / 0.94);
	}

	.cutscene-loader {
		margin-top: 2rem;
		width: min(22rem, 78vw);
	}

	.cutscene-bar {
		position: relative;
		width: 100%;
		height: 5px;
		border-radius: 9999px;
		background: rgb(255 255 255 / 0.1);
		overflow: hidden;
	}
	.cutscene-bar-fill {
		width: 100%;
		height: 100%;
		border-radius: 9999px;
		transform-origin: left center;
		background: linear-gradient(90deg, rgb(var(--brand-500)), rgb(255 236 184));
		transition: transform 220ms cubic-bezier(0.22, 1, 0.36, 1);
		will-change: transform;
	}

	.cutscene-update-box {
		margin-top: 1.85rem;
		width: min(23rem, 84vw);
		border-radius: 1rem;
		border: 1px solid rgb(var(--brand-400) / 0.32);
		background: rgb(var(--bg-elevated) / 0.94);
		padding: 1.25rem 1.35rem;
		box-shadow: 0 20px 44px rgb(0 0 0 / 0.52);
	}

	.cutscene-update-btn {
		display: flex;
		width: 100%;
		align-items: center;
		justify-content: center;
		gap: 0.5rem;
		height: 2.65rem;
		border-radius: 0.75rem;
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

	@media (prefers-reduced-motion: reduce) {
		.cs-sky-crown,
		.cs-ray,
		.cs-mote {
			animation: none !important;
		}
	}
</style>
