<script lang="ts">
	import { AlertTriangle, CheckCircle2, Info, X, XCircle } from 'lucide-svelte';
	import { useTranslation } from '$lib/i18n/useTranslation.svelte';

	const { t } = useTranslation();

	interface Props {
		message: string;
		type?: 'success' | 'error' | 'info' | 'warning';
		duration?: number;
		onClose?: () => void;
	}

	let { message, type = 'info', duration = 3000, onClose }: Props = $props();
	let visible = $state(true);
	let leaving = $state(false);

	const styles: Record<NonNullable<Props['type']>, { icon: typeof Info; iconClass: string; barClass: string }> = {
		success: { icon: CheckCircle2, iconClass: 'text-success', barClass: 'bg-success' },
		error: { icon: XCircle, iconClass: 'text-danger', barClass: 'bg-danger' },
		info: { icon: Info, iconClass: 'text-info', barClass: 'bg-info' },
		warning: { icon: AlertTriangle, iconClass: 'text-warning', barClass: 'bg-warning' }
	};

	function dismiss() {
		if (leaving) return;
		leaving = true;
		const root = document.documentElement;
		const motionOff = !root.classList.contains('force-ui-motion')
			&& (root.classList.contains('no-ui-motion') || root.classList.contains('no-anim')
				|| window.matchMedia('(prefers-reduced-motion: reduce)').matches);
		setTimeout(() => { visible = false; onClose?.(); }, motionOff ? 0 : 190);
	}

	$effect(() => {
		if (duration <= 0) return;
		const id = setTimeout(dismiss, duration);
		return () => clearTimeout(id);
	});
</script>

{#if visible}
	{@const Icon = styles[type].icon}
	<div
		class="lux-toast-single fixed bottom-5 right-5 z-[1300] flex w-[min(400px,calc(100vw-2.5rem))] items-start gap-3 overflow-hidden rounded-2xl border border-fg/[0.11] bg-bg-elevated py-3 pl-4 pr-2 shadow-[0_16px_44px_rgb(0_0_0/0.5)]"
		class:lux-toast-single-leaving={leaving}
		role={type === 'error' || type === 'warning' ? 'alert' : 'status'}
		aria-live={type === 'error' ? 'assertive' : 'polite'}
	>
		<span class="absolute inset-y-0 left-0 w-1 {styles[type].barClass}" aria-hidden="true"></span>
		<Icon class="mt-0.5 h-5 w-5 shrink-0 {styles[type].iconClass}" aria-hidden="true" />
		<p class="min-w-0 flex-1 break-words text-[13.5px] font-medium leading-5 text-fg">{message}</p>
		<button
			type="button"
			aria-label={t('common.close')}
			class="grid h-10 w-10 shrink-0 cursor-pointer place-items-center rounded-full text-fg-muted transition-[background-color,color,transform] duration-[160ms] ease-out hover:bg-fg/[0.1] hover:text-fg active:scale-95 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 motion-reduce:transition-none"
			onclick={dismiss}
		>
			<X size={17} />
		</button>
	</div>
{/if}

<style>
	.lux-toast-single { animation: lux-toast-single-in 240ms cubic-bezier(0.16, 1, 0.3, 1) both; will-change: transform, opacity; }
	.lux-toast-single-leaving { animation: lux-toast-single-out 190ms ease-out both; }
	@keyframes lux-toast-single-in {
		from { opacity: 0; transform: translate3d(20px, 6px, 0) scale(0.98); }
		to { opacity: 1; transform: translate3d(0, 0, 0) scale(1); }
	}
	@keyframes lux-toast-single-out {
		from { opacity: 1; transform: translate3d(0, 0, 0) scale(1); }
		to { opacity: 0; transform: translate3d(16px, 0, 0) scale(0.98); }
	}
	:global(html.no-ui-motion) .lux-toast-single,
	:global(html.no-anim) .lux-toast-single { animation: none; }
	@media (prefers-reduced-motion: reduce) {
		:global(html:not(.force-ui-motion)) .lux-toast-single { animation: none; }
	}
</style>
