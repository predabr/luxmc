<script lang="ts">
	import { HardDrive, ArrowDown, Gauge, Zap } from "lucide-svelte";

	interface Props {
		values: number[];
		diskValues?: number[];
		format: (value: number) => string;
		title: string;
		diskTitle?: string;
		tone?: string;
		live?: boolean;
	}

	let {
		values,
		diskValues,
		format,
		title,
		diskTitle = "Disco (Leitura / Gravação)",
		tone = "brand",
		live = false,
	}: Props = $props();

	const uid = $state(`tc${Math.random().toString(36).slice(2, 9)}`);
	const netAreaId = $derived(`${uid}-net-area`);
	const netLineId = $derived(`${uid}-net-line`);
	const diskAreaId = $derived(`${uid}-disk-area`);
	const diskLineId = $derived(`${uid}-disk-line`);
	const barGradId = $derived(`${uid}-bar-grad`);

	const W = 560;
	const H = 176;
	const PAD_TOP = 16;
	const PAD_BOTTOM = 10;

	const netPeak = $derived(Math.max(0, ...values));
	const netLast = $derived(values[values.length - 1] ?? 0);
	const netActiveSamples = $derived(values.filter((v) => v > 0));
	const netAvg = $derived(
		netActiveSamples.length > 0
			? netActiveSamples.reduce((s, v) => s + v, 0) / netActiveSamples.length
			: 0
	);

	const hasDiskSeries = $derived(diskValues !== undefined);
	const diskSeries = $derived(
		diskValues && diskValues.length > 0 ? diskValues : Array(values.length).fill(0)
	);
	const diskPeak = $derived(Math.max(0, ...diskSeries));
	const diskLast = $derived(diskSeries[diskSeries.length - 1] ?? 0);
	const diskActiveSamples = $derived(diskSeries.filter((v) => v > 0));
	const diskAvg = $derived(
		diskActiveSamples.length > 0
			? diskActiveSamples.reduce((s, v) => s + v, 0) / diskActiveSamples.length
			: 0
	);

	const combinedPeak = $derived(Math.max(netPeak, hasDiskSeries ? diskPeak : 0));
	const scaleMax = $derived.by(() => {
		if (combinedPeak <= 0) return 10 * 1024 * 1024;
		const raw = combinedPeak * 1.18;
		const mb = 1024 * 1024;
		if (raw >= mb) {
			const steps = [1, 2, 5, 10, 20, 40, 80, 120, 200, 500, 1000];
			const found = steps.find((s) => s * mb >= raw);
			return (found ?? Math.ceil(raw / mb / 50) * 50) * mb;
		}
		const kb = 1024;
		const kbSteps = [64, 128, 256, 512, 1024];
		const foundKb = kbSteps.find((s) => s * kb >= raw);
		return (foundKb ?? 1024) * kb;
	});

	function buildSmoothPath(series: number[], maxVal: number): string {
		if (series.length === 0) return `M0,${H - PAD_BOTTOM}`;
		const usableH = H - PAD_TOP - PAD_BOTTOM;
		const pts = series.map((v, i) => {
			const ratio = Math.max(0, Math.min(1, v / maxVal));
			return {
				x: (i / Math.max(1, series.length - 1)) * W,
				y: H - PAD_BOTTOM - ratio * usableH,
			};
		});
		if (pts.length === 1) return `M${pts[0].x.toFixed(2)},${pts[0].y.toFixed(2)}`;
		let d = `M${pts[0].x.toFixed(2)},${pts[0].y.toFixed(2)}`;
		for (let i = 0; i < pts.length - 1; i += 1) {
			const p0 = pts[Math.max(0, i - 1)];
			const p1 = pts[i];
			const p2 = pts[i + 1];
			const p3 = pts[Math.min(pts.length - 1, i + 2)];
			const c1x = p1.x + (p2.x - p0.x) / 6;
			const c1y = Math.max(PAD_TOP, Math.min(H - PAD_BOTTOM, p1.y + (p2.y - p0.y) / 6));
			const c2x = p2.x - (p3.x - p1.x) / 6;
			const c2y = Math.max(PAD_TOP, Math.min(H - PAD_BOTTOM, p2.y - (p3.y - p1.y) / 6));
			d += ` C${c1x.toFixed(2)},${c1y.toFixed(2)} ${c2x.toFixed(2)},${c2y.toFixed(2)} ${p2.x.toFixed(2)},${p2.y.toFixed(2)}`;
		}
		return d;
	}

	const netLine = $derived(buildSmoothPath(values, scaleMax));
	const netArea = $derived(`${netLine} L${W},${H - PAD_BOTTOM} L0,${H - PAD_BOTTOM} Z`);
	const diskLine = $derived(buildSmoothPath(diskSeries, scaleMax));
	const diskArea = $derived(`${diskLine} L${W},${H - PAD_BOTTOM} L0,${H - PAD_BOTTOM} Z`);

	const netBars = $derived(
		values.map((v, i) => {
			const barW = W / Math.max(1, values.length);
			const usableH = H - PAD_TOP - PAD_BOTTOM;
			const h = v > 0 ? Math.max(3, (Math.min(v, scaleMax) / scaleMax) * usableH) : 0;
			return {
				x: i * barW + barW * 0.22,
				y: H - PAD_BOTTOM - h,
				w: Math.max(2, barW * 0.56),
				h,
			};
		})
	);

	const netDotY = $derived(
		H - PAD_BOTTOM - Math.max(0, Math.min(1, netLast / scaleMax)) * (H - PAD_TOP - PAD_BOTTOM)
	);
	const diskDotY = $derived(
		H - PAD_BOTTOM - Math.max(0, Math.min(1, diskLast / scaleMax)) * (H - PAD_TOP - PAD_BOTTOM)
	);

	let hoverIndex = $state<number | null>(null);
	const hoverX = $derived(
		hoverIndex !== null ? (hoverIndex / Math.max(1, values.length - 1)) * W : 0
	);
	const hoverNet = $derived(hoverIndex !== null ? (values[hoverIndex] ?? 0) : 0);
	const hoverDisk = $derived(hoverIndex !== null ? (diskSeries[hoverIndex] ?? 0) : 0);
	const hoverPct = $derived(
		hoverIndex !== null ? (hoverIndex / Math.max(1, values.length - 1)) * 100 : 0
	);

	function handlePointerMove(event: PointerEvent) {
		const target = event.currentTarget as HTMLElement | null;
		if (!target || values.length === 0) return;
		const rect = target.getBoundingClientRect();
		const ratio = Math.max(0, Math.min(1, (event.clientX - rect.left) / Math.max(1, rect.width)));
		hoverIndex = Math.round(ratio * (values.length - 1));
	}

	function handlePointerLeave() {
		hoverIndex = null;
	}
