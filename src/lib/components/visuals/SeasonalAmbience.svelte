<script lang="ts">
	import { SEASONAL_THEMES, type SeasonalThemeId } from "$lib/utils/seasonalTheme";

	type Props = {
		season: SeasonalThemeId;
		veilOnly?: boolean;
	};

	let { season, veilOnly = false }: Props = $props();
	const theme = $derived(SEASONAL_THEMES[season]);
</script>

<div
	class="lux-seasonal lux-seasonal--{season}"
	aria-hidden="true"
	style:--season-veil={theme.veil}
	style:--season-glow={theme.glow}
	style:--season-particle={theme.particle}
>
	<span class="lux-seasonal-veil"></span>
	{#if !veilOnly}
		<span class="lux-seasonal-particles lux-seasonal-particles--a"></span>
		<span class="lux-seasonal-particles lux-seasonal-particles--b"></span>
	{/if}
</div>

<style>
	.lux-seasonal {
		position: absolute;
		inset: 0;
		overflow: hidden;
		pointer-events: none;
		contain: strict;
		isolation: isolate;
		--season-opacity: 1;
		opacity: var(--season-opacity);
		animation: lux-seasonal-in 700ms cubic-bezier(0.22, 1, 0.36, 1) both;
	}
	.lux-seasonal-veil {
		position: absolute;
		inset: -10%;
		background:
			radial-gradient(90% 62% at 50% -14%, rgb(var(--season-glow) / 0.13), transparent 62%),
			radial-gradient(72% 54% at 88% 108%, rgb(var(--season-veil) / 0.34), transparent 68%),
			radial-gradient(64% 48% at 6% 96%, rgb(var(--season-veil) / 0.22), transparent 70%);
		animation: lux-seasonal-breathe 16s ease-in-out infinite alternate;
	}
	.lux-seasonal-particles {
		position: absolute;
		inset: -6%;
		background-repeat: no-repeat;
	}
	.lux-seasonal-particles--a {
		background-image:
			radial-gradient(circle at 8% 18%, rgb(var(--season-particle) / 0.5) 0 1.2px, transparent 1.9px),
			radial-gradient(circle at 17% 64%, rgb(var(--season-particle) / 0.38) 0 1px, transparent 1.7px),
			radial-gradient(circle at 26% 34%, rgb(var(--season-particle) / 0.44) 0 1.3px, transparent 2px),
			radial-gradient(circle at 38% 82%, rgb(var(--season-particle) / 0.34) 0 1px, transparent 1.7px),
			radial-gradient(circle at 47% 12%, rgb(var(--season-particle) / 0.46) 0 1.2px, transparent 1.9px),
			radial-gradient(circle at 58% 52%, rgb(var(--season-particle) / 0.36) 0 1px, transparent 1.7px),
			radial-gradient(circle at 66% 26%, rgb(var(--season-particle) / 0.48) 0 1.3px, transparent 2px),
			radial-gradient(circle at 74% 74%, rgb(var(--season-particle) / 0.34) 0 1px, transparent 1.7px),
			radial-gradient(circle at 83% 40%, rgb(var(--season-particle) / 0.44) 0 1.2px, transparent 1.9px),
			radial-gradient(circle at 92% 16%, rgb(var(--season-particle) / 0.4) 0 1px, transparent 1.7px),
			radial-gradient(circle at 95% 88%, rgb(var(--season-particle) / 0.36) 0 1.2px, transparent 1.9px),
			radial-gradient(circle at 31% 94%, rgb(var(--season-particle) / 0.32) 0 1px, transparent 1.7px);
		animation: lux-seasonal-drift-a 28s ease-in-out infinite alternate;
	}
	.lux-seasonal-particles--b {
		opacity: 0.65;
		background-image:
			radial-gradient(circle at 12% 42%, rgb(var(--season-particle) / 0.4) 0 0.9px, transparent 1.5px),
			radial-gradient(circle at 22% 88%, rgb(var(--season-particle) / 0.34) 0 0.9px, transparent 1.5px),
			radial-gradient(circle at 34% 58%, rgb(var(--season-particle) / 0.42) 0 0.9px, transparent 1.5px),
			radial-gradient(circle at 44% 30%, rgb(var(--season-particle) / 0.36) 0 0.9px, transparent 1.5px),
			radial-gradient(circle at 54% 90%, rgb(var(--season-particle) / 0.38) 0 0.9px, transparent 1.5px),
			radial-gradient(circle at 62% 68%, rgb(var(--season-particle) / 0.34) 0 0.9px, transparent 1.5px),
			radial-gradient(circle at 71% 8%, rgb(var(--season-particle) / 0.42) 0 0.9px, transparent 1.5px),
			radial-gradient(circle at 79% 56%, rgb(var(--season-particle) / 0.36) 0 0.9px, transparent 1.5px),
			radial-gradient(circle at 88% 70%, rgb(var(--season-particle) / 0.4) 0 0.9px, transparent 1.5px),
			radial-gradient(circle at 4% 78%, rgb(var(--season-particle) / 0.34) 0 0.9px, transparent 1.5px);
		animation: lux-seasonal-drift-b 36s ease-in-out infinite alternate;
	}
	@keyframes lux-seasonal-in {
		from { opacity: 0; }
		to { opacity: var(--season-opacity); }
	}
	@keyframes lux-seasonal-breathe {
		from { opacity: 0.82; }
		to { opacity: 1; }
	}
	@keyframes lux-seasonal-drift-a {
		from { transform: translate3d(0, -7px, 0); }
		to { transform: translate3d(5px, 11px, 0); }
	}
	@keyframes lux-seasonal-drift-b {
		from { transform: translate3d(4px, 9px, 0); }
		to { transform: translate3d(-4px, -8px, 0); }
	}
	:global(html.light) .lux-seasonal {
		--season-opacity: 0.5;
	}
	:global(html.platform-linux) .lux-seasonal-particles {
		animation: none;
	}
	:global(html.scroll-active) .lux-seasonal-particles,
	:global(html.platform-linux:has(.settings-floating-dialog, .settings-page)) .lux-seasonal :is(.lux-seasonal-veil, .lux-seasonal-particles) {
		animation-play-state: paused;
	}
	:global(html.no-anim) .lux-seasonal,
	:global(html.no-anim) .lux-seasonal :is(.lux-seasonal-veil, .lux-seasonal-particles),
	:global(html.no-ui-motion) .lux-seasonal,
	:global(html.no-ui-motion) .lux-seasonal :is(.lux-seasonal-veil, .lux-seasonal-particles),
	:global(html.perf-mode) .lux-seasonal,
	:global(html.perf-mode) .lux-seasonal :is(.lux-seasonal-veil, .lux-seasonal-particles),
	:global(html.resource-busy) .lux-seasonal :is(.lux-seasonal-veil, .lux-seasonal-particles) {
		animation: none;
	}
	@media (prefers-reduced-motion: reduce) {
		:global(html:not(.force-ui-motion)) .lux-seasonal,
		:global(html:not(.force-ui-motion)) .lux-seasonal :is(.lux-seasonal-veil, .lux-seasonal-particles) {
			animation: none;
		}
	}
</style>
