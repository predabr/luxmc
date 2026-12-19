<script lang="ts">
	import { Tooltip } from 'bits-ui';
	import type { Snippet } from 'svelte';

	let {
		text,
		side = 'top',
		delayDuration = 200,
		class: klass = '',
		children
	}: {
		text: string;
		side?: 'top' | 'bottom' | 'left' | 'right';
		delayDuration?: number;
		class?: string;
		children: Snippet;
	} = $props();
</script>

<Tooltip.Provider {delayDuration}>
	<Tooltip.Root>
		<Tooltip.Trigger>
			{#snippet child({ props })}
				<span {...props} class="inline-flex {klass}">
					{@render children()}
				</span>
			{/snippet}
		</Tooltip.Trigger>
		<Tooltip.Portal>
			<Tooltip.Content
				{side}
				sideOffset={8}
				class="lux-tooltip-content z-50 max-w-xs overflow-hidden rounded-xl border border-fg/10 bg-bg-elevated/95 px-3.5 py-2 text-[12.5px] font-semibold leading-5 text-fg shadow-xl backdrop-blur-xl"
			>
				{text}
				<Tooltip.Arrow class="fill-bg-elevated/95" />
			</Tooltip.Content>
		</Tooltip.Portal>
	</Tooltip.Root>
</Tooltip.Provider>

<style>
	:global(.lux-tooltip-content) { will-change: transform, opacity; }
	:global(.lux-tooltip-content[data-state='delayed-open']),
	:global(.lux-tooltip-content[data-state='instant-open']) { animation: lux-tooltip-content-in 170ms ease-out both; }
	:global(.lux-tooltip-content[data-state='closed']) { animation: lux-tooltip-content-out 140ms ease-out both; }
	@keyframes lux-tooltip-content-in {
		from { opacity: 0; transform: translate3d(0, 4px, 0) scale(0.98); }
		to { opacity: 1; transform: translate3d(0, 0, 0) scale(1); }
	}
	@keyframes lux-tooltip-content-out {
		from { opacity: 1; transform: translate3d(0, 0, 0) scale(1); }
		to { opacity: 0; transform: translate3d(0, 3px, 0) scale(0.98); }
	}
	:global(html.no-ui-motion .lux-tooltip-content),
	:global(html.no-anim .lux-tooltip-content) { animation: none; }
	@media (prefers-reduced-motion: reduce) {
		:global(html:not(.force-ui-motion) .lux-tooltip-content) { animation: none; }
	}
</style>
