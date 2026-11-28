<script lang="ts">
    import { button as launcherButton } from "$lib/components/ui/button";
	import { onDestroy } from "svelte";
	import { SvelteSet } from "svelte/reactivity";
	import { CheckCircle2, AlertCircle, AlertTriangle, Info, X } from "lucide-svelte";
	import { useTranslation } from "$lib/i18n/useTranslation.svelte";

	const { t } = useTranslation();

	type Toast = {
		id: number;
		message: string;
		level: "info" | "success" | "warning" | "error";
		duration: number;
		action?: { label: string; run: () => void };
	};

	let toasts = $state<Toast[]>([]);
	let counter = 0;
	const dismissing = new SvelteSet<number>();
	const timers = new Map<number, ReturnType<typeof setTimeout>>();
	let destroyed = false;

	export function push(message: string, level: Toast["level"] = "info", action?: Toast["action"]) {
		if (destroyed || toasts.some(item => item.message === message && item.level === level && !dismissing.has(item.id))) return;
		if (toasts.length >= 20) {
            for (const item of toasts.slice(0, -15)) {
                clearTimeout(timers.get(item.id)); clearTimeout(timers.get(item.id + 0.5));
                timers.delete(item.id); timers.delete(item.id + 0.5); dismissing.delete(item.id);
            }
            toasts = toasts.slice(-15);
        }
		const id = ++counter;
		const duration = level === "error" || action ? 10000 : 4500;
		toasts = [...toasts, { id, message, level, duration, action }];
		const t1 = setTimeout(() => {
			timers.delete(id);
			if (!destroyed) dismiss(id);
		}, duration);
		timers.set(id, t1);
	}

	function tone(level: Toast["level"]) {
		switch (level) {
			case "success":
				return {
					accent: "rgb(var(--success))",
					bg: "rgb(var(--success) / 0.14)",
					border: "rgb(var(--success) / 0.3)",
					Icon: CheckCircle2
				};
			case "error":
				return {
					accent: "rgb(var(--danger))",
					bg: "rgb(var(--danger) / 0.14)",
					border: "rgb(var(--danger) / 0.32)",
					Icon: AlertCircle
				};
			case "warning":
				return {
					accent: "rgb(var(--warning))",
					bg: "rgb(var(--warning) / 0.14)",
					border: "rgb(var(--warning) / 0.3)",
					Icon: AlertTriangle
				};
			default:
				return {
					accent: "rgb(var(--brand-400))",
					bg: "rgb(var(--brand-500) / 0.14)",
					border: "rgb(var(--brand-400) / 0.3)",
					Icon: Info
				};
		}
	}

	function dismiss(id: number) {
		if (dismissing.has(id)) return;
		clearTimeout(timers.get(id));
		timers.delete(id);
		dismissing.add(id);
		const t2 = setTimeout(() => {
			timers.delete(id + 0.5);
			if (destroyed) return;
			toasts = toasts.filter((t) => t.id !== id);
			dismissing.delete(id);
		}, 180);
		timers.set(id + 0.5, t2);
	}

	onDestroy(() => {
		destroyed = true;
		timers.forEach((t) => clearTimeout(t));
		timers.clear();
	});
</script>

<div class="pointer-events-none fixed right-5 top-14 z-[1100] flex w-[min(390px,calc(100vw-32px))] flex-col gap-2.5">
    {#each toasts as item (item.id)}
        {@const cfg = tone(item.level)}
        <div
            class="lux-toast pointer-events-auto relative flex items-start gap-3 overflow-hidden rounded-xl border px-3.5 py-3 text-fg shadow-2xl {dismissing.has(item.id) ? 'leaving' : ''}"
            style:border-color={cfg.border}
            role={item.level === 'error' ? 'alert' : 'status'}
        >
            <div
                class="mt-0.5 grid h-8 w-8 shrink-0 place-items-center rounded-lg border"
                style:color={cfg.accent}
                style:background={cfg.bg}
                style:border-color={cfg.border}
            >
                <cfg.Icon class="h-4 w-4" />
            </div>
            <div class="min-w-0 flex-1 py-0.5">
                <p class="break-words text-[13px] font-medium leading-snug text-fg">{item.message}</p>
                {#if item.action}
                    <button
                        type="button"
                        class={launcherButton({ variant: 'ghostBrand', size: 'sm', class: 'mt-2 px-0' })}
                        onclick={() => { item.action?.run(); dismiss(item.id); }}
                    >
                        {item.action.label}
                    </button>
                {/if}
            </div>
            <button
                type="button"
                class="grid h-7 w-7 shrink-0 cursor-pointer place-items-center rounded-lg text-fg-muted transition-colors hover:bg-fg/10 hover:text-fg focus-visible:ring-2 focus-visible:ring-brand-400"
                onclick={() => dismiss(item.id)}
                aria-label={t('common.close')}
            >
                <X class="h-3.5 w-3.5" />
            </button>
            <span
                class="lux-toast-bar pointer-events-none absolute bottom-0 left-0 h-[2px] w-full origin-left opacity-80"
                style:background={cfg.accent}
                style:animation-duration={`${item.duration}ms`}
            ></span>
        </div>
    {/each}
</div>

<style>
    .lux-toast {
        background: rgb(var(--bg-elevated) / 0.96) !important;
        backdrop-filter: blur(22px) saturate(1.15);
        box-shadow: 0 14px 36px -10px rgb(0 0 0 / 0.55), inset 0 1px 0 rgb(var(--fg) / 0.06);
        animation: toast-in 200ms cubic-bezier(0.16, 1, 0.3, 1);
    }
    .lux-toast.leaving {
        opacity: 0;
        transform: translateX(18px) scale(0.98);
        transition: opacity 180ms ease, transform 180ms ease;
    }
    .lux-toast-bar {
        animation: toast-shrink linear forwards;
    }
    @keyframes toast-in {
        from { opacity: 0; transform: translateY(-8px) scale(0.97); }
        to { opacity: 1; transform: none; }
    }
    @keyframes toast-shrink {
        from { transform: scaleX(1); }
        to { transform: scaleX(0); }
    }
    @media (prefers-reduced-motion: reduce) {
        .lux-toast { animation: none; }
        .lux-toast.leaving { transition: none; }
        .lux-toast-bar { animation: none; }
    }
</style>
