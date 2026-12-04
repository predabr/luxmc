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

	const MIN_DURATION = 2200;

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
		}, 6500);

		let cancelled = false;
		void (async () => {
			const waitReadyStart = Date.now();
			while (!ready && !cancelled && Date.now() - waitReadyStart < 2500) {
				await new Promise((resolve) => setTimeout(resolve, 40));
			}
			if (cancelled) return;

			if (settings.value.autoCheckUpdates !== false) {
				stageLabel = "Verificando atualizações…";
				progress = 18;
				try {
					await Promise.race([
						updaterStore.check(false),
						new Promise((resolve) => setTimeout(resolve, 3500))
					]);
				} catch {}
				if (cancelled) return;

				if (updaterStore.updateAvailable && updaterStore.downloadUrl) {
					updaterStore.showModal = false;
					updateRequired = true;
					clearTimeout(safetyTimer);
					stageLabel = "Atualização obrigatória encontrada";
					progress = 100;
					return;
				}
			}

			const pageSize = settings.value.catalogPageSize || 36;
			const warmCatalog = (types: string[]) =>
				Promise.allSettled(
					types.map((ct) =>
						modsSearch("", "", pageSize, 0, ct, "downloads", undefined, undefined, "all").catch(() => [])
					)
				);

			const tasks: Array<{ label: string; pct: number; wait: number; run: () => void | Promise<unknown> }> = [
				{ label: "Carregando configurações e tema…", pct: 28, wait: 150, run: () => { void settings.value; preloadRoute("/", true); } },
				{ label: "Localizando suas instâncias…", pct: 42, wait: 180, run: () => { preloadRoute("/instances", true); return profiles.refresh().catch(() => {}); } },
				{
					label: "Pré-carregando modpacks e mods…",
					pct: 58,
					wait: 160,
					run: () => {
						preloadRoute("/mods", true);
						return warmCatalog(["modpack", "mod"]);
					}
				},
				{
					label: "Pré-carregando texturas, shaders, datapacks e mundos…",
					pct: 74,
					wait: 160,
					run: () => {
						const initial = warmCatalog(["resourcepack", "shader"]);
						void initial.then(async () => {
							await new Promise((r) => setTimeout(r, 120));
							await warmCatalog(["datapack", "world"]);
						});
						return initial;
					}
				},
				{ label: "Sincronizando amigos e rede LAN/P2P…", pct: 86, wait: 160, run: () => { preloadRoute("/friends", true); return friendsState.refresh().catch(() => {}); } },
				{ label: "Preparando personalização e downloads…", pct: 95, wait: 140, run: () => { preloadRoute("/skins", true); preloadRoute("/settings", true); preloadRoute("/downloads", true); } }
			];

			for (const task of tasks) {
				if (cancelled) return;
				stageLabel = task.label;
				progress = task.pct;
				try {
					await Promise.race([
						Promise.resolve(task.run()),
						new Promise((r) => setTimeout(r, 900))
					]);
				} catch {}
				await new Promise((r) => setTimeout(r, task.wait));
			}
			if (!cancelled) {
				preloadDone = true;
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
	class="cutscene fixed inset-0 z-[99999] select-none overflow-hidden text-brand-50 transition-opacity duration-300 ease-out"
	class:opacity-0={leaving}
	class:pointer-events-none={leaving}
	role="status"
	aria-busy={!ready && !updateRequired}
	aria-label={uiText("ui.6b516b49d3d1f7a3")}
>
	<div class="cutscene-ribbon cutscene-ribbon-a" aria-hidden="true"></div>
	<div class="cutscene-ribbon cutscene-ribbon-b" aria-hidden="true"></div>
	<div class="cutscene-rays" aria-hidden="true">
		<span class="cutscene-ray cutscene-ray-1"></span>
		<span class="cutscene-ray cutscene-ray-2"></span>
		<span class="cutscene-ray cutscene-ray-3"></span>
		<span class="cutscene-ray cutscene-ray-4"></span>
		<span class="cutscene-ray cutscene-ray-5"></span>
	</div>

	<div class="relative z-10 flex h-full w-full flex-col items-center justify-center px-6">
		<div
			class="flex flex-col items-center transition-all duration-300 ease-out"
			class:opacity-0={logoOut}
			class:scale-95={logoOut}
		>
			<div
				class="flex flex-col items-center transition-all duration-500 ease-out"
				class:opacity-0={!revealed}
				class:translate-y-4={!revealed}
				class:scale-95={!revealed}
			>
				<div class="cutscene-emblem">
					<div class="cutscene-aura" aria-hidden="true"></div>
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
								<div class="cutscene-bar-fill" style:width={`${updaterStore.progressPercent}%`}></div>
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
							<div class="cutscene-bar-fill" style:width={`${progress}%`}></div>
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
		background: linear-gradient(155deg, #060b1a 0%, #091024 46%, #040712 100%);
	}

	.cutscene-ribbon {
		position: absolute;
		border-radius: 46% 54% 62% 38% / 44% 48% 52% 56%;
		pointer-events: none;
		will-change: transform;
	}
	.cutscene-ribbon-a {
		top: -22%;
		left: -12%;
		width: 78vw;
		height: 64vh;
		background: radial-gradient(ellipse at center, rgb(var(--brand-500) / 0.34) 0%, rgb(37 99 235 / 0.14) 44%, transparent 72%);
		animation: csWaveA 10s ease-in-out infinite alternate;
	}
	.cutscene-ribbon-b {
		bottom: -24%;
		right: -14%;
		width: 76vw;
		height: 62vh;
		background: radial-gradient(ellipse at center, rgb(139 92 246 / 0.3) 0%, rgb(56 189 248 / 0.14) 46%, transparent 72%);
		animation: csWaveB 12s ease-in-out infinite alternate;
	}
	.cutscene-rays {
		position: absolute;
		inset: -20% -15% 0 -15%;
		pointer-events: none;
		overflow: hidden;
		filter: blur(22px);
		mix-blend-mode: screen;
		mask-image: linear-gradient(180deg, rgba(0, 0, 0, 0.98) 0%, rgba(0, 0, 0, 0.65) 56%, transparent 96%);
		-webkit-mask-image: linear-gradient(180deg, rgba(0, 0, 0, 0.98) 0%, rgba(0, 0, 0, 0.65) 56%, transparent 96%);
	}
	.cutscene-ray {
		position: absolute;
		top: -25%;
		height: 145%;
		transform-origin: top center;
		pointer-events: none;
		will-change: transform, opacity;
		background: linear-gradient(
			90deg,
			transparent 0%,
			rgb(var(--brand-500) / 0.08) 20%,
			rgb(147 197 253 / 0.24) 42%,
			rgb(236 248 255 / 0.34) 50%,
			rgb(147 197 253 / 0.22) 58%,
			rgb(139 92 246 / 0.08) 80%,
			transparent 100%
		);
	}
	.cutscene-ray-1 {
		left: 4%;
		width: 24vw;
		animation: csRaySway1 9.5s ease-in-out infinite alternate;
	}
	.cutscene-ray-2 {
		left: 24%;
		width: 28vw;
		animation: csRaySway2 11.2s ease-in-out infinite alternate;
	}
	.cutscene-ray-3 {
		left: 42%;
		width: 30vw;
		animation: csRaySway3 8.8s ease-in-out infinite alternate;
	}
	.cutscene-ray-4 {
		left: 60%;
		width: 26vw;
		animation: csRaySway2 12s ease-in-out infinite alternate-reverse;
	}
	.cutscene-ray-5 {
		left: 76%;
		width: 22vw;
		animation: csRaySway1 10.4s ease-in-out infinite alternate-reverse;
	}

	.cutscene-emblem {
		position: relative;
		display: grid;
		place-items: center;
		width: 12.5rem;
		height: 12.5rem;
		border-radius: 3rem;
		border: 1px solid rgb(255 255 255 / 0.14);
		background: linear-gradient(155deg, rgb(255 255 255 / 0.1), rgb(255 255 255 / 0.02));
		box-shadow: 0 32px 80px rgb(0 0 0 / 0.72), inset 0 1px 0 rgb(255 255 255 / 0.16);
		padding: 1.65rem;
		animation: csFloat 4.5s ease-in-out infinite;
	}

	.cutscene-aura {
		position: absolute;
		inset: -28px;
		border-radius: 9999px;
		background: radial-gradient(circle, rgb(var(--brand-500) / 0.34) 0%, rgb(56 189 248 / 0.1) 48%, transparent 72%);
		pointer-events: none;
		z-index: -1;
		animation: csAura 4s ease-in-out infinite alternate;
	}

	.cutscene-logo {
		width: 100%;
		height: 100%;
		object-fit: contain;
		border-radius: 1.5rem;
		filter: drop-shadow(0 14px 30px rgb(0 0 0 / 0.55));
	}

	.cutscene-wordmark {
		margin-top: 2.1rem;
		font-size: 2.5rem;
		font-weight: 800;
		letter-spacing: 0.38em;
		padding-left: 0.38em;
		color: rgb(248 250 255 / 0.98);
		text-shadow: 0 8px 36px rgb(var(--brand-500) / 0.5);
	}

	.cutscene-user {
		display: inline-flex;
		align-items: center;
		gap: 0.7rem;
		margin-top: 1.3rem;
		padding: 0.48rem 1.15rem 0.48rem 0.55rem;
		border-radius: 9999px;
		border: 1px solid rgb(255 255 255 / 0.12);
		background: rgb(255 255 255 / 0.06);
	}

	.cutscene-avatar {
		width: 2.1rem;
		height: 2.1rem;
		border-radius: 9999px;
		object-fit: cover;
		image-rendering: pixelated;
	}

	.cutscene-name {
		font-size: 0.92rem;
		font-weight: 700;
		color: rgb(241 245 249 / 0.94);
	}

	.cutscene-loader {
		margin-top: 2.5rem;
		width: min(24rem, 78vw);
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
		height: 100%;
		border-radius: 9999px;
		background: linear-gradient(90deg, rgb(var(--brand-500)), rgb(56 189 248), rgb(192 132 252));
		box-shadow: 0 0 18px rgb(var(--brand-400) / 0.8);
		transition: width 260ms cubic-bezier(0.22, 1, 0.36, 1);
	}

	.cutscene-update-box {
		margin-top: 2.2rem;
		width: min(23rem, 84vw);
		border-radius: 1.25rem;
		border: 1px solid rgb(var(--brand-400) / 0.3);
		background: rgb(var(--bg-elevated) / 0.88);
		padding: 1.25rem 1.35rem;
		box-shadow: 0 24px 60px rgb(0 0 0 / 0.55);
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
		transition: background-color 100ms ease, transform 100ms ease;
	}
	.cutscene-update-btn:hover {
		background: rgb(var(--brand-400));
	}
	.cutscene-update-btn:active {
		transform: scale(0.985);
	}

	@keyframes csWaveA {
		from { transform: translate3d(-6%, -4%, 0) rotate(-6deg) scale(1); }
		to { transform: translate3d(10%, 8%, 0) rotate(8deg) scale(1.12); }
	}
	@keyframes csWaveB {
		from { transform: translate3d(6%, 5%, 0) rotate(6deg) scale(1.06); }
		to { transform: translate3d(-10%, -8%, 0) rotate(-8deg) scale(0.96); }
	}
	@keyframes csRaySway1 {
		0% { transform: rotate(-18deg) translateX(-3%); opacity: 0.45; }
		50% { transform: rotate(-10deg) translateX(2%); opacity: 0.85; }
		100% { transform: rotate(-22deg) translateX(-1%); opacity: 0.55; }
	}
	@keyframes csRaySway2 {
		0% { transform: rotate(-6deg) translateX(2%); opacity: 0.7; }
		50% { transform: rotate(5deg) translateX(-3%); opacity: 0.4; }
		100% { transform: rotate(-12deg) translateX(1%); opacity: 0.9; }
	}
	@keyframes csRaySway3 {
		0% { transform: rotate(4deg) translateX(-2%); opacity: 0.5; }
		50% { transform: rotate(-8deg) translateX(3%); opacity: 0.92; }
		100% { transform: rotate(10deg) translateX(-1%); opacity: 0.55; }
	}
	@keyframes csFloat {
		0%, 100% { transform: translateY(0); }
		50% { transform: translateY(-6px); }
	}
	@keyframes csAura {
		from { opacity: 0.6; transform: scale(0.94); }
		to { opacity: 1; transform: scale(1.08); }
	}
</style>
