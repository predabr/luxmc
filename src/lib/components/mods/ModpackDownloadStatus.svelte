<script lang="ts">
    import { modpackInstallation } from "$lib/stores/modpackInstallation.svelte";
    import { contentActivity } from '$lib/stores/contentActivity.svelte';
    import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
    import { goto } from '$app/navigation';
    import { Download, LoaderCircle, X, CheckCircle2, AlertCircle, Check, Clock3, Pause, ChevronDown, ChevronUp, Play, Trash2, ArrowUp } from "lucide-svelte";
    import { listenDownloadProgress } from "$lib/api";
    import { elapsedTime, installationProgressPercent, installationStep } from '$lib/utils/installProgress';
    import SnakeProgress from '$lib/components/downloads/SnakeProgress.svelte';
    import { button } from "$lib/components/ui/button";
    import { onMount } from 'svelte';

    let transferPercent = $state(-1);
    const task = $derived(modpackInstallation.state);

    onMount(() => {
        let disposed = false;
        let unlisten: (() => void) | undefined;
        void modpackInstallation.initialize().catch(() => {});
        void listenDownloadProgress(progress => {
            if (!task.busy || task.phase !== 'package' || task.percent >= 0 || !['downloading', 'done'].includes(progress.phase)) return;
            transferPercent = progress.totalBytes > 0
                ? Math.min(100, Math.round(progress.bytesDownloaded / progress.totalBytes * 100))
                : progress.total > 0 ? Math.min(100, Math.round(progress.completed / progress.total * 100)) : -1;
        }).then(stop => { if (disposed) stop(); else unlisten = stop; })
            .catch(error => console.error("modpack download progress listener failed", error));
        return () => { disposed = true; unlisten?.(); };
    });

    let now = $state(Date.now());
    const step = $derived(installationStep(task.phase, !!task.profileId && !task.busy && !task.error));
    const labels = $derived(['package', 'files', 'validation', 'ready'].map(key => uiText(`performanceUi.${key}`)));
    const expanded = $derived(modpackInstallation.panelExpanded);
    const percent = $derived(installationProgressPercent(task.phase, task.percent, transferPercent));
    const visualPercent = $derived(task.busy ? Math.max(percent, 3) : percent);

    $effect(() => {
        task.startedAt;
        transferPercent = -1;
    });

    $effect(() => {
        if (!task.busy) return;
        now = Date.now();
        const timer = setInterval(() => now = Date.now(), 1000);
        return () => clearInterval(timer);
    });
</script>

