<script lang="ts">
	import { onMount } from "svelte";
	import { goto } from "$app/navigation";
	import { fly } from "svelte/transition";
	import { quintOut } from "svelte/easing";
	import { page } from "$app/state";
	import {
		ChevronLeft,
		ChevronRight,
		Home,
		Layers,
		Compass,
		Shirt,
		Users,
		Server,
		Terminal,
		Download,
		Settings,
		Newspaper,
		Image,
		ShieldCheck,
		Wrench
	} from "lucide-svelte";
	import { account } from "$lib/stores/account.svelte";
	import { appState } from "$lib/stores/app.svelte";
	import { profiles } from "$lib/stores/profiles.svelte";
	import { translateUi as uiText, currentUiLocale } from "$lib/i18n/useTranslation.svelte";
	import TasksPopover from "$lib/components/layout/TasksPopover.svelte";

	type WindowLike = {
		minimize: () => Promise<void>;
		toggleMaximize: () => Promise<void>;
		close: () => Promise<void>;
		isMaximized: () => Promise<boolean>;
		onResized: (handler: () => void) => Promise<() => void>;
	};

	type CrumbKind =
		| "home"
		| "instances"
		| "mods"
		| "skins"
		| "server"
		| "friends"
		| "logs"
		| "downloads"
		| "settings"
		| "news"
		| "screenshots"
		| "owner"
		| "workshop";

	let maximized = $state(false);
	let controls = $state(false);
	let active = $state(true);
	let win: WindowLike | null = null;
	const reducedMotion = typeof window !== "undefined" && matchMedia("(prefers-reduced-motion: reduce)").matches;

	function safeUiText(key: string, fallback: string): string {
		const value = uiText(key);
		return value && value !== key ? value : fallback;
	}

	const noInstancesRunningLabel = $derived.by(() => {
		const translated = uiText("titlebar.noInstancesRunning");
		if (translated && translated !== "titlebar.noInstancesRunning") return translated;
		const locale = currentUiLocale();
		if (locale === "en") return "No instances running";
		if (locale === "es") return "Ninguna instancia en ejecución";
		return "Nenhuma instância rodando";
	});

	const routeCrumb = $derived.by((): { kind: CrumbKind; label: string } => {
		if (appState.showSettingsModal) {
			return { kind: "settings", label: safeUiText("nav.settings", "Ajustes") };
		}
		const path = page.url.pathname;
		if (path === "/") {
			return { kind: "home", label: safeUiText("nav.home", "Início") };
		}
		if (path.startsWith("/instances")) {
			const parts = path.split("/").filter(Boolean);
			if (parts.length >= 2) {
				const matched = profiles.list.find((p) => p.id === parts[1]);
				if (matched?.name) return { kind: "instances", label: matched.name };
			}
			return { kind: "instances", label: safeUiText("nav.instances", "Instâncias") };
		}
		if (path.startsWith("/mods")) {
			return { kind: "mods", label: safeUiText("nav.mods", "Mods") };
		}
		if (path.startsWith("/skins")) {
			return { kind: "skins", label: safeUiText("nav.skins", "Personalização") };
		}
		if (path.startsWith("/hosting/server")) {
			return { kind: "server", label: safeUiText("nav.serverManager", "Gerenciador de servidor") };
		}
		if (path.startsWith("/friends") || path.startsWith("/hosting")) {
			return { kind: "friends", label: safeUiText("nav.friends", "Amigos") };
		}
		if (path.startsWith("/owner")) {
			return { kind: "owner", label: safeUiText("socialUi.ownerPanel", "Painel Owner") };
		}
		if (path.startsWith("/logs")) {
			return { kind: "logs", label: safeUiText("nav.logs", "Registros") };
		}
		if (path.startsWith("/downloads")) {
			return { kind: "downloads", label: safeUiText("nav.downloads", "Downloads") };
		}
		if (path.startsWith("/settings")) {
			return { kind: "settings", label: safeUiText("nav.settings", "Ajustes") };
		}
		if (path.startsWith("/news")) {
			return { kind: "news", label: safeUiText("nav.news", "Notícias") };
		}
		if (path.startsWith("/screenshots")) {
			return { kind: "screenshots", label: safeUiText("nav.screenshots", "Capturas de tela") };
		}
		if (path.startsWith("/workshop")) {
			return { kind: "workshop", label: "Workshop" };
		}
		return { kind: "home", label: "Luxmc" };
	});

	async function windowApi(): Promise<WindowLike> {
		if (win) return win;
		const { getCurrentWindow } = await import("@tauri-apps/api/window");
		win = getCurrentWindow() as unknown as WindowLike;
		return win;
	}

	async function minimize() {
		try { await (await windowApi()).minimize(); } catch {}
	}

	async function toggleMaximize() {
		try {
			const current = await windowApi();
			await current.toggleMaximize();
			maximized = await current.isMaximized();
		} catch {}
	}

	async function closeWindow() {
		try { await (await windowApi()).close(); } catch {}
	}

	onMount(() => {
		let disposed = false;
		let stop: (() => void) | undefined;
		const setActive = (value: boolean) => () => { active = value; };
		const onFocus = setActive(true);
		const onBlur = setActive(false);
		const onKeydown = (e: KeyboardEvent) => {
			if (!e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
			const target = e.target as HTMLElement | null;
			if (target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.isContentEditable)) return;
			if (e.key === "ArrowLeft") { e.preventDefault(); history.back(); }
			else if (e.key === "ArrowRight") { e.preventDefault(); history.forward(); }
		};
		window.addEventListener("focus", onFocus);
		window.addEventListener("blur", onBlur);
		window.addEventListener("keydown", onKeydown);
		void (async () => {
			try {
				const current = await windowApi();
				maximized = await current.isMaximized();
				if (!disposed) controls = true;
				const unlisten = await current.onResized(async () => {
					try { maximized = await current.isMaximized(); } catch {}
				});
				if (disposed) unlisten();
				else stop = unlisten;
			} catch {
				if (!disposed) controls = false;
			}
		})();
		return () => {
			disposed = true;
			stop?.();
			window.removeEventListener("focus", onFocus);
			window.removeEventListener("blur", onBlur);
			window.removeEventListener("keydown", onKeydown);
		};
	});
