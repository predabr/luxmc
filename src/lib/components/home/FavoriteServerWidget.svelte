<script lang="ts">
import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
    import { button as launcherButton } from "$lib/components/ui/button";
	import { quintOut } from "svelte/easing";
	import { onMount, untrack } from "svelte";
	import { fade } from "svelte/transition";
	import {
		Server,
		Radio,
		RefreshCw,
		Play,
		ExternalLink,
		Check,
		Edit2,
		Users,
		Signal,
		Wifi,
		Zap
	} from "lucide-svelte";
	import { serverPing, type ServerStatus } from "$lib/api";
	import { toast } from "$lib/stores/toasts.svelte";
	import { playSound } from "$lib/utils/sound";

	let { onQuickJoin }: { onQuickJoin?: (host: string, port: number) => void } = $props();

	const presetServers = $derived([
		{ name: "MushMC", host: "jogar.mush.com.br", port: 25565, banner: uiText("ui.8fa0c22a3830408d") },
		{ name: "Hypixel Network", host: "mc.hypixel.net", port: 25565, banner: uiText("home.globalServerBanner") },
		{ name: "Rede Sky", host: "jogar.redesky.com", port: 25565, banner: "⚔️ Minigames & PvP" },
		{ name: "Complex Gaming", host: "hub.mc-complex.com", port: 25565, banner: "🎮 Pixelmon & Survival" }
	]);

	let selectedServer = $state(untrack(() => presetServers[0]));
	let isCustomServer = $state(false);
	let customHost = $state("");
	let customPort = $state("25565");
	let showEditModal = $state(false);

	let status = $state<ServerStatus | null>(null);
	let isPinging = $state(false);
	let lastPingTime = $state<number>(0);
	let pingInterval: ReturnType<typeof setInterval> | null = null;

	onMount(() => {
		const saved = localStorage.getItem("luxmc_favorite_server");
		if (saved) {
			try {
				const parsed: unknown = JSON.parse(saved);
				const loaded = normalizeServer(parsed);
				if (loaded) {
					selectedServer = loaded;
					if (!presetServers.some((srv) => srv.host === loaded.host)) {
						isCustomServer = true;
						customHost = loaded.host;
						customPort = String(loaded.port);
					}
				}
			} catch {}
		}
		pingServer();
		pingInterval = setInterval(pingServer, 15000);
		return () => {
			if (pingInterval) clearInterval(pingInterval);
		};
	});

	function normalizeServer(value: unknown): { name: string; host: string; port: number; banner: string } | null {
		if (!value || typeof value !== "object") return null;
		const candidate = value as { name?: unknown; host?: unknown; port?: unknown; banner?: unknown };
		if (typeof candidate.host !== "string") return null;
		const host = candidate.host.trim();
		if (!host || /\s/.test(host) || host.includes("://")) return null;
		const port = Number(candidate.port);
		if (!Number.isInteger(port) || port < 1 || port > 65535) return null;
		return {
			name: typeof candidate.name === "string" && candidate.name.trim() ? candidate.name.trim() : host,
			host,
			port,
			banner: typeof candidate.banner === "string" ? candidate.banner : uiText("ui.2170dbb2a4bdf485")
		};
	}

	async function pingServer() {
		if (isPinging) return;
		isPinging = true;
		try {
			const res = await serverPing(selectedServer.host, selectedServer.port);
			status = res;
			lastPingTime = Date.now();
		} catch (e) {
			status = {
				online: false,
				version: uiText("ui.71d770406cf1cc87"),
				playersMax: 0,
				playersOnline: 0,
				motd: uiText("ui.b4993fa570f5c595"),
				latencyMs: 999
			};
		} finally {
			isPinging = false;
		}
	}

	function handleSaveServer() {
		if (isCustomServer) {
			const h = customHost.trim().replace(/^minecraft:\/\//i, "");
			const rawPort = customPort.trim() || "25565";
			const p = Number(rawPort);
			if (!h || /\s/.test(h) || h.includes("://")) {
				toast(uiText("ui.56b4cdadd243761c"), "error");
				return;
			}
			if (!Number.isInteger(p) || p < 1 || p > 65535) {
				toast(uiText("ui.c97bc476f9660df0"), "error");
				return;
			}
			selectedServer = {
				name: h,
				host: h,
				port: p,
				banner: uiText("ui.2170dbb2a4bdf485")
			};
		}
		const normalized = normalizeServer(selectedServer);
		if (!normalized) {
			toast(uiText("ui.5fa88f255abbb5c3"), "error");
			return;
		}
		selectedServer = normalized;
		localStorage.setItem("luxmc_favorite_server", JSON.stringify(selectedServer));
		showEditModal = false;
		pingServer();
	}

	function cleanMotd(raw?: string): string {
		if (!raw) return uiText("ui.3e97792dfec4f9d7");
		return raw.replace(/§[0-9a-fk-or]/gi, "").trim();
	}

	function handleConnect() {
		playSound("click");
		if (onQuickJoin) {
			onQuickJoin(selectedServer.host, selectedServer.port);
		} else {
			toast(uiText("ui.a41c2bc9d451a5ab", {arg0: (selectedServer.host), arg1: (selectedServer.port)}), "info");
		}
	}
</script>

<div class="rounded-lg border border-border bg-bg-elevated p-4 transition-colors hover:border-border-strong">
	<div class="flex flex-wrap items-center justify-between gap-4">
		<div class="flex min-w-0 items-center gap-3">
			<div class="relative flex h-12 w-12 shrink-0 items-center justify-center overflow-hidden rounded-md border border-border bg-bg-subtle">
				{#if status?.favicon}
					<img loading="lazy" decoding="async" src={status.favicon} alt={selectedServer.name} class="h-full w-full object-cover [image-rendering:pixelated]" />
				{:else}
					<Server class="h-5 w-5 text-fg-subtle" />
				{/if}
			</div>

			<div class="min-w-0">
				<div class="flex flex-wrap items-center gap-2">
					<h3 class="max-w-[200px] truncate text-[13px] font-semibold text-fg">{selectedServer.name}</h3>
					<span class="inline-flex items-center gap-1 rounded-full border px-2 py-0.5 text-[11px] font-medium {status?.online ? 'border-success/35 bg-success/10 text-success' : 'border-border bg-bg-subtle text-fg-muted'}">
						<span class="h-1.5 w-1.5 rounded-full {status?.online ? 'bg-success' : 'bg-fg-subtle'}"></span>
						{status?.online ? 'Online' : 'Offline'}
					</span>

					{#if status?.online && status?.latencyMs != null}
						<span class="inline-flex items-center gap-1 rounded-full border border-border bg-bg-subtle px-2 py-0.5 font-mono text-[11px] font-medium text-fg-muted">
							<Signal class="h-3 w-3" />
							{status.latencyMs}ms
						</span>
					{/if}
				</div>

				<div class="mt-0.5 flex flex-wrap items-center gap-2 font-mono text-[11px] text-fg-muted">
					<span class="font-medium">{selectedServer.host}:{selectedServer.port}</span>
					{#if status?.online && status?.playersMax}
						<span aria-hidden="true">·</span>
						<span class="inline-flex items-center gap-1 font-medium">
							<Users class="h-3 w-3" />
							{status.playersOnline.toLocaleString()} / {status.playersMax.toLocaleString()}
						</span>
					{/if}
				</div>

				<p class="mt-0.5 max-w-[360px] truncate text-[11px] italic text-fg-subtle">
					{cleanMotd(status?.motd)}
				</p>
			</div>
		</div>

		<div class="flex shrink-0 items-center gap-2">
			<button
				type="button"
				class={launcherButton({ variant: "ghost", size: "iconSm" })}
				onclick={pingServer}
				title={uiText("ui.363617910a89f3ef")}
				disabled={isPinging}
			>
				<RefreshCw class="h-4 w-4 {isPinging ? 'animate-spin' : ''}" />
			</button>

			<button
				type="button"
				class={launcherButton({ variant: "secondary", size: "sm" })}
				onclick={() => showEditModal = true}
				title={uiText("ui.997bccf129529f0e")}
			>
				<Edit2 class="h-3.5 w-3.5" />
				<span>{uiText("ui.a5575a1a9fa7978f")}</span>
			</button>

			<button
				type="button"
				class={launcherButton({ variant: "primary", size: "sm" })}
				onclick={handleConnect}
				disabled={!status?.online}
				title={status?.online ? uiText("ui.a716da6b2932de5e") : uiText("ui.4685a6fc5a37f9c5")}
			>
				<Play class="h-3.5 w-3.5 fill-current" />
				<span>{uiText("home.connect")}</span>
			</button>
		</div>
	</div>
</div>

<!-- Modal: Selecionar ou Inserir Servidor -->
{#if showEditModal}
	<div class="fixed inset-0 z-50 flex items-center justify-center bg-bg-overlay/80 p-4" in:fade={{ easing: quintOut, duration: 220 }}>
		<div class="w-full max-w-md space-y-5 rounded-lg border border-border bg-bg-elevated p-6 shadow-elevated">
			<div class="flex items-center justify-between border-b border-border pb-4">
				<div class="flex items-center gap-2.5">
					<div class="flex h-8 w-8 items-center justify-center rounded-md border border-border bg-bg-subtle text-fg-muted">
						<Server class="h-4 w-4" />
					</div>
					<div>
						<h3 class="text-[13px] font-semibold text-fg">{uiText("ui.deeefc89c2d49a2b")}</h3>
						<p class="text-[11px] text-fg-muted">{uiText("ui.571f8dd958b62695")}</p>
					</div>
				</div>
				<button
					type="button"
					class={launcherButton({ variant: "ghost", size: "sm" })}
					onclick={() => showEditModal = false}
				>
					✕
				</button>
			</div>

			<div class="space-y-2">
				<span class="block text-[11px] font-semibold uppercase tracking-wide text-fg-subtle">{uiText("ui.a01363c13ca70960")}</span>
				<div class="grid grid-cols-2 gap-2">
					{#each presetServers as srv (srv.name)}
						<button
							type="button"
							class="flex cursor-pointer flex-col justify-between rounded-md border p-3 text-left transition-colors {selectedServer.host === srv.host && !isCustomServer ? 'border-brand-500/50 bg-brand-500/10' : 'border-border bg-bg-subtle hover:border-border-strong'}"
							onclick={() => { selectedServer = srv; isCustomServer = false; }}
						>
							<div class="flex items-center justify-between">
								<span class="text-xs font-semibold text-fg">{srv.name}</span>
								{#if selectedServer.host === srv.host && !isCustomServer}
									<Check class="h-3.5 w-3.5 text-brand-400" />
								{/if}
							</div>
							<span class="mt-1 font-mono text-[10px] text-fg-muted">{srv.host}</span>
						</button>
					{/each}
				</div>
			</div>

			<div class="space-y-2 border-t border-border pt-3">
				<label class="flex cursor-pointer items-center gap-2">
					<input type="checkbox" bind:checked={isCustomServer} class="accent-brand-500 rounded" />
					<span class="text-xs font-semibold text-fg">{uiText("ui.408b86eea08552f2")}</span>
				</label>

				{#if isCustomServer}
					<div class="flex gap-2 pt-1" in:fade={{ easing: quintOut, duration: 220 }}>
						<input
							type="text"
							bind:value={customHost}
							placeholder={uiText("ui.1448383d6aea5a7e")}
							class="flex-1 rounded-md border border-border bg-bg-subtle px-3 py-2 font-mono text-xs text-fg placeholder:text-fg-subtle outline-none transition-colors focus:border-brand-500"
						/>
						<input
							type="text"
							bind:value={customPort}
							placeholder="25565"
							class="w-20 rounded-md border border-border bg-bg-subtle px-3 py-2 text-center font-mono text-xs text-fg placeholder:text-fg-subtle outline-none transition-colors focus:border-brand-500"
						/>
					</div>
				{/if}
			</div>

			<div class="flex items-center justify-end gap-2 pt-1">
				<button
					type="button"
					class={launcherButton({ variant: "secondary", size: "sm" })}
					onclick={() => showEditModal = false}
				>
					{uiText("common.cancel")}
				</button>
				<button
					type="button"
					class={launcherButton({ variant: "primary", size: "sm" })}
					onclick={handleSaveServer}
				>
					{uiText("ui.2bf7003afaa2e5da")}
				</button>
			</div>
		</div>
	</div>
{/if}
