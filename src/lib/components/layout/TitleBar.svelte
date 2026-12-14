<script lang="ts">
	import { onMount } from "svelte";
	import { goto, afterNavigate } from "$app/navigation";
	import { page } from "$app/state";
	import {
		Search,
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
	// Pin the displayed route path to committed navigations so transient route states never flicker the indicator.
	let committedPath = $state<string>(page.url.pathname);

	afterNavigate(({ to }) => {
		const nextPath = to?.url?.pathname;
		if (nextPath && nextPath !== committedPath) {
			committedPath = nextPath;
		}
	});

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
		const path = committedPath;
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
		if (path.startsWith("/bedrock")) {
			return { kind: "instances", label: "Bedrock" };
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
			class="lux-titlebar-brand cursor-pointer rounded-lg px-1.5 py-1 transition-colors hover:bg-fg/[0.06]"
			onclick={() => {
				appState.closeSettings();
				void goto("/");
			}}
			title="Luxmc"
		>
			<img src="/logo.png" alt="Luxmc" class="lux-titlebar-logo" />
			<span class="lux-titlebar-name">Luxmc</span>
		</button>

		{#if account.value}
			<div class="ml-1 flex items-center gap-1" role="group" aria-label={safeUiText("common.back", "Voltar")}>
				<button
					type="button"
					class="grid h-6 w-6 cursor-pointer place-items-center rounded-full border border-fg/[0.08] bg-fg/[0.04] text-fg-muted transition-[background-color,border-color,color,transform] duration-150 hover:border-fg/[0.16] hover:bg-fg/[0.09] hover:text-fg active:scale-[0.93]"
					onclick={() => history.back()}
					title={safeUiText("common.back", "Voltar")}
					aria-label={safeUiText("common.back", "Voltar")}
				>
					<ChevronLeft class="h-3.5 w-3.5" strokeWidth={2.2} />
				</button>
				<button
					type="button"
					class="grid h-6 w-6 cursor-pointer place-items-center rounded-full border border-fg/[0.08] bg-fg/[0.04] text-fg-muted transition-[background-color,border-color,color,transform] duration-150 hover:border-fg/[0.16] hover:bg-fg/[0.09] hover:text-fg active:scale-[0.93]"
					onclick={() => history.forward()}
					title={safeUiText("ui.859e48c3c9333657", "Avançar")}
					aria-label={safeUiText("ui.859e48c3c9333657", "Avançar")}
				>
					<ChevronRight class="h-3.5 w-3.5" strokeWidth={2.2} />
				</button>
			</div>

			<span class="mx-1 hidden h-3.5 w-px shrink-0 bg-fg/[0.1] sm:block" aria-hidden="true"></span>

			{#key `${routeCrumb.kind}:${routeCrumb.label}`}
				<div class="lux-titlebar-crumb hidden min-w-0 max-w-[210px] items-center gap-1.5 rounded-md bg-[rgb(var(--bg-frame))] px-1 py-0.5 text-[12px] font-semibold text-fg/90 sm:inline-flex">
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
						<ShieldCheck class="h-3.5 w-3.5 shrink-0 text-warning" strokeWidth={2} />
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
				</div>
			{/key}
		{/if}
	</div>

	<div class="lux-titlebar-drag" role="presentation" data-tauri-drag-region ondblclick={toggleMaximize}></div>

	{#if account.value}
		<div class="lux-titlebar-center">
			<button
				type="button"
				onclick={() => window.dispatchEvent(new CustomEvent("luxmc-toggle-palette"))}
				class="lux-titlebar-search hidden h-[26px] w-[210px] cursor-pointer items-center justify-between gap-2.5 rounded-lg border border-fg/[0.08] bg-fg/[0.04] px-2.5 text-[11.5px] text-fg-muted hover:border-fg/[0.16] hover:bg-fg/[0.07] hover:text-fg lg:inline-flex xl:w-[244px]"
				title={uiText("commandPalette.triggerTitle")}
			>
				<span class="inline-flex min-w-0 items-center gap-2">
					<Search class="h-3 w-3 shrink-0 text-fg-subtle" />
					<span class="truncate">{uiText("commandPalette.triggerPlaceholder")}</span>
				</span>
				<kbd class="shrink-0 rounded border border-fg/[0.1] bg-fg/[0.05] px-1.5 py-0.5 font-mono text-[9.5px] leading-none text-fg-subtle">Ctrl+K</kbd>
			</button>
		</div>
	{/if}

	<div class="lux-titlebar-right">
		{#if account.value}
			<TasksPopover />

			{#if appState.isGameRunning}
				<button
					type="button"
					onclick={() => {
						appState.closeSettings();
						void goto("/logs");
					}}
					class="inline-flex h-[26px] max-w-[185px] cursor-pointer items-center gap-2 rounded-full border border-success/30 bg-success/12 px-2.5 text-[11.5px] font-semibold text-fg transition-[background-color,border-color,color] duration-150 hover:border-success/50 hover:bg-success/18"
					title={safeUiText("nav.logs", "Abrir console de logs")}
					aria-label={`Instância em execução: ${appState.activeGameDetails?.name || "Minecraft"}`}
				>
					<span class="relative flex h-2 w-2 shrink-0 items-center justify-center">
						<span class="lux-running-dot-ring absolute inline-flex h-full w-full rounded-full bg-success/65"></span>
						<span class="relative inline-flex h-2 w-2 rounded-full bg-success"></span>
					</span>
					<span class="truncate">{appState.activeGameDetails?.name || "Minecraft"}</span>
				</button>
			{:else}
				<button
					type="button"
					onclick={() => {
						appState.closeSettings();
						void goto("/instances");
					}}
					class="inline-flex h-[26px] max-w-[140px] cursor-pointer items-center gap-2 rounded-full border border-fg/[0.08] bg-fg/[0.04] px-2.5 text-[11px] font-medium text-fg-muted transition-[background-color,border-color,color] duration-150 hover:border-fg/[0.16] hover:bg-fg/[0.07] hover:text-fg/90 sm:max-w-[195px]"
					title={safeUiText("nav.instances", "Instâncias")}
					aria-label={noInstancesRunningLabel}
				>
					<span class="h-1.5 w-1.5 shrink-0 rounded-full bg-fg-subtle/75" aria-hidden="true"></span>
					<span class="truncate">{noInstancesRunningLabel}</span>
				</button>
			{/if}
		{/if}
		{#if controls}
			{#if account.value}
				<span class="mx-0.5 h-4 w-px shrink-0 bg-fg/[0.08]" aria-hidden="true"></span>
			{/if}
			<div class="lux-titlebar-actions">
				<button type="button" class="lux-titlebar-button is-minimize" onclick={minimize} title={uiText("window.minimize")} aria-label={uiText("window.minimize")}>
					<svg viewBox="0 0 12 12" aria-hidden="true"><path d="M2.5 6h7" /></svg>
				</button>
				<button type="button" class="lux-titlebar-button is-maximize" onclick={toggleMaximize} title={maximized ? uiText("window.restore") : uiText("window.maximize")} aria-label={maximized ? uiText("window.restore") : uiText("window.maximize")}>
					{#if maximized}
						<svg viewBox="0 0 12 12" aria-hidden="true"><path d="M4 3.5V2.5h5.5V8h-1" /><rect x="2.5" y="4" width="5.5" height="5.5" rx="0.8" /></svg>
					{:else}
						<svg viewBox="0 0 12 12" aria-hidden="true"><rect x="2.5" y="2.5" width="7" height="7" rx="1" /></svg>
					{/if}
				</button>
				<button type="button" class="lux-titlebar-button is-close" onclick={closeWindow} title={uiText("window.close")} aria-label={uiText("window.close")}>
					<svg viewBox="0 0 12 12" aria-hidden="true"><path d="M3 3l6 6M9 3l-6 6" /></svg>
				</button>
			</div>
		{/if}
	</div>
</header>
