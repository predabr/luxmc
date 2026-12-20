<script lang="ts">
	import { onMount } from "svelte";
	import { startVisibleInterval } from "$lib/utils/visiblePolling";
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import {
		Activity,
		Download,
		HardDrive,
		CheckCircle2,
		CircleDashed,
		Package,
		Trash2,
		FolderOpen,
		RotateCcw,
		Boxes,
		Image,
		Sparkles,
		Layers,
		Pause,
		X,
	} from "lucide-svelte";
	import { open as openFolderDialog } from "@tauri-apps/plugin-dialog";
	import SnakeProgress from "$lib/components/downloads/SnakeProgress.svelte";
	import TransferChart from "$lib/components/downloads/TransferChart.svelte";
	import {
		downloadActivity,
		type CompletedDownload,
		type DownloadKind,
	} from "$lib/stores/downloadActivity.svelte";
	import { modpackInstallation } from "$lib/stores/modpackInstallation.svelte";
	import {
		storageListDrives,
		storageDownloadRoot,
		storageSetDownloadRoot,
		storageResetDownloadRoot,
		storageOpenPath,
		networkThroughputSample,
	} from "$lib/api/system";
	import type { DownloadProgress, DriveInfo } from "$lib/api/types";
	import { formatBytes, formatSpeed, formatEta } from "$lib/utils/downloadFormat";

	const PHASE_LABEL: Record<string, string> = {
		package: "Preparando modpack",
		preparing: "Preparando instalação",
		downloading: "Baixando",
		files: "Baixando arquivos",
		mods: "Baixando mods",
		overrides: "Aplicando configurações",
		extracting: "Extraindo pacote",
		validation: "Validando integridade",
		indexing: "Indexando",
		java: "Instalando Java",
		complete: "Concluído",
	};

	const KIND_LABEL: Record<DownloadKind, string> = {
		modpack: "Modpack",
		mod: "Mod",
		resourcepack: "Resource Pack",
		shader: "Shader",
		datapack: "Datapack",
		world: "Mundo",
		minecraft: "Minecraft",
		update: "Atualização",
		content: "Conteúdo",
	};

	let progress = $state<DownloadProgress | null>(null);
	let history = $state<CompletedDownload[]>([]);
	let speedSamples = $state<number[]>(Array(48).fill(0));
	let diskSamples = $state<number[]>(Array(48).fill(0));
	let speed = $state(0);
	let diskSpeed = $state(0);

	let drives = $state<DriveInfo[]>([]);
	let rootPath = $state("");
	let activeDrive = $state<DriveInfo | undefined>();
	let customRoot = $state(false);
	let rootBusy = $state(false);
	let rootError = $state("");

	const modpackTask = $derived(modpackInstallation.state);
	const modpackActive = $derived(Boolean(modpackTask.busy && modpackTask.item));
	const activeMeta = $derived(downloadActivity.activeMeta);
	const active = $derived(modpackActive || progress !== null || activeMeta !== null);
	const activeName = $derived.by(() => {
		if (modpackActive) return modpackTask.name || modpackTask.item?.title || "Modpack";
		if (activeMeta?.name) return activeMeta.name;
		if (progress) return PHASE_LABEL[progress.phase] ?? "Download em andamento";
		return "Nenhum download ativo";
	});
	const waitingQueue = $derived(
		modpackInstallation.jobs.filter((job) => {
			if (job.status === "running" || job.id === modpackInstallation.currentId) return false;
			if (active && job.name === activeName) return false;
			return job.status === "queued" || job.status === "paused";
		})
	);
	const downloadedBytes = $derived(downloadActivity.sessionDownloadedBytes);
	const totalBytes = $derived(downloadActivity.sessionTotalBytes);

	const phaseLabel = $derived.by(() => {
		if (modpackActive) {
			return modpackTask.text || PHASE_LABEL[modpackTask.phase] || "Instalando modpack";
		}
		if (progress) return PHASE_LABEL[progress.phase] ?? progress.phase;
		return "Preparando";
	});

	const activeKind = $derived<DownloadKind>(
		modpackActive ? "modpack" : (activeMeta?.kind ?? "content")
	);

	const activeIconUrl = $derived(
		modpackActive ? (modpackTask.item?.iconUrl || "") : (activeMeta?.iconUrl || "")
	);

	const percent = $derived.by(() => {
		const unified = downloadActivity.unifiedPercent;
		if (modpackActive && modpackTask.percent >= 0) {
			return Math.min(99, Math.max(unified, modpackTask.percent));
		}
		return Math.min(99, Math.max(0, unified));
	});

	const eta = $derived(formatEta(Math.max(0, totalBytes - downloadedBytes), speed));
	const totalDownloaded = $derived(
		history.reduce((sum, item) => sum + (item.totalBytes || item.bytes), 0) + downloadedBytes
	);

	const driveLetter = $derived(
		(rootPath.match(/^([A-Za-z]):/)?.[1] || activeDrive?.path.match(/^([A-Za-z]):/)?.[1] || "C").toUpperCase()
	);
	const diskUsedPercent = $derived.by(() => {
		if (!activeDrive || activeDrive.totalBytes <= 0) return 0;
		return Math.min(100, Math.max(0, ((activeDrive.totalBytes - activeDrive.freeBytes) / activeDrive.totalBytes) * 100));
	});

	function kindLabel(kind?: DownloadKind): string {
		if (!kind) return "Instalado";
		return KIND_LABEL[kind] ?? "Instalado";
	}

	function timeAgo(ts: number): string {
		const seconds = Math.max(0, Math.floor((Date.now() - ts) / 1000));
		if (seconds < 60) return "agora";
		const minutes = Math.floor(seconds / 60);
		if (minutes < 60) return `há ${minutes} min`;
		const hours = Math.floor(minutes / 60);
		if (hours < 24) return `há ${hours} h`;
		const days = Math.floor(hours / 24);
		return `há ${days} d`;
	}

	function clearHistory(): void {
		downloadActivity.clearHistory();
		history = [];
	}

	async function loadStorage(): Promise<void> {
		const [list, root] = await Promise.all([storageListDrives(), storageDownloadRoot()]);
		drives = list;
		rootPath = root.path;
		customRoot = root.configured;
		activeDrive = list.find((drive) => root.path.toLowerCase().startsWith(drive.path.toLowerCase()));
	}

	const visibleDrives = $derived.by(() => {
		const seen = new Set<string>();
		const out: typeof drives = [];
		const ignored = new Set(["/boot", "/boot/efi", "/root", "/srv", "/var/cache", "/var/log", "/var/tmp", "/tmp", "/home"]);
		for (const drive of drives) {
			const clean = drive.path.replace(/\/+$/, "") || "/";
			if (ignored.has(clean) && clean !== activeDrive?.path?.replace(/\/+$/, "")) continue;
			const sig = `${drive.totalBytes}:${Math.round(drive.freeBytes / (1024 * 1024 * 64))}`;
			if (seen.has(sig) && clean !== activeDrive?.path?.replace(/\/+$/, "")) continue;
			seen.add(sig);
			out.push(drive);
		}
		return out;
	});

	async function openDownloadsFolder(): Promise<void> {
		if (!rootPath) return;
		rootError = "";
		try {
			await storageOpenPath(rootPath);
		} catch (err) {
			rootError = err instanceof Error ? err.message : String(err);
		}
	}

	async function changeRoot(): Promise<void> {
		rootError = "";
		try {
			const picked = await openFolderDialog({
				directory: true,
				multiple: false,
				title: "Pasta de downloads",
			});
			if (typeof picked !== "string" || !picked) return;
			rootBusy = true;
			await storageSetDownloadRoot(picked);
			await loadStorage();
		} catch (err) {
			rootError = err instanceof Error ? err.message : String(err);
		} finally {
			rootBusy = false;
		}
	}

	async function resetRoot(): Promise<void> {
		rootError = "";
		rootBusy = true;
		try {
			await storageResetDownloadRoot();
			await loadStorage();
		} catch (err) {
			rootError = err instanceof Error ? err.message : String(err);
		} finally {
			rootBusy = false;
		}
	}

	onMount(() => {
		void (async () => {
			try {
				await loadStorage();
			} catch {
			}
		})();

		downloadActivity.start();
		void modpackInstallation.initialize().catch(() => {});

		const sync = () => {
			const current = downloadActivity.current;
			progress = current ? { ...current } : null;
			history = downloadActivity.history.slice();
			speed = downloadActivity.speedBps;
			diskSpeed = downloadActivity.diskReadBps;
			speedSamples = [...speedSamples.slice(1), speed];
			diskSamples = [...diskSamples.slice(1), diskSpeed];
		};

		let disposed = false;
		let samplingNet = false;
		const sampleNetwork = async () => {
			if (disposed || samplingNet || !active) return;
			samplingNet = true;
			try {
				const sample = await networkThroughputSample();
				if (!disposed) {
					downloadActivity.recordNetworkSample(sample.receivedBytesPerSecond, active);
				}
			} catch {}
			finally {
				samplingNet = false;
			}
		};

		sync();
		const stopSync = startVisibleInterval(sync, 350);
		const stopNet = startVisibleInterval(() => {
			if (active) void sampleNetwork();
		}, 650);

		return () => {
			disposed = true;
			stopSync();
			stopNet();
		};
	});
