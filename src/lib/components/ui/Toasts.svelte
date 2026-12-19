<script lang="ts">
	import { onDestroy } from 'svelte';
	import { AlertTriangle, CheckCircle2, Info, X, XCircle } from 'lucide-svelte';
	import { useTranslation } from '$lib/i18n/useTranslation.svelte';

	const { t } = useTranslation();
	type Level = 'info' | 'success' | 'warning' | 'error';
	type ToastAction = { label: string; run: () => void };
	interface ToastItem {
		id: number;
		message: string;
		level: Level;
		action?: ToastAction;
		leaving: boolean;
		paused: boolean;
		remaining: number;
		startedAt: number;
		timer?: ReturnType<typeof setTimeout>;
	}

	const DURATIONS: Record<Level, number> = { info: 4500, success: 4500, warning: 6500, error: 8500 };
	const MAX_VISIBLE = 4;
	let items = $state<ToastItem[]>([]);
	let nextId = 1;

	const styles: Record<Level, { icon: typeof Info; iconClass: string; barClass: string }> = {
		info: { icon: Info, iconClass: 'text-info', barClass: 'bg-info' },
		success: { icon: CheckCircle2, iconClass: 'text-success', barClass: 'bg-success' },
		warning: { icon: AlertTriangle, iconClass: 'text-warning', barClass: 'bg-warning' },
		error: { icon: XCircle, iconClass: 'text-danger', barClass: 'bg-danger' }
	};

	function motionOff() {
		const root = document.documentElement;
		if (root.classList.contains('force-ui-motion')) return false;
		return root.classList.contains('no-ui-motion') || root.classList.contains('no-anim')
			|| window.matchMedia('(prefers-reduced-motion: reduce)').matches;
	}

	function schedule(item: ToastItem) {
		clearTimeout(item.timer);
		item.startedAt = Date.now();
		item.timer = setTimeout(() => dismiss(item.id), item.remaining);
	}

	function pause(item: ToastItem) {
		if (item.leaving || item.paused) return;
		item.paused = true;
		clearTimeout(item.timer);
		item.remaining = Math.max(600, item.remaining - (Date.now() - item.startedAt));
	}

	function resume(item: ToastItem) {
		if (item.leaving || !item.paused) return;
		item.paused = false;
		schedule(item);
	}

	function dismiss(id: number) {
		const item = items.find((entry) => entry.id === id);
		if (!item || item.leaving) return;
		clearTimeout(item.timer);
		item.leaving = true;
		setTimeout(() => { items = items.filter((entry) => entry.id !== id); }, motionOff() ? 0 : 190);
	}

	export function push(message: string, level: Level = 'info', action?: ToastAction) {
		if (!message) return;
		const existing = items.find((entry) => !entry.leaving && entry.message === message && entry.level === level && !entry.action && !action);
		if (existing) {
			existing.remaining = DURATIONS[level];
			if (!existing.paused) schedule(existing);
			return;
		}
		const item: ToastItem = {
			id: nextId++, message, level, action,
			leaving: false, paused: false, remaining: DURATIONS[level], startedAt: Date.now()
		};
		items = [...items, item];
		const overflow = items.filter((entry) => !entry.leaving).slice(0, -MAX_VISIBLE);
		for (const stale of overflow) dismiss(stale.id);
		schedule(item);
	}

	onDestroy(() => { for (const item of items) clearTimeout(item.timer); });
</script>

{#if items.length}
	<div class="pointer-events-none fixed bottom-5 right-5 z-[1300] flex w-[min(400px,calc(100vw-2.5rem))] flex-col gap-2.5" aria-live="off">
		{#each items as item (item.id)}
			{@const Icon = styles[item.level].icon}
			<div
				class="lux-toast pointer-events-auto relative flex items-start gap-3 overflow-hidden rounded-2xl border border-fg/[0.11] bg-bg-elevated py-3 pl-4 pr-2 shadow-[0_16px_44px_rgb(0_0_0/0.5)]"
				class:lux-toast-leaving={item.leaving}
				role={item.level === 'error' || item.level === 'warning' ? 'alert' : 'status'}
				aria-live={item.level === 'error' ? 'assertive' : 'polite'}
				onmouseenter={() => pause(item)}
				onmouseleave={() => resume(item)}
				onfocusin={() => pause(item)}
				onfocusout={() => resume(item)}
			>
				<span class="absolute inset-y-0 left-0 w-1 {styles[item.level].barClass}" aria-hidden="true"></span>
				<Icon class="mt-0.5 h-5 w-5 shrink-0 {styles[item.level].iconClass}" aria-hidden="true" />
				<div class="min-w-0 flex-1">
					<p class="break-words text-[13.5px] font-medium leading-5 text-fg">{item.message}</p>
					{#if item.action}
						<button
							type="button"
							class="mt-2 inline-flex min-h-10 cursor-pointer items-center rounded-[10px] border border-brand-500/40 bg-brand-500/10 px-4 text-[13px] font-semibold text-brand-400 transition-[background-color,border-color,transform] duration-[160ms] ease-out hover:bg-brand-500/[0.18] active:scale-[0.98] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 motion-reduce:transition-none"
							onclick={() => { item.action?.run(); dismiss(item.id); }}
						>{item.action.label}</button>
					{/if}
				</div>
				<button
					type="button"
					aria-label={t('common.close')}
					class="grid h-10 w-10 shrink-0 cursor-pointer place-items-center rounded-full text-fg-muted transition-[background-color,color,transform] duration-[160ms] ease-out hover:bg-fg/[0.1] hover:text-fg active:scale-95 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 motion-reduce:transition-none"
					onclick={() => dismiss(item.id)}
				>
					<X size={17} />
				</button>
			</div>
		{/each}
	</div>
{/if}

<style>
	.lux-toast { animation: lux-toast-in 240ms cubic-bezier(0.16, 1, 0.3, 1) both; will-change: transform, opacity; }
	.lux-toast-leaving { animation: lux-toast-out 190ms ease-out both; }
	@keyframes lux-toast-in {
		from { opacity: 0; transform: translate3d(20px, 6px, 0) scale(0.98); }
		to { opacity: 1; transform: translate3d(0, 0, 0) scale(1); }
	}
	@keyframes lux-toast-out {
		from { opacity: 1; transform: translate3d(0, 0, 0) scale(1); }
		to { opacity: 0; transform: translate3d(16px, 0, 0) scale(0.98); }
	}
	:global(html.no-ui-motion) .lux-toast,
	:global(html.no-anim) .lux-toast { animation: none; }
	@media (prefers-reduced-motion: reduce) {
		:global(html:not(.force-ui-motion)) .lux-toast { animation: none; }
	}
</style>
