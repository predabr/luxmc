<script lang="ts">
	interface Props {
		percent: number;
		active?: boolean;
		error?: boolean;
		done?: boolean;
		label?: string;
		class?: string;
	}

	let {
		percent = 0,
		active = false,
		error = false,
		done = false,
		label = "",
		class: className = "",
	}: Props = $props();

	const uid = $state(`snk${Math.random().toString(36).slice(2, 8)}`);
	const gradId = $derived(`${uid}-grad`);
	const clamped = $derived(Math.max(0, Math.min(100, Number.isFinite(percent) ? percent : 0)));
	const animating = $derived(active && !done && !error && clamped > 0 && clamped < 100);

	const wavePath = $derived.by(() => {
		const wl = 28;
		const amp = animating ? 3.1 : 0;
		const cy = 10;
		const cycles = 36;
		const k = wl * 0.182;
		let d = `M 0 ${cy}`;
		for (let i = 0; i < cycles; i += 1) {
			const x0 = i * wl;
			const xPeak = x0 + wl * 0.25;
			const xMid = x0 + wl * 0.5;
			const xTrough = x0 + wl * 0.75;
			const xEnd = x0 + wl;
			d += ` C ${x0 + k} ${cy - amp}, ${xPeak - k} ${cy - amp}, ${xPeak} ${cy - amp}`;
			d += ` C ${xPeak + k} ${cy - amp}, ${xMid - k} ${cy}, ${xMid} ${cy}`;
			d += ` C ${xMid + k} ${cy}, ${xTrough - k} ${cy + amp}, ${xTrough} ${cy + amp}`;
			d += ` C ${xTrough + k} ${cy + amp}, ${xEnd - k} ${cy}, ${xEnd} ${cy}`;
		}
		return d;
	});
</script>

<div class="snake-progress {className}" class:active={animating} class:done class:error>
	<div class="snake-bar" role="progressbar" aria-valuenow={Math.round(clamped)} aria-valuemin="0" aria-valuemax="100">
		<div class="snake-fill-clip" style="width: {clamped}%">
			<svg class="snake-svg" class:rippling={animating} viewBox="0 0 1008 20" preserveAspectRatio="none" aria-hidden="true">
				<defs>
					<linearGradient id={gradId} x1="0" y1="0" x2="1" y2="0">
						<stop offset="0%" stop-color={error ? "rgb(var(--danger))" : done ? "rgb(var(--success))" : "rgb(var(--brand-600))"} />
						<stop offset="60%" stop-color={error ? "rgb(var(--danger))" : done ? "rgb(var(--success))" : "rgb(var(--brand-400))"} />
						<stop offset="100%" stop-color={error ? "rgb(var(--danger))" : done ? "rgb(var(--success))" : "rgb(var(--brand-300))"} />
					</linearGradient>
				</defs>
				<path
					d={wavePath}
					fill="none"
					stroke={`url(#${gradId})`}
					stroke-width="4.2"
					stroke-linecap="round"
					stroke-linejoin="round"
				/>
			</svg>
		</div>

		{#if clamped > 1 && clamped < 100 && !error}
			<span class="snake-head" style="left: calc({clamped}% - 4px)"></span>
		{/if}

		{#if clamped < 99}
			<div class="snake-track-rest" style="left: calc({clamped}% + {clamped > 1 ? 8 : 0}px)"></div>
		{/if}
	</div>

	{#if label}
		<span class="snake-label">{label}</span>
	{/if}
</div>

<style>
	.snake-progress {
		width: 100%;
	}

	.snake-bar {
		position: relative;
		width: 100%;
		height: 20px;
		display: flex;
		align-items: center;
	}

	.snake-track-rest {
		position: absolute;
		right: 0;
		top: 50%;
		height: 4px;
		transform: translateY(-50%);
		border-radius: 999px;
		background: rgb(var(--fg) / 0.1);
		transition: left 0.35s cubic-bezier(0.22, 1, 0.36, 1);
	}

	.snake-fill-clip {
		position: relative;
		height: 20px;
		overflow: hidden;
		transition: width 0.35s cubic-bezier(0.22, 1, 0.36, 1);
		-webkit-mask-image: linear-gradient(90deg, #000 0%, #000 calc(100% - 3px), transparent 100%);
		mask-image: linear-gradient(90deg, #000 0%, #000 calc(100% - 3px), transparent 100%);
	}

	.snake-svg {
		position: absolute;
		left: 0;
		top: 0;
		width: 1008px;
		height: 20px;
		display: block;
		will-change: transform;
	}

	.snake-svg.rippling {
		animation: snake-crawl 0.85s linear infinite;
	}

	.snake-head {
		position: absolute;
		top: 50%;
		width: 8px;
		height: 8px;
		border-radius: 999px;
		background: rgb(var(--brand-300));
		box-shadow: 0 0 8px rgb(var(--brand-400) / 0.85);
		transform: translateY(-50%);
		transition: left 0.35s cubic-bezier(0.22, 1, 0.36, 1);
		pointer-events: none;
	}

	.snake-progress.active .snake-head {
		animation: snake-head-bob 0.85s ease-in-out infinite;
	}

	@keyframes snake-crawl {
		from {
			transform: translateX(0);
		}
		to {
			transform: translateX(-28px);
		}
	}

	@keyframes snake-head-bob {
		0%, 100% {
			transform: translateY(calc(-50% - 2px));
		}
		50% {
			transform: translateY(calc(-50% + 2px));
		}
	}

	.snake-label {
		display: block;
		margin-top: 6px;
		font-size: 11px;
		font-weight: 600;
		color: rgb(var(--fg-muted));
	}

	@media (prefers-reduced-motion: reduce) {
		.snake-svg.rippling,
		.snake-progress.active .snake-head {
			animation: none;
		}
	}
</style>
