<script lang="ts">
    import { button as launcherButton } from "$lib/components/ui/button";
    import { onMount, tick } from "svelte";
    import { Portal } from 'bits-ui';
    import { ChevronDown, Check, type Icon } from "lucide-svelte";
    let { value = $bindable(""), options, label, icon: IconComponent, disabled = false, size = "sm", onchange }: { value?: string; options: {value: string; label: string}[]; label: string; icon?: typeof Icon; disabled?: boolean; size?: "sm" | "md"; onchange?: (value:string)=>void } = $props();
    let open = $state(false);
    let root: HTMLDivElement;
    let button: HTMLButtonElement;
    let popup: HTMLDivElement;
    let portalTarget = $state<string | HTMLElement>('body');
    let supportsPopover = $state(false);
    let placement = $state({ left: 0, top: 0, width: 240, height: 256 });
    const selected = $derived(options.find(option => option.value === value)?.label || label);
    function choose(next: string) { if (disabled) return; value = next; onchange?.(next); open = false; button.focus(); }
    $effect(() => {
        if (!open) { popup?.hidePopover?.(); return; }
        void tick().then(() => {
            if (!open) return;
            const rect = button.getBoundingClientRect();
            const width = Math.min(Math.max(rect.width, 280), window.innerWidth - 24);
            const below = window.innerHeight - rect.bottom - 16;
            const above = rect.top - 16;
            const useBelow = below >= 256 || below >= above;
            const height = Math.max(48, Math.min(256, useBelow ? below : above));
            placement = { left: Math.max(12, Math.min(rect.left, window.innerWidth - width - 12)), top: useBelow ? rect.bottom + 8 : Math.max(12, rect.top - height - 8), width, height };
            popup.showPopover?.();
            (popup.querySelector<HTMLElement>('[role="option"][aria-selected="true"]') || popup.querySelector<HTMLElement>('[role="option"]'))?.focus({ preventScroll: true });
        });
    });
    function listKey(event: KeyboardEvent) {
        if (event.key === "Escape") { event.preventDefault(); open = false; button.focus(); return; }
        if (!["ArrowDown", "ArrowUp", "Home", "End"].includes(event.key)) return;
        event.preventDefault();
        const items = Array.from(popup.querySelectorAll<HTMLButtonElement>('[role="option"]'));
        if (!items.length) return;
        const index = items.findIndex(item => item === document.activeElement);
        const next = event.key === "Home" ? 0 : event.key === "End" ? items.length - 1 : (index + (event.key === "ArrowDown" ? 1 : -1) + items.length) % items.length;
        items[next]?.focus();
    }
    onMount(() => {
        supportsPopover = typeof HTMLElement.prototype.showPopover === 'function';
        portalTarget = root.closest<HTMLElement>('[role="dialog"]') || document.body;
        const inside = (node: Element | undefined, target: EventTarget | null) => node != null && target instanceof Node && node.contains(target);
        const outside = (event: PointerEvent) => { if (!inside(root, event.target) && !inside(popup, event.target)) open = false; };
        const reposition = (event: Event) => { if (!inside(popup, event.target)) open = false; };
        document.addEventListener("pointerdown", outside);
        window.addEventListener('resize', reposition);
        window.addEventListener('scroll', reposition, true);
        return () => { document.removeEventListener("pointerdown", outside); window.removeEventListener('resize', reposition); window.removeEventListener('scroll', reposition, true); };
    });
</script>
<div class="relative min-w-24" bind:this={root}>
    <button bind:this={button} type="button" {disabled} class={launcherButton({ variant: "secondary", size, class: "glass-select-trigger w-full justify-between text-left" })} aria-label={label} aria-haspopup="listbox" aria-expanded={open} onclick={() => open = !open} onkeydown={(event) => {
        if (event.key === "Escape") open = false;
        if (event.key === "ArrowDown" || event.key === "ArrowUp") { event.preventDefault(); const index = options.findIndex(option => option.value === value); const next = (index + (event.key === "ArrowDown" ? 1 : -1) + options.length) % options.length; if (options[next]) choose(options[next].value); }
    }}>{#if IconComponent}<IconComponent class="h-4 w-4 shrink-0 text-brand-400" />{/if}<span class="min-w-0 flex-1 truncate">{selected}</span><ChevronDown class="h-[17px] w-[17px] shrink-0 text-fg-muted transition-transform duration-[180ms] ease-out motion-reduce:transition-none {open ? 'rotate-180' : ''}" /></button>
    <Portal to={portalTarget}>
        <div bind:this={popup} popover={supportsPopover ? 'auto' : undefined} role="listbox" aria-label={label} tabindex="-1" style:display={!open ? 'none' : undefined} style:left={`${placement.left}px`} style:top={`${placement.top}px`} style:width={`${placement.width}px`} style:max-height={`${placement.height}px`} class="glass-select-popup fixed z-[1200] m-0 overflow-y-auto rounded-xl border border-fg/[0.08] bg-bg-elevated p-1.5 shadow-elevated custom-scrollbar" onkeydown={listKey} ontoggle={event => { if ((event as ToggleEvent).newState === 'closed') open = false; }}>
            {#if open}
            {#each options as option}
                <button type="button" role="option" {disabled} aria-selected={value === option.value} class={launcherButton({ variant: value === option.value ? "ghostBrand" : "ghost", size: "sm", class: "h-auto min-h-10 w-full justify-between px-3.5 py-2 text-left text-[13px] rounded-lg" })} onclick={() => choose(option.value)}><span class="min-w-0 break-words leading-5">{option.label}</span>{#if value === option.value}<Check class="h-4 w-4 shrink-0" />{/if}</button>
            {/each}
            {/if}
        </div>
    </Portal>
</div>

<style>
    .glass-select-popup { transform-origin: top center; will-change: transform, opacity; }
    .glass-select-popup:popover-open { animation: select-reveal 190ms cubic-bezier(0.16,1,0.3,1) both; }
    @keyframes select-reveal { from { opacity:0; transform: translate3d(0,-4px,0) scale(0.99); } to { opacity:1; transform: translate3d(0,0,0) scale(1); } }
    :global(.no-ui-motion) .glass-select-popup,:global(.no-anim) .glass-select-popup { animation:none; }
    @media(prefers-reduced-motion:reduce) { :global(html:not(.force-ui-motion)) .glass-select-popup { animation:none; } }
</style>
