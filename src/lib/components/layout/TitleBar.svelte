<script lang="ts">
	import { onMount } from "svelte";
	import { Search } from "lucide-svelte";
	import { account } from "$lib/stores/account.svelte";
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import TasksPopover from "$lib/components/layout/TasksPopover.svelte";

	type WindowLike = {
		minimize: () => Promise<void>;
		toggleMaximize: () => Promise<void>;
		close: () => Promise<void>;
		isMaximized: () => Promise<boolean>;
		onResized: (handler: () => void) => Promise<() => void>;
	};

	let maximized = $state(false);
	let controls = $state(false);
	let active = $state(true);
	let win: WindowLike | null = null;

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
		window.addEventListener("focus", onFocus);
		window.addEventListener("blur", onBlur);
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
		};
	});
</script>

<header class="lux-titlebar" class:is-inactive={!active}>
	<div class="lux-titlebar-drag" role="presentation" data-tauri-drag-region ondblclick={toggleMaximize}></div>
	{#if account.value}
		<div class="lux-titlebar-search-hotspot">
			<button
				type="button"
				onclick={() => window.dispatchEvent(new CustomEvent("luxmc-toggle-palette"))}
				class="lux-titlebar-search hidden h-7 w-full max-w-[260px] cursor-pointer items-center justify-between gap-2.5 rounded-lg border border-fg/12 bg-bg-elevated/95 px-3 text-[11.5px] text-fg-muted shadow-lg backdrop-blur-xl hover:border-brand-400/45 hover:text-fg sm:inline-flex"
				title={uiText("commandPalette.triggerTitle")}
			>
				<span class="inline-flex min-w-0 items-center gap-2">
					<Search class="h-3.5 w-3.5 shrink-0 text-fg-subtle" />
					<span class="truncate">{uiText("commandPalette.triggerPlaceholder")}</span>
				</span>
				<kbd class="shrink-0 rounded border border-fg/12 bg-fg/[0.06] px-1.5 py-0.5 font-mono text-[9.5px] leading-none text-fg-subtle">Ctrl+K</kbd>
			</button>
		</div>
	{/if}
	{#if account.value}
		<div class="mr-1 flex items-center gap-2" style="pointer-events: auto;">
			<TasksPopover />
		</div>
	{/if}
	{#if controls}
		<div class="lux-titlebar-actions">
			<button type="button" class="lux-titlebar-button is-minimize" onclick={minimize} title={uiText("window.minimize")} aria-label={uiText("window.minimize")}>
				<svg viewBox="0 0 12 12" aria-hidden="true"><path d="M2.4 6h7.2" /></svg>
			</button>
			<button type="button" class="lux-titlebar-button is-maximize" onclick={toggleMaximize} title={maximized ? uiText("window.restore") : uiText("window.maximize")} aria-label={maximized ? uiText("window.restore") : uiText("window.maximize")}>
				{#if maximized}
					<svg viewBox="0 0 12 12" aria-hidden="true"><path d="M3.4 4.6h4v4h-4z" /><path d="M5 4.6V3.2h3.8V7h-1.4" /></svg>
				{:else}
					<svg viewBox="0 0 12 12" aria-hidden="true"><path d="M3.2 5.2V3.2h3.6M8.8 6.8v2H5.2" /></svg>
				{/if}
			</button>
			<button type="button" class="lux-titlebar-button is-close" onclick={closeWindow} title={uiText("window.close")} aria-label={uiText("window.close")}>
				<svg viewBox="0 0 12 12" aria-hidden="true"><path d="M3.4 3.4l5.2 5.2M8.6 3.4l-5.2 5.2" /></svg>
			</button>
		</div>
	{/if}
</header>
