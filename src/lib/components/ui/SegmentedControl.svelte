<script lang="ts">
	import type { Snippet } from "svelte";

	interface SegmentedOption {
		value: string;
		label: string;
		disabled?: boolean;
	}

	interface Props {
		options: SegmentedOption[];
		value?: string;
		ariaLabel?: string;
		onChange?: (value: string) => void;
		icon?: Snippet<[SegmentedOption]>;
		class?: string;
	}

	let { options, value = $bindable(""), ariaLabel, onChange, icon, class: className = "" }: Props = $props();

	const tabbableValue = $derived(
		options.find((option) => option.value === value && !option.disabled)?.value ??
			options.find((option) => !option.disabled)?.value
	);

	function choose(option: SegmentedOption) {
		if (option.disabled) return;
		value = option.value;
		onChange?.(option.value);
	}

	function onKeydown(event: KeyboardEvent) {
		if (
			event.key !== "ArrowLeft" &&
			event.key !== "ArrowRight" &&
			event.key !== "Home" &&
			event.key !== "End"
		)
			return;
		event.preventDefault();
		const enabled = options.filter((option) => !option.disabled);
		if (!enabled.length) return;
		const current = enabled.findIndex((option) => option.value === value);
		let next: SegmentedOption;
		if (event.key === "Home") {
			next = enabled[0];
		} else if (event.key === "End") {
			next = enabled[enabled.length - 1];
		} else if (current === -1) {
			next = event.key === "ArrowRight" ? enabled[0] : enabled[enabled.length - 1];
		} else {
			const direction = event.key === "ArrowRight" ? 1 : -1;
			next = enabled[(current + direction + enabled.length) % enabled.length];
		}
		choose(next);
		(event.currentTarget as HTMLElement)
			.closest('[role="group"]')
			?.querySelector<HTMLButtonElement>(`[data-segment-value="${CSS.escape(next.value)}"]`)
			?.focus();
	}
</script>

<div
	class="segmented relative flex w-full gap-1 rounded-xl border border-border bg-[rgb(var(--surface-input)/0.55)] p-1 {className}"
	style:--segment-count={options.length}
	role="group"
	aria-label={ariaLabel}
>
	{#each options as option (option.value)}
		{@const selected = option.value === value}
		<button
			type="button"
			data-segment-value={option.value}
			aria-pressed={selected}
			tabindex={option.value === tabbableValue ? 0 : -1}
			disabled={option.disabled}
			onclick={() => choose(option)}
			onkeydown={onKeydown}
			class="segmented-button relative z-10 flex h-[38px] min-w-0 flex-1 cursor-pointer items-center justify-center gap-1.5 rounded-lg border px-2 transition-[background-color,border-color,color,transform] duration-[180ms] ease-out active:scale-[0.98] disabled:cursor-not-allowed disabled:opacity-45 {selected
				? 'is-active border-brand-400/40 bg-brand-500/[0.18] font-semibold text-brand-300'
				: 'border-transparent font-medium text-fg-muted hover:bg-fg/[0.05] hover:text-fg'}"
		>
			{#if icon}<span class="segmented-icon flex shrink-0 items-center">{@render icon(option)}</span>{/if}
			<span class="whitespace-nowrap">{option.label}</span>
		</button>
	{/each}
</div>

<style>
	.segmented {
		container-type: inline-size;
	}
	.segmented-button {
		font-size: 14px;
		font-size: clamp(11px, calc((100cqw / var(--segment-count, 1) - 24px) / 4.4), 14px);
	}
	@container (max-width: 460px) {
		.segmented-button {
			gap: 2px;
			padding-inline: 2px;
		}
		.segmented-icon :global(img),
		.segmented-icon :global(svg) {
			width: 12px !important;
			height: 12px !important;
		}
	}
	@container (max-width: 320px) {
		.segmented-icon {
			display: none;
		}
	}
	.segmented-button.is-active {
		animation: segmented-active-in var(--motion-base) var(--ease-out);
	}
	@keyframes segmented-active-in {
		from { opacity: 0.55; transform: scale(0.96); }
		to { opacity: 1; transform: scale(1); }
	}
	.segmented-icon {
		transition: transform 180ms cubic-bezier(0.16, 1, 0.3, 1);
	}
	.segmented-button:hover .segmented-icon {
		transform: scale(1.08);
	}
	@media (prefers-reduced-motion: reduce) {
		:global(html:not(.force-ui-motion)) .segmented-button.is-active {
			animation: none;
		}
		:global(html:not(.force-ui-motion)) .segmented-icon {
			transition: none;
		}
		:global(html:not(.force-ui-motion)) .segmented-button:hover .segmented-icon {
			transform: none;
		}
	}
	:global(.no-ui-motion) .segmented-button.is-active,
	:global(.no-anim) .segmented-button.is-active {
		animation: none;
	}
	:global(.no-ui-motion) .segmented-icon,
	:global(.no-anim) .segmented-icon {
		transition: none;
	}
	:global(.no-ui-motion) .segmented-button:hover .segmented-icon,
	:global(.no-anim) .segmented-button:hover .segmented-icon {
		transform: none;
	}
</style>
