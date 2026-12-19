<script lang="ts">
	import { onMount, tick } from "svelte";
	import type { Snippet } from "svelte";
	import { flipWormIndicator, type IndicatorRect } from "$lib/utils/wormIndicator";

	interface Tab {
		id: string;
		label: string;
		icon?: typeof import("lucide-svelte").Circle;
	}

	interface Props {
		tabs: Tab[];
		active?: string;
		onChange?: (id: string) => void;
		size?: 'sm' | 'md' | 'lg';
		variant?: 'line' | 'pill' | 'box';
		children?: Snippet;
	}

	let { tabs, active = $bindable(tabs[0]?.id), onChange, size = 'md', variant = 'line', children }: Props = $props();

	const sizeClasses: Record<NonNullable<Props['size']>, string> = {
		sm: 'min-h-[38px] px-4 text-sm',
		md: 'min-h-[44px] px-[18px] text-[15px]',
		lg: 'min-h-[48px] px-6 text-base',
	};

	const isPill = $derived(variant === 'pill' || variant === 'box');

	let tablist = $state<HTMLDivElement | undefined>(undefined);
	let indicatorEl = $state<HTMLSpanElement | undefined>(undefined);
	let indicator = $state({ x: 0, y: 0, width: 0, height: 0, visible: false });
	let indicatorReady = $state(false);
	let previousRect: IndicatorRect | null = null;
	let previousActive: string | undefined = undefined;
	let wormAnimation: Animation | null = null;

	function measure() {
		if (!tablist || active === undefined) return;
		const activeTab = tablist.querySelector<HTMLButtonElement>(
			`[data-tab-id="${CSS.escape(active)}"]`
		);
		if (!activeTab) {
			if (indicator.visible) indicator = { ...indicator, visible: false };
			previousRect = null;
			previousActive = active;
			return;
		}
		const next = {
			x: activeTab.offsetLeft,
			y: activeTab.offsetTop,
			width: activeTab.offsetWidth,
			height: activeTab.offsetHeight
		};
		const activeChanged = previousActive !== undefined && previousActive !== active;
		indicator = { ...next, visible: true };
		if (indicatorReady && activeChanged) {
			const rect = (r: IndicatorRect) => ({ x: r.x, y: isPill ? r.y : 0, width: r.width, height: isPill ? r.height : 2 });
			wormAnimation = flipWormIndicator(indicatorEl, previousRect ? rect(previousRect) : null, rect(next), wormAnimation);
		} else {
			wormAnimation?.cancel();
			wormAnimation = null;
		}
		previousRect = next;
		previousActive = active;
	}

	$effect(() => {
		active;
		tabs;
		variant;
		size;
		void tick().then(() => {
			measure();
			if (!indicatorReady) requestAnimationFrame(() => (indicatorReady = true));
		});
	});

	onMount(() => {
		measure();
		const observer = new ResizeObserver(() => measure());
		if (tablist) observer.observe(tablist);
		void document.fonts?.ready.then(() => measure());
		return () => { observer.disconnect(); wormAnimation?.cancel(); };
	});

	function choose(id: string) {
		active = id;
		onChange?.(id);
	}

	function onKeydown(event: KeyboardEvent) {
		if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) return;
		if (!tabs.length) return;
		event.preventDefault();
		const current = tabs.findIndex((tab) => tab.id === active);
		let next: Tab;
		if (event.key === "Home") {
			next = tabs[0];
		} else if (event.key === "End") {
			next = tabs[tabs.length - 1];
		} else if (current === -1) {
			next = event.key === "ArrowRight" ? tabs[0] : tabs[tabs.length - 1];
		} else {
			const direction = event.key === "ArrowRight" ? 1 : -1;
			next = tabs[(current + direction + tabs.length) % tabs.length];
		}
		choose(next.id);
		tablist
			?.querySelector<HTMLButtonElement>(`[data-tab-id="${CSS.escape(next.id)}"]`)
			?.focus();
	}
</script>

<div
	bind:this={tablist}
	class={isPill
		? 'relative flex flex-wrap gap-1 rounded-xl border border-border bg-[rgb(var(--surface-input)/0.55)] p-1'
		: 'relative flex gap-1 overflow-x-auto border-b border-border'}
	role="tablist"
>
	<span
		bind:this={indicatorEl}
		aria-hidden="true"
		class="tabs-indicator pointer-events-none absolute left-0 z-0 {indicatorReady ? 'is-ready' : ''} {isPill
			? 'top-0 rounded-lg border border-brand-400/40 bg-brand-500/[0.18]'
			: 'bottom-0 h-[2px] rounded-full bg-brand-400'}"
		style:width="{indicator.width}px"
		style:height={isPill ? `${indicator.height}px` : undefined}
		style:transform="translate3d({indicator.x}px, {isPill ? indicator.y : 0}px, 0)"
		style:opacity={indicator.visible ? 1 : 0}
	></span>
	{#each tabs as tab (tab.id)}
		<button
			type="button"
			role="tab"
			data-tab-id={tab.id}
			aria-selected={active === tab.id}
			tabindex={active === tab.id ? 0 : -1}
			onclick={() => choose(tab.id)}
			onkeydown={onKeydown}
			class={[
				'tabs-button relative z-10 flex shrink-0 items-center gap-2 font-semibold transition-[color,background-color] duration-[180ms] ease-out focus-visible:outline-2 focus-visible:outline-brand-400',
				sizeClasses[size],
				isPill
					? ['rounded-lg border border-transparent bg-transparent', active === tab.id ? 'text-brand-300' : 'text-fg-muted hover:bg-fg/[0.07] hover:text-fg'].join(' ')
					: active === tab.id
						? 'text-brand-300'
						: 'text-fg-muted hover:text-fg'
			].join(' ')}
		>
			{#if tab.icon}
				<tab.icon size={18} />
			{/if}
			{tab.label}
		</button>
	{/each}
</div>

{#if children}
	<div class="lux-tab-panel-enter mt-4">
		{@render children()}
	</div>
{/if}

<style>
	.tabs-indicator {
		transform-origin: 0 0;
		will-change: transform;
	}
	.tabs-indicator.is-ready {
		transition: opacity 150ms ease;
	}
	:global(html:not(.no-anim):not(.no-ui-motion)) .tabs-button[aria-selected="true"] {
		animation: none;
	}
	@media (prefers-reduced-motion: reduce) {
		:global(html:not(.force-ui-motion)) .tabs-indicator.is-ready {
			transition: none;
		}
	}
	:global(.no-ui-motion) .tabs-indicator.is-ready,
	:global(.no-anim) .tabs-indicator.is-ready {
		transition: none;
	}
</style>
