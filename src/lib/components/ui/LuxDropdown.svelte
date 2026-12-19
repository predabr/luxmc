<script lang="ts">
	import { DropdownMenu } from 'bits-ui';
	import { tick, type Snippet } from 'svelte';

	export interface DropdownMenuItem {
		id: string;
		label: string;
		icon?: any;
		danger?: boolean;
		disabled?: boolean;
		separator?: boolean;
		action: () => void;
	}

	let {
		items,
		align = 'end',
		class: klass = '',
		trigger
	}: {
		items: DropdownMenuItem[];
		align?: 'start' | 'center' | 'end';
		class?: string;
		trigger: Snippet;
	} = $props();
	let isOpen = $state(false);

	async function selectItem(item: DropdownMenuItem) {
		isOpen = false;
		await tick();
		item.action();
	}
</script>

<DropdownMenu.Root bind:open={isOpen}>
	<DropdownMenu.Trigger class="rounded-[10px] outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 focus-visible:ring-offset-2 focus-visible:ring-offset-bg {klass}">
		{@render trigger()}
	</DropdownMenu.Trigger>
	<DropdownMenu.Portal>
		<DropdownMenu.Content
			{align}
			sideOffset={6}
			preventScroll={false}
			strategy="fixed"
			class="lux-dropdown-content z-50 min-w-[204px] overflow-hidden rounded-2xl border border-fg/10 bg-bg-elevated/95 p-1.5 shadow-2xl backdrop-blur-2xl focus:outline-none"
		>
			{#each items as item (item.id)}
				{#if item.separator}
					<DropdownMenu.Separator class="my-1 h-px bg-fg/10" />
				{/if}
				<DropdownMenu.Item
					disabled={item.disabled}
					onSelect={() => { void selectItem(item); }}
					class="relative flex min-h-10 cursor-pointer select-none items-center gap-2.5 rounded-xl px-3.5 py-2 text-[13px] font-semibold outline-none transition-colors duration-[140ms] ease-out data-[disabled]:pointer-events-none data-[disabled]:opacity-40 motion-reduce:transition-none {item.danger ? 'text-danger hover:bg-danger/10 focus:bg-danger/10' : 'text-fg/80 hover:bg-fg/5 hover:text-fg focus:bg-fg/5 focus:text-fg'}"
				>
					{#if item.icon}
						{@const IconComponent = item.icon}
						<IconComponent class="h-4 w-4 shrink-0" />
					{/if}
					<span>{item.label}</span>
				</DropdownMenu.Item>
			{/each}
		</DropdownMenu.Content>
	</DropdownMenu.Portal>
</DropdownMenu.Root>

<style>
	:global(.lux-dropdown-content) {
		transform-origin: var(--bits-dropdown-menu-content-transform-origin, top center);
		will-change: transform, opacity;
	}
	:global(.lux-dropdown-content[data-state='open']) { animation: lux-dropdown-in 190ms cubic-bezier(0.16, 1, 0.3, 1) both; }
	:global(.lux-dropdown-content[data-state='closed']) { animation: lux-dropdown-out 150ms ease-out both; }
	@keyframes lux-dropdown-in {
		from { opacity: 0; transform: translate3d(0, -4px, 0) scale(0.98); }
		to { opacity: 1; transform: translate3d(0, 0, 0) scale(1); }
	}
	@keyframes lux-dropdown-out {
		from { opacity: 1; transform: translate3d(0, 0, 0) scale(1); }
		to { opacity: 0; transform: translate3d(0, -3px, 0) scale(0.98); }
	}
	:global(html.no-ui-motion .lux-dropdown-content),
	:global(html.no-anim .lux-dropdown-content) { animation: none; }
	@media (prefers-reduced-motion: reduce) {
		:global(html:not(.force-ui-motion) .lux-dropdown-content) { animation: none; }
	}
</style>
