<script lang="ts">
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { catalogTypes } from "$lib/utils/catalogTypes";

	let { selectedType = $bindable("Modpack") }: { selectedType: string } = $props();
</script>

<nav class="catalog-navigation" aria-label={uiText("ui.931d062a37647b8d")}>
	{#each catalogTypes as type (type.id)}
		<button type="button" class="catalog-type" aria-pressed={selectedType === type.id} aria-current={selectedType === type.id ? "page" : undefined} onclick={() => selectedType = type.id}>
			<type.icon class="type-icon h-4 w-4" aria-hidden="true" />
			<span>{uiText(type.labelKey)}</span>
		</button>
	{/each}
</nav>

<style>
	.catalog-navigation { display: inline-flex; flex-wrap: wrap; gap: 4px; padding: 4px; border: 1px solid rgb(var(--border)); border-radius: 12px; background: rgb(var(--bg-subtle)); }
	.catalog-type {
		display: flex; align-items: center; gap: 10px; min-width: 0; min-height: 38px;
		padding: 0 14px; border: 1px solid transparent; border-radius: 8px;
		background: transparent; color: rgb(var(--fg-muted)); font-size: 12px; font-weight: 600; text-align: left;
		transition: color 140ms ease, background-color 140ms ease, border-color 140ms ease;
	}
	.catalog-type span { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
	.catalog-type:hover { background: rgb(var(--fg) / .055); color: rgb(var(--fg)); }
	.catalog-type[aria-current="page"] {
		border-color: rgb(var(--brand-500) / .35); background: rgb(var(--brand-700) / .32);
		color: rgb(var(--brand-400));
		box-shadow: none;
	}
	:global(.type-icon) { flex: none; opacity: .8; }
	.catalog-type[aria-current="page"] :global(.type-icon) { opacity: 1; }
	.catalog-type:focus-visible { outline: 2px solid rgb(var(--brand-action)); outline-offset: 2px; }
	:global(html.has-custom-wallpaper) .catalog-navigation { background-color: rgb(var(--bg-subtle)) !important; backdrop-filter: none !important; }
	:global(html.has-custom-wallpaper) .catalog-type { backdrop-filter: none !important; }
	@media (max-width: 760px) { .catalog-type { min-height: 38px; padding-inline: 10px; } }
	@media (prefers-reduced-motion: reduce) { .catalog-type { transition: none; } }
</style>
