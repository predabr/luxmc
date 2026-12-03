<script lang="ts">
	import { onMount } from 'svelte';
	import { downloadActivity } from '$lib/stores/downloadActivity.svelte';
	import { translateUi as uiText } from '$lib/i18n/useTranslation.svelte';
	import { formatSpeed, formatBytes } from '$lib/utils/downloadFormat';
	import { Activity, HardDrive, Download, ArrowDown, ArrowUp } from 'lucide-svelte';
	import { storageListDrives, storageDownloadRoot } from '$lib/api/system';
	import type { DriveInfo } from '$lib/api/types';
	import TransferChart from '$lib/components/downloads/TransferChart.svelte';

	let downloadSamples = $state<number[]>([0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
	let writeSamples = $state<number[]>([0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
	let drives = $state<DriveInfo[]>([]);
	let currentRoot = $state('');
	let activeDriveInfo = $state<DriveInfo | undefined>();
	let now = $state(Date.now());
	let writtenBytes = $state(0);
	let smoothSpeed = $state(0);
	let lastBytes = $state(0);
	let lastSampleAt = $state(Date.now());

	const driveLetter = $derived(
		(currentRoot.match(/^([A-Za-z]):/)?.[1]
			|| activeDriveInfo?.path.match(/^([A-Za-z]):/)?.[1]
			|| 'C').toUpperCase()
	);

	const active = $derived(downloadActivity.active);
	const liveSpeed = $derived(active ? Math.max(downloadActivity.current?.speed?.bytesPerSecond ?? 0, smoothSpeed) : smoothSpeed);
	const peak = $derived(Math.max(...downloadSamples, ...writeSamples));

	$effect(() => {
		if (active) now = Date.now();
	});

	async function loadDrives() {
		try {
			drives = await storageListDrives();
			const info = await storageDownloadRoot();
			currentRoot = info.path;
			activeDriveInfo = drives.find(d => info.path.toLowerCase().startsWith(d.path.toLowerCase()));
		} catch {
			// silent
		}
	}

	function init() {
		void loadDrives();
		const timer = setInterval(() => {
			const ts = Date.now();
			const bytes = downloadActivity.current?.bytesDownloaded ?? 0;
			const elapsed = ts - lastSampleAt;

			if (elapsed >= 600) {
				activeDriveInfo = drives.find(d => currentRoot.toLowerCase().startsWith(d.path.toLowerCase())) || activeDriveInfo;
				const secs = Math.max(0.001, elapsed / 1000);
				const write = bytes < lastBytes ? 0 : Math.max(0, (bytes - lastBytes) / secs);
				lastBytes = bytes;
				lastSampleAt = ts;

				if (write > 0) writtenBytes += Math.round(write * secs);
				smoothSpeed = write > 0 ? smoothSpeed * 0.35 + write * 0.65 : smoothSpeed * 0.55;

				downloadSamples = [...downloadSamples.slice(1), downloadActivity.speedBps > 0 ? Math.max(smoothSpeed, downloadActivity.speedBps) : 0];
				writeSamples = [...writeSamples.slice(1), write];
				now = ts;
			} else if (active) {
				now = ts;
			}
		}, 250);

		const driveRefresh = setInterval(loadDrives, 30000);

		return () => {
			clearInterval(timer);
			clearInterval(driveRefresh);
		};
	}

	onMount(init);
</script>

<section class="speed-monitor relative overflow-hidden rounded-2xl border border-white/[0.06] bg-bg p-5 shadow-lg">
	<div class="absolute top-0 left-0 right-0 h-px bg-gradient-to-r from-transparent via-brand-400 to-transparent opacity-30"></div>

	<div class="flex items-center justify-between">
		<h2 class="flex items-center gap-2.5 text-sm font-bold text-fg">
			<Activity class="h-4 w-4 text-brand-400" />
			{uiText('downloadsDesign.speed')}
		</h2>
		<span class="flex items-center gap-1.5 rounded-full border border-white/[0.08] bg-white/[0.03] px-2.5 py-1 text-[10px] font-semibold uppercase tracking-wider text-fg-muted">
			<span class="h-1.5 w-1.5 rounded-full {active ? 'bg-brand-400 animate-pulse' : 'bg-fg-muted'}"></span>
			{uiText('downloadsDesign.live')}
		</span>
	</div>

	<div class="mt-4 space-y-5">
		<div>
			<TransferChart
				values={downloadSamples}
				format={formatSpeed}
				title={uiText('downloadsDesign.downloadSpeed')}
				tone="brand"
				live={active}
			/>
		</div>

		<div>
			<TransferChart
				values={writeSamples}
				format={formatSpeed}
				title={uiText('downloadsDesign.writeSpeed')}
				tone="pink"
				live={active}
			/>
		</div>

		{#if activeDriveInfo}
			<div class="rounded-xl border border-white/[0.06] bg-white/[0.02] p-4">
				<div class="flex items-center justify-between">
					<span class="flex items-center gap-2 text-xs font-semibold text-fg">
						<HardDrive class="h-3.5 w-3.5 text-fg-muted" />
						{uiText('downloadsDesign.diskLocal', { drive: driveLetter })}
					</span>
					<span class="font-mono text-[10px] tabular-nums text-fg-muted">{uiText('downloadsDesign.diskUsage', { used: formatBytes(Math.max(0, activeDriveInfo.totalBytes - activeDriveInfo.freeBytes)), total: formatBytes(activeDriveInfo.totalBytes) })}</span>
				</div>
				<div class="mt-2.5 h-2 rounded-full bg-fg/5">
					<div class="h-full rounded-full bg-gradient-to-r from-brand-500 to-brand-400 transition-all duration-500" style="width: {activeDriveInfo.totalBytes > 0 ? ((activeDriveInfo.totalBytes - activeDriveInfo.freeBytes) / activeDriveInfo.totalBytes) * 100 : 0}%"></div>
				</div>
			</div>
		{/if}
	</div>
</section>

{#if !active}
<section class="speed-monitor relative overflow-hidden rounded-2xl border border-white/[0.06] bg-bg p-6 text-center shadow-lg">
	<div class="absolute top-0 left-0 right-0 h-px bg-gradient-to-r from-transparent via-brand-400 to-transparent opacity-30"></div>
	<div class="flex flex-col items-center justify-center gap-3 text-fg-muted">
		<Download class="h-8 w-8 opacity-30" />
		<span class="text-sm font-medium">{uiText('downloadsDesign.noDownloads')}</span>
	</div>
</section>
{/if}

<style>
	.speed-monitor {
		backdrop-filter: blur(12px);
	}
</style>