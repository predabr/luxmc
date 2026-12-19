<script lang="ts">
    import { modpackUpdates } from '$lib/stores/modpackUpdates.svelte';
    import { modpackInstallation } from '$lib/stores/modpackInstallation.svelte';
    import { translateUi as t } from '$lib/i18n/useTranslation.svelte';
    import { goto } from '$app/navigation';
    import { LoaderCircle, CheckCircle2, AlertCircle, ArrowUpRight, X } from 'lucide-svelte';
    import { button } from '$lib/components/ui/button';
    const task = $derived(modpackUpdates.task);
</script>

{#if task && !modpackInstallation.state.busy}
    <aside aria-label={t('packFollowup.updating')} data-modpack-update-status class="animate-slide-up fixed bottom-5 right-5 z-[149] w-[min(440px,calc(100vw-40px))] overflow-hidden rounded-3xl border border-border bg-bg-elevated text-fg shadow-elevated">
        <div class="flex items-start gap-3.5 p-5">
            {#if task.busy}<LoaderCircle class="mt-0.5 h-6 w-6 shrink-0 animate-spin text-brand-400 motion-reduce:animate-none" />{:else if task.error}<AlertCircle class="mt-0.5 h-6 w-6 shrink-0 text-danger" />{:else}<CheckCircle2 class="mt-0.5 h-6 w-6 shrink-0 text-success" />{/if}
            <div class="min-w-0 flex-1"><p class="text-[11px] font-bold uppercase tracking-wider text-fg-muted">{task.busy ? t('packFollowup.updating') : task.complete ? t('packFollowup.updated') : t('downloadsDesign.failed')}</p><p class="mt-1 truncate text-[15px] font-semibold" title={task.name}>{task.name}</p><p role="status" class="mt-2 text-[13px] leading-relaxed text-fg-muted break-words">{task.error || task.text}</p>{#if task.busy}<p class="mt-2 text-xs text-fg-subtle">{t('downloadsDesign.navigate')}</p>{/if}</div>
            {#if !task.busy}<button type="button" class={button({variant:'ghost',size:'icon',class:'h-11 w-11 shrink-0'})} aria-label={t('common.close')} onclick={() => modpackUpdates.dismiss()}><X class="h-5 w-5" /></button>{/if}
        </div>
        <div class="flex items-center justify-between gap-3 border-t border-border px-5 py-3.5"><button type="button" class={button({variant:'ghostBrand',size:'md',class:'h-11 px-4 text-sm'})} onclick={() => goto(`/instances/${task.profileId}`)}>{t('downloadsDesign.open')}<ArrowUpRight class="h-[18px] w-[18px]" /></button><span class="text-sm font-bold tabular-nums text-brand-400">{Math.round(task.percent)}%</span></div>
        <div role="progressbar" aria-label={t('packFollowup.updating')} aria-valuemin="0" aria-valuemax="100" aria-valuenow={task.percent} aria-valuetext={task.text} class="h-2.5 overflow-hidden bg-bg-subtle"><div class="h-full rounded-r-full bg-brand-400 transition-[width] duration-500 ease-out motion-reduce:transition-none" style:width={`${task.percent}%`}></div></div>
    </aside>
{/if}
