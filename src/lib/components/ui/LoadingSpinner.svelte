<script lang="ts">
	import { translateUi as uiText } from '$lib/i18n/useTranslation.svelte';

	let { size = 'md', color = 'brand' }: { size?: 'sm' | 'md' | 'lg'; color?: 'brand' | 'white' | 'muted' } = $props();

	const sizes = { sm: 'h-5 w-5 border-2', md: 'h-7 w-7 border-[2.5px]', lg: 'h-10 w-10 border-[3px]' };
	const colors = {
		brand: 'border-brand-500',
		white: 'border-fg',
		muted: 'border-fg-muted'
	};
</script>

<div class="lux-spinner animate-spin rounded-full border-t-transparent {sizes[size]} {colors[color]}" role="status" aria-label={uiText('common.loading')}>
	<span class="sr-only">{uiText('common.loading')}</span>
</div>

<style>
	@media (prefers-reduced-motion: reduce) {
		:global(html:not(.force-ui-motion)) .lux-spinner { animation-duration: 2.4s; }
	}
</style>
