<script lang="ts">
	import { onMount, tick } from "svelte";
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { catalogTypes } from "$lib/utils/catalogTypes";
	import { flipWormIndicator, type IndicatorRect } from "$lib/utils/wormIndicator";

	let { selectedType = $bindable("Modpack"), onSelect }: { selectedType: string; onSelect?: (type: string) => void } = $props();

	let nav = $state<HTMLElement | undefined>(undefined);
	let indicatorEl = $state<HTMLSpanElement | undefined>(undefined);
	let indicator = $state({ x: 0, y: 0, width: 0, height: 0, visible: false });
	let indicatorReady = $state(false);
	let previousRect: IndicatorRect | null = null;
	let previousType: string | undefined = undefined;
	let wormAnimation: Animation | null = null;

	function measure() {
		if (!nav) return;
		const active = nav.querySelector<HTMLButtonElement>(
			`[data-catalog-type="${CSS.escape(selectedType)}"]`
		);
		if (!active) {
			if (indicator.visible) indicator = { ...indicator, visible: false };
			previousRect = null;
			previousType = selectedType;
			return;
		}
		const next = {
			x: active.offsetLeft,
			y: active.offsetTop,
			width: active.offsetWidth,
			height: active.offsetHeight
		};
		const typeChanged = previousType !== undefined && previousType !== selectedType;
		indicator = { ...next, visible: true };
		if (indicatorReady && typeChanged) {
			wormAnimation = flipWormIndicator(indicatorEl, previousRect, next, wormAnimation);
		} else {
			wormAnimation?.cancel();
			wormAnimation = null;
		}
		previousRect = next;
		previousType = selectedType;
	}

	$effect(() => {
		selectedType;
		void tick().then(() => {
			measure();
			if (!indicatorReady) {
				requestAnimationFrame(() => requestAnimationFrame(() => (indicatorReady = true)));
			}
		});
	});

	onMount(() => {
		measure();
		const observer = new ResizeObserver(() => measure());
		if (nav) observer.observe(nav);
		void document.fonts?.ready.then(() => measure());
		return () => { observer.disconnect(); wormAnimation?.cancel(); };
	});
</script>

<nav bind:this={nav} class="catalog-navigation" aria-label={uiText("ui.931d062a37647b8d")}>
	<span
		bind:this={indicatorEl}
		aria-hidden="true"
		class="catalog-indicator {indicatorReady ? 'is-ready' : ''}"
		style:width="{indicator.width}px"
		style:height="{indicator.height}px"
		style:transform="translate3d({indicator.x}px, {indicator.y}px, 0)"
		style:opacity={indicator.visible ? 1 : 0}
	></span>
	{#each catalogTypes as type (type.id)}
		<button type="button" class="catalog-type" data-catalog-type={type.id} aria-pressed={selectedType === type.id} aria-current={selectedType === type.id ? "page" : undefined} onclick={() => { selectedType = type.id; onSelect?.(type.id); }}>
			<type.icon class="type-icon h-[15px] w-[15px]" aria-hidden="true" />
			<span>{uiText(type.labelKey)}</span>
		</button>
	{/each}
</nav>

<style>
	.catalog-navigation { position: relative; display: inline-flex; flex-wrap: nowrap; gap: 2px; max-width: 100%; overflow-x: auto; scrollbar-width: none; padding: 3px; border: 1px solid rgb(var(--border)); border-radius: 10px; background: rgb(var(--bg-subtle)); } .catalog-navigation::-webkit-scrollbar { display: none; }
	.catalog-indicator {
		position: absolute; left: 0; top: 0; z-index: 0; pointer-events: none;
		border: 1px solid rgb(var(--brand-500) / .45); border-radius: 7px;
		background: rgb(var(--brand-700) / .34); will-change: transform; transform-origin: 0 0;
	}
	.catalog-indicator.is-ready {
		transition: opacity 120ms ease;
	}
	.catalog-type {
		position: relative; z-index: 1;
		display: flex; align-items: center; gap: 7px; flex: none; min-width: 0; min-height: 34px;
		padding: 0 11px; border: 1px solid transparent; border-radius: 7px;
		background: transparent; color: rgb(var(--fg-muted)); font-size: 12.5px; font-weight: 600; text-align: left; cursor: pointer;
		transition: color 140ms ease, background-color 140ms ease;
	}
	.catalog-type span { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
	.catalog-type:not([aria-current="page"]):hover { background: rgb(var(--fg) / .055); color: rgb(var(--fg)); }
	.catalog-type[aria-current="page"] {
		background: transparent;
		color: rgb(var(--brand-400));
		box-shadow: none;
	}
	.catalog-type[aria-current="page"]:hover { background: transparent; color: rgb(var(--brand-400)); }
	:global(.type-icon) { flex: none; opacity: .8; }
	.catalog-type[aria-current="page"] :global(.type-icon) { opacity: 1; }
	.catalog-type:focus-visible { outline: 2px solid rgb(var(--brand-action)); outline-offset: 2px; }
	:global(html.has-custom-wallpaper) .catalog-navigation { background-color: rgb(var(--bg-subtle)) !important; backdrop-filter: none !important; }
	:global(html.has-custom-wallpaper) .catalog-type { backdrop-filter: none !important; }
	@media (max-width: 760px) { .catalog-type { min-height: 34px; padding-inline: 9px; } }
	@media (prefers-reduced-motion: reduce) {
		:global(html:not(.force-ui-motion)) .catalog-type { transition: none; }
		:global(html:not(.force-ui-motion)) .catalog-indicator.is-ready { transition: none; }
	}
	:global(.no-ui-motion) .catalog-indicator.is-ready,
	:global(.no-anim) .catalog-indicator.is-ready { transition: none; }
</style>