</script>

<div class="telemetry-wrap {tone}">
	<div class="kpi-grid">
		<div class="kpi-card net">
			<div class="kpi-top">
				<span class="kpi-badge net-badge">
					<span class="dot net-dot" class:live={live && netLast > 0}></span>
					<ArrowDown class="h-3.5 w-3.5" />
					{title}
				</span>
				<span class="kpi-value">{format(netLast)}</span>
			</div>
			<div class="kpi-meta">
				<span><Zap class="h-3 w-3 text-brand-400" /> Pico <strong>{format(netPeak)}</strong></span>
				<span><Gauge class="h-3 w-3 text-fg-subtle" /> Média <strong>{format(netAvg)}</strong></span>
			</div>
		</div>

		{#if hasDiskSeries}
			<div class="kpi-card disk">
				<div class="kpi-top">
					<span class="kpi-badge disk-badge">
						<span class="dot disk-dot" class:live={live && diskLast > 0}></span>
						<HardDrive class="h-3.5 w-3.5" />
						{diskTitle}
					</span>
					<span class="kpi-value disk-val">{format(diskLast)}</span>
				</div>
				<div class="kpi-meta">
					<span><Zap class="h-3 w-3 text-success" /> Pico <strong>{format(diskPeak)}</strong></span>
					<span><Gauge class="h-3 w-3 text-fg-subtle" /> Média <strong>{format(diskAvg)}</strong></span>
				</div>
			</div>
		{/if}
	</div>

	<div
		class="chart-stage"
		role="img"
		aria-label={`${title}: ${format(netLast)}`}
		onpointermove={handlePointerMove}
		onpointerleave={handlePointerLeave}
	>
		<svg viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" class="telemetry-svg" aria-hidden="true">
			<defs>
				<linearGradient id={netAreaId} x1="0" y1="0" x2="0" y2="1">
					<stop offset="0%" stop-color="rgb(var(--brand-400))" stop-opacity="0.34" />
					<stop offset="65%" stop-color="rgb(var(--brand-500))" stop-opacity="0.09" />
					<stop offset="100%" stop-color="rgb(var(--brand-500))" stop-opacity="0" />
				</linearGradient>
				<linearGradient id={netLineId} x1="0" y1="0" x2="1" y2="0">
					<stop offset="0%" stop-color="rgb(var(--brand-500))" stop-opacity="0.55" />
					<stop offset="55%" stop-color="rgb(var(--brand-400))" stop-opacity="1" />
					<stop offset="100%" stop-color="rgb(var(--brand-300))" stop-opacity="1" />
				</linearGradient>
				<linearGradient id={barGradId} x1="0" y1="0" x2="0" y2="1">
					<stop offset="0%" stop-color="rgb(var(--brand-400))" stop-opacity="0.34" />
					<stop offset="100%" stop-color="rgb(var(--brand-500))" stop-opacity="0.04" />
				</linearGradient>
				<linearGradient id={diskAreaId} x1="0" y1="0" x2="0" y2="1">
					<stop offset="0%" stop-color="rgb(var(--success))" stop-opacity="0.22" />
					<stop offset="100%" stop-color="rgb(var(--success))" stop-opacity="0" />
				</linearGradient>
				<linearGradient id={diskLineId} x1="0" y1="0" x2="1" y2="0">
					<stop offset="0%" stop-color="rgb(var(--success))" stop-opacity="0.5" />
					<stop offset="100%" stop-color="rgb(var(--success))" stop-opacity="1" />
				</linearGradient>
			</defs>

			<line x1="0" y1="16" x2={W} y2="16" class="grid-line" />
			<line x1="0" y1="66" x2={W} y2="66" class="grid-line" />
			<line x1="0" y1="116" x2={W} y2="116" class="grid-line" />
			<line x1="0" y1={H - PAD_BOTTOM} x2={W} y2={H - PAD_BOTTOM} class="base-line" />

			{#each netBars as bar, i (i)}
				{#if bar.h > 0}
					<rect
						x={bar.x.toFixed(2)}
						y={bar.y.toFixed(2)}
						width={bar.w.toFixed(2)}
						height={bar.h.toFixed(2)}
						rx="2"
						fill={`url(#${barGradId})`}
					/>
				{/if}
			{/each}

			{#if hasDiskSeries && diskPeak > 0}
				<path d={diskArea} fill={`url(#${diskAreaId})`} />
				<path
					d={diskLine}
					fill="none"
					stroke={`url(#${diskLineId})`}
					stroke-width="2"
					stroke-dasharray="4 3"
					stroke-linecap="round"
					stroke-linejoin="round"
				/>
			{/if}

			{#if netPeak > 0}
				<path d={netArea} fill={`url(#${netAreaId})`} />
				<path
					d={netLine}
					fill="none"
					stroke={`url(#${netLineId})`}
					stroke-width="2.4"
					stroke-linecap="round"
					stroke-linejoin="round"
				/>
			{/if}

			{#if live && netLast > 0}
				<circle cx={W - 3} cy={netDotY.toFixed(2)} r="5.5" class="net-live-halo" />
				<circle cx={W - 3} cy={netDotY.toFixed(2)} r="3" class="net-live-dot" />
			{/if}

			{#if hasDiskSeries && live && diskLast > 0}
				<circle cx={W - 3} cy={diskDotY.toFixed(2)} r="2.6" class="disk-live-dot" />
			{/if}

			{#if hoverIndex !== null}
				<line x1={hoverX.toFixed(2)} y1={PAD_TOP} x2={hoverX.toFixed(2)} y2={H - PAD_BOTTOM} class="hover-line" />
			{/if}
		</svg>

		<div class="axis-labels" aria-hidden="true">
			<span>{combinedPeak > 0 ? format(scaleMax) : "10 MB/s"}</span>
			<span>{combinedPeak > 0 ? format(scaleMax * 0.5) : "5 MB/s"}</span>
			<span>0</span>
		</div>

		{#if combinedPeak === 0}
			<div class="idle-overlay" aria-hidden="true">
				<span>Aguardando tráfego de rede e gravação em disco</span>
			</div>
		{/if}

		{#if hoverIndex !== null && combinedPeak > 0}
			<div
				class="hover-tooltip"
				style:left={`${Math.min(78, Math.max(8, hoverPct))}%`}
			>
				<span class="tt-row"><i class="tt-dot net-dot"></i>{format(hoverNet)}</span>
				{#if hasDiskSeries}
					<span class="tt-row"><i class="tt-dot disk-dot"></i>{format(hoverDisk)}</span>
				{/if}
			</div>
		{/if}
	</div>

	<div class="legend-bar">
		<span class="legend-item"><i class="legend-swatch net-swatch"></i>Download (Rede)</span>
		{#if hasDiskSeries}
			<span class="legend-item"><i class="legend-swatch disk-swatch"></i>Disco (Leitura / Gravação)</span>
		{/if}
		<span class="legend-scale">Escala automática · {combinedPeak > 0 ? `máx ${format(scaleMax)}` : "em espera"}</span>
	</div>
</div>

<style>
	.telemetry-wrap {
		display: flex;
		flex-direction: column;
		gap: 12px;
	}

	.kpi-grid {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
		gap: 10px;
	}

	.kpi-card {
		display: flex;
		flex-direction: column;
		gap: 8px;
		padding: 12px 14px;
		border-radius: 12px;
		border: 1px solid rgb(var(--fg) / 0.08);
		background: linear-gradient(155deg, rgb(var(--bg) / 0.72), rgb(var(--bg-subtle) / 0.32));
	}

	.kpi-card.net {
		border-color: rgb(var(--brand-400) / 0.22);
	}

	.kpi-card.disk {
		border-color: rgb(var(--success) / 0.22);
	}

	.kpi-top {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
	}

	.kpi-badge {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		font-size: 11px;
		font-weight: 700;
		letter-spacing: 0.01em;
	}

	.net-badge { color: rgb(var(--brand-300)); }
	.disk-badge { color: rgb(var(--success)); }

	.kpi-value {
		font-family: ui-monospace, SFMono-Regular, monospace;
		font-variant-numeric: tabular-nums;
		font-size: 16px;
		font-weight: 800;
		color: rgb(var(--fg));
	}

	.kpi-value.disk-val {
		color: rgb(var(--success));
	}

	.kpi-meta {
		display: flex;
		align-items: center;
		gap: 14px;
		font-size: 11px;
		color: rgb(var(--fg-muted));
		font-family: ui-monospace, SFMono-Regular, monospace;
		font-variant-numeric: tabular-nums;
	}

	.kpi-meta span {
		display: inline-flex;
		align-items: center;
		gap: 4px;
	}

	.kpi-meta strong {
		color: rgb(var(--fg));
		font-weight: 700;
	}

	.dot {
		width: 7px;
		height: 7px;
		border-radius: 50%;
		opacity: 0.5;
	}
	.net-dot { background: rgb(var(--brand-400)); }
	.disk-dot { background: rgb(var(--success)); }
	.dot.live { opacity: 1; animation: pulseDot 1.3s ease-in-out infinite; }

	@keyframes pulseDot {
		0%, 100% { opacity: 0.5; transform: scale(0.85); }
		50% { opacity: 1; transform: scale(1.18); }
	}

	.chart-stage {
		position: relative;
		height: 184px;
		border-radius: 12px;
		border: 1px solid rgb(var(--fg) / 0.08);
		background:
			radial-gradient(ellipse 80% 55% at 50% 0%, rgb(var(--brand-500) / 0.09), transparent 70%),
			linear-gradient(180deg, rgb(var(--bg) / 0.78), rgb(var(--bg) / 0.45));
		padding: 8px 58px 8px 10px;
		overflow: hidden;
		cursor: crosshair;
	}

	.telemetry-svg {
		width: 100%;
		height: 100%;
		display: block;
	}

	.grid-line {
		stroke: rgb(var(--fg) / 0.065);
		stroke-width: 1;
		stroke-dasharray: 2 5;
	}

	.base-line {
		stroke: rgb(var(--fg) / 0.14);
		stroke-width: 1;
	}

	.hover-line {
		stroke: rgb(var(--fg) / 0.28);
		stroke-width: 1;
		stroke-dasharray: 3 3;
	}

	.net-live-halo {
		fill: rgb(var(--brand-400) / 0.25);
	}

	.net-live-dot {
		fill: rgb(var(--brand-300));
		filter: drop-shadow(0 0 5px rgb(var(--brand-400)));
	}

	.disk-live-dot {
		fill: rgb(var(--success));
		filter: drop-shadow(0 0 4px rgb(var(--success)));
	}

	.axis-labels {
		position: absolute;
		top: 10px;
		right: 10px;
		bottom: 10px;
		display: flex;
		flex-direction: column;
		justify-content: space-between;
		align-items: flex-end;
		font-size: 10px;
		font-weight: 600;
		font-family: ui-monospace, SFMono-Regular, monospace;
		font-variant-numeric: tabular-nums;
		color: rgb(var(--fg-subtle));
		pointer-events: none;
	}

	.idle-overlay {
		position: absolute;
		inset: 0;
		display: grid;
		place-items: center;
		pointer-events: none;
	}

	.idle-overlay span {
		padding: 5px 12px;
		border-radius: 999px;
		border: 1px solid rgb(var(--fg) / 0.08);
		background: rgb(var(--bg-elevated) / 0.72);
		font-size: 11px;
		font-weight: 600;
		color: rgb(var(--fg-muted));
	}

	.hover-tooltip {
		position: absolute;
		top: 10px;
		transform: translateX(-50%);
		display: flex;
		align-items: center;
		gap: 10px;
		padding: 5px 10px;
		border-radius: 8px;
		border: 1px solid rgb(var(--fg) / 0.14);
		background: rgb(var(--bg-elevated) / 0.94);
		box-shadow: 0 8px 20px rgb(0 0 0 / 0.35);
		font-family: ui-monospace, SFMono-Regular, monospace;
		font-size: 11px;
		font-weight: 700;
		color: rgb(var(--fg));
		pointer-events: none;
		white-space: nowrap;
	}

	.tt-row {
		display: inline-flex;
		align-items: center;
		gap: 5px;
	}

	.tt-dot {
		display: inline-block;
		width: 6px;
		height: 6px;
		border-radius: 50%;
	}

	.legend-bar {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 14px;
		font-size: 11px;
		color: rgb(var(--fg-muted));
	}

	.legend-item {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		font-weight: 600;
	}

	.legend-swatch {
		display: inline-block;
		width: 12px;
		height: 3px;
		border-radius: 2px;
	}

	.net-swatch {
		background: rgb(var(--brand-400));
	}

	.disk-swatch {
		background: rgb(var(--success));
	}

	.legend-scale {
		margin-left: auto;
		font-family: ui-monospace, SFMono-Regular, monospace;
		font-size: 10px;
		color: rgb(var(--fg-subtle));
	}
</style>
