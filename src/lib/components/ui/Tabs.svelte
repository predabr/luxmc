<script lang="ts">
	import type { Snippet } from "svelte";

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

	let { tabs, active = tabs[0]?.id, onChange, size = 'md', variant = 'line', children }: Props = $props();

	const sizeClasses: Record<NonNullable<Props['size']>, string> = {
		sm: 'min-h-[38px] px-4 text-sm',
		md: 'min-h-[44px] px-[18px] text-[15px]',
		lg: 'min-h-[48px] px-6 text-base',
	};
</script>

<div
	class={variant === 'pill'
		? 'flex flex-wrap gap-1 rounded-xl border border-border bg-[rgb(var(--surface-input)/0.55)] p-1'
		: 'flex gap-1 border-b border-border'}
	role="tablist"
>
	{#each tabs as tab (tab.id)}
		<button
			type="button"
			role="tab"
			aria-selected={active === tab.id}
			onclick={() => onChange?.(tab.id)}
			class={[
				'flex items-center gap-2 font-semibold',
				sizeClasses[size],
				variant === 'pill'
					? ['rounded-lg border', active === tab.id ? 'border-brand-400/40 bg-brand-500/[0.18] text-brand-300' : 'border-transparent text-fg-muted hover:bg-fg/[0.07] hover:text-fg'].join(' ')
					: active === tab.id
						? 'text-brand-300 border-b-2 border-brand-400 -mb-[2px]'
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

<div class="lux-tab-panel-enter mt-4">
	{#if children}{@render children()}{/if}
</div>
