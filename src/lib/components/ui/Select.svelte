<script lang="ts">
	import { ChevronDown } from "lucide-svelte";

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
		size?: "sm" | "md" | "lg";
	}

	let {
		options,
		value,
		placeholder = "Selecione...",
		onChange,
		disabled = false,
		size = "md"
	}: Props = $props();
	let isOpen = $state(false);
	let containerEl = $state<HTMLDivElement | null>(null);

	const sizeClasses: Record<NonNullable<Props["size"]>, string> = {
		sm: "px-3 py-1.5 text-xs",
		md: "px-3.5 py-2 text-sm",
		lg: "px-4 py-2.5 text-sm"
	};

	const selectedLabel = $derived(options.find((opt) => opt.value === value)?.label ?? placeholder);

	function handleWindowClick(event: MouseEvent) {
		if (!isOpen) return;
		if (containerEl && !containerEl.contains(event.target as Node)) {
			isOpen = false;
		}
	}

	function handleWindowKeydown(event: KeyboardEvent) {
		if (isOpen && event.key === "Escape") {
			event.stopPropagation();
			isOpen = false;
		}
	}
</script>

<svelte:window onclick={handleWindowClick} onkeydown={handleWindowKeydown} />

<div class="relative" bind:this={containerEl}>
	<button
		type="button"
		aria-haspopup="listbox"
		aria-expanded={isOpen}
		onclick={() => (isOpen = !isOpen)}
		{disabled}
		class="flex w-full cursor-pointer items-center justify-between rounded-sm border border-border bg-bg-elevated text-fg transition-colors hover:bg-bg-subtle disabled:cursor-not-allowed disabled:opacity-50 {sizeClasses[size]}"
	>
		<span class={value !== undefined && value !== "" ? "text-fg" : "text-fg-muted"}>{selectedLabel}</span>
		<ChevronDown size={16} class="shrink-0 text-fg-muted transition-transform {isOpen ? 'rotate-180' : ''}" />
	</button>

	{#if isOpen}
		<div
			class="absolute left-0 right-0 top-full z-50 mt-1 max-h-60 overflow-y-auto rounded-sm border border-border bg-bg-elevated p-1 shadow-elevated"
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
						}
					}}
					class="w-full cursor-pointer rounded-xs px-3 py-2 text-left text-xs transition-colors hover:bg-bg-subtle disabled:cursor-not-allowed disabled:opacity-50 {value ===
					option.value
						? 'bg-brand-500/15 font-semibold text-brand-400'
						: 'text-fg'}"
					disabled={option.disabled}
				>
					{option.label}
				</button>
			{/each}
		</div>
	{/if}
</div>
