<script lang="ts">
    import { friendsState } from '$lib/stores/friends.svelte';
    import { account } from '$lib/stores/account.svelte';
    import { isOwnerRole } from '$lib/utils/owner';
    import { profiles } from '$lib/stores/profiles.svelte';
    import { appState } from '$lib/stores/app.svelte';
    import { ownerTools } from '$lib/api/owner';
    import { button } from '$lib/components/ui/button';
    import { translateUi as t } from '$lib/i18n/useTranslation.svelte';
    import { ShieldCheck, Activity, Wrench, LoaderCircle } from 'lucide-svelte';
    let selected = $state(profiles.activeId || profiles.list[0]?.id || '');
    let busy = $state(false);
    let error = $state('');
    let result = $state<Record<string, unknown> | null>(null);
    const isOwner = $derived(isOwnerRole(friendsState.ownProfile?.role ?? friendsState.me?.role, friendsState.ownProfile ?? friendsState.me ?? account.value));
    async function run(operation: 'diagnose' | 'repair') {
        if (busy || !selected || !isOwner) return;
        busy = true; error = ''; result = null;
        try { result = await ownerTools(friendsState.accountId || account.value?.id || '', selected, operation); }
        catch (cause) { error = String(cause); }
        finally { busy = false; }
    }
</script>
<div class="lux-page-enter mx-auto w-full max-w-4xl space-y-6 pb-10 text-left">
    <header data-solid-surface class="product-header flex items-center gap-4 rounded-2xl border border-border bg-surface-card p-5 shadow-soft"><div class="rounded-2xl border border-brand-400/25 bg-brand-400/10 p-4"><ShieldCheck class="h-7 w-7 text-brand-400" /></div><div><p class="page-eyebrow">{t('ownerTools.badge')}</p><h1 class="page-title">{t('ownerTools.title')}</h1></div></header>
    {#if !isOwner}<p role="status" data-solid-surface class="rounded-2xl border border-dashed border-border bg-surface-card p-6 text-left text-sm leading-relaxed text-fg-muted">{t('ownerTools.restricted')}</p>
    {:else}
        <section data-solid-surface class="space-y-5 rounded-2xl border border-border bg-surface-card p-6 shadow-soft">
            <p class="text-sm leading-relaxed text-fg-muted">{t('ownerTools.description')}</p>
            <label class="block text-left text-sm font-semibold text-fg">{t('ownerTools.instance')}<select bind:value={selected} disabled={busy} data-solid-surface class="mt-2 block h-[42px] w-full rounded-[11px] border border-border bg-surface-input px-3.5 text-left text-sm text-fg outline-none transition-colors hover:border-border-strong focus:border-brand-400 focus-visible:ring-2 focus-visible:ring-brand-400/70 disabled:cursor-not-allowed disabled:opacity-45">{#each profiles.list as profile}<option value={profile.id}>{profile.name}</option>{/each}</select>{#if !profiles.list.length}<span class="mt-2 block text-sm font-normal text-fg-muted">{t('ownerTools.noInstances')}</span>{/if}</label>
            <div class="flex flex-wrap gap-3"><button type="button" class={button({variant:'primary',size:'lg'})} aria-busy={busy} disabled={busy || !selected} onclick={() => run('diagnose')}><Activity class="h-5 w-5 shrink-0" />{t('ownerTools.diagnose')}</button><button type="button" class={button({variant:'secondary',size:'lg'})} disabled={busy || !selected || appState.isGameRunning} onclick={() => run('repair')}><Wrench class="h-5 w-5 shrink-0" />{t('ownerTools.repair')}</button><a href="/logs-history" class={button({variant:'secondary',size:'lg'})}>{t('ownerTools.history')}</a></div>
            {#if busy}<p role="status" class="flex items-center gap-2 text-sm text-fg-muted"><LoaderCircle class="h-5 w-5 shrink-0 animate-spin" />{t('common.loading')}</p>{/if}
            {#if error}<p role="alert" data-solid-surface class="rounded-xl border border-danger/40 bg-surface-raised p-4 text-left text-sm font-medium text-danger">{error}</p>{/if}
            {#if result}<pre data-solid-surface class="max-h-96 overflow-auto whitespace-pre-wrap break-words rounded-xl border border-border bg-surface-raised p-4 text-left text-xs leading-relaxed text-fg">{JSON.stringify(result,null,2)}</pre>{/if}
        </section>
    {/if}
</div>
