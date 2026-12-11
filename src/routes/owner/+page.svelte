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
        return new Date(ts * 1000).toLocaleDateString('pt-BR');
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

<svelte:head><title>Administração · Luxmc</title></svelte:head>
<div class="mx-auto w-full max-w-6xl space-y-6 pb-10" use:pageMotion={'owner'}>
    <a href="/friends" class={button({variant:'ghost',size:'sm'})}><ArrowLeft class="h-4 w-4" />Amigos</a>
    <header class="product-header rounded-3xl border border-brand-400/20 bg-bg-elevated luxmc-card p-6"><p class="page-eyebrow flex items-center gap-2"><ShieldCheck class="h-4 w-4" />Acesso do dono</p><h1 class="mt-3 text-3xl font-semibold text-fg">Comunidade Luxmc</h1><p class="mt-2 text-sm text-fg-muted">Acompanhe a comunidade, conceda planos Plus/Pro e gerencie tags e perfis.</p></header>
    {#if !allowed}
        <div role="status" class="space-y-3 rounded-3xl border border-border bg-bg-elevated luxmc-card p-6 text-sm text-fg-muted">
            <p>Este painel está disponível apenas para a conta autenticada do dono.</p>
            {#if activeSocialId}
                <div class="flex flex-wrap items-center gap-2 pt-1 text-xs">
                    <span>ID social ativo nesta instalação: <code class="rounded bg-bg px-2 py-0.5 font-mono text-fg">{activeSocialId}</code></span>
                    <button type="button" class={button({ variant: 'secondary', size: 'sm' })} onclick={() => void copyActiveSocialId()}>{copiedSocialId ? 'Copiado!' : 'Copiar ID'}</button>
                </div>
                <p class="text-xs text-fg-subtle">Em uma nova instalação no Linux/Debian, entre com a sua conta do portal Luxmc ou inclua este Social ID em <code>OWNER_SOCIAL_ID</code> no servidor do portal.</p>
            {/if}
        </div>
    {:else}
        {#if error}
            <div role="alert" class="space-y-3 rounded-2xl border border-danger/25 bg-danger/10 p-4 text-sm text-danger">
                <p>{error}</p>
                {#if activeSocialId}
                    <div class="flex flex-wrap items-center gap-2 text-xs text-fg-muted">
                        <span>ID social ativo nesta instalação: <code class="rounded bg-bg px-2 py-0.5 font-mono text-fg">{activeSocialId}</code></span>
                        <button type="button" class={button({ variant: 'secondary', size: 'sm' })} onclick={() => void copyActiveSocialId()}>{copiedSocialId ? 'Copiado!' : 'Copiar ID'}</button>
                    </div>
                    <p class="text-xs text-fg-muted">Se o servidor retornou acesso restrito (403) nesta nova instalação no Linux/Debian, entre com a sua conta do portal Luxmc ou adicione este Social ID em <code>OWNER_SOCIAL_ID</code> no portal.</p>
                {/if}
            </div>
        {/if}
        <div class="grid gap-4 sm:grid-cols-3">{#each [{label:'Online agora',value:overview?.stats.online,icon:Users},{label:'Jogando agora',value:overview?.stats.playing,icon:Gamepad2},{label:'Perfis cadastrados',value:overview?.stats.total,icon:ShieldCheck}] as metric (metric.label)}<section class="rounded-3xl border border-border bg-bg-elevated luxmc-card p-5"><metric.icon class="h-5 w-5 text-brand-400" /><p class="mt-4 text-3xl font-semibold text-fg">{metric.value ?? '—'}</p><p class="mt-1 text-sm text-fg-muted">{metric.label}</p></section>{/each}</div>
        <section class="overflow-hidden rounded-3xl border border-border bg-bg-elevated luxmc-card"><form class="flex flex-wrap items-center gap-3 border-b border-border p-5" onsubmit={(event) => {event.preventDefault(); void refresh(query,0);}}><label class="relative min-w-56 flex-1"><span class="sr-only">Buscar usuário</span><Search class="absolute left-3 top-3.5 h-4 w-4 text-fg-muted" /><input bind:value={query} maxlength="80" placeholder="Buscar nome ou perfil" class="w-full rounded-sm border border-fg/[0.08] bg-fg/[0.07] py-3 pl-10 pr-4 text-sm text-fg" /></label><button type="submit" class={button({variant:'primary'})} disabled={busy}>Buscar</button><button type="button" aria-label="Atualizar usuários" class={button({variant:'secondary'})} disabled={busy} onclick={() => refresh()}>{#if busy}<LoaderCircle class="h-4 w-4 animate-spin" />{:else}<RefreshCw class="h-4 w-4" />{/if}</button></form>
            <div class="space-y-3 p-5">
                {#each overview?.users ?? [] as user (user.id)}
                    {@const planDraft = getPlanDraft(user)}
                    <article class="rounded-2xl border border-border bg-bg/35 p-4">
                        <div class="flex flex-wrap items-center gap-3">
                            <MinecraftAvatar username={user.username} avatarUrl={user.avatarUrl} status={user.status === 'offline' ? 'offline' : 'online'} class="h-12 w-12" />
                            <div class="min-w-0 flex-1">
                                <div class="flex flex-wrap items-center gap-2">
                                    <p class="truncate font-semibold text-fg">{user.displayName || user.username}</p>
                                    {#if user.plan === 'pro'}
                                        <span class="inline-flex items-center gap-1 rounded-full border border-amethyst-400/35 bg-amethyst-500/15 px-2.5 py-0.5 text-[11px] font-semibold text-amethyst-300"><Crown class="h-3 w-3" />Pro {user.planExpiresAt ? `· até ${formatPlanExpiry(user.planExpiresAt)}` : ''}</span>
                                    {:else if user.plan === 'plus'}
                                        <span class="inline-flex items-center gap-1 rounded-full border border-brand-400/35 bg-brand-500/15 px-2.5 py-0.5 text-[11px] font-semibold text-brand-300"><Crown class="h-3 w-3" />Plus {user.planExpiresAt ? `· até ${formatPlanExpiry(user.planExpiresAt)}` : ''}</span>
                                    {:else}
                                        <span class="rounded-full border border-fg/10 bg-fg/5 px-2.5 py-0.5 text-[11px] font-medium text-fg-muted">Plano Grátis</span>
                                    {/if}
                                </div>
                                <p class="mt-1 text-xs text-fg-muted">{user.username} · {user.status === 'in_game' ? 'Jogando' : user.status === 'online' ? 'Online' : 'Offline'}</p>
                            </div>
                            {#if user.id === friendsState.me?.id}<span class="rounded-full bg-brand-500/10 px-3 py-1 text-xs text-brand-400">Você</span>{:else}<button type="button" aria-label={`Excluir perfil de ${user.username}`} class={button({variant:'ghostDanger',size:'sm'})} disabled={!!saving || !!planSaving || deleting} onclick={() => askDelete(user)}><Trash2 class="h-4 w-4" />Excluir perfil</button>{/if}
                        </div>

                        <div class="mt-4 flex flex-wrap items-center gap-2 rounded-xl border border-border bg-bg-elevated/40 p-3">
                            <span class="inline-flex items-center gap-1.5 text-[11px] font-semibold text-fg-muted mr-1"><Crown class="h-3.5 w-3.5 text-brand-400" />Plano:</span>
                            <select
                                aria-label="Plano"
                                value={planDraft.plan}
                                onchange={(e) => updatePlanDraft(user, { plan: (e.currentTarget.value === 'plus' ? 'plus' : 'pro') })}
                                class="h-8 rounded-lg border border-fg/12 bg-bg-elevated px-2.5 text-xs font-semibold text-fg outline-none"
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
                                    class="h-8 w-16 rounded-lg border border-fg/12 bg-bg-elevated px-2 text-xs font-semibold text-fg outline-none"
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
                                    class="h-8 w-14 rounded-lg border border-fg/12 bg-bg-elevated px-2 text-xs font-semibold text-fg outline-none"
                                />
                                <span>h</span>
                            </label>
                            <label class="inline-flex cursor-pointer items-center gap-1.5 rounded-lg border border-fg/10 bg-bg/60 px-2.5 h-8 text-[11px] font-medium text-fg-muted hover:text-fg">
                                <input
                                    type="checkbox"
                                    checked={planDraft.extend}
                                    onchange={(e) => updatePlanDraft(user, { extend: e.currentTarget.checked })}
                                    class="accent-brand-400"
                                />
                                <span>Somar ao tempo atual</span>
                            </label>
                            <button
                                type="button"
                                disabled={!!saving || !!planSaving}
                                onclick={() => void applyCustomPlan(user)}
                                class="inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-lg bg-brand-500 px-3 text-xs font-semibold text-brand-foreground transition-colors hover:bg-brand-400 disabled:opacity-50"
                            >
                                {planSaving.startsWith(`${user.id}:`) ? 'Salvando…' : planDraft.extend ? 'Somar tempo' : 'Aplicar plano'}
                            </button>
                            {#if user.plan && user.plan !== 'free'}
                                <button type="button" disabled={!!saving || !!planSaving} onclick={() => void grantPlan(user, 'free', 0)} class="ml-auto inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-lg border border-danger/30 bg-danger/10 px-3 text-xs font-semibold text-danger transition-colors hover:bg-danger/20 disabled:opacity-50">
                                    Remover plano
                                </button>
                            {/if}
                        </div>

                        <div class="mt-3 rounded-xl border border-border bg-bg-elevated/40 p-3.5">
                            <div class="mb-3 flex items-center gap-2 text-[11px] font-medium text-fg-muted"><Tags class="h-3.5 w-3.5" /><span>Tags do perfil</span><span class="ml-auto tabular-nums">{user.tags.length}/5</span></div>
                            <div class="flex min-h-9 flex-wrap items-center gap-2">
                                {#each user.tags as tag (tag)}<ProfileBadge label={tag} size="md" action="remove" disabled={!!saving || !!planSaving} onaction={() => save(user,user.tags.filter(value => value !== tag))} />{:else}<p class="text-xs text-fg-subtle">Escolha uma tag abaixo para destacar este perfil.</p>{/each}
                            </div>
                            <div class="mt-3 flex flex-wrap items-center gap-2 border-t border-border pt-3">
                                {#each ['Testador','Amigo','Plus','Pro'].filter(tag => !user.tags.some(existing => existing.toLowerCase() === tag.toLowerCase())) as tag (tag)}<ProfileBadge label={tag} action="add" disabled={!!saving || !!planSaving || user.tags.length >= 5} onaction={() => save(user,[...user.tags,tag])} />{/each}
                                <form class="flex min-w-0 flex-wrap gap-2 sm:ml-auto" onsubmit={(event) => {event.preventDefault(); const tag = drafts[user.id]?.trim(); if (tag) void save(user,[...user.tags,tag]);}}><input aria-label={`Nova tag para ${user.username}`} bind:value={drafts[user.id]} maxlength="24" placeholder="Tag personalizada" disabled={user.tags.length >= 5} class="w-40 rounded-lg border border-border bg-bg px-3 py-2 text-xs text-fg" /><button type="submit" disabled={!!saving || !!planSaving || user.tags.length >= 5 || !drafts[user.id]?.trim()} class={button({variant:'secondary',size:'sm'})}>{saving === user.id ? 'Salvando…' : 'Adicionar'}</button></form>
                            </div>
                        </div>
                    </article>
                {:else}{#if !busy}<p class="p-5 text-center text-sm text-fg-muted">Nenhum perfil encontrado.</p>{/if}{/each}
            </div>
            <footer class="flex flex-wrap items-center justify-between gap-3 border-t border-border p-5 text-xs text-fg-muted"><p>{overview?.total ?? 0} perfis nesta busca · {updatedAt ? `Atualizado às ${updatedAt}` : 'Carregando…'}</p><div class="flex gap-2"><button class={button({variant:'secondary',size:'sm'})} disabled={busy || offset === 0} onclick={() => refresh(query,Math.max(0,offset-24))}><ArrowLeft class="h-4 w-4" />Anterior</button><button class={button({variant:'secondary',size:'sm'})} disabled={busy || overview?.nextOffset == null} onclick={() => refresh(query,overview!.nextOffset!)}>Próxima<ArrowRight class="h-4 w-4" /></button></div></footer>
        </section><p class="text-xs leading-5 text-fg-muted">A contagem usa a presença recebida nos últimos 75 segundos. Conceder Plus ou Pro ativa o plano imediatamente no banco de dados e sincroniza a badge do perfil.</p>
    {/if}
</div>

<Modal isOpen={!!deletion} onClose={closeDelete} title="Excluir perfil da comunidade" showClose={!deleting}>
    {#if deletion}
        <form class="space-y-5" onsubmit={(event) => { event.preventDefault(); void removeProfile(); }}>
            <p class="text-sm leading-6 text-fg-muted">O perfil de <strong class="text-fg">{deletion.username}</strong>, suas amizades, tags e personalização pública serão removidos da comunidade. A conta do jogo e os mundos no computador da pessoa são preservados.</p>
            <p class="text-sm leading-6 text-fg-muted">Este perfil deixará de acessar o serviço social do Luxmc.</p>
            <label class="block space-y-2 text-sm text-fg"><span>Digite <strong>{deletion.username}</strong> para confirmar</span><input bind:value={confirmation} autocomplete="off" disabled={deleting} class="w-full rounded-xl border border-border bg-bg px-4 py-3" /></label>
            {#if deletionError}<p role="alert" class="text-sm text-danger">{deletionError}</p>{/if}
            <div class="flex justify-end gap-3"><button type="button" class={button({variant:'secondary'})} disabled={deleting} onclick={closeDelete}>Cancelar</button><button type="submit" class={button({variant:'ghostDanger'})} disabled={deleting || confirmation !== deletion.username}>{#if deleting}<LoaderCircle class="h-4 w-4 animate-spin" />Excluindo…{:else}<Trash2 class="h-4 w-4" />Excluir perfil{/if}</button></div>
        </form>
    {/if}
</Modal>
