<script lang="ts">
    import { settings, type AppSettings } from '$lib/stores/settings.svelte';
    import { schedulePersist } from '$lib/stores/persistence.svelte';
    import { versionsList } from '$lib/api/launch';
    import { settingsSetConcurrentDownloads } from '$lib/api/settings';
    import { translateUi as t } from '$lib/i18n/useTranslation.svelte';
    import { button } from '$lib/components/ui/button';
    import { RefreshCw } from 'lucide-svelte';
    let busy = $state(false);
    let message = $state('');
    let error = $state('');
    function update(value: Partial<AppSettings>) { settings.patch(value); schedulePersist(); }
    async function refresh() {
        if (busy) return;
        busy = true; error = '';
        try { const manifest = await versionsList(); message = `${t('extendedSettings.latestRelease')}: ${manifest.latestRelease} · ${t('extendedSettings.snapshot')}: ${manifest.latestSnapshot}`; }
        catch (cause) { error = String(cause); }
        finally { busy = false; }
    }
    async function downloads(value: number) {
        try { await settingsSetConcurrentDownloads(value); update({concurrentDownloads: value}); error = ''; }
        catch (cause) { error = String(cause); }
    }
</script>

<section class="space-y-6">
    <header class="space-y-1">
        <h2 class="text-xl font-bold tracking-tight text-fg">{t('extendedSettings.catalog')}</h2>
        <p class="text-xs leading-relaxed text-fg-muted">{t('extendedSettings.catalogHelp')}</p>
    </header>
    <div class="divide-y divide-border/60">
        <label class="block space-y-2 py-4 text-left text-sm">
            <span class="block text-sm font-semibold text-fg">{t('settings.concurrentDownloads')}</span>
            <select class="h-[42px] w-full rounded-md border border-border bg-bg-subtle px-2.5 text-left text-[13px] text-fg outline-none transition-colors focus:border-brand-500" value={settings.value.concurrentDownloads ?? 24} onchange={event => void downloads(Number(event.currentTarget.value))}>{#each [2,4,8,16,24] as count}<option value={count}>{count}</option>{/each}</select>
            <small class="block text-[11px] leading-5 text-fg-muted">{t('settings.concurrentDownloadsDesc')}</small>
        </label>
        <label class="block space-y-2 py-4 text-left text-sm">
            <span class="block text-sm font-semibold text-fg">{t('settings.catalog.pageSize')}</span>
            <select class="h-[42px] w-full rounded-md border border-border bg-bg-subtle px-2.5 text-left text-[13px] text-fg outline-none transition-colors focus:border-brand-500" value={settings.value.catalogPageSize || 36} onchange={event => update({catalogPageSize: Number(event.currentTarget.value) as 24|36|48})}>{#each [24,36,48] as count}<option value={count}>{count}</option>{/each}</select>
            <small class="block text-[11px] leading-5 text-fg-muted">Quantidade de itens carregados por página no catálogo.</small>
        </label>
        <div class="flex items-center justify-between gap-6 py-4 text-left">
            <div class="min-w-0">
                <p class="text-sm font-semibold text-fg">{t('settings.catalog.compact')}</p>
                <p class="mt-0.5 text-[11px] text-fg-muted">Cards menores para visualizar mais itens de uma vez.</p>
            </div>
            <button
                type="button"
                role="switch"
                aria-checked={settings.value.catalogCompactCards === true}
                aria-label={t('settings.catalog.compact')}
                onclick={() => update({ catalogCompactCards: !(settings.value.catalogCompactCards === true) })}
                class="relative shrink-0 cursor-pointer"
            >
                <span></span>
            </button>
        </div>
        <div class="flex items-center justify-between gap-6 py-4 text-left">
            <div class="min-w-0">
                <p class="text-sm font-semibold text-fg">{t('extendedSettings.preload')}</p>
                <p class="mt-0.5 text-[11px] text-fg-muted">Carrega capas em segundo plano para rolagem instantânea.</p>
            </div>
            <button
                type="button"
                role="switch"
                aria-checked={settings.value.preloadContentIcons !== false}
                aria-label={t('extendedSettings.preload')}
                onclick={() => update({ preloadContentIcons: settings.value.preloadContentIcons === false })}
                class="relative shrink-0 cursor-pointer"
            >
                <span></span>
            </button>
        </div>
    </div>
    <div class="flex flex-wrap items-center justify-between gap-6 border-t border-border/60 py-4 text-left">
        <div class="min-w-0 space-y-1">
            <h3 class="text-sm font-bold text-fg">{t('extendedSettings.minecraftCatalog')}</h3>
            <p class="text-xs leading-relaxed text-fg-muted">{t('extendedSettings.versionsHelp')}</p>
            {#if message}<p role="status" class="pt-1 text-xs font-medium text-brand-300">{message}</p>{/if}
        </div>
        <button type="button" class={button({variant:'secondary', size:'md', class:'shrink-0'})} disabled={busy} onclick={() => void refresh()}>
            <RefreshCw class="h-4 w-4 {busy ? 'animate-spin' : ''}" />
            {t('extendedSettings.refreshCatalog')}
        </button>
    </div>
    {#if error}<p role="alert" class="text-sm text-danger">{error}</p>{/if}
</section>
