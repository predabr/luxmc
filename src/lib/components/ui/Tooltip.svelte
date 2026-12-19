<script lang="ts">
	import { onDestroy, type Snippet } from 'svelte';

	interface Props {
		content: string;
		position?: 'top' | 'bottom' | 'left' | 'right';
		delay?: number;
		maxWidth?: string;
		children?: Snippet;
	}

	let { content, position = 'top', delay = 300, maxWidth = 'max-w-xs', children }: Props = $props();
	let rendered = $state(false);
	let leaving = $state(false);
	let showTimer: ReturnType<typeof setTimeout> | undefined;
	let hideTimer: ReturnType<typeof setTimeout> | undefined;

	const positionClasses: Record<NonNullable<Props['position']>, string> = {
		top: 'bottom-full left-1/2 mb-2 [--lux-tt-x:-50%] [--lux-tt-y:4px]',
		bottom: 'top-full left-1/2 mt-2 [--lux-tt-x:-50%] [--lux-tt-y:-4px]',
		left: 'right-full top-1/2 mr-2 [--lux-tt-x:4px] [--lux-tt-y:-50%]',
		right: 'left-full top-1/2 ml-2 [--lux-tt-x:-4px] [--lux-tt-y:-50%]'
	};
	const restTransform: Record<NonNullable<Props['position']>, string> = {
		top: 'translate(-50%, 0)',
		bottom: 'translate(-50%, 0)',
		left: 'translate(0, -50%)',
		right: 'translate(0, -50%)'
	};

	function show() {
		clearTimeout(hideTimer);
		leaving = false;
		rendered = true;
	}

	function hide() {
		clearTimeout(showTimer);
		if (!rendered || leaving) return;
		leaving = true;
		hideTimer = setTimeout(() => { rendered = false; leaving = false; }, 140);
	}

	onDestroy(() => { clearTimeout(showTimer); clearTimeout(hideTimer); });
</script>

<div
	class="relative inline-flex"
	onmouseenter={() => { clearTimeout(showTimer); showTimer = setTimeout(show, delay); }}
	onmouseleave={hide}
	onfocusin={show}
	onfocusout={hide}
	onkeydown={(e) => { if (e.key === 'Escape') hide(); }}
	role="presentation"
>
	{#if children}{@render children()}{/if}

	{#if rendered}
		<div
			role="tooltip"
			style="--lux-tt-rest: {restTransform[position]};"
			class="lux-tooltip pointer-events-none absolute z-50 w-max {positionClasses[position]} {maxWidth} rounded-xl border border-fg/10 bg-bg-elevated/95 px-3.5 py-2 text-center text-[12.5px] font-semibold leading-5 text-fg shadow-xl backdrop-blur-xl"
			class:lux-tooltip-leaving={leaving}
		>
			{content}
		</div>
	{/if}
</div>

<style>
	.lux-tooltip { animation: lux-tooltip-in 170ms ease-out both; will-change: transform, opacity; }
	.lux-tooltip-leaving { animation: lux-tooltip-out 140ms ease-out both; }
	@keyframes lux-tooltip-in {
		from { opacity: 0; transform: translate(var(--lux-tt-x, 0), var(--lux-tt-y, 4px)); }
		to { opacity: 1; transform: var(--lux-tt-rest); }
	}
	@keyframes lux-tooltip-out {
		from { opacity: 1; transform: var(--lux-tt-rest); }
		to { opacity: 0; transform: translate(var(--lux-tt-x, 0), var(--lux-tt-y, 4px)); }
	}
	:global(html.no-ui-motion) .lux-tooltip,
	:global(html.no-anim) .lux-tooltip { animation: none; transform: var(--lux-tt-rest); }
	@media (prefers-reduced-motion: reduce) {
		:global(html:not(.force-ui-motion)) .lux-tooltip { animation: none; transform: var(--lux-tt-rest); }
	}
</style>
