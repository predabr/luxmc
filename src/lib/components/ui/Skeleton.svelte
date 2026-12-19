<script lang="ts">
	let {
		class: klass = '',
		variant = 'text',
		width,
		height
	}: {
		class?: string;
		variant?: 'text' | 'circular' | 'rectangular';
		width?: string;
		height?: string;
	} = $props();

	const variants = {
		text: 'h-4 rounded-md',
		circular: 'rounded-full',
		rectangular: 'rounded-xl'
	};
</script>

<div
	class="lux-skeleton relative overflow-hidden bg-fg/[0.07] {variants[variant]} {klass}"
	style:width={width}
	style:height={height}
	aria-hidden="true"
></div>

<style>
	.lux-skeleton::after {
		content: '';
		position: absolute;
		inset: 0;
		background: linear-gradient(100deg, transparent 20%, rgb(var(--fg) / 0.09) 50%, transparent 80%);
		transform: translateX(-100%);
		animation: lux-skeleton-shimmer 1600ms ease-in-out infinite;
		will-change: transform;
	}
	@keyframes lux-skeleton-shimmer {
		0% { transform: translateX(-100%); }
		55%, 100% { transform: translateX(100%); }
	}
	:global(html.no-ui-motion) .lux-skeleton::after,
	:global(html.no-anim) .lux-skeleton::after { animation: none; opacity: 0; }
	@media (prefers-reduced-motion: reduce) {
		:global(html:not(.force-ui-motion)) .lux-skeleton::after { animation: none; opacity: 0; }
	}
</style>