</script>

<svelte:head>
	<title>{uiText("downloadsDesign.title")}</title>
</svelte:head>

<div class="downloads-page lux-page-enter text-left">
	<header data-solid-surface class="page-head">
		<div class="head-left">
			<div class="head-icon">
				<Download class="h-6 w-6" />
			</div>
			<div>
				<h1>{uiText("downloadsDesign.title")}</h1>
				<p>{uiText("downloadsDesign.subtitle")}</p>
			</div>
		</div>
		<button type="button" class="ghost-btn" onclick={openDownloadsFolder} disabled={!rootPath}>
			<FolderOpen class="h-5 w-5 shrink-0" />
			{uiText("downloadsDesign.openFolder")}
		</button>
	</header>

	<div class="stats-row">
		<div data-solid-surface class="stat">
			<span class="stat-icon"><Download class="h-5 w-5" /></span>
			<div>
				<p class="stat-label">{uiText("downloadsDesign.totalDownloaded")}</p>
				<p class="stat-value">{formatBytes(totalDownloaded)}</p>
			</div>
		</div>
		<div data-solid-surface class="stat">
			<span class="stat-icon"><CheckCircle2 class="h-5 w-5" /></span>
			<div>
				<p class="stat-label">{uiText("downloadsDesign.completed")}</p>
				<p class="stat-value">{history.length}</p>
			</div>
		</div>
	</div>

	<div class="content-grid">
		<div class="main-col">
			{#if active}
				<section data-solid-surface class="hero">
					<div class="hero-cover">
						{#if activeIconUrl}
							<img src={activeIconUrl} alt="" class="hero-cover-img" />
						{:else}
							<Package class="h-9 w-9" />
						{/if}
					</div>

					<div class="hero-body">
						<div class="hero-top">
							<div class="hero-title-wrap">
								<div class="eyebrow-row">
									<span class="eyebrow"><span class="pulse"></span>{kindLabel(activeKind)}</span>
									<span class="phase-chip">{phaseLabel}</span>
								</div>
								<h2 class="hero-name" title={activeName}>{activeName}</h2>
							</div>
							<div class="hero-percent">{Math.round(percent)}<span>%</span></div>
						</div>

						<div class="hero-snake">
							<SnakeProgress percent={Math.max(percent, 2)} active={active} error={false} done={false} />
						</div>

						<div class="hero-footer">
							<div class="hero-meta">
								{#if totalBytes > 0}
									<span class="meta-strong">{formatBytes(downloadedBytes)} <span class="meta-sep">/</span> {formatBytes(totalBytes)}</span>
								{:else if downloadedBytes > 0}
									<span class="meta-strong">{formatBytes(downloadedBytes)}</span>
								{/if}
								<span><Activity class="meta-icon" />{formatSpeed(speed)}</span>
								<span><HardDrive class="meta-icon-disk" />{formatSpeed(diskSpeed)}</span>
								{#if totalBytes > 0 && speed > 0}
									<span>ETA {eta}</span>
								{/if}
							</div>

							{#if modpackActive}
								<div class="hero-actions">
									{#if waitingQueue.length > 0}
										<button type="button" class="mini-action" onclick={() => modpackInstallation.pause()} disabled={modpackTask.cancelling}>
											<Pause class="h-5 w-5 shrink-0" /> {uiText("downloadsDesign.pause")}
										</button>
									{/if}
									<button type="button" class="mini-action danger" onclick={() => modpackInstallation.cancel()} disabled={modpackTask.cancelling}>
										<X class="h-5 w-5 shrink-0" /> {uiText("downloadsDesign.cancel")}
									</button>
								</div>
							{/if}
						</div>
					</div>
				</section>
			{:else}
				<section data-solid-surface class="hero idle-hero">
					<div class="hero-cover idle-cover">
						<CircleDashed class="h-9 w-9" />
					</div>
					<div class="hero-body">
						<div class="hero-title-wrap">
							<span class="eyebrow">{uiText("downloadsDesign.progress")}</span>
							<h2 class="hero-name">{uiText("downloadsDesign.noTransfers")}</h2>
						</div>
						<p class="idle-hint" role="status">{uiText("downloadsDesign.idleHint")}</p>
					</div>
				</section>
			{/if}

			<section data-solid-surface class="card chart-card">
				<div class="card-head">
					<h3><Activity class="h-5 w-5 shrink-0" />{uiText("downloadsDesign.networkDisk")}</h3>
					<span class="live-tag" class:on={active}><span class="live-dot"></span>{uiText("downloadsDesign.live")}</span>
				</div>
				<TransferChart
					values={speedSamples}
					diskValues={diskSamples}
					format={formatSpeed}
					title={uiText("downloadsDesign.downloadSpeedTitle")}
					diskTitle={uiText("downloadsDesign.diskSpeedTitle")}
					live={active}
				/>
			</section>
		</div>

		<aside class="side-col">
			<section data-solid-surface class="storage-panel">
				<div class="card-head">
					<h3><HardDrive class="h-5 w-5 shrink-0" />{uiText("downloadsDesign.diskSpace")}</h3>
					<span class="drive-chip">{driveLetter}:</span>
				</div>

				<p class="storage-used">{formatBytes(activeDrive ? activeDrive.totalBytes - activeDrive.freeBytes : 0)} <span>{uiText("downloadsDesign.ofTotal", { total: formatBytes(activeDrive?.totalBytes ?? 0) })}</span></p>
				<div class="disk-bar">
					<div class="disk-fill" style="width: {diskUsedPercent}%"></div>
				</div>
				<div class="disk-meta">
					<span>{uiText("downloadsDesign.percentUsed", { percent: Math.round(diskUsedPercent) })}</span>
					<span>{uiText("downloadsDesign.freeAmount", { amount: formatBytes(activeDrive?.freeBytes ?? 0) })}</span>
				</div>

				<div class="storage-divider"></div>

				<div class="root-info" title={rootPath || "—"}>
					<span class="root-label">{uiText("downloadsDesign.downloadFolder")}</span>
					<strong class="root-value">{rootPath || "—"}</strong>
				</div>

				<div class="storage-actions">
					<button type="button" class="mini-btn" onclick={openDownloadsFolder} disabled={!rootPath}>
						<FolderOpen class="h-5 w-5 shrink-0" />
						{uiText("downloadsDesign.openFolder")}
					</button>
					<button type="button" class="mini-btn" onclick={changeRoot} disabled={rootBusy}>
						<HardDrive class="h-5 w-5 shrink-0" />
						{uiText("downloadsDesign.browseFolder")}
					</button>
					{#if customRoot}
						<button type="button" class="mini-btn" onclick={resetRoot} disabled={rootBusy}>
							<RotateCcw class="h-5 w-5 shrink-0" />
							{uiText("downloadsDesign.resetLocation")}
						</button>
					{/if}
				</div>
				{#if rootError}
					<p class="storage-error" role="alert">{rootError}</p>
				{/if}

				{#if visibleDrives.length > 1}
					<div class="storage-divider"></div>
					<div class="drive-list">
						{#each visibleDrives as drive (drive.path)}
							<div class="drive-row" class:selected={drive.path === activeDrive?.path}>
								<span class="drive-name">{drive.path === "/" ? uiText("downloadsDesign.systemDrive") : drive.path.replace("\\", "").replace(":", "")}</span>
								<span class="drive-free">{uiText("downloadsDesign.freeAmount", { amount: formatBytes(drive.freeBytes) })}</span>
							</div>
						{/each}
					</div>
				{/if}
			</section>

			<section data-solid-surface class="storage-panel">
				<div class="card-head">
					<h3><Package class="h-5 w-5 shrink-0" />{uiText("downloadsDesign.queue")}</h3>
					<span class="queue-count">{waitingQueue.length}</span>
				</div>
				{#if waitingQueue.length > 0}
					<div class="queued-list lux-list-stagger">
						{#each waitingQueue as job (job.id)}
							<div class="queued-row">
								<span class="queued-title" title={job.name}>{job.name}</span>
								<div class="queued-actions">
									<span class="queued-badge">{job.status === "paused" ? uiText("downloadsDesign.pausedLabel") : uiText("downloadsDesign.queuedLabel")}</span>
									<button
										type="button"
										class="queued-remove"
										title={uiText("downloadsDesign.removeFromQueue")} aria-label={uiText("downloadsDesign.removeFromQueue")}
										onclick={() => modpackInstallation.remove(job.id)}
									>
										<X class="h-5 w-5 shrink-0" />
									</button>
								</div>
							</div>
						{/each}
					</div>
				{:else}
					<p class="queue-empty" role="status">{uiText("downloadsDesign.queueEmptyHint")}</p>
				{/if}
			</section>
		</aside>
	</div>

	<section data-solid-surface class="card history-card">
		<div class="card-head">
			<h3><CheckCircle2 class="h-5 w-5 shrink-0" />{uiText("downloadsDesign.transfers")}</h3>
			{#if history.length > 0}
				<button type="button" class="text-btn" onclick={clearHistory}><Trash2 class="h-5 w-5 shrink-0" />{uiText("common.clear")}</button>
			{/if}
		</div>

		{#if history.length === 0}
			<div class="empty-history">
				<CircleDashed class="h-9 w-9" />
				<p role="status">{uiText("downloadsDesign.historyEmptyHint")}</p>
			</div>
		{:else}
			<ul class="history-list lux-list-stagger">
				{#each history as item (item.id)}
					<li class="history-item">
						<span class="history-icon">
							{#if item.iconUrl}
								<img src={item.iconUrl} alt="" class="history-thumb" />
							{:else if item.kind === "minecraft"}
								<img src="/grass_block.png" alt="Minecraft" class="h-6 w-6 object-contain [image-rendering:pixelated]" />
							{:else if item.kind === "mod"}
								<Boxes class="h-4 w-4" />
							{:else if item.kind === "resourcepack"}
								<Image class="h-4 w-4" />
							{:else if item.kind === "shader"}
								<Sparkles class="h-4 w-4" />
							{:else if item.kind === "datapack"}
								<Layers class="h-4 w-4" />
							{:else}
								<Package class="h-4 w-4" />
							{/if}
						</span>
						<div class="history-main">
							<div class="history-title-row">
								<span class="history-name" title={item.name}>{item.name}</span>
								<span class="history-kind">{kindLabel(item.kind)}</span>
							</div>
							<span class="history-sub">{uiText("downloadsDesign.installedOk", { time: timeAgo(item.finishedAt) })}</span>
						</div>
						<div class="history-side">
							{#if (item.totalBytes || item.bytes) > 0}
								<span class="history-size">{formatBytes(item.totalBytes || item.bytes)}</span>
							{/if}
							<span class="history-date">{timeAgo(item.finishedAt)}</span>
						</div>
						<span class="history-check"><CheckCircle2 class="h-4 w-4" /></span>
					</li>
				{/each}
			</ul>
		{/if}
	</section>
</div>

<style>
	.downloads-page {
		min-height: 100%;
		padding: 4px;
		color: rgb(var(--fg));
	}

	.page-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 16px;
		flex-wrap: wrap;
		margin-bottom: 18px;
		padding: 20px;
		border: 1px solid rgb(var(--border));
		border-radius: 16px;
		background: rgb(var(--surface-card));
		box-shadow: var(--shadow-soft);
		text-align: left;
	}
	.head-left { display: flex; align-items: center; gap: 14px; }
	.head-icon {
		display: flex;
		align-items: center;
		justify-content: center;
		width: 48px;
		height: 48px;
		border: 1px solid rgb(var(--brand-500) / 0.3);
		border-radius: 12px;
		color: rgb(var(--brand-400));
		background: rgb(var(--brand-500) / 0.15);
	}
	.page-head h1 { font-size: 24px; font-weight: 600; letter-spacing: -0.02em; text-align: left; }
	.page-head p { margin-top: 4px; font-size: 14px; color: rgb(var(--fg-muted)); text-align: left; }

	.ghost-btn {
		display: inline-flex;
		align-items: center;
		justify-content: flex-start;
		gap: 8px;
		min-height: var(--btn-h-md);
		padding: 0 var(--btn-px-md);
		border-radius: var(--btn-radius);
		border: 1px solid rgb(var(--fg) / 0.1);
		background: rgb(var(--surface-input));
		font-size: var(--btn-font-md);
		font-weight: 600;
		color: rgb(var(--fg));
		cursor: pointer;
		transition: background-color var(--motion-fast) var(--ease-standard), border-color var(--motion-fast) var(--ease-standard), transform var(--motion-fast) var(--ease-out);
	}
	.ghost-btn:hover:not(:disabled) { background: rgb(var(--surface-hover)); border-color: rgb(var(--fg) / 0.18); }
	.ghost-btn:active:not(:disabled) { transform: scale(var(--motion-press-scale)); }
	.ghost-btn:focus-visible, .mini-btn:focus-visible, .mini-action:focus-visible, .text-btn:focus-visible, .queued-remove:focus-visible { outline: 2px solid rgb(var(--brand-action)); outline-offset: 2px; }
	.ghost-btn:disabled, .mini-btn:disabled { opacity: 0.45; cursor: not-allowed; }

	.stats-row {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: 12px;
		margin-bottom: 16px;
	}
	.stat {
		display: flex;
		align-items: center;
		gap: 14px;
		padding: 16px;
		border: 1px solid rgb(var(--border));
		border-radius: 16px;
		background: rgb(var(--surface-card));
		box-shadow: var(--shadow-soft);
		text-align: left;
	}
	.stat-icon {
		display: flex;
		align-items: center;
		justify-content: center;
		width: 40px;
		height: 40px;
		border-radius: 10px;
		color: rgb(var(--brand-400));
		background: rgb(var(--brand-500) / 0.12);
		flex-shrink: 0;
	}
	.stat-label { font-size: 11px; font-weight: 600; text-transform: uppercase; letter-spacing: 0.06em; color: rgb(var(--fg-muted)); }
	.stat-value { margin-top: 2px; font-size: 19px; font-weight: 800; font-family: ui-monospace, SFMono-Regular, monospace; font-variant-numeric: tabular-nums; }

	.content-grid {
		display: grid;
		grid-template-columns: minmax(0, 1.65fr) minmax(290px, 0.9fr);
		gap: 16px;
		align-items: stretch;
	}
	.main-col, .side-col { display: flex; flex-direction: column; gap: 14px; min-height: 0; }
	.chart-card { flex: 1; display: flex; flex-direction: column; justify-content: space-between; min-height: 300px; }

	.hero {
		display: flex;
		gap: 18px;
		padding: 20px;
		border: 1px solid rgb(var(--border));
		border-radius: 16px;
		background: rgb(var(--surface-card));
		box-shadow: var(--shadow-soft);
		text-align: left;
	}
	.hero-cover {
		position: relative;
		display: flex;
		align-items: center;
		justify-content: center;
		width: 88px;
		height: 88px;
		border-radius: 12px;
		flex-shrink: 0;
		padding: 6px;
		border: 1px solid rgb(var(--brand-500) / 0.3);
		color: rgb(var(--brand-400));
		background: rgb(var(--brand-500) / 0.15);
		overflow: hidden;
	}
	.hero-cover-img {
		width: 100%;
		height: 100%;
		border-radius: 8px;
		object-fit: cover;
	}
	.hero-body { flex: 1; min-width: 0; }
	.hero-top { display: flex; align-items: flex-start; justify-content: space-between; gap: 14px; }
	.hero-title-wrap { min-width: 0; }
	.eyebrow-row { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
	.eyebrow {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		font-size: 11px;
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.08em;
		color: rgb(var(--brand-300));
	}
	.phase-chip {
		font-size: 11px;
		font-weight: 600;
		color: rgb(var(--fg-muted));
	}
	.pulse { width: 7px; height: 7px; border-radius: 50%; background: rgb(var(--brand-400)); animation: pulse 1.2s ease-in-out infinite; }
	@keyframes pulse { 0%, 100% { opacity: 0.35; transform: scale(0.8); } 50% { opacity: 1; transform: scale(1); } }
	.hero-name {
		margin-top: 4px;
		font-size: 19px;
		font-weight: 800;
		letter-spacing: -0.01em;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.hero-percent {
		font-size: 30px;
		font-weight: 800;
		line-height: 1;
		font-family: ui-monospace, SFMono-Regular, monospace;
		font-variant-numeric: tabular-nums;
		color: rgb(var(--fg));
	}
	.hero-percent span { font-size: 14px; color: rgb(var(--fg-muted)); margin-left: 2px; }

	.hero-snake {
		margin-top: 12px;
	}
	.hero-footer {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
		flex-wrap: wrap;
		margin-top: 10px;
	}
	.hero-meta {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: 14px;
		font-size: 12px;
		font-family: ui-monospace, SFMono-Regular, monospace;
		font-variant-numeric: tabular-nums;
		color: rgb(var(--fg-muted));
	}
	.hero-meta > span { display: inline-flex; align-items: center; gap: 5px; }
	.meta-strong { color: rgb(var(--fg)); font-weight: 700; }
	.meta-sep { color: rgb(var(--fg-subtle)); }
	:global(.meta-icon) { height: 13px; width: 13px; color: rgb(var(--brand-400)); }
	:global(.meta-icon-disk) { height: 13px; width: 13px; color: rgb(var(--success)); }

	.hero-actions { display: flex; align-items: center; gap: 6px; }
	.mini-action {
		display: inline-flex;
		align-items: center;
		justify-content: flex-start;
		gap: 8px;
		min-height: var(--btn-h-md);
		padding: 0 var(--btn-px-md);
		border: 1px solid rgb(var(--fg) / 0.1);
		border-radius: var(--btn-radius);
		background: rgb(var(--surface-input));
		font-size: var(--btn-font-md);
		font-weight: 600;
		color: rgb(var(--fg));
		cursor: pointer;
		transition: background-color var(--motion-fast) var(--ease-standard), border-color var(--motion-fast) var(--ease-standard), transform var(--motion-fast) var(--ease-out);
	}
	.mini-action:hover:not(:disabled) { background: rgb(var(--surface-hover)); }
	.mini-action:active:not(:disabled) { transform: scale(var(--motion-press-scale)); }
	.mini-action:disabled { opacity: 0.45; cursor: not-allowed; }
	.mini-action.danger { color: rgb(var(--danger)); background: rgb(var(--danger) / 0.1); }
	.mini-action.danger:hover:not(:disabled) { background: rgb(var(--danger) / 0.18); }

	.idle-cover { border-color: rgb(var(--border)); background: rgb(var(--surface-raised)); color: rgb(var(--fg-subtle)); }
	.idle-hero { align-items: center; }
	.idle-hint { margin-top: 5px; font-size: 12px; color: rgb(var(--fg-muted)); }

	.card {
		padding: 20px;
		border-radius: 16px;
		border: 1px solid rgb(var(--border));
		background: rgb(var(--surface-card));
		box-shadow: var(--shadow-soft);
		text-align: left;
	}

	.storage-panel {
		padding: 20px;
		border-radius: 16px;
		background: rgb(var(--surface-card));
		border: 1px solid rgb(var(--border));
		box-shadow: var(--shadow-soft);
		text-align: left;
	}

	.card-head { display: flex; align-items: center; justify-content: space-between; gap: 12px; margin-bottom: 14px; }
	.card-head h3 { display: flex; align-items: center; gap: 8px; font-size: 15px; font-weight: 600; color: rgb(var(--fg)); text-align: left; }
	.card-head h3 :global(svg) { color: rgb(var(--brand-400)); }

	.live-tag {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		padding: 3px 9px;
		border-radius: 999px;
		background: rgb(var(--fg) / 0.06);
		font-size: 10px;
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.05em;
		color: rgb(var(--fg-muted));
	}
	.live-tag.on { color: rgb(var(--brand-300)); background: rgb(var(--brand-500) / 0.14); }
	.live-dot { width: 6px; height: 6px; border-radius: 50%; background: currentColor; opacity: 0.4; }
	.live-tag.on .live-dot { opacity: 1; animation: pulse 1.2s ease-in-out infinite; }

	.drive-chip {
		padding: 3px 9px;
		border-radius: 7px;
		font-family: ui-monospace, monospace;
		font-size: 11px;
		font-weight: 700;
		color: rgb(var(--brand-300));
		background: rgb(var(--brand-500) / 0.14);
	}
	.storage-used { font-size: 22px; font-weight: 800; font-family: ui-monospace, monospace; font-variant-numeric: tabular-nums; }
	.storage-used span { font-size: 12px; font-weight: 500; color: rgb(var(--fg-muted)); }
	.disk-bar { margin-top: 10px; height: 8px; border-radius: 999px; background: rgb(var(--surface-input)); overflow: hidden; }
	.disk-fill { height: 100%; border-radius: 999px; background: rgb(var(--brand-500)); transition: width var(--motion-slow) var(--ease-out); }
	.disk-meta { display: flex; justify-content: space-between; margin-top: 7px; font-size: 11px; color: rgb(var(--fg-muted)); font-family: ui-monospace, monospace; }

	.storage-divider {
		height: 1px;
		margin: 14px 0;
		background: rgb(var(--fg) / 0.06);
	}

	.root-info {
		display: flex;
		flex-direction: column;
		gap: 3px;
	}
	.root-label {
		font-size: 10px;
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.06em;
		color: rgb(var(--fg-subtle));
	}
	.root-value {
		font-family: ui-monospace, monospace;
		font-size: 11px;
		font-weight: 600;
		color: rgb(var(--fg-muted));
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.storage-actions { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 10px; }
	.mini-btn {
		display: inline-flex;
		align-items: center;
		justify-content: flex-start;
		gap: 8px;
		min-height: var(--btn-h-md);
		padding: 0 var(--btn-px-md);
		border-radius: var(--btn-radius);
		border: 1px solid rgb(var(--fg) / 0.1);
		background: rgb(var(--surface-input));
		font-size: var(--btn-font-md);
		font-weight: 600;
		color: rgb(var(--fg));
		cursor: pointer;
		transition: background-color var(--motion-fast) var(--ease-standard), border-color var(--motion-fast) var(--ease-standard), transform var(--motion-fast) var(--ease-out);
	}
	.mini-btn:hover:not(:disabled) { background: rgb(var(--surface-hover)); border-color: rgb(var(--fg) / 0.18); }
	.mini-btn:active:not(:disabled) { transform: scale(var(--motion-press-scale)); }
	.storage-error { margin-top: 10px; padding: 12px 14px; border: 1px solid rgb(var(--danger) / 0.4); border-radius: 12px; background: rgb(var(--surface-raised)); font-size: 14px; font-weight: 500; color: rgb(var(--danger)); text-align: left; }

	.drive-list { display: flex; flex-direction: column; gap: 4px; }
	.drive-row {
		display: flex;
		justify-content: space-between;
		padding: 7px 10px;
		border-radius: 8px;
		font-size: 12px;
		color: rgb(var(--fg-muted));
		background: transparent;
		transition: background 0.15s ease;
	}
	.drive-row:hover { background: rgb(var(--fg) / 0.04); }
	.drive-row.selected { color: rgb(var(--fg)); background: rgb(var(--brand-500) / 0.12); }
	.drive-name { font-weight: 700; font-family: ui-monospace, monospace; }
	.drive-free { font-family: ui-monospace, monospace; }

	.queue-count { min-width: 22px; height: 22px; padding: 0 7px; border-radius: 999px; display: inline-flex; align-items: center; justify-content: center; font-size: 11px; font-weight: 800; color: rgb(var(--brand-300)); background: rgb(var(--brand-500) / 0.14); }
	.queue-empty { padding: 14px; border: 1px dashed rgb(var(--border)); border-radius: 12px; background: rgb(var(--surface-raised)); font-size: 14px; color: rgb(var(--fg-muted)); text-align: left; }
	.queued-list { display: flex; flex-direction: column; gap: 6px; }
	.queued-row { display: flex; align-items: center; justify-content: space-between; gap: 8px; padding: 8px 8px 8px 14px; border: 1px solid rgb(var(--border)); border-radius: 12px; background: rgb(var(--surface-raised)); font-size: 14px; text-align: left; }
	.queued-title { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 600; }
	.queued-actions { display: inline-flex; align-items: center; gap: 6px; flex-shrink: 0; }
	.queued-badge { font-size: 10px; color: rgb(var(--fg-muted)); }
	.queued-remove { display: inline-flex; align-items: center; justify-content: center; width: var(--btn-h-md); height: var(--btn-h-md); border-radius: var(--btn-radius); color: rgb(var(--fg-muted)); cursor: pointer; transition: color var(--motion-fast) var(--ease-standard), background-color var(--motion-fast) var(--ease-standard), transform var(--motion-fast) var(--ease-out); }
	.queued-remove:active { transform: scale(var(--motion-press-scale)); }
	.queued-remove:hover { color: rgb(var(--danger)); background: rgb(var(--danger) / 0.12); }

	.history-card { margin-top: 16px; }
	.text-btn { display: inline-flex; align-items: center; justify-content: flex-start; gap: 8px; min-height: var(--btn-h-md); font-size: var(--btn-font-md); font-weight: 600; color: rgb(var(--fg-muted)); padding: 0 var(--btn-px-md); border-radius: var(--btn-radius); cursor: pointer; transition: color var(--motion-fast) var(--ease-standard), background-color var(--motion-fast) var(--ease-standard), transform var(--motion-fast) var(--ease-out); }
	.text-btn:active { transform: scale(var(--motion-press-scale)); }
	.text-btn:hover { color: rgb(var(--danger)); background: rgb(var(--danger) / 0.1); }
	.empty-history { display: flex; flex-direction: column; align-items: flex-start; justify-content: center; gap: 12px; padding: 28px; border: 1px dashed rgb(var(--border)); border-radius: 12px; background: rgb(var(--surface-raised)); color: rgb(var(--fg-muted)); text-align: left; }
	.empty-history p { font-size: 14px; }
	.history-list { display: flex; flex-direction: column; gap: 6px; }
	.history-item {
		display: flex;
		align-items: center;
		gap: 14px;
		padding: 12px;
		border: 1px solid rgb(var(--border));
		border-radius: 12px;
		background: rgb(var(--surface-raised));
		text-align: left;
		transition: background-color var(--motion-fast) var(--ease-standard), border-color var(--motion-fast) var(--ease-standard);
	}
	.history-item:hover { background: rgb(var(--surface-hover)); border-color: rgb(var(--border-strong)); }
	.history-icon {
		padding: 4px;
		display: flex;
		align-items: center;
		justify-content: center;
		width: 38px;
		height: 38px;
		border-radius: 9px;
		flex-shrink: 0;
		overflow: hidden;
		color: rgb(var(--brand-400));
		background: rgb(var(--brand-500) / 0.12);
	}
	.history-thumb { width: 100%; height: 100%; border-radius: 6px; object-fit: cover; }
	.history-main { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
	.history-title-row { display: flex; align-items: center; gap: 8px; min-width: 0; }
	.history-name { font-size: 13px; font-weight: 700; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
	.history-kind {
		font-size: 10px;
		font-weight: 700;
		padding: 1px 7px;
		border-radius: 6px;
		color: rgb(var(--brand-300));
		background: rgb(var(--brand-500) / 0.14);
		flex-shrink: 0;
	}
	.history-sub { font-size: 11px; color: rgb(var(--fg-subtle)); }
	.history-side { display: flex; flex-direction: column; align-items: flex-end; gap: 2px; font-family: ui-monospace, monospace; }
	.history-size { font-size: 12px; font-weight: 700; font-variant-numeric: tabular-nums; }
	.history-date { font-size: 10px; color: rgb(var(--fg-subtle)); }
	.history-check { color: rgb(var(--success)); flex-shrink: 0; }

	@media (max-width: 900px) {
		.content-grid { grid-template-columns: minmax(0, 1fr); }
		.stats-row { grid-template-columns: minmax(0, 1fr); }
		.hero { flex-direction: column; }
		.hero-cover { width: 76px; height: 76px; }
	}
</style>
