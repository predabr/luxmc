<script lang="ts">
import { translateUi as uiText, currentUiLocale } from "$lib/i18n/useTranslation.svelte";
    import { focusTrap } from "$lib/utils/focusTrap";
    import { portal } from "$lib/actions/portal";
    import { button } from "$lib/components/ui/button";
    import LazyImage from "$lib/components/ui/LazyImage.svelte";
    import SourceBadge from "./SourceBadge.svelte";
    import { PackagePlus, Download, Loader2, X, Cpu, Check, FolderCheck } from "lucide-svelte";
    import type { ModSearchResultItem } from "$lib/api";
    let { modpack, instanceName = $bindable(""), ramMb = $bindable(0), isInstalling = false, queueMode = false, progressText = "", progressPercent = 0, onConfirm, onClose, onCancel, cancelling = false }: {
        modpack: ModSearchResultItem; instanceName?: string; ramMb?: number; isInstalling?: boolean; queueMode?: boolean; progressText?: string; progressPercent?: number; onConfirm: () => void; onClose: () => void; onCancel: () => void; cancelling?: boolean;
    } = $props();
    const percent = $derived(Math.max(0, Math.min(100, progressPercent)));
    const indeterminate = $derived(progressPercent < 0);
    const status = $derived(progressText.toLowerCase());
    const stage = $derived(/finaliz|conclu|verific|conferindo|registrando/.test(status) ? 3 : /mods|extraindo|instalando|configurando/.test(status) && !/buscando/.test(status) ? 2 : /baixando pacote|download|baixando arquivo/.test(status) ? 1 : 0);
    const stages = $derived([{ label: uiText("ui.edbadf0d55e84195"), icon: PackagePlus }, { label: uiText("ui.d7e616e73950c566"), icon: Download }, { label: uiText("ui.a52fd8beef3c087f"), icon: FolderCheck }, { label: uiText("ui.80a5037a33b80200"), icon: Check }]);
    let closing = $state(false);
    function requestClose() {
        if (closing || isInstalling) return;
        closing = true;
        const reduced = typeof matchMedia !== "undefined" && matchMedia("(prefers-reduced-motion: reduce)").matches;
        setTimeout(onClose, reduced ? 0 : 150);
    }
    const downloads = $derived(new Intl.NumberFormat(currentUiLocale(), { notation: "compact" }).format(modpack.downloads));
    const loaders = $derived(modpack.categories.filter((c) => ["fabric", "forge", "neoforge", "quilt"].includes(c.toLowerCase())));
    const gameVersions = $derived((modpack.versions ?? []).slice(0, 4));
    const ramOptions = [0, 4096, 6144, 8192, 12288];
</script>

