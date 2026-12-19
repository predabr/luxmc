<script lang="ts">
    import type { ModVersion } from '$lib/api/types';
    import { modsVersionHistory } from '$lib/api/mods';
    import { versionChangelog } from '$lib/utils/changelogHistory';
    import { translateUi as t } from '$lib/i18n/useTranslation.svelte';
    import { button } from '$lib/components/ui/button';
    import { LoaderCircle, History, RefreshCw } from 'lucide-svelte';
    import { untrack } from 'svelte';

    let { projectId, source, versions, renderBody }: { projectId: string; source: string; versions: ModVersion[]; renderBody: (body: string) => string } = $props();
    let history = $state<ModVersion[]>([]);
    let entries = $state<Record<string, { body: string; error: string; loading: boolean }>>({});
    let visibleCount = $state(6);
    let selected = $state('');
    let nextOffset = $state<number | null>(null);
    let loadingPage = $state(false);
    let pageError = $state('');
    let generation = 0;
    const shown = $derived(selected ? history.filter(version => version.id === selected) : history.slice(0, visibleCount));
    const hasMore = $derived(!selected && (history.length > visibleCount || nextOffset !== null));

    $effect(() => {
        const id = projectId;
        const provider = source;
        const initial = versions;
        generation += 1;
        history = [...new Map(initial.map(version => [version.id, version])).values()];
        entries = {};
        visibleCount = 6;
        selected = '';
        pageError = '';
        loadingPage = false;
        nextOffset = provider === 'curseforge' ? 0 : null;
        if (provider === 'curseforge') untrack(() => { void loadPage(id, provider, generation, 0); });
    });

    $effect(() => {
        const batch = shown;
        const id = projectId;
        const provider = source;
        const token = generation;
        untrack(() => { for (const version of batch) if (!entries[version.id]) void loadEntry(version.id, id, provider, token); });
    });

    async function loadEntry(versionId: string, id = projectId, provider = source, token = generation) {
        entries[versionId] = { body: '', error: '', loading: true };
        try {
            const body = await versionChangelog(id, provider, versionId);
            if (generation === token) entries[versionId] = { body, error: '', loading: false };
        } catch (error) {
            if (generation === token) entries[versionId] = { body: '', error: String(error), loading: false };
        }
    }

    async function loadPage(id = projectId, provider = source, token = generation, offset = nextOffset) {
        if (loadingPage || offset === null) return;
        loadingPage = true;
        pageError = '';
        try {
            const page = await modsVersionHistory(id, provider, offset);
            if (generation !== token) return;
            const merged = offset === 0 ? [...page.versions, ...history] : [...history, ...page.versions];
            history = [...new Map(merged.map(version => [version.id, version])).values()];
            nextOffset = page.nextOffset !== null && page.nextOffset > offset ? page.nextOffset : null;
        } catch (error) {
            if (generation === token) pageError = String(error);
        } finally {
            if (generation === token) loadingPage = false;
        }
    }

    async function more() {
        if (visibleCount >= history.length) await loadPage();
        visibleCount += 6;
    }
</script>

<section class="animate-fade-in space-y-6 rounded-3xl border border-border bg-bg-elevated p-6 sm:p-7" aria-label={t('packFollowup.history')}>
    <div class="flex flex-wrap items-start justify-between gap-4"><div><h2 class="flex items-center gap-2.5 text-lg font-semibold text-fg"><History class="h-6 w-6 text-brand-400" />{t('packFollowup.history')}</h2><p class="mt-2 max-w-xl text-[13px] leading-relaxed text-fg-muted">{t('packFollowup.historyHelp')}</p></div><label class="text-[13px] font-semibold text-fg">{t('catalog.versionChanges')}<select bind:value={selected} class="mt-2 block h-12 w-full max-w-80 cursor-pointer rounded-xl border border-border-strong bg-bg-subtle px-4 text-sm font-medium text-fg transition-colors duration-150 motion-reduce:transition-none hover:border-fg/25 focus:border-brand-400 focus:outline-none focus:ring-2 focus:ring-brand-400/40" disabled={!history.length}><option value="">{t('packFollowup.allVersions')}</option>{#each history as version (version.id)}<option value={version.id}>{version.name || version.versionNumber || version.id}</option>{/each}</select></label></div>
    {#if !shown.length && !loadingPage}<p class="rounded-2xl border border-border bg-bg-subtle p-6 text-center text-sm text-fg-muted">{t('catalog.noVersions')}</p>{/if}
    <ol class="space-y-4">
        {#each shown as version (version.id)}
            {@const entry = entries[version.id]}
            <li class="animate-fade-in overflow-hidden rounded-2xl border border-border bg-bg-subtle p-5 sm:p-6" data-changelog-version={version.id}>
                <h3 class="mb-4 text-base font-semibold text-fg break-words">{version.name || version.versionNumber || version.id}</h3>
                {#if !entry || entry.loading}<p role="status" class="flex items-center gap-2.5 text-[13px] text-fg-muted"><LoaderCircle class="h-5 w-5 animate-spin motion-reduce:animate-none" />{t('common.loading')}</p>{:else if entry.error}<p role="alert" class="text-[13px] leading-relaxed text-danger break-words">{entry.error}</p><button type="button" class={button({variant:'secondary',size:'md',class:'mt-3 h-11 px-5 text-sm'})} onclick={() => loadEntry(version.id)}><RefreshCw class="h-4 w-4" />{t('ui.b9e10688be012d8b')}</button>{:else if entry.body}<div class="prose max-w-none break-words text-sm text-fg [&_a]:text-brand-400 [&_img]:max-w-full [&_pre]:overflow-x-auto">{@html renderBody(entry.body)}</div>{:else}<p class="text-[13px] text-fg-muted">{t('catalog.noChangelog')}</p>{/if}
            </li>
        {/each}
    </ol>
    {#if pageError}<p role="alert" class="text-[13px] leading-relaxed text-danger break-words">{pageError}</p><button type="button" class={button({variant:'secondary',size:'md',class:'h-11 px-6 text-sm'})} onclick={() => loadPage()}>{t('ui.b9e10688be012d8b')}</button>{/if}
    {#if loadingPage}<p role="status" class="flex items-center gap-2.5 text-[13px] text-fg-muted"><LoaderCircle class="h-5 w-5 animate-spin motion-reduce:animate-none" />{t('common.loading')}</p>{/if}
    {#if hasMore}<button type="button" class={button({variant:'secondary',size:'lg',block:true,class:'h-12 text-sm rounded-xl'})} disabled={loadingPage} onclick={more}>{t('packFollowup.moreHistory')}</button>{/if}
</section>
