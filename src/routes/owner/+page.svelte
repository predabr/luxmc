<script lang="ts">
    import { onMount } from 'svelte';
    import { Users, Gamepad2, ShieldCheck, Search, LoaderCircle, ArrowLeft, ArrowRight, RefreshCw, Tags, Trash2, Crown } from 'lucide-svelte';
    import { friendsState } from '$lib/stores/friends.svelte';
    import { account } from '$lib/stores/account.svelte';
    import { isOwnerRole } from '$lib/utils/owner';
    import { ownerUsers, ownerSetTags, ownerSetPlan, ownerDeleteProfile, type OwnerOverview, type OwnerUser } from '$lib/api/owner';
    import Modal from '$lib/components/ui/Modal.svelte';
    import MinecraftAvatar from '$lib/components/ui/MinecraftAvatar.svelte';
    import ProfileBadge from '$lib/components/ui/ProfileBadge.svelte';
    import { button } from '$lib/components/ui/button';
    import { pageMotion } from '$lib/actions/pageMotion';
    import { translateUi as t, currentUiLocale } from '$lib/i18n/useTranslation.svelte';
    let overview = $state<OwnerOverview | null>(null);
    let query = $state('');
    let offset = $state(0);
    let busy = $state(false);
    let error = $state('');
    let saving = $state('');
    let planSaving = $state('');
    type PlanDraft = { plan: 'plus' | 'pro'; days: string; hours: string; extend: boolean };
    let customPlanDrafts = $state<Record<string, PlanDraft>>({});
    function defaultPlanDraft(user: OwnerUser): PlanDraft {
        const hasActivePlan = Boolean(user.plan && user.plan !== 'free' && user.planExpiresAt && user.planExpiresAt > Math.floor(Date.now() / 1000));
        return {
            plan: user.plan === 'plus' ? 'plus' : 'pro',
            days: '1',
            hours: '0',
            extend: hasActivePlan
        };
    }
    function getPlanDraft(user: OwnerUser): PlanDraft {
        return customPlanDrafts[user.id] ?? defaultPlanDraft(user);
    }
    function updatePlanDraft(user: OwnerUser, patch: Partial<PlanDraft>) {
        const current = customPlanDrafts[user.id] ?? defaultPlanDraft(user);
        customPlanDrafts = { ...customPlanDrafts, [user.id]: { ...current, ...patch } };
    }
    let drafts = $state<Record<string,string>>({});
    let updatedAt = $state('');
    let deletion = $state<OwnerUser | null>(null);
    let confirmation = $state('');
    let deleting = $state(false);
    let deletionError = $state('');
    let disposed = false;
    let timer: ReturnType<typeof setTimeout>;
    let copiedSocialId = $state(false);
    const activeSocialId = $derived(friendsState.me?.id ?? friendsState.ownProfile?.id ?? '');
    async function copyActiveSocialId() {
        if (!activeSocialId || !navigator?.clipboard) return;
        try {
            await navigator.clipboard.writeText(activeSocialId);
            copiedSocialId = true;
            setTimeout(() => { copiedSocialId = false; }, 2000);
        } catch {}
    }
    const allowed = $derived(isOwnerRole(friendsState.ownProfile?.role ?? friendsState.me?.role, friendsState.ownProfile ?? friendsState.me ?? account.value));
    async function refresh(search = query, start = offset) {
        if (busy || !allowed) return;
        busy = true; error = '';
        try { const result = await ownerUsers(friendsState.accountId,search,start); if (!disposed) { overview = result; offset = start; updatedAt = new Date().toLocaleTimeString(); } }
        catch (failure) { if (!disposed) error = String(failure); }
        finally { if (!disposed) busy = false; }
    }
    onMount(() => {
        async function poll() { await refresh(); if (!disposed) timer = setTimeout(poll,15000); }
        void poll();
        return () => { disposed = true; clearTimeout(timer); };
    });
    $effect(() => { if (allowed && !overview && !busy && !error) void refresh(); });
    async function save(user: OwnerUser, tags: string[]) {
        if (saving || planSaving) return;
        saving = user.id; error = '';
        try {
            const seen = new Set<string>();
            const cleanTags = tags.map(t => t.trim()).filter(Boolean).filter(t => { const k = t.toLowerCase(); if (seen.has(k)) return false; seen.add(k); return true; }).slice(0, 5);
            const saved = await ownerSetTags(friendsState.accountId,user.id,cleanTags);
            if (overview) overview.users = overview.users.map(item => item.id === user.id ? {...item,tags:saved} : item);
            drafts[user.id] = '';
            if (user.id === friendsState.me?.id) await friendsState.refreshProfile();
            await friendsState.refresh();
        }
        catch (failure) { error = String(failure); }
        finally { saving = ''; }
    }
    async function grantPlan(user: OwnerUser, plan: 'free' | 'plus' | 'pro', days = 30, options?: { hours?: number; extend?: boolean }) {
        if (saving || planSaving) return;
        planSaving = `${user.id}:${plan}`; error = '';
        try {
            const result = await ownerSetPlan(friendsState.accountId, user.id, plan, days, options);
            if (overview) {
                overview.users = overview.users.map(item => item.id === user.id
                    ? { ...item, plan: result.plan, planExpiresAt: result.expiresAt, tags: result.tags }
                    : item);
            }
            if (user.id === friendsState.me?.id) await friendsState.refreshProfile();
            await friendsState.refresh();
        } catch (failure) {
            error = String(failure);
        } finally {
            planSaving = '';
        }
    }

    async function applyCustomPlan(user: OwnerUser) {
        const draft = getPlanDraft(user);
        const parsedDays = Math.max(0, Number(String(draft.days).replace(',', '.')) || 0);
        const parsedHours = Math.max(0, Number(String(draft.hours).replace(',', '.')) || 0);
        const totalHours = Math.max(1, parsedDays * 24 + parsedHours);
        const totalDays = totalHours / 24;
        await grantPlan(user, draft.plan, totalDays, { hours: totalHours, extend: draft.extend });
    }
    function formatPlanExpiry(ts: number | null | undefined): string {
        if (!ts) return '';
        return new Date(ts * 1000).toLocaleDateString(currentUiLocale());
    }
    function askDelete(user: OwnerUser) { deletion = user; confirmation = ''; deletionError = ''; }
    function closeDelete() { if (!deleting) deletion = null; }
    async function removeProfile() {
        if (!deletion || deleting || confirmation !== deletion.username) return;
        deleting = true; deletionError = '';
        try {
            await ownerDeleteProfile(friendsState.accountId,deletion.id,confirmation);
            deletion = null;
            await refresh(query,0);
            await friendsState.refresh();
        } catch (failure) { deletionError = String(failure); }
        finally { deleting = false; }
    }
