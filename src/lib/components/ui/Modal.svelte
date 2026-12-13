<script lang="ts">
	import { focusTrap } from '$lib/utils/focusTrap';
    import { Portal } from 'bits-ui';
	import { X } from 'lucide-svelte';
	import type { Snippet } from 'svelte';
	import { useTranslation } from '$lib/i18n/useTranslation.svelte';

	const { t } = useTranslation();

	interface Props {
		isOpen: boolean;
		onClose: () => void;
		title: string;
		maxWidth?: string;
		showClose?: boolean;
		children?: Snippet;
	}

	let { isOpen, onClose, title, maxWidth = 'max-w-md', showClose = true, children }: Props = $props();

	const titleId = $derived(`modal-title-${title.replace(/\s+/g, '-').toLowerCase()}`);

	function handleBackdropClick(e: MouseEvent) {
		if (e.target === e.currentTarget) onClose();
	}

	function handleBackdropKeydown(e: KeyboardEvent) {
		if (e.key === 'Escape') { e.stopPropagation(); onClose(); }
	}
</script>

{#if isOpen}
	<Portal to="body">
	<div
		class="fixed inset-0 z-[1000] pointer-events-auto flex items-center justify-center bg-bg-overlay/75 backdrop-blur-md"
		role="dialog"
        use:focusTrap
		aria-modal="true"
		aria-labelledby={titleId}
		tabindex="-1"
		onclick={handleBackdropClick}
		onkeydown={handleBackdropKeydown}
	>
		<div
			class={`bg-bg-elevated border border-fg/[0.11] rounded-2xl shadow-[0_24px_70px_rgb(0_0_0/0.65)] ${maxWidth} w-full mx-4 max-h-[90vh] overflow-y-auto`}
			style="animation: modalIn 170ms ease-out;"
		>
			<div class="flex items-center justify-between border-b border-fg/[0.08] px-6 py-4">
				<h2 id={titleId} class="text-[17px] font-bold tracking-tight text-fg">{title}</h2>
				{#if showClose}
					<button
						type="button"
						aria-label={t("common.close")}
						onclick={onClose}
						class="grid h-8 w-8 cursor-pointer place-items-center rounded-full border border-fg/[0.1] bg-bg-subtle/90 text-fg-muted transition-colors hover:border-fg/[0.2] hover:bg-fg/[0.14] hover:text-fg"
					>
						<X size={16} />
					</button>
				{/if}
			</div>
			<div class="p-6">
				{#if children}{@render children()}{/if}
			</div>
		</div>
	</div>
	</Portal>
{/if}

<style>
	@keyframes modalIn {
		from {
			opacity: 0;
			transform: scale(0.95) translateY(4px);
		}
		to {
			opacity: 1;
			transform: scale(1) translateY(0);
		}
	}
</style>
