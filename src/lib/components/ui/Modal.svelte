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
		footer?: Snippet;
	}

	let { isOpen, onClose, title, maxWidth = 'max-w-md', showClose = true, children, footer }: Props = $props();

	const titleId = $derived(`modal-title-${title.replace(/\s+/g, '-').toLowerCase()}`);
	let rendered = $state(false);
	let closing = $state(false);
	let backdropEl = $state<HTMLDivElement | null>(null);
	let pressedBackdrop = false;

	function motionOff() {
		if (typeof window === 'undefined') return true;
		const root = document.documentElement;
		if (root.classList.contains('force-ui-motion')) return false;
		return root.classList.contains('no-ui-motion') || root.classList.contains('no-anim')
			|| window.matchMedia('(prefers-reduced-motion: reduce)').matches;
	}

	$effect(() => {
		if (isOpen) {
			rendered = true;
			closing = false;
			return;
		}
		if (!rendered) return;
		closing = true;
		const id = setTimeout(() => { rendered = false; closing = false; }, motionOff() ? 0 : 180);
		return () => clearTimeout(id);
	});

	function isTopmost() {
		if (!backdropEl) return false;
		const dialogs = document.querySelectorAll('[role="dialog"]');
		return dialogs[dialogs.length - 1] === backdropEl;
	}

	function handleKeydown(e: KeyboardEvent) {
		if (!isOpen || closing || e.key !== 'Escape' || !isTopmost()) return;
		e.stopPropagation();
		onClose();
	}
</script>

<svelte:window onkeydown={handleKeydown} />

{#if rendered}
	<Portal to="body">
	<div
		bind:this={backdropEl}
		class="lux-modal-backdrop fixed inset-0 z-[1000] pointer-events-auto flex items-center justify-center bg-bg-overlay/75 p-4 backdrop-blur-md"
		class:lux-modal-closing={closing}
		role="dialog"
		use:focusTrap
		aria-modal="true"
		aria-labelledby={titleId}
		aria-hidden={closing || undefined}
		inert={closing}
		tabindex="-1"
		onpointerdown={(e) => { pressedBackdrop = e.target === e.currentTarget; }}
		onclick={(e) => { if (pressedBackdrop && e.target === e.currentTarget) onClose(); pressedBackdrop = false; }}
	>
		<div class="lux-modal-panel flex max-h-[calc(100dvh-2rem)] w-full flex-col overflow-hidden rounded-2xl border border-fg/[0.11] bg-bg-elevated shadow-[0_24px_70px_rgb(0_0_0/0.65)] {maxWidth}">
			<div class="flex shrink-0 items-center justify-between gap-4 border-b border-fg/[0.08] px-6 py-4">
				<h2 id={titleId} class="min-w-0 text-[17px] font-bold tracking-tight text-fg">{title}</h2>
				{#if showClose}
					<button
						type="button"
						aria-label={t("common.close")}
						onclick={onClose}
						class="grid h-10 w-10 shrink-0 cursor-pointer place-items-center rounded-full border border-fg/[0.1] bg-bg-subtle/90 text-fg-muted transition-[background-color,border-color,color,transform] duration-[160ms] ease-out hover:border-fg/[0.2] hover:bg-fg/[0.14] hover:text-fg active:scale-95 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 focus-visible:ring-offset-2 focus-visible:ring-offset-bg-elevated motion-reduce:transition-none"
					>
						<X size={18} />
					</button>
				{/if}
			</div>
			<div class="min-h-0 overflow-y-auto p-6">
				{#if children}{@render children()}{/if}
			</div>
			{#if footer}
				<div class="lux-modal-footer flex shrink-0 flex-wrap items-center justify-end gap-3 border-t border-fg/[0.08] px-6 py-4">
					{@render footer()}
				</div>
			{/if}
		</div>
	</div>
	</Portal>
{/if}

<style>
	.lux-modal-backdrop { animation: lux-modal-fade-in 200ms ease-out both; }
	.lux-modal-panel { animation: lux-modal-panel-in 220ms cubic-bezier(0.16, 1, 0.3, 1) both; will-change: transform, opacity; }
	.lux-modal-closing { animation: lux-modal-fade-out 180ms ease-out both; pointer-events: none; }
	.lux-modal-closing .lux-modal-panel { animation: lux-modal-panel-out 180ms ease-out both; }
	.lux-modal-panel :global(.launcher-button:not(.w-8):not(.w-9):not(.rounded-full)) {
		min-height: 42px;
		padding-inline: max(1rem, 18px);
		font-size: 13.5px;
	}
	@keyframes lux-modal-fade-in { from { opacity: 0; } to { opacity: 1; } }
	@keyframes lux-modal-fade-out { from { opacity: 1; } to { opacity: 0; } }
	@keyframes lux-modal-panel-in {
		from { opacity: 0; transform: translate3d(0, 10px, 0) scale(0.97); }
		to { opacity: 1; transform: translate3d(0, 0, 0) scale(1); }
	}
	@keyframes lux-modal-panel-out {
		from { opacity: 1; transform: translate3d(0, 0, 0) scale(1); }
		to { opacity: 0; transform: translate3d(0, 6px, 0) scale(0.98); }
	}
	:global(html.no-ui-motion) .lux-modal-backdrop,
	:global(html.no-ui-motion) .lux-modal-panel,
	:global(html.no-anim) .lux-modal-backdrop,
	:global(html.no-anim) .lux-modal-panel { animation: none; }
	@media (prefers-reduced-motion: reduce) {
		:global(html:not(.force-ui-motion)) .lux-modal-backdrop,
		:global(html:not(.force-ui-motion)) .lux-modal-panel { animation: none; }
	}
</style>