</script>

<header class="lux-titlebar" class:is-inactive={!active}>
	<div class="lux-titlebar-left">
		<button
			type="button"
			class="lux-titlebar-brand cursor-pointer rounded-md px-1.5 py-1 transition-colors duration-150 hover:bg-fg/[0.06]"
			onclick={() => {
				void goto("/").then(() => appState.closeSettings());
			}}
			title="Luxmc"
		>
			<img src="/logo.png" alt="Luxmc" class="lux-titlebar-logo" />
			<span class="lux-titlebar-name">Luxmc</span>
		</button>

		{#if account.value}
			<div class="ml-1 flex items-center gap-0.5" role="group" aria-label={safeUiText("common.back", "Voltar")}>
				<button
					type="button"
					class="grid h-6 w-6 cursor-pointer place-items-center rounded-md text-fg-muted transition-colors duration-150 hover:bg-fg/[0.06] hover:text-fg"
					onclick={() => history.back()}
					title={safeUiText("common.back", "Voltar")}
					aria-label={safeUiText("common.back", "Voltar")}
				>
					<ChevronLeft class="h-3.5 w-3.5" strokeWidth={2.2} />
				</button>
				<button
					type="button"
					class="grid h-6 w-6 cursor-pointer place-items-center rounded-md text-fg-muted transition-colors duration-150 hover:bg-fg/[0.06] hover:text-fg"
					onclick={() => history.forward()}
					title={safeUiText("ui.859e48c3c9333657", "Avançar")}
					aria-label={safeUiText("ui.859e48c3c9333657", "Avançar")}
				>
					<ChevronRight class="h-3.5 w-3.5" strokeWidth={2.2} />
				</button>
			</div>

			<span class="mx-1 hidden h-4 w-px shrink-0 bg-border sm:block" aria-hidden="true"></span>

			<div class="lux-titlebar-crumb hidden min-w-0 max-w-[210px] items-center px-1 text-[12px] font-medium text-fg sm:inline-flex">
				{#key routeCrumb.kind + routeCrumb.label}
				<span class="inline-flex min-w-0 items-center gap-1.5" in:fly={{ y: 4, duration: reducedMotion ? 0 : 160, easing: quintOut }}>
				{#if routeCrumb.kind === "home"}
					<Home class="h-3.5 w-3.5 shrink-0 text-fg-muted" strokeWidth={2} />
				{:else if routeCrumb.kind === "instances"}
					<Layers class="h-3.5 w-3.5 shrink-0 text-fg-muted" strokeWidth={2} />
				{:else if routeCrumb.kind === "mods"}
					<Compass class="h-3.5 w-3.5 shrink-0 text-fg-muted" strokeWidth={2} />
				{:else if routeCrumb.kind === "skins"}
					<Shirt class="h-3.5 w-3.5 shrink-0 text-fg-muted" strokeWidth={2} />
				{:else if routeCrumb.kind === "server"}
					<Server class="h-3.5 w-3.5 shrink-0 text-fg-muted" strokeWidth={2} />
				{:else if routeCrumb.kind === "friends"}
					<Users class="h-3.5 w-3.5 shrink-0 text-fg-muted" strokeWidth={2} />
				{:else if routeCrumb.kind === "owner"}
					<ShieldCheck class="h-3.5 w-3.5 shrink-0 text-fg-muted" strokeWidth={2} />
				{:else if routeCrumb.kind === "logs"}
					<Terminal class="h-3.5 w-3.5 shrink-0 text-fg-muted" strokeWidth={2} />
				{:else if routeCrumb.kind === "downloads"}
					<Download class="h-3.5 w-3.5 shrink-0 text-fg-muted" strokeWidth={2} />
				{:else if routeCrumb.kind === "settings"}
					<Settings class="h-3.5 w-3.5 shrink-0 text-fg-muted" strokeWidth={2} />
				{:else if routeCrumb.kind === "news"}
					<Newspaper class="h-3.5 w-3.5 shrink-0 text-fg-muted" strokeWidth={2} />
				{:else if routeCrumb.kind === "screenshots"}
					<Image class="h-3.5 w-3.5 shrink-0 text-fg-muted" strokeWidth={2} />
				{:else}
					<Wrench class="h-3.5 w-3.5 shrink-0 text-fg-muted" strokeWidth={2} />
				{/if}
				<span class="truncate">{routeCrumb.label}</span>
				</span>
				{/key}
			</div>
		{/if}
	</div>

	<div class="lux-titlebar-drag" role="presentation" data-tauri-drag-region ondblclick={toggleMaximize}></div>

	<div class="lux-titlebar-right">
		{#if account.value}
			<TasksPopover />

			{#if appState.isGameRunning}
				<button
					type="button"
					onclick={() => {
						void goto("/logs").then(() => appState.closeSettings());
					}}
					class="lux-instance-pill is-running"
					title={safeUiText("nav.logs", "Abrir console de logs")}
					aria-label={uiText("titlebar.instanceRunning", { name: appState.activeGameDetails?.name || "Minecraft" })}
				>
					<span class="lux-instance-dot is-running" aria-hidden="true"><span class="lux-running-dot-ring"></span></span>
					<span class="truncate">{appState.activeGameDetails?.name || "Minecraft"}</span>
				</button>
			{:else}
				<button
					type="button"
					onclick={() => {
						void goto("/instances").then(() => appState.closeSettings());
					}}
					class="lux-instance-pill"
					title={safeUiText("nav.instances", "Instâncias")}
					aria-label={noInstancesRunningLabel}
				>
					<span class="lux-instance-dot" aria-hidden="true"></span>
					<span class="truncate">{noInstancesRunningLabel}</span>
				</button>
			{/if}
		{/if}
		{#if controls}
			{#if account.value}
				<span class="mx-0.5 h-4 w-px shrink-0 bg-border" aria-hidden="true"></span>
			{/if}
			<div class="lux-titlebar-actions">
				<button type="button" class="lux-titlebar-button is-minimize" onclick={minimize} title={uiText("window.minimize")} aria-label={uiText("window.minimize")}>
					<svg viewBox="0 0 12 12" aria-hidden="true"><path d="M1.8 6h8.4" /></svg>
				</button>
				<button type="button" class="lux-titlebar-button is-maximize" onclick={toggleMaximize} title={maximized ? uiText("window.restore") : uiText("window.maximize")} aria-label={maximized ? uiText("window.restore") : uiText("window.maximize")}>
					{#if maximized}
						<svg viewBox="0 0 12 12" aria-hidden="true"><path d="M4.2 3.4V2h5.8v5.8H8.6" /><rect x="2" y="4.2" width="6" height="6" rx="1" /></svg>
					{:else}
						<svg viewBox="0 0 12 12" aria-hidden="true"><rect x="1.9" y="1.9" width="8.2" height="8.2" rx="1.4" /></svg>
					{/if}
				</button>
				<button type="button" class="lux-titlebar-button is-close" onclick={closeWindow} title={uiText("window.close")} aria-label={uiText("window.close")}>
					<svg viewBox="0 0 12 12" aria-hidden="true"><path d="M2.6 2.6l6.8 6.8M9.4 2.6l-6.8 6.8" /></svg>
				</button>
			</div>
		{/if}
	</div>
</header>

<style>
	.lux-instance-pill {
		display: inline-flex;
		align-items: center;
		gap: 8px;
		height: 30px;
		max-width: 240px;
		min-width: 0;
		padding: 0 13px;
		border: 1px solid rgb(var(--fg) / 0.1);
		border-radius: 999px;
		background: rgb(var(--fg) / 0.045);
		color: rgb(var(--fg-muted));
		font-size: 12px;
		font-weight: 550;
		line-height: 1;
		white-space: nowrap;
		cursor: pointer;
		transition: background-color 150ms ease, border-color 150ms ease, color 150ms ease, transform 120ms cubic-bezier(0.22, 1, 0.36, 1);
	}
	.lux-instance-pill:hover { background: rgb(var(--fg) / 0.09); border-color: rgb(var(--fg) / 0.18); color: rgb(var(--fg)); }
	.lux-instance-pill:active { transform: scale(0.98); }
	.lux-instance-pill:focus-visible { outline: 2px solid rgb(var(--brass-400)); outline-offset: 2px; }
	.lux-instance-pill.is-running { color: rgb(var(--fg)); border-color: rgb(var(--success) / 0.28); background: rgb(var(--success) / 0.07); }
	.lux-instance-pill.is-running:hover { background: rgb(var(--success) / 0.12); border-color: rgb(var(--success) / 0.4); }
	.lux-instance-dot {
		position: relative;
		flex: none;
		width: 6px;
		height: 6px;
		border-radius: 999px;
		background: rgb(var(--fg-subtle) / 0.75);
	}
	.lux-instance-dot.is-running { background: rgb(var(--success)); }
	.lux-instance-dot .lux-running-dot-ring {
		position: absolute;
		inset: 0;
		border-radius: 999px;
		background: rgb(var(--success) / 0.55);
	}
	:global(.lux-titlebar-actions) { gap: 4px; }
	:global(.lux-titlebar-button) {
		width: 40px;
		height: 32px;
		border-radius: 9px;
		color: rgb(var(--fg) / 0.72);
		transition: background-color 150ms ease, color 150ms ease, transform 110ms cubic-bezier(0.22, 1, 0.36, 1);
	}
	:global(.lux-titlebar-button svg) { width: 15px; height: 15px; stroke-width: 1.7; }
	:global(.lux-titlebar-button:hover) { background-color: rgb(var(--fg) / 0.09); color: rgb(var(--fg)); }
	:global(.lux-titlebar-button.is-close:hover) { background-color: rgb(var(--danger) / 0.16); color: rgb(var(--danger)); }
	:global(.lux-titlebar-button:active) { transform: scale(0.94); }
	:global(.lux-titlebar-button:focus-visible) { outline: 2px solid rgb(var(--brass-400)); outline-offset: 1px; }
	@media (max-width: 720px) {
		.lux-instance-pill { max-width: 150px; padding: 0 10px; }
		:global(.lux-titlebar-button) { width: 36px; }
	}
	:global(html.no-ui-motion) .lux-instance-pill,
	:global(html.no-anim) .lux-instance-pill,
	:global(html.no-ui-motion .lux-titlebar-button),
	:global(html.no-anim .lux-titlebar-button) { transition: none; }
	@media (prefers-reduced-motion: reduce) {
		:global(html:not(.force-ui-motion)) .lux-instance-pill,
		:global(html:not(.force-ui-motion) .lux-titlebar-button) { transition: none; }
		:global(html:not(.force-ui-motion)) .lux-instance-pill:active,
		:global(html:not(.force-ui-motion) .lux-titlebar-button:active) { transform: none; }
	}
</style>