{#if !contentActivity.updateProfileId && (task.item || modpackInstallation.jobs.length)}
    <aside
        aria-label={uiText('workshop.queue')}
        data-installation-status
        data-expanded={expanded}
        data-done={!task.busy && !!task.profileId && !task.error}
        class="install-card max-h-[min(76vh,36rem)] w-full overflow-y-auto rounded-2xl border border-fg/14 text-fg shadow-2xl custom-scrollbar"
    >
        <button
            type="button"
            class="flex w-full cursor-pointer items-center gap-3.5 px-4 py-3.5 text-left transition-colors hover:bg-fg/[0.03]"
            onclick={() => modpackInstallation.togglePanel()}
            aria-expanded={expanded}
        >
            <div class="grid h-11 w-11 shrink-0 place-items-center overflow-hidden rounded-xl border border-fg/12 bg-fg/[0.04] transition-all duration-300 {task.busy ? '' : task.error ? 'bg-danger/10 border-danger/20' : 'bg-success/10 border-success/20'}">
                {#if task.busy}
                    <LoaderCircle class="h-5 w-5 animate-spin text-brand-400 motion-reduce:animate-none" />
                {:else if task.error}
                    <X class="h-5 w-5 text-danger" />
                {:else if task.item?.iconUrl}
                    <img src={task.item.iconUrl} alt="" class="h-full w-full object-cover" />
                {:else}
                    <CheckCircle2 class="h-5 w-5 text-success" />
                {/if}
            </div>
            <div class="min-w-0 flex-1">
                <div class="flex items-center gap-2">
                    <span class="inline-flex h-2 w-2 shrink-0 rounded-full {task.error ? 'bg-danger' : task.busy ? 'bg-brand-400 animate-pulse' : 'bg-success ring-4 ring-success/20'}"></span>
                    <span class="text-[10px] font-bold uppercase tracking-wider {task.error ? 'text-danger' : task.busy ? 'text-brand-400' : 'text-success'}">
                        {!task.item ? uiText('workshop.queue') : task.paused ? uiText('workshop.paused') : task.busy ? uiText('downloadsDesign.title') : task.error ? uiText('downloadsDesign.failed') : uiText('downloadsDesign.complete')}
                    </span>
                </div>
                <p class="mt-0.5 truncate text-sm font-bold text-fg">
                    {task.item ? task.name : uiText('workshop.queueCount', { count: modpackInstallation.jobs.length })}
                </p>
            </div>
            <div class="flex shrink-0 items-center gap-2">
                <span class="rounded-lg border border-brand-400/30 bg-brand-500/12 px-2.5 py-1 font-mono text-xs font-bold tabular-nums text-brand-300">
                    {percent}%
                </span>
                <span class="grid h-7 w-7 place-items-center rounded-lg text-fg-muted">
                    {#if expanded}
                        <ChevronDown class="h-4 w-4" />
                    {:else}
                        <ChevronUp class="h-4 w-4" />
                    {/if}
                </span>
            </div>
        </button>

        <div class="px-4 pb-3.5">
            <div class="{task.busy ? 'opacity-80' : 'opacity-70'} transition-opacity duration-300">
                <SnakeProgress
                    percent={visualPercent}
                    active={task.busy && !task.error}
                    error={!!task.error}
                    done={!task.busy && !!task.profileId && !task.error}
                    label={task.text || uiText('downloadsDesign.title')}
                />
            </div>

            <div class="mt-2.5 grid grid-cols-4 gap-1.5">
                {#each labels as label, index}
                    {@const done = index < step || (!task.busy && !!task.profileId && !task.error)}
                    {@const current = index === step && task.busy}
                    <div class="flex items-center justify-center gap-1 rounded-lg px-1.5 py-1.5 text-[10px] font-semibold transition-all duration-300 {done ? 'bg-success/10 text-success ring-1 ring-success/15' : current ? 'bg-brand-500/14 text-brand-300 ring-1 ring-brand-400/20' : 'text-fg-subtle/60 ring-1 ring-transparent'}">
                        {#if done}
                            <Check class="h-3 w-3 shrink-0" />
                        {:else if current}
                            <LoaderCircle class="h-3 w-3 shrink-0 animate-spin" />
                        {:else}
                            <span class="h-1.5 w-1.5 rounded-full bg-current opacity-40"></span>
                        {/if}
                        <span class="truncate">{label}</span>
                    </div>
                {/each}
            </div>
        </div>

        {#if expanded && task.item}
            <div class="space-y-4 border-t border-fg/[0.08] px-4 py-4 transition-colors duration-500 {task.busy ? '' : task.error ? 'bg-danger/[0.02]' : 'bg-success/[0.02]'}">
                <div class="flex items-start justify-between gap-3">
                    <p role="status" class="flex min-w-0 flex-1 items-start gap-2.5 text-xs leading-relaxed {task.busy ? 'text-fg-muted' : task.error ? 'text-danger' : 'text-success'}">
                        {#if task.busy}
                            <LoaderCircle class="mt-0.5 h-4 w-4 shrink-0 animate-spin text-brand-400 motion-reduce:animate-none" />
                        {:else if task.error}
                            <AlertCircle class="mt-0.5 h-5 w-5 shrink-0 text-danger" />
                        {:else}
                            <CheckCircle2 class="mt-0.5 h-5 w-5 shrink-0 text-success" />
                        {/if}
                        <span class="break-words">{task.error || task.text}</span>
                    </p>
                    {#if task.startedAt > 0}
                        <span class="inline-flex shrink-0 items-center gap-1 rounded-md border border-fg/10 bg-fg/[0.04] px-2.5 py-1 font-mono text-[10px] tabular-nums text-fg-muted">
                            <Clock3 class="h-3.5 w-3.5" />
                            {elapsedTime(task.startedAt, task.finishedAt || now)}
                        </span>
                    {/if}
                </div>

                {#if task.busy}
                    <p class="text-[11px] text-fg-subtle">{uiText('downloadsDesign.navigate')}</p>
                    <div class="grid grid-cols-2 gap-2">
                        {#if modpackInstallation.jobs.length}
                            <button
                                type="button"
                                class={button({ variant: 'secondary', size: 'sm', class: 'h-9 justify-center gap-1.5' })}
                                disabled={task.cancelling}
                                onclick={() => modpackInstallation.pause()}
                            >
                                <Pause class="h-3.5 w-3.5" />
                                <span>Pausar</span>
                            </button>
                        {/if}
                        <button
                            type="button"
                            class={button({ variant: 'danger', size: 'sm', class: `h-9 justify-center gap-1.5 ${modpackInstallation.jobs.length ? '' : 'col-span-2'}` })}
                            disabled={task.cancelling}
                            onclick={() => modpackInstallation.cancel()}
                        >
                            <X class="h-3.5 w-3.5" />
                            <span>{task.cancelling ? uiText('downloadsDesign.cancelling') : uiText('common.cancel')}</span>
                        </button>
                    </div>
                {:else}
                    <div class="flex gap-2">
                        {#if task.profileId}
                            <button
                                type="button"
                                class={button({ variant: 'primary', size: 'sm', class: 'h-10 flex-1 justify-center rounded-xl text-sm font-semibold' })}
                                onclick={() => { void goto(`/instances/${task.profileId}`); modpackInstallation.dismiss(); }}
                            >
                                {uiText('downloadsDesign.open')}
                            </button>
                        {/if}
                        <button
                            type="button"
                            class={button({ variant: 'secondary', size: 'sm', class: 'h-10 flex-1 justify-center rounded-xl' })}
                            onclick={() => modpackInstallation.dismiss()}
                        >
                            {uiText('common.close')}
                        </button>
                    </div>
                {/if}
            </div>
        {/if}

        {#if expanded && modpackInstallation.jobs.length > 1}
            <div class="space-y-2 border-t border-fg/[0.08] px-4 py-3">
                <p class="text-[10px] font-bold uppercase tracking-wider text-fg-subtle">Fila de downloads</p>
                {#each modpackInstallation.jobs as job (job.id)}
                    <div class="flex items-center justify-between gap-2 rounded-xl border border-fg/10 bg-fg/[0.03] px-3 py-2">
                        <div class="min-w-0 flex-1">
                            <p class="truncate text-xs font-semibold text-fg">{job.name}</p>
                            <p class="text-[10px] text-fg-muted">
                                {job.status === 'running' ? uiText('workshop.running') : job.status === 'paused' ? uiText('workshop.paused') : job.status === 'failed' ? uiText('workshop.failed') : uiText('workshop.queued')}
                            </p>
                            {#if job.error}
                                <p class="mt-0.5 line-clamp-2 text-[10px] text-danger">{job.error}</p>
                            {/if}
                        </div>
                        {#if job.status !== 'running'}
                            <div class="flex shrink-0 items-center gap-1">
                                <button type="button" class={button({ variant: 'ghostBrand', size: 'icon', class: 'h-7 w-7' })} title={uiText('workshop.resume')} onclick={() => modpackInstallation.resume(job.id)}><Play class="h-3.5 w-3.5" /></button>
                                <button type="button" class={button({ variant: 'ghost', size: 'icon', class: 'h-7 w-7' })} title={uiText('workshop.prioritize')} onclick={() => modpackInstallation.prioritize(job.id)}><ArrowUp class="h-3.5 w-3.5" /></button>
                                <button type="button" class={button({ variant: 'ghostDanger', size: 'icon', class: 'h-7 w-7' })} title={uiText('workshop.remove')} onclick={() => modpackInstallation.remove(job.id)}><Trash2 class="h-3.5 w-3.5" /></button>
                            </div>
                        {/if}
                    </div>
                {/each}
            </div>
        {/if}
    </aside>
{/if}

<style>
    .install-card {
        background: rgb(var(--bg-elevated) / 0.96) !important;
        backdrop-filter: blur(24px) saturate(1.15);
        box-shadow: 0 20px 50px -12px rgb(0 0 0 / 0.6), inset 0 1px 0 rgb(var(--fg) / 0.07);
    }
    .install-card[data-expanded="true"] {
        transition: box-shadow 0.4s ease;
    }
    .install-card[data-expanded="true"][data-done] {
        box-shadow: 0 20px 50px -12px rgb(0 0 0 / 0.6), inset 0 1px 0 rgb(var(--fg) / 0.07), 0 0 0 1px rgb(var(--success) / 0.15), 0 0 32px -4px rgb(var(--success) / 0.12);
    }
</style>
