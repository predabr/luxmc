<script lang="ts">
	import { fly } from "svelte/transition";
	import { quintOut } from "svelte/easing";
	import { Cpu, MemoryStick, Clock, Terminal, Square, Loader2, ChevronDown, ChevronUp } from "lucide-svelte";
	import { appState } from "$lib/stores/app.svelte";
	import { gamingStats } from "$lib/stores/gamingStats.svelte";
	import { voiceChat } from "$lib/stores/voiceChat.svelte";
	import { activeGameMetrics, stopGame, type ActiveGameMetrics } from "$lib/api";
	import { toast } from "$lib/stores/toasts.svelte";
	import { goto } from "$app/navigation";

	let metrics = $state<ActiveGameMetrics | null>(null);
	let minimized = $state(false);

	$effect(() => {
		if (!appState.isGameRunning) {
			metrics = null;
			return;
		}
		if (minimized) return;
		let active = true;
		let inFlight = false;
		let timer: ReturnType<typeof setInterval> | null = null;
		const sample = async () => {
			if (!active || inFlight || document.hidden) return;
			inFlight = true;
			try {
				const res = await activeGameMetrics();
				if (!active || !res) return;
				if (
					!metrics ||
					metrics.memoryMb !== res.memoryMb ||
					metrics.cpuPercent !== res.cpuPercent ||
					metrics.uptimeSecs !== res.uptimeSecs
				) {
					metrics = res;
				}
			} catch {
			} finally {
				inFlight = false;
			}
		};
		const start = () => {
			if (timer !== null || document.hidden) return;
			void sample();
			timer = setInterval(() => void sample(), 2500);
		};
		const stop = () => {
			if (timer !== null) clearInterval(timer);
			timer = null;
		};
		const onVisibility = () => {
			if (document.hidden) stop();
			else start();
		};
		document.addEventListener("visibilitychange", onVisibility);
		start();
		return () => {
			active = false;
			stop();
			document.removeEventListener("visibilitychange", onVisibility);
		};
	});

	function formatUptime(secs: number): string {
		const h = Math.floor(secs / 3600);
		const m = Math.floor((secs % 3600) / 60);
		const s = secs % 60;
		const pad = (n: number) => String(n).padStart(2, "0");
		return h > 0 ? `${h}:${pad(m)}:${pad(s)}` : `${pad(m)}:${pad(s)}`;
	}

	function formatRam(mb: number): string {
		if (mb >= 1024) return `${(mb / 1024).toFixed(2)} GB`;
		return `${Math.round(mb)} MB`;
	}

	async function handleStop() {
		if (appState.isStopping) return;
		appState.isStopping = true;
		appState.wasManuallyTerminated = true;
		try {
			await stopGame();
			appState.isGameRunning = false;
			appState.activeGameDetails = null;
			gamingStats.onGameExit();
		} catch (e) {
			toast(String(e), "error");
		} finally {
			appState.isStopping = false;
		}
	}
</script>

{#if appState.isGameRunning}
	<aside
		transition:fly={{ y: 12, duration: 180, easing: quintOut }}
		aria-label="Monitor de sessão do Minecraft"
		class="fixed left-5 z-[185] overflow-hidden rounded-md border border-brand-400/35 bg-bg-elevated/95 shadow-elevated backdrop-blur-xl transition-[bottom] duration-200 {voiceChat.active ? 'bottom-20' : 'bottom-5'}"
	>
		<div class="flex items-center justify-between gap-3 px-3.5 py-2">
			<div class="flex min-w-0 items-center gap-2">
				<span class="h-2 w-2 shrink-0 rounded-full bg-success shadow-[0_0_8px_rgb(var(--success)/0.75)]"></span>
				<span class="max-w-[160px] truncate text-xs font-bold text-fg">
					{appState.activeGameDetails?.name || "Minecraft"}
				</span>
				{#if appState.activeGameDetails?.version}
					<span class="hidden rounded-xs border border-fg/10 bg-bg-subtle/70 px-1.5 py-0.5 font-mono text-[10px] text-fg-muted sm:inline">
						{appState.activeGameDetails.version}
					</span>
				{/if}
			</div>

			<div class="flex items-center gap-1.5">
				<button
					type="button"
					onclick={() => void goto("/logs")}
					class="grid h-7 w-7 cursor-pointer place-items-center rounded-xs border border-fg/10 bg-bg-subtle/60 text-fg-muted transition-colors hover:border-brand-400/45 hover:text-fg"
					title="Abrir Logs ao Vivo"
					aria-label="Abrir Logs ao Vivo"
				>
					<Terminal class="h-3.5 w-3.5" />
				</button>
				<button
					type="button"
					disabled={appState.isStopping}
					onclick={handleStop}
					class="inline-flex h-7 cursor-pointer items-center gap-1 rounded-xs border border-danger/35 bg-danger/12 px-2 text-[11px] font-bold text-danger transition-colors hover:bg-danger/22 disabled:opacity-50"
					title="Encerrar Minecraft"
				>
					{#if appState.isStopping}
						<Loader2 class="h-3 w-3 animate-spin" />
					{:else}
						<Square class="h-3 w-3 fill-current" />
					{/if}
					<span>Parar</span>
				</button>
				<button
					type="button"
					onclick={() => (minimized = !minimized)}
					class="grid h-7 w-7 cursor-pointer place-items-center rounded-xs text-fg-muted transition-colors hover:bg-fg/10 hover:text-fg"
					aria-label={minimized ? "Expandir métricas" : "Recolher métricas"}
				>
					{#if minimized}
						<ChevronUp class="h-3.5 w-3.5" />
					{:else}
						<ChevronDown class="h-3.5 w-3.5" />
					{/if}
				</button>
			</div>
		</div>

		{#if !minimized}
			<div class="grid grid-cols-3 gap-2 border-t border-fg/[0.08] bg-bg/45 px-3.5 py-2 text-[11px]">
				<div class="flex items-center gap-1.5">
					<MemoryStick class="h-3.5 w-3.5 shrink-0 text-brand-400" />
					<div class="min-w-0">
						<span class="block text-[9px] uppercase tracking-wider text-fg-subtle">RAM Java</span>
						<span class="font-mono font-bold text-fg">{metrics ? formatRam(metrics.memoryMb) : "—"}</span>
					</div>
				</div>
				<div class="flex items-center gap-1.5">
					<Cpu class="h-3.5 w-3.5 shrink-0 text-emerald-400" />
					<div class="min-w-0">
						<span class="block text-[9px] uppercase tracking-wider text-fg-subtle">CPU</span>
						<span class="font-mono font-bold text-fg">{metrics ? `${metrics.cpuPercent.toFixed(1)}%` : "—"}</span>
					</div>
				</div>
				<div class="flex items-center gap-1.5">
					<Clock class="h-3.5 w-3.5 shrink-0 text-amber-400" />
					<div class="min-w-0">
						<span class="block text-[9px] uppercase tracking-wider text-fg-subtle">Sessão</span>
						<span class="font-mono font-bold text-fg">{metrics ? formatUptime(metrics.uptimeSecs) : "00:00"}</span>
					</div>
				</div>
			</div>
		{/if}
	</aside>
{/if}