</script>

<svelte:head><title>{t('ownerPanel.title')} · Luxmc</title></svelte:head>
<div class="lux-page-enter mx-auto w-full max-w-6xl space-y-6 pb-10 text-left" use:pageMotion={'owner'}>
    <a href="/friends" class={button({variant:'ghost',size:'md',class:'justify-start'})}><ArrowLeft class="h-5 w-5 shrink-0" />{t('ownerPanel.friends')}</a>
    <header data-solid-surface class="product-header rounded-2xl border border-brand-400/25 bg-surface-card p-6 text-left shadow-soft"><p class="page-eyebrow flex items-center gap-2"><ShieldCheck class="h-5 w-5 shrink-0" />{t('ownerPanel.badge')}</p><h1 class="mt-3 text-3xl font-semibold tracking-tight text-fg">{t('ownerPanel.heading')}</h1><p class="mt-2 max-w-2xl text-sm leading-relaxed text-fg-muted">{t('ownerPanel.subtitle')}</p></header>
    {#if !allowed}
        <div role="status" data-solid-surface class="space-y-3 rounded-2xl border border-dashed border-border bg-surface-card p-6 text-left text-sm leading-relaxed text-fg-muted shadow-soft">
            <p>{t('ownerPanel.restricted')}</p>
            {#if activeSocialId}
                <div class="flex flex-wrap items-center gap-2 pt-1 text-xs">
                    <span>{t('ownerPanel.activeSocialId')} <code data-solid-surface class="rounded-md border border-border bg-surface-raised px-2 py-0.5 font-mono text-fg">{activeSocialId}</code></span>
                    <button type="button" class={button({ variant: 'secondary', size: 'md' })} onclick={() => void copyActiveSocialId()}>{copiedSocialId ? t('ownerPanel.copied') : t('ownerPanel.copyId')}</button>
                </div>
                <p class="text-xs leading-relaxed text-fg-subtle">{t('ownerPanel.restrictedHint')} <code>OWNER_SOCIAL_ID</code> {t('ownerPanel.restrictedHintEnd')}</p>
            {/if}
        </div>
    {:else}
        {#if error}
            <div role="alert" data-solid-surface class="space-y-3 rounded-2xl border border-danger/40 bg-surface-card p-5 text-left text-sm text-danger shadow-soft">
                <p>{error}</p>
                {#if activeSocialId}
                    <div class="flex flex-wrap items-center gap-2 text-xs text-fg-muted">
                        <span>{t('ownerPanel.activeSocialId')} <code data-solid-surface class="rounded-md border border-border bg-surface-raised px-2 py-0.5 font-mono text-fg">{activeSocialId}</code></span>
                        <button type="button" class={button({ variant: 'secondary', size: 'md' })} onclick={() => void copyActiveSocialId()}>{copiedSocialId ? t('ownerPanel.copied') : t('ownerPanel.copyId')}</button>
                    </div>
                    <p class="text-xs leading-relaxed text-fg-muted">{t('ownerPanel.forbiddenHint')} <code>OWNER_SOCIAL_ID</code> {t('ownerPanel.forbiddenHintEnd')}</p>
                {/if}
            </div>
        {/if}
        <div class="lux-list-stagger grid gap-4 sm:grid-cols-3">{#each [{label:t('ownerPanel.onlineNow'),value:overview?.stats.online,icon:Users},{label:t('ownerPanel.playingNow'),value:overview?.stats.playing,icon:Gamepad2},{label:t('ownerPanel.registeredProfiles'),value:overview?.stats.total,icon:ShieldCheck}] as metric (metric.label)}<section data-solid-surface class="rounded-2xl border border-border bg-surface-card p-5 text-left shadow-soft"><metric.icon class="h-6 w-6 text-brand-400" /><p class="mt-4 text-3xl font-semibold text-fg">{metric.value ?? '—'}</p><p class="mt-1 text-sm text-fg-muted">{metric.label}</p></section>{/each}</div>
        <section data-solid-surface class="overflow-hidden rounded-2xl border border-border bg-surface-card text-left shadow-soft"><form class="flex flex-wrap items-center gap-3 border-b border-border p-5" onsubmit={(event) => {event.preventDefault(); void refresh(query,0);}}><label class="relative min-w-56 flex-1"><span class="sr-only">{t('ownerPanel.searchUser')}</span><Search class="pointer-events-none absolute left-3.5 top-1/2 h-5 w-5 -translate-y-1/2 text-fg-subtle" /><input bind:value={query} maxlength="80" placeholder={t('ownerPanel.searchPlaceholder')} data-solid-surface class="h-[42px] w-full rounded-[11px] border border-border bg-surface-input pl-11 pr-3.5 text-left text-sm text-fg placeholder:text-fg-subtle outline-none transition-colors hover:border-border-strong focus:border-brand-400 focus-visible:ring-2 focus-visible:ring-brand-400/70" /></label><button type="submit" class={button({variant:'primary',size:'lg'})} aria-busy={busy} disabled={busy}>{t('common.search')}</button><button type="button" aria-label={t('ownerPanel.refreshUsers')} class={button({variant:'secondary',size:'icon'})} aria-busy={busy} disabled={busy} onclick={() => refresh()}>{#if busy}<LoaderCircle class="h-5 w-5 shrink-0 animate-spin" />{:else}<RefreshCw class="h-5 w-5 shrink-0" />{/if}</button></form>
            <div class="lux-list-stagger space-y-3 p-5">
                {#each overview?.users ?? [] as user (user.id)}
                    {@const planDraft = getPlanDraft(user)}
                    <article data-solid-surface class="rounded-2xl border border-border bg-surface-raised p-4 text-left">
                        <div class="flex flex-wrap items-center gap-3">
                            <MinecraftAvatar username={user.username} avatarUrl={user.avatarUrl} status={user.status === 'offline' ? 'offline' : 'online'} class="h-12 w-12" />
                            <div class="min-w-0 flex-1">
                                <div class="flex flex-wrap items-center gap-2">
                                    <p class="truncate font-semibold text-fg">{user.displayName || user.username}</p>
                                    {#if user.plan === 'pro'}
                                        <span class="inline-flex items-center gap-1 rounded-full border border-amethyst-400/35 bg-amethyst-500/15 px-2.5 py-0.5 text-[11px] font-semibold text-amethyst-300"><Crown class="h-3 w-3" />Pro {user.planExpiresAt ? t('ownerPanel.until', { date: formatPlanExpiry(user.planExpiresAt) }) : ''}</span>
                                    {:else if user.plan === 'plus'}
                                        <span class="inline-flex items-center gap-1 rounded-full border border-brand-400/35 bg-brand-500/15 px-2.5 py-0.5 text-[11px] font-semibold text-brand-300"><Crown class="h-3 w-3" />Plus {user.planExpiresAt ? t('ownerPanel.until', { date: formatPlanExpiry(user.planExpiresAt) }) : ''}</span>
                                    {:else}
                                        <span data-solid-surface class="rounded-full border border-border bg-surface-card px-2.5 py-1 text-[11px] font-medium text-fg-muted">{t('ownerPanel.freePlan')}</span>
                                    {/if}
                                </div>
                                <p class="mt-1 text-xs text-fg-muted">{user.username} · {user.status === 'in_game' ? t('ownerPanel.playing') : user.status === 'online' ? t('ownerPanel.online') : t('ownerPanel.offline')}</p>
                            </div>
                            {#if user.id === friendsState.me?.id}<span class="rounded-full border border-brand-400/30 bg-brand-500/15 px-3 py-1 text-xs font-semibold text-brand-300">{t('ownerPanel.you')}</span>{:else}<button type="button" aria-label={t('ownerPanel.deleteProfileOf', { username: user.username })} class={button({variant:'ghostDanger',size:'md'})} disabled={!!saving || !!planSaving || deleting} onclick={() => askDelete(user)}><Trash2 class="h-5 w-5 shrink-0" />{t('ownerPanel.deleteProfile')}</button>{/if}
                        </div>

                        <div data-solid-surface class="mt-4 flex flex-wrap items-center gap-2 rounded-xl border border-border bg-surface-card p-3 text-left">
                            <span class="mr-1 inline-flex items-center gap-1.5 text-sm font-semibold text-fg-muted"><Crown class="h-5 w-5 shrink-0 text-brand-400" />{t('ownerPanel.plan')}</span>
                            <select
                                aria-label={t('ownerPanel.planLabel')}
                                value={planDraft.plan}
                                onchange={(e) => updatePlanDraft(user, { plan: (e.currentTarget.value === 'plus' ? 'plus' : 'pro') })}
                                data-solid-surface class="h-[42px] rounded-[11px] border border-border bg-surface-input px-3.5 text-left text-sm font-semibold text-fg outline-none transition-colors hover:border-border-strong focus:border-brand-400 focus-visible:ring-2 focus-visible:ring-brand-400/70"
                            >
                                <option value="pro">Luxmc Pro</option>
                                <option value="plus">Luxmc Plus</option>
                            </select>
                            <label class="inline-flex items-center gap-1 text-xs text-fg-muted">
                                <input
                                    type="number"
                                    min="0"
                                    max="3650"
                                    step="0.5"
                                    value={planDraft.days}
                                    oninput={(e) => updatePlanDraft(user, { days: e.currentTarget.value })}
                                    data-solid-surface class="h-[42px] w-20 rounded-[11px] border border-border bg-surface-input px-3 text-left text-sm font-semibold text-fg outline-none transition-colors hover:border-border-strong focus:border-brand-400 focus-visible:ring-2 focus-visible:ring-brand-400/70"
                                />
                                <span>d</span>
                            </label>
                            <label class="inline-flex items-center gap-1 text-xs text-fg-muted">
                                <input
                                    type="number"
                                    min="0"
                                    max="720"
                                    step="1"
                                    value={planDraft.hours}
                                    oninput={(e) => updatePlanDraft(user, { hours: e.currentTarget.value })}
                                    data-solid-surface class="h-[42px] w-16 rounded-[11px] border border-border bg-surface-input px-3 text-left text-sm font-semibold text-fg outline-none transition-colors hover:border-border-strong focus:border-brand-400 focus-visible:ring-2 focus-visible:ring-brand-400/70"
                                />
                                <span>h</span>
                            </label>
                            <label data-solid-surface class="inline-flex h-[42px] cursor-pointer items-center gap-2 rounded-[11px] border border-border bg-surface-input px-3.5 text-sm font-medium text-fg-muted transition-colors hover:bg-surface-hover hover:text-fg">
                                <input
                                    type="checkbox"
                                    checked={planDraft.extend}
                                    onchange={(e) => updatePlanDraft(user, { extend: e.currentTarget.checked })}
                                    class="h-5 w-5 shrink-0 accent-brand-500"
                                />
                                <span>{t('ownerPanel.addToCurrent')}</span>
                            </label>
                            <button
                                type="button"
                                disabled={!!saving || !!planSaving}
                                onclick={() => void applyCustomPlan(user)}
                                class={button({variant:'primary',size:'md'})}
                            >
                                {planSaving.startsWith(`${user.id}:`) ? t('ownerPanel.saving') : planDraft.extend ? t('ownerPanel.addTime') : t('ownerPanel.applyPlan')}
                            </button>
                            {#if user.plan && user.plan !== 'free'}
                                <button type="button" disabled={!!saving || !!planSaving} onclick={() => void grantPlan(user, 'free', 0)} class={button({variant:'danger',size:'md',class:'sm:ml-auto'})}>
                                    {t('ownerPanel.removePlan')}
                                </button>
                            {/if}
                        </div>

                        <div data-solid-surface class="mt-3 rounded-xl border border-border bg-surface-card p-4 text-left">
                            <div class="mb-3 flex items-center gap-2 text-sm font-medium text-fg-muted"><Tags class="h-5 w-5 shrink-0" /><span>{t('ownerPanel.profileTags')}</span><span class="ml-auto tabular-nums">{user.tags.length}/5</span></div>
                            <div class="flex min-h-9 flex-wrap items-center gap-2">
                                {#each user.tags as tag (tag)}<ProfileBadge label={tag} size="md" action="remove" disabled={!!saving || !!planSaving} onaction={() => save(user,user.tags.filter(value => value !== tag))} />{:else}<p class="text-sm text-fg-subtle">{t('ownerPanel.chooseTag')}</p>{/each}
                            </div>
                            <div class="mt-3 flex flex-wrap items-center gap-2 border-t border-border pt-3">
                                {#each ['Testador','Amigo','Plus','Pro'].filter(tag => !user.tags.some(existing => existing.toLowerCase() === tag.toLowerCase())) as tag (tag)}<ProfileBadge label={tag} action="add" disabled={!!saving || !!planSaving || user.tags.length >= 5} onaction={() => save(user,[...user.tags,tag])} />{/each}
                                <form class="flex min-w-0 flex-wrap gap-2 sm:ml-auto" onsubmit={(event) => {event.preventDefault(); const tag = drafts[user.id]?.trim(); if (tag) void save(user,[...user.tags,tag]);}}><input aria-label={t('ownerPanel.newTagFor', { username: user.username })} bind:value={drafts[user.id]} maxlength="24" placeholder={t('ownerPanel.customTag')} disabled={user.tags.length >= 5} data-solid-surface class="h-[42px] w-44 rounded-[11px] border border-border bg-surface-input px-3.5 text-left text-sm text-fg placeholder:text-fg-subtle outline-none transition-colors hover:border-border-strong focus:border-brand-400 focus-visible:ring-2 focus-visible:ring-brand-400/70 disabled:cursor-not-allowed disabled:opacity-45" /><button type="submit" disabled={!!saving || !!planSaving || user.tags.length >= 5 || !drafts[user.id]?.trim()} class={button({variant:'secondary',size:'md'})}>{saving === user.id ? t('ownerPanel.saving') : t('ownerPanel.add')}</button></form>
                            </div>
                        </div>
                    </article>
                {:else}{#if !busy}<p role="status" data-solid-surface class="rounded-xl border border-dashed border-border bg-surface-raised p-5 text-left text-sm text-fg-muted">{t('ownerPanel.noProfiles')}</p>{/if}{/each}
            </div>
            <footer class="flex flex-wrap items-center justify-between gap-3 border-t border-border p-5 text-sm text-fg-muted"><p>{t('ownerPanel.profilesInSearch', { count: overview?.total ?? 0 })} · {updatedAt ? t('ownerPanel.updatedAt', { time: updatedAt }) : t('common.loading')}</p><div class="flex gap-2"><button class={button({variant:'secondary',size:'md'})} disabled={busy || offset === 0} onclick={() => refresh(query,Math.max(0,offset-24))}><ArrowLeft class="h-5 w-5 shrink-0" />{t('ownerPanel.previous')}</button><button class={button({variant:'secondary',size:'md'})} disabled={busy || overview?.nextOffset == null} onclick={() => refresh(query,overview!.nextOffset!)}>{t('ownerPanel.next')}<ArrowRight class="h-5 w-5 shrink-0" /></button></div></footer>
        </section><p class="text-left text-xs leading-5 text-fg-muted">{t('ownerPanel.footnote')}</p>
    {/if}
</div>

<Modal isOpen={!!deletion} onClose={closeDelete} title={t('ownerPanel.deleteTitle')} showClose={!deleting}>
    {#if deletion}
        <form class="space-y-5" onsubmit={(event) => { event.preventDefault(); void removeProfile(); }}>
            <p class="text-left text-sm leading-6 text-fg-muted">{t('ownerPanel.deleteBodyStart')} <strong class="text-fg">{deletion.username}</strong>{t('ownerPanel.deleteBodyEnd')}</p>
            <p class="text-left text-sm leading-6 text-fg-muted">{t('ownerPanel.deleteBodySocial')}</p>
            <label class="block space-y-2 text-left text-sm text-fg"><span>{t('ownerPanel.typeToConfirmStart')} <strong>{deletion.username}</strong> {t('ownerPanel.typeToConfirmEnd')}</span><input bind:value={confirmation} autocomplete="off" disabled={deleting} data-solid-surface class="h-[42px] w-full rounded-[11px] border border-border bg-surface-input px-3.5 text-left text-sm text-fg outline-none transition-colors hover:border-border-strong focus:border-brand-400 focus-visible:ring-2 focus-visible:ring-brand-400/70 disabled:cursor-not-allowed disabled:opacity-45" /></label>
            {#if deletionError}<p role="alert" data-solid-surface class="rounded-xl border border-danger/40 bg-surface-raised p-4 text-left text-sm font-medium text-danger">{deletionError}</p>{/if}
            <div class="flex flex-wrap justify-start gap-3"><button type="button" class={button({variant:'secondary',size:'md'})} disabled={deleting} onclick={closeDelete}>{t('common.cancel')}</button><button type="submit" class={button({variant:'danger',size:'lg'})} aria-busy={deleting} disabled={deleting || confirmation !== deletion.username}>{#if deleting}<LoaderCircle class="h-5 w-5 shrink-0 animate-spin" />{t('ownerPanel.deleting')}{:else}<Trash2 class="h-5 w-5 shrink-0" />{t('ownerPanel.deleteProfile')}{/if}</button></div>
        </form>
    {/if}
</Modal>
