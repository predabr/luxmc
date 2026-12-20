<script lang="ts">
    import type { PackArtwork } from '$lib/api/social';
    import { profiles } from '$lib/stores/profiles.svelte';
    import { distinctFavourites } from '$lib/utils/profileFavourites';
    let { names, artwork = [], layout = 'grid', compact = false, disabled = false, onselect }: {names:string[];artwork?:PackArtwork[];layout?:'grid'|'spotlight'|'poster';compact?:boolean;disabled?:boolean;onselect?:(name:string,kind:'mod'|'modpack')=>void} = $props();
    const entries = $derived(distinctFavourites(names, artwork, profiles.list));
    function fallback(event: Event) { const image = event.currentTarget as HTMLImageElement; if (!image.src.endsWith('/grass_block.png')) image.src = '/grass_block.png'; }
</script>

<div class="showcase-grid" class:showcase-spotlight={layout === 'spotlight' && !compact} class:showcase-poster={layout === 'poster' && !compact} class:showcase-compact={compact}>
    {#each entries as entry, index (entry.name)}
        <button type="button" class="showcase-pack" style="--i:{index}" disabled={disabled || !onselect} onclick={() => onselect?.(entry.title,entry.kind || 'modpack')}>
            <span class="showcase-art"><img src={entry.icon} alt="" loading="lazy" decoding="async" onerror={fallback} /></span>
            <span class="showcase-meta">
                <span class="showcase-title" title={entry.title}>{entry.title}</span>
                <span class="showcase-kind">{entry.kind === 'mod' ? 'Mod' : 'Modpack'}</span>
            </span>
        </button>
    {/each}
</div>

<style>
    .showcase-grid { display:grid; grid-template-columns:repeat(auto-fill,minmax(min(100%,168px),1fr)); gap:12px; }
    .showcase-pack { min-width:0; display:flex; flex-direction:column; gap:10px; padding:10px; border:1px solid rgb(var(--border)); border-radius:16px; background:rgb(var(--bg-elevated)); box-shadow:0 1px 2px rgb(0 0 0/.18); color:rgb(var(--fg)); text-align:left; opacity:1; animation:showcase-in 460ms cubic-bezier(.22,1,.36,1) backwards; animation-delay:calc(min(var(--i,0),8) * 45ms); transition:transform 220ms cubic-bezier(.22,1,.36,1),border-color 220ms ease,box-shadow 220ms ease; }
    .showcase-pack:not(:disabled) { cursor:pointer; }
    .showcase-pack:not(:disabled):hover { transform:translateY(-3px); border-color:rgb(var(--brand-400)/.55); box-shadow:0 16px 30px -14px rgb(0 0 0/.55); }
    .showcase-pack:not(:disabled):active { transform:translateY(-1px) scale(.995); }
    .showcase-pack:focus-visible { outline:2px solid rgb(var(--brand-400)); outline-offset:3px; }
    .showcase-art { display:grid; place-items:center; aspect-ratio:1; overflow:hidden; border:1px solid rgb(var(--fg)/.08); border-radius:12px; background:radial-gradient(120% 120% at 50% 0%,rgb(var(--brand-500)/.09),transparent 60%),rgb(var(--bg-subtle)); }
    .showcase-art img { width:82%; height:82%; object-fit:contain; border-radius:19%; filter:drop-shadow(0 8px 16px rgb(0 0 0/.32)); transition:transform 340ms cubic-bezier(.22,1,.36,1); }
    .showcase-pack:not(:disabled):hover .showcase-art img { transform:scale(1.07); }
    .showcase-meta { display:flex; min-width:0; flex-direction:column; gap:3px; padding:0 2px 2px; }
    .showcase-title { display:-webkit-box; min-height:2.7em; overflow:hidden; font-size:13px; font-weight:650; line-height:1.35; overflow-wrap:anywhere; -webkit-box-orient:vertical; -webkit-line-clamp:2; line-clamp:2; }
    .showcase-kind { display:inline-flex; align-items:center; gap:6px; font-size:10.5px; font-weight:600; letter-spacing:.08em; text-transform:uppercase; color:rgb(var(--fg-muted)); }
    .showcase-kind::before { width:5px; height:5px; flex-shrink:0; border-radius:999px; background:rgb(var(--brand-500)); content:""; }
    .showcase-poster { grid-template-columns:repeat(auto-fill,minmax(min(100%,196px),1fr)); }
    .showcase-poster .showcase-art { aspect-ratio:4/5; }
    .showcase-poster .showcase-art img { width:86%; height:86%; }
    .showcase-poster .showcase-title { font-size:14px; }
    .showcase-spotlight .showcase-pack:first-child { grid-column:1/-1; flex-direction:row; align-items:center; gap:18px; padding:14px; background:linear-gradient(120deg,rgb(var(--brand-500)/.14),rgb(var(--brand-500)/.03) 55%),rgb(var(--bg-elevated)); }
    .showcase-spotlight .showcase-pack:first-child .showcase-art { width:136px; height:136px; flex-shrink:0; aspect-ratio:auto; }
    .showcase-spotlight .showcase-pack:first-child .showcase-title { min-height:0; font-size:19px; font-weight:700; letter-spacing:-.01em; }
    .showcase-spotlight .showcase-pack:first-child .showcase-kind { font-size:11px; }
    .showcase-compact { grid-template-columns:1fr; gap:8px; }
    .showcase-compact .showcase-pack { flex-direction:row; align-items:center; gap:10px; padding:8px; border-radius:12px; }
    .showcase-compact .showcase-art { width:46px; height:46px; flex-shrink:0; aspect-ratio:auto; border-radius:10px; }
    .showcase-compact .showcase-art img { width:86%; height:86%; filter:drop-shadow(0 4px 8px rgb(0 0 0/.3)); }
    .showcase-compact .showcase-meta { gap:2px; padding:0; }
    .showcase-compact .showcase-title { min-height:0; font-size:12.5px; -webkit-line-clamp:1; line-clamp:1; }
    .showcase-compact .showcase-kind { font-size:10px; }
    @keyframes showcase-in { from { opacity:0; transform:translateY(8px); } to { opacity:1; transform:translateY(0); } }
    @media (prefers-reduced-motion:reduce) { .showcase-pack { animation:none; transition:none; } .showcase-art img { transition:none; } .showcase-pack:not(:disabled):hover,.showcase-pack:not(:disabled):active { transform:none; } .showcase-pack:not(:disabled):hover .showcase-art img { transform:none; } }
</style>
