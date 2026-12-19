<script lang="ts">
	import { Check, ChevronDown } from 'lucide-svelte';

	interface Option {
		value: string | number;
		label: string;
		disabled?: boolean;
	}

	interface Props {
		options: Option[];
		value?: string | number;
		placeholder?: string;
		onChange?: (value: string | number) => void;
		disabled?: boolean;
		size?: 'sm' | 'md' | 'lg';
	}

	let {
		options,
		value,
		placeholder = 'Selecione...',
		onChange,
		disabled = false,
		size = 'md'
	}: Props = $props();
	let isOpen = $state(false);
	let containerEl = $state<HTMLDivElement | null>(null);
	let triggerEl = $state<HTMLButtonElement | null>(null);

	const sizeClasses: Record<NonNullable<Props['size']>, string> = {
		sm: 'min-h-9 px-3.5 text-[13px]',
		md: 'min-h-10 px-4 text-sm',
		lg: 'min-h-11 px-5 text-sm'
	};

	const selectedLabel = $derived(options.find((opt) => opt.value === value)?.label ?? placeholder);

	function handleWindowClick(event: MouseEvent) {
		if (!isOpen) return;
		if (containerEl && !containerEl.contains(event.target as Node)) isOpen = false;
	}

	function handleWindowKeydown(event: KeyboardEvent) {
		if (isOpen && event.key === 'Escape') {
			event.stopPropagation();
			isOpen = false;
			triggerEl?.focus();
		}
	}
</script>

<svelte:window onclick={handleWindowClick} onkeydown={handleWindowKeydown} />

<div class="relative" bind:this={containerEl}>
	<button
		bind:this={triggerEl}
		type="button"
		aria-haspopup="listbox"
		aria-expanded={isOpen}
		onclick={() => (isOpen = !isOpen)}
		{disabled}
		class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-[10px] border border-border bg-bg-elevated font-medium text-fg transition-[background-color,border-color] duration-[160ms] ease-out hover:bg-bg-subtle focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 focus-visible:ring-offset-2 focus-visible:ring-offset-bg disabled:cursor-not-allowed disabled:opacity-50 motion-reduce:transition-none {sizeClasses[size]}"
	>
		<span class="min-w-0 truncate text-left {value !== undefined && value !== '' ? 'text-fg' : 'text-fg-muted'}">{selectedLabel}</span>
		<ChevronDown size={17} class="shrink-0 text-fg-muted transition-transform duration-[180ms] ease-out motion-reduce:transition-none {isOpen ? 'rotate-180' : ''}" />
	</button>

	{#if isOpen}
		<div
			class="lux-select-popup absolute left-0 right-0 top-full z-50 mt-1.5 max-h-64 overflow-y-auto rounded-xl border border-border bg-bg-elevated p-1.5 shadow-elevated"
			role="listbox"
		>
			{#each options as option (option.value)}
				<button
					type="button"
					role="option"
					aria-selected={value === option.value}
					onclick={() => {
						if (!option.disabled) {
							onChange?.(option.value);
							isOpen = false;
							triggerEl?.focus();
						}
					}}
					class="flex min-h-10 w-full cursor-pointer items-center justify-between gap-2 rounded-lg px-3.5 py-2 text-left text-[13px] transition-colors duration-[140ms] ease-out hover:bg-bg-subtle focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 disabled:cursor-not-allowed disabled:opacity-50 motion-reduce:transition-none {value === option.value
						? 'bg-brand-500/15 font-semibold text-brand-400'
						: 'text-fg'}"
					disabled={option.disabled}
				>
					<span class="min-w-0 break-words">{option.label}</span>
					{#if value === option.value}<Check class="h-4 w-4 shrink-0" aria-hidden="true" />{/if}
				</button>
			{/each}
		</div>
	{/if}
</div>

<style>
	.lux-select-popup { animation: lux-select-in 180ms cubic-bezier(0.16, 1, 0.3, 1) both; transform-origin: top center; will-change: transform, opacity; }
	@keyframes lux-select-in {
		from { opacity: 0; transform: translate3d(0, -4px, 0) scale(0.99); }
		to { opacity: 1; transform: translate3d(0, 0, 0) scale(1); }
	}
	:global(html.no-ui-motion) .lux-select-popup,
	:global(html.no-anim) .lux-select-popup { animation: none; }
	@media (prefers-reduced-motion: reduce) {
		:global(html:not(.force-ui-motion)) .lux-select-popup { animation: none; }
	}
</style>
