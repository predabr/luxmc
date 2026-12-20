import { tick } from 'svelte';
import { settings } from '$lib/stores/settings.svelte';

export function pageMotion(node: HTMLElement, route: string) {
    node.dataset.motionScope = 'page';
    let frame = 0;
    let generation = 0;
    let activeAnimation: Animation | null = null;
    const reduced = matchMedia('(prefers-reduced-motion: reduce)');

    function cancel() {
        generation++;
        cancelAnimationFrame(frame);
        if (activeAnimation) {
            activeAnimation.cancel();
            activeAnimation = null;
        }
    }

    function enabled() {
        const root = document.documentElement;
        return root.classList.contains('settings-ready') && !document.hidden &&
            !root.classList.contains('no-ui-motion') && !root.classList.contains('no-anim') &&
            !root.classList.contains('perf-mode') && !root.classList.contains('resource-busy') &&
            !(reduced.matches && settings.value.respectReducedMotion !== false);
    }

    async function enter() {
        cancel();
        const current = generation;
        await tick();
        if (current !== generation || !node.isConnected || !enabled()) return;
        frame = requestAnimationFrame(() => {
            if (current !== generation || !node.isConnected || !enabled()) return;
            const expressive = settings.value.motionStyle !== 'subtle';
            const duration = settings.value.motionSpeed === 'fast' ? 115 : 180;
            const offset = expressive ? 6 : 3;
            const fromOpacity = expressive ? 0.7 : 0.88;
            // Pure GPU-composited transform + opacity on the single route container (zero layout thrash on Linux/Windows).
            const anim = node.animate(
                [
                    { opacity: fromOpacity, transform: `translate3d(0, ${offset}px, 0)` },
                    { opacity: 1, transform: 'translate3d(0, 0, 0)' }
                ],
                { duration, easing: 'cubic-bezier(0.16, 1, 0.3, 1)' }
            );
            anim.id = 'luxmc-page-entry';
            activeAnimation = anim;
            anim.onfinish = () => {
                if (activeAnimation === anim) activeAnimation = null;
                anim.cancel();
            };
        });
    }

    const ready = () => { void enter(); };
    const interrupt = () => { if (!enabled()) cancel(); };
    document.addEventListener('luxmc-settings-ready', ready);
    document.addEventListener('visibilitychange', interrupt);
    reduced.addEventListener('change', interrupt);
    void enter();

    return {
        update(next: string) { if (route !== next) { route = next; void enter(); } },
        destroy() {
            cancel();
            delete node.dataset.motionScope;
            document.removeEventListener('luxmc-settings-ready', ready);
            document.removeEventListener('visibilitychange', interrupt);
            reduced.removeEventListener('change', interrupt);
        }
    };
}
