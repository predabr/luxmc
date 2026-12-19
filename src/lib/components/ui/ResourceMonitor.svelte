<script lang="ts">
import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { Cpu, MemoryStick } from "lucide-svelte";

	type Reading = {
		cpuPercent: number;
		memMb: number;
		ts: number;
	};

	type Props = {
		pid: number | null;
		running: boolean;
	};

	let { pid, running }: Props = $props();

	const MAX_READINGS = 60;
	const readings: Reading[] = Array.from({ length: MAX_READINGS }, () => ({ cpuPercent: 0, memMb: 0, ts: 0 }));
	let idx = $state(0);
	let sampledPid: number | null = null;

	async function sampleProcess(_pid: number): Promise<Reading | null> {
		return null;
	}

	$effect(() => {
		if (!running || pid === null) return;
		const currentPid = pid;
		if (sampledPid !== currentPid) {
			sampledPid = currentPid;
			for (const reading of readings) {
				reading.cpuPercent = 0;
				reading.memMb = 0;
				reading.ts = 0;
			}
			idx = 0;
		}
		let active = true;
		let inFlight = false;
		let handle: ReturnType<typeof setInterval> | null = null;
		const tick = async () => {
			if (!active || inFlight || document.hidden) return;
			inFlight = true;
			try {
				const sample = await sampleProcess(currentPid);
				if (!active || !sample) return;
				readings[idx] = sample;
				idx = (idx + 1) % MAX_READINGS;
			} catch {
			} finally {
				inFlight = false;
			}
		};
		const start = () => {
			if (handle !== null || document.hidden) return;
			void tick();
			handle = setInterval(() => void tick(), 2000);
		};
		const stop = () => {
			if (handle !== null) clearInterval(handle);
			handle = null;
		};
		const onVisibility = () => {
			if (document.hidden) stop();
			else start();
		};
		document.addEventListener("visibilitychange", onVisibility);
		start();
		return () => {
			active = false;
			stop();
			document.removeEventListener("visibilitychange", onVisibility);
		};
	});

	const current = $derived.by(() => {
		const reading = readings[idx === 0 ? MAX_READINGS - 1 : idx - 1];
		return reading.ts > 0 ? reading : null;
	});

	const max = $derived.by(() => {
		void idx;
		let peak = 1024;
		for (const reading of readings) {
			if (reading.ts > 0 && reading.memMb > peak) peak = reading.memMb;
		}
		return peak;
	});
</script>

<div
	class="flex items-stretch gap-3 rounded-lg p-2"
	style="border: 1px solid rgb(var(--border)); background: rgb(var(--bg-subtle));"
>
	<div class="flex flex-1 items-center gap-2">
		<MemoryStick class="h-3.5 w-3.5" style="color: rgb(var(--brand-400));" />
		<div class="flex-1">
			<p class="text-[10px] uppercase tracking-wide" style="color: rgb(var(--fg-subtle));">
				{uiText("ui.85a389ca028406b9")}
			</p>
			<p class="text-sm font-medium" style="color: rgb(var(--fg));">
				{current ? `${(current.memMb / 1024).toFixed(1)} GB` : "—"}
			</p>
			<div
				class="mt-1 h-1 w-full overflow-hidden rounded-full"
				style="background: rgb(var(--fg) / 0.04);"
			>
				<div
					class="h-full"
					style="width: {current ? Math.min(100, (current.memMb / max) * 100) : 0}%; background: rgb(var(--brand-500));"
				></div>
			</div>
		</div>
	</div>
	<div class="flex flex-1 items-center gap-2">
		<Cpu class="h-3.5 w-3.5" style="color: rgb(var(--brand-400));" />
		<div class="flex-1">
			<p class="text-[10px] uppercase tracking-wide" style="color: rgb(var(--fg-subtle));">
				{uiText("ui.e418d7715b448bbe")}
			</p>
			<p class="text-sm font-medium" style="color: rgb(var(--fg));">
				{current ? `${current.cpuPercent.toFixed(1)} %` : "—"}
			</p>
			<div
				class="mt-1 h-1 w-full overflow-hidden rounded-full"
				style="background: rgb(var(--fg) / 0.04);"
			>
				<div
					class="h-full"
					style="width: {current ? Math.min(100, current.cpuPercent) : 0}%; background: rgb(var(--brand-500));"
				></div>
			</div>
		</div>
	</div>
</div>
