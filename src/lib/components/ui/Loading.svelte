<script lang="ts">
	import { translateUi as uiText } from '$lib/i18n/useTranslation.svelte';
	import { quintOut } from 'svelte/easing';
	import { fade, scale } from 'svelte/transition';
	import { Loader } from 'lucide-svelte';

	interface Props {
		isOpen: boolean;
		message?: string;
		progress?: number;
	}

	let { isOpen, message = uiText('app.loading'), progress }: Props = $props();
	const clamped = $derived(progress === undefined ? undefined : Math.min(100, Math.max(0, progress)));
</script>

{#if isOpen}
	<div
		class="fixed inset-0 z-[1100] flex items-center justify-center bg-bg-overlay/45 backdrop-blur-sm"
		role="status"
		aria-live="polite"
		aria-label={message}
		transition:fade={{ easing: quintOut, duration: 200 }}
	>
		<div
			class="flex min-w-56 flex-col items-center gap-4 rounded-2xl border border-fg/[0.11] bg-bg-elevated px-10 py-8 shadow-[0_24px_70px_rgb(0_0_0/0.55)]"
			transition:scale={{ start: 0.97, opacity: 0, easing: quintOut, duration: 220 }}
		>
			<Loader class="h-10 w-10 animate-spin text-brand-400" aria-hidden="true" />
			<p class="text-center text-[15px] font-semibold text-fg">{message}</p>
			{#if clamped !== undefined}
				<div
					class="h-1.5 w-44 overflow-hidden rounded-full bg-fg/10"
					role="progressbar"
					aria-valuemin="0"
					aria-valuemax="100"
					aria-valuenow={Math.round(clamped)}
					aria-label={message}
				>
					<div
						class="h-full w-full origin-left rounded-full bg-brand-500 transition-transform duration-300 ease-out motion-reduce:transition-none"
						style="transform: scaleX({clamped / 100});"
					></div>
				</div>
				<p class="text-[13px] font-medium tabular-nums text-fg-muted">{Math.round(clamped)}%</p>
			{/if}
		</div>
	</div>
{/if}
