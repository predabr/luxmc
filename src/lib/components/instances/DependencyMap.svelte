<script lang="ts">
    import { dependencyGraph, type DependencyNode } from '$lib/api/studio';
    import { removalImpact } from '$lib/utils/dependencyImpact';
    import { translateUi as t } from '$lib/i18n/useTranslation.svelte';
    import { button } from '$lib/components/ui/button';
    import { GitBranch, RefreshCw, ArrowRight } from 'lucide-svelte';
    let { profileId }: {profileId:string}=$props();
    let nodes=$state<DependencyNode[]>([]);let selected=$state('');let loaded=$state('');let search=$state('');let limit=$state(60);let busy=$state(false);let error=$state('');
    const current=$derived(nodes.find(node=>node.id===selected));
    const filtered=$derived(nodes.filter(node=>(node.name+' '+node.id).toLowerCase().includes(search.toLowerCase())));
    const affected=$derived(current ? removalImpact(nodes,current.file) : []);
    $effect(()=>{if(loaded!==profileId){nodes=[];selected='';}});
    async function load(){if(busy || !profileId)return;const id=profileId;busy=true;error='';try{const value=await dependencyGraph(id);if(id===profileId){nodes=value;loaded=id;selected=value[0]?.id||'';}}catch(cause){error=String(cause);}finally{busy=false;}}
</script>
<section data-solid-surface class="workshop-card rounded-2xl border border-border bg-bg-elevated p-6 text-left shadow-soft space-y-4">
    <div class="flex flex-wrap items-start justify-between gap-4"><div class="min-w-0"><h2 class="flex items-center gap-3 text-lg font-semibold"><GitBranch class="h-5 w-5 shrink-0 text-brand-400" />{t('studio.dependencies')}</h2><p class="mt-2 text-xs leading-relaxed text-fg-muted">{t('studio.dependenciesHelp')}</p></div><button type="button" disabled={busy || !profileId} class={button({variant:'secondary',size:'lg'})} aria-busy={busy} onclick={()=>void load()}><RefreshCw class="h-5 w-5 shrink-0 {busy ? 'animate-spin' : ''}" />{busy?t('common.loading'):t('studio.scan')}</button></div>
    {#if error}<p role="alert" data-solid-surface class="rounded-xl border border-danger/40 bg-bg-subtle p-4 text-left text-sm font-medium text-danger">{error}</p>{/if}
    {#if loaded===profileId}
        <input aria-label={t('studio.findMod')} bind:value={search} oninput={()=>limit=60} data-solid-surface class="w-full h-[42px] rounded-[11px] border border-border bg-bg-subtle px-3.5 text-left text-sm text-fg transition-colors duration-150 hover:border-border-strong focus:border-brand-400 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 disabled:cursor-not-allowed disabled:opacity-45 motion-reduce:transition-none placeholder:text-fg-subtle" placeholder={t('studio.findMod')} />
        <div class="grid gap-4 md:grid-cols-2">
            <div data-solid-surface class="max-h-96 space-y-1 overflow-y-auto rounded-xl border border-border bg-bg-subtle p-2 custom-scrollbar" role="group" aria-label={t('studio.dependencies')}>
                {#each filtered.slice(0,limit) as node}<button type="button" aria-pressed={selected===node.id} class={button({variant:selected===node.id?'tinted':'ghost',size:'md',block:true,class:'justify-start text-left'})} onclick={()=>selected=node.id}><span class="min-w-0 flex-1 truncate text-left" title={node.name}>{node.name}</span><span class="ml-auto text-xs text-warning">{node.missing.length || ''}</span></button>{/each}
                {#if filtered.length>limit}<button type="button" class={button({variant:'secondary',block:true,size:'md'})} onclick={()=>limit+=60}>{t('studio.more')}</button>{/if}
                {#if !filtered.length}<p class="rounded-[10px] border border-dashed border-border p-4 text-left text-sm leading-relaxed text-fg-muted">{t('studio.noMods')}</p>{/if}
            </div>
            {#if current}<article data-solid-surface class="min-w-0 space-y-4 rounded-xl border border-brand-400/30 bg-bg-subtle p-4 text-left"><div><h3 class="break-words font-semibold">{current.name}</h3><p class="mt-1 break-all text-xs text-fg-muted">{current.file} · {current.version}</p></div><div><p class="text-xs font-semibold">{t('studio.requires')}</p><div class="mt-2 flex flex-wrap gap-2">{#each current.requires as id}<button type="button" class={button({variant:current.missing.includes(id)?'danger':'secondary',size:'sm',class:'max-w-full'})} onclick={()=>{const provider=nodes.find(node=>node.id===id||node.provides.includes(id));if(provider)selected=provider.id;}}><ArrowRight class="h-4 w-4 shrink-0" /><span class="truncate">{id}</span></button>{/each}</div></div><div data-solid-surface class="rounded-[11px] border border-warning/40 bg-bg-elevated p-4 text-left"><h4 class="text-xs font-semibold">{t('studio.removalImpact')}</h4><p class="mt-2 break-words text-xs leading-relaxed text-fg-muted">{affected.length ? affected.map(node=>node.name).join(', '):t('studio.noDependents')}</p></div><p class="text-[11px] leading-relaxed text-fg-muted">{current.metadataKnown?t('studio.graphLimit'):t('studio.unknownMetadata')}</p></article>{/if}
        </div>
    {/if}
</section>