<div use:portal class="modal-backdrop fixed inset-0 z-[999999] flex items-center justify-center bg-bg-overlay/90 p-4 {closing ? 'modal-closing' : ''}" >
    <button type="button" class="absolute inset-0 cursor-default" tabindex="-1" aria-label={uiText("ui.2de7443df5f6a877")} disabled={isInstalling} onclick={requestClose}></button>
    <div role="dialog" aria-modal="true" aria-label={queueMode ? uiText("workshop.enqueue") : uiText("ui.ae9010b55c74629b")} tabindex="-1" use:focusTrap class="modal-panel relative flex max-h-[calc(100dvh-2rem)] w-full max-w-2xl flex-col overflow-hidden font-sans rounded-3xl border border-border-strong installer-surface shadow-elevated" onkeydown={(event) => { if (event.key === "Escape" && !isInstalling) { event.stopPropagation(); requestClose(); } }}>
        <header class="relative shrink-0 overflow-hidden border-b border-border installer-surface-subtle p-6 sm:p-7">

            <div class="relative flex items-start gap-4">
                <div class="h-24 w-24 shrink-0 rounded-[20px] border border-border-strong installer-surface-subtle p-1.5"><div class="h-full w-full overflow-hidden rounded-[14px] border border-fg/10 installer-surface"><LazyImage src={modpack.iconUrl || '/grass_block.png'} alt="" loading="eager" class="object-cover" /></div></div>
                <div class="min-w-0 flex-1"><div class="mb-2 flex items-center gap-2"><SourceBadge source={modpack.source} /><span class="text-[10px] font-semibold uppercase tracking-widest text-brand-400">{uiText("ui.456abc53629fc5af")}</span></div><h2 class="text-2xl font-semibold leading-tight text-fg break-words">{modpack.title}</h2><p class="mt-1.5 text-[13px] text-fg-muted">{modpack.author || modpack.slug} · {downloads} {uiText("ui.4eed41d911d75723")}</p></div>
                {#if !isInstalling}<button type="button" class={button({ variant: 'ghost', size: 'icon', class: 'h-11 w-11 shrink-0' })} aria-label={uiText("ui.2de7443df5f6a877")} onclick={requestClose}><X class="h-6 w-6" /></button>{/if}
            </div>
            <p class="relative mt-4 line-clamp-2 text-[13px] leading-relaxed text-fg-muted">{modpack.description}</p>
            {#if loaders.length > 0 || gameVersions.length > 0}
                <div class="relative mt-4 flex flex-wrap items-center gap-2">
                    {#each loaders as loader (loader)}<span class="rounded-lg border border-brand-400/30 bg-brand-500/10 px-2.5 py-1 text-[11px] font-bold capitalize text-brand-400" title={uiText("ui.321385b0db5420d2")}>{loader}</span>{/each}
                    {#each gameVersions as version (version)}<span class="rounded-lg border border-fg/10 installer-surface px-2.5 py-1 font-mono text-[11px] font-semibold text-fg/75" title={uiText("ui.ca1f6b638d8a298d")}>{version}</span>{/each}
                </div>
            {/if}
        </header>
        <div class="min-h-0 flex-1 overflow-y-auto overscroll-contain custom-scrollbar p-6 sm:p-7 space-y-6">
            {#if !isInstalling}
                <div><h3 class="text-lg font-semibold text-fg">{uiText("ui.d271c5645474da6d")}</h3><p class="mt-1.5 text-[13px] text-fg-muted">{uiText("ui.dd01b055a7d23328")}</p></div>
                <label class="block space-y-2.5 text-[13px] font-semibold text-fg" for="modpack-inst-name"><span>{uiText("instances.namePlaceholder")}</span><input id="modpack-inst-name" type="text" bind:value={instanceName} placeholder={modpack.title} class="h-12 w-full rounded-xl border border-border-strong installer-surface-subtle px-4 text-[15px] text-fg transition-colors duration-150 motion-reduce:transition-none hover:border-fg/25 focus:border-brand-400 focus:outline-none focus:ring-2 focus:ring-brand-400/40" /></label>
                <div class="space-y-5 rounded-2xl border border-border installer-surface-subtle p-5"><div class="flex items-center gap-3"><Cpu class="h-6 w-6 shrink-0 text-brand-400" /><div class="flex-1"><label for="modpack-ram" class="text-sm font-semibold text-fg">{uiText("ui.27d363405331c831")}</label><p class="mt-1 text-[13px] text-fg-muted">{uiText("ui.7e24067202e46e23")}</p></div><output for="modpack-ram" class="text-xl font-bold tabular-nums text-brand-400">{#if ramMb === 0}<span class="text-sm">Auto</span>{:else}{ramMb / 1024} <span class="text-xs">GB</span>{/if}</output></div>
                    <div>
                        <input id="modpack-ram" type="range" min="1024" max="16384" step="512" value={ramMb === 0 ? 1024 : ramMb} oninput={(event) => ramMb = Number((event.currentTarget as HTMLInputElement).value)} aria-valuetext={ramMb === 0 ? "Auto" : `${ramMb / 1024} GB`} class="ram-slider w-full cursor-pointer" />
                        <div class="mt-1.5 flex items-center justify-between text-[11px] font-semibold tabular-nums text-fg-muted" aria-hidden="true"><span>1 GB</span><span>16 GB</span></div>
                    </div>
                    <div class="flex flex-wrap items-center gap-2" role="group" aria-label={uiText("ui.27d363405331c831")}>{#each ramOptions as value (value)}<button type="button" aria-pressed={ramMb === value} class="ram-chip h-11 min-w-[76px] rounded-xl px-5 text-sm font-semibold" onclick={() => ramMb = value}>{value === 0 ? "Auto" : `${value / 1024} GB`}</button>{/each}<span class="ml-auto text-[11px] text-fg-muted">{ramMb === 0 ? uiText("modDetail.ramAutoHint") : uiText("ui.3410fe309bb2f912")}</span></div>
                </div>
            {:else}
                <div class="flex flex-wrap items-center gap-3 text-[13px] text-fg-muted"><span class="font-semibold text-fg">{instanceName}</span><span class="ml-auto flex items-center gap-2"><Cpu class="h-4 w-4" />{ramMb === 0 ? "Auto" : `${ramMb / 1024} GB`} {uiText("ui.48e64b8ad7aed3b9")}</span></div>
                <ol class="grid grid-cols-4 gap-2.5" aria-label={uiText("ui.19108679a75dbdf5")}>{#each stages as step, index}<li class="flex flex-col items-center gap-2.5 text-center text-[11px] font-semibold leading-tight {index <= stage ? 'text-brand-400' : 'text-fg-subtle'}"><span class="flex h-11 w-11 items-center justify-center rounded-xl border transition-colors duration-300 motion-reduce:transition-none {index <= stage ? 'border-brand-500/30 bg-brand-500/10' : 'border-border installer-surface-subtle'}">{#if index < stage}<Check class="h-5 w-5" />{:else if index === stage}<Loader2 class="h-5 w-5 animate-spin motion-reduce:animate-none" />{:else}<step.icon class="h-5 w-5" />{/if}</span>{step.label}</li>{/each}</ol>
                <div class="space-y-4 rounded-2xl border border-brand-500/20 bg-brand-500/5 p-6"><div class="flex items-center justify-between gap-3"><h3 class="text-base font-semibold text-fg">{cancelling ? uiText("ui.6ae6319c82afbb57") : stages[stage].label}</h3>{#if !indeterminate}<span class="text-xl font-bold tabular-nums text-brand-400">{Math.round(percent)}%</span>{/if}</div><div role="progressbar" aria-label={uiText("ui.84fb8a36577543fb")} aria-valuemin="0" aria-valuemax="100" aria-valuenow={indeterminate ? undefined : percent} class="h-3 overflow-hidden rounded-full bg-fg/10"><div class="installer-progress-fill h-full rounded-full bg-brand-500 transition-[width] duration-500 ease-out motion-reduce:transition-none {indeterminate ? 'animate-pulse motion-reduce:animate-none' : ''}" style:width={indeterminate ? '100%' : `${percent}%`}></div></div><p class="break-words text-[13px] leading-relaxed text-fg-muted" role="status">{progressText || uiText("ui.27fb477239f6b217")}</p></div>
            {/if}
        </div>
        <footer class="shrink-0 flex flex-wrap items-center justify-between gap-3 border-t border-border installer-surface-subtle px-6 py-5"><button type="button" class={button({ variant: 'secondary', size: 'lg', class: 'h-12 px-6 text-sm rounded-xl' })} disabled={isInstalling && cancelling} onclick={isInstalling ? onCancel : requestClose}>{cancelling ? uiText("ui.6ae6319c82afbb57") : isInstalling ? uiText("ui.bf526874f31d132e") : uiText("common.cancel")}</button>{#if !isInstalling}<button type="button" class={button({ variant: 'primary', size: 'xl', class: 'h-12 min-w-52 px-7 text-[15px] rounded-xl' })} disabled={!instanceName.trim()} onclick={onConfirm}><Download class="h-5 w-5" />{queueMode ? uiText("workshop.enqueue") : uiText("ui.ae9010b55c74629b")}</button>{:else}<span class="flex items-center gap-2.5 text-sm font-semibold text-fg-muted"><Loader2 class="h-5 w-5 animate-spin motion-reduce:animate-none" />{cancelling ? uiText("ui.6ae6319c82afbb57") : uiText("ui.e767cd8c5098119b")}</span>{/if}</footer>
    </div>
</div>

<style>
    .modal-backdrop { animation: detail-backdrop-in 160ms ease-out; }
    .modal-panel { animation: detail-panel-in 180ms cubic-bezier(0.22, 1, 0.36, 1); }
    .modal-closing .modal-backdrop, .modal-closing.modal-backdrop { animation: detail-backdrop-out 150ms ease-in forwards; }
    .modal-closing .modal-panel { animation: detail-panel-out 150ms ease-in forwards; }
    @keyframes detail-backdrop-in { from { opacity: 0; } to { opacity: 1; } }
    @keyframes detail-backdrop-out { from { opacity: 1; } to { opacity: 0; } }
    @keyframes detail-panel-in { from { opacity: 0; transform: translateY(8px) scale(0.97); } to { opacity: 1; transform: translateY(0) scale(1); } }
    @keyframes detail-panel-out { from { opacity: 1; transform: translateY(0) scale(1); } to { opacity: 0; transform: translateY(6px) scale(0.97); } }
    .installer-surface { background-color: rgb(var(--bg-elevated)); }
    .installer-surface-subtle { background-color: rgb(var(--bg-subtle)); }
    .ram-chip {
        border: 1px solid rgb(var(--fg) / .12);
        background-color: rgb(var(--fg) / .05);
        color: rgb(var(--fg) / .78);
        cursor: pointer;
        transition: background-color 150ms ease, border-color 150ms ease, color 150ms ease, transform 150ms ease;
    }
    .ram-chip:hover { background-color: rgb(var(--fg) / .1); color: rgb(var(--fg)); }
    .ram-chip[aria-pressed="true"] {
        background-color: rgb(var(--brand-500));
        border-color: rgb(var(--brand-400));
        color: rgb(var(--brand-foreground));
        font-weight: 700;
        box-shadow: 0 6px 16px -8px rgb(var(--brand-500) / .7);
    }
    .ram-chip:focus-visible { outline: 2px solid rgb(var(--brand-action)); outline-offset: 2px; }
    .ram-chip:active { transform: scale(.98); }
    .ram-slider { appearance: none; -webkit-appearance: none; height: 28px; background: transparent; }
    .ram-slider::-webkit-slider-runnable-track { height: 8px; border-radius: 999px; background: rgb(var(--fg) / .14); border: 1px solid rgb(var(--fg) / .08); }
    .ram-slider::-webkit-slider-thumb {
        -webkit-appearance: none; appearance: none;
        width: 22px; height: 22px; margin-top: -8px; border-radius: 999px;
        background: rgb(var(--brand-400)); border: 2px solid rgb(var(--brand-foreground) / .55);
        box-shadow: 0 2px 8px rgb(0 0 0 / .45);
        transition: transform 150ms ease, background-color 150ms ease;
    }
    .ram-slider:hover::-webkit-slider-thumb, .ram-slider:focus-visible::-webkit-slider-thumb { background: rgb(var(--brand-300)); transform: scale(1.1); }
    .ram-slider::-moz-range-track { height: 8px; border-radius: 999px; background: rgb(var(--fg) / .14); border: 1px solid rgb(var(--fg) / .08); }
    .ram-slider::-moz-range-thumb { width: 18px; height: 18px; border-radius: 999px; background: rgb(var(--brand-400)); border: 2px solid rgb(var(--brand-foreground) / .55); box-shadow: 0 2px 8px rgb(0 0 0 / .45); }
    .ram-slider:focus-visible { outline: 2px solid rgb(var(--brand-action)); outline-offset: 2px; border-radius: 999px; }
    @media (prefers-reduced-motion: reduce) {
        .modal-backdrop, .modal-panel, .modal-closing .modal-backdrop, .modal-closing.modal-backdrop, .modal-closing .modal-panel { animation: none; }
        .ram-chip, .ram-slider::-webkit-slider-thumb { transition: none; }
        .ram-chip:active { transform: none; }
    }
</style>
