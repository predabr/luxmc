<script lang="ts">
	import { fade, fly } from "svelte/transition";
	import { cubicOut } from "svelte/easing";
	import {
		Download,
		ChevronDown,
		Pause,
		Play,
		X,
		Check,
		Clock,
		Inbox
	} from "lucide-svelte";
	import { downloadActivity } from "$lib/stores/downloadActivity.svelte";
	import { modpackInstallation } from "$lib/stores/modpackInstallation.svelte";
	import { appState } from "$lib/stores/app.svelte";
	import { formatSpeed } from "$lib/utils/downloadFormat";
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";

	let open = $state(false);
	let activeExpanded = $state(true);
	let containerEl = $state<HTMLElement | null>(null);

	interface TaskItem {
		id: string;
		name: string;
		subtitle: string;
		iconUrl: string;
		percent: number;
		cancellable: boolean;
		pausable: boolean;
		paused: boolean;
		onPause?: () => void;
		onCancel?: () => void;
	}

	const activeTasks = $derived.by<TaskItem[]>(() => {
		const list: TaskItem[] = [];
		const mp = modpackInstallation.state;
		if (mp.busy || mp.paused) {
			const pct = mp.percent >= 0 ? Math.min(100, Math.max(2, Math.round(mp.percent))) : Math.round(downloadActivity.unifiedPercent || 4);
			const speed = downloadActivity.speedBps > 0 ? ` · ${formatSpeed(downloadActivity.speedBps)}` : "";
			list.push({
				id: "modpack-active",
				name: mp.name || mp.item?.title || "Modpack",
				subtitle: `${mp.text || uiText("tasksPopover.downloadingFiles")}${speed}`,
				iconUrl: mp.item?.iconUrl || "",
				percent: pct,
				cancellable: !mp.cancelling,
				pausable: typeof (modpackInstallation as unknown as { pause?: () => void }).pause === "function",
				paused: mp.paused,
				onPause: () => {
					const api = modpackInstallation as unknown as { pause?: () => void; resume?: () => void };
					if (mp.paused) api.resume?.();
					else api.pause?.();
				},
				onCancel: () => {
					void modpackInstallation.cancel();
				}
			});
		} else if (downloadActivity.active) {
			const meta = downloadActivity.activeMeta;
			const cur = downloadActivity.current;
			const pct = Math.min(100, Math.max(2, Math.round(downloadActivity.unifiedPercent || 0)));
			const speed = downloadActivity.speedBps > 0 ? ` · ${formatSpeed(downloadActivity.speedBps)}` : "";
			const phaseLabel = cur?.phase ? cur.phase : uiText("tasksPopover.downloading");
			list.push({
				id: "download-active",
				name: meta?.name || cur?.currentFile || "Download",
				subtitle: `${phaseLabel}${speed}`,
				iconUrl: meta?.iconUrl || "",
				percent: pct,
				cancellable: false,
				pausable: false,
				paused: false
			});
		}
		if (appState.isLaunching && list.length === 0) {
			list.push({
				id: "game-launch",
				name: appState.activeGameDetails?.name || "Minecraft",
				subtitle: appState.launchStage || uiText("tasksPopover.preparingGame"),
				iconUrl: "/grass_block.png",
				percent: Math.min(99, Math.max(8, Math.round(downloadActivity.unifiedPercent || 22))),
				cancellable: false,
				pausable: false,
				paused: false
			});
		}
		return list;
	});

	const queuedJobs = $derived(
		modpackInstallation.jobs.filter((job) => job.status === "queued" || job.status === "paused")
	);
	const totalActiveCount = $derived(activeTasks.length + queuedJobs.length);
	const primaryTask = $derived(activeTasks[0] ?? null);
	const recentHistory = $derived(downloadActivity.history.slice(0, 4));
	const ringCircumference = 2 * Math.PI * 11.5;
	const ringDashOffset = $derived(
		primaryTask
			? ringCircumference * (1 - Math.min(100, Math.max(4, primaryTask.percent)) / 100)
			: ringCircumference
	);

	function initials(name: string): string {
		const parts = name.trim().split(/\s+/).filter(Boolean);
		if (parts.length >= 2) return (parts[0][0] + parts[1][0]).toUpperCase();
		return name.slice(0, 2).toUpperCase() || "DL";
	}

	function handleWindowClick(event: MouseEvent) {
		if (!open || !containerEl) return;
		if (!containerEl.contains(event.target as Node)) {
			open = false;
		}
	}

	function handleKeydown(event: KeyboardEvent) {
		if (open && event.key === "Escape") {
			open = false;
		}
	}
</script>

<svelte:window onclick={handleWindowClick} onkeydown={handleKeydown} />

<div bind:this={containerEl} class="relative flex items-center" style="pointer-events: auto;">
	<button
		type="button"
		onclick={() => (open = !open)}
		aria-expanded={open}
		aria-label={totalActiveCount > 0 && primaryTask ? `${uiText("tasksPopover.title")}: ${primaryTask.name} (${primaryTask.percent}%)` : uiText("tasksPopover.ariaIdle")}
		title={totalActiveCount > 0 && primaryTask ? `${primaryTask.name} · ${primaryTask.percent}%` : uiText("tasksPopover.ariaIdle")}
		class="group relative grid h-7 w-7 shrink-0 cursor-pointer place-items-center rounded-[9px] border transition-[background-color,border-color,color,transform] duration-150 active:scale-[0.94] {totalActiveCount > 0
			? 'border-brand-400/45 bg-brand-500/14 text-brand-300 hover:border-brand-400/70 hover:bg-brand-500/20'
			: open
				? 'border-fg/[0.18] bg-fg/[0.1] text-fg'
				: 'border-fg/[0.09] bg-fg/[0.04] text-fg-muted hover:border-fg/[0.18] hover:bg-fg/[0.08] hover:text-fg'}"
	>
		{#if totalActiveCount > 0 && primaryTask}
			<svg
				class="pointer-events-none absolute inset-0 h-full w-full -rotate-90"
				viewBox="0 0 28 28"
				aria-hidden="true"
			>
				<circle
					cx="14"
					cy="14"
					r="11.5"
					fill="none"
					stroke="rgb(var(--brand-500) / 0.18)"
					stroke-width="2"
				/>
				<circle
					cx="14"
					cy="14"
					r="11.5"
					fill="none"
					stroke="rgb(var(--brand-400))"
					stroke-width="2"
					stroke-linecap="round"
					stroke-dasharray={ringCircumference}
					stroke-dashoffset={ringDashOffset}
					class="transition-[stroke-dashoffset] duration-200 ease-out"
				/>
			</svg>
			<Download class="h-3.5 w-3.5" strokeWidth={2.2} />
			<span class="absolute -right-1 -top-1 grid h-3.5 min-w-3.5 place-items-center rounded-full bg-brand-500 px-1 font-mono text-[9px] font-extrabold leading-none text-brand-foreground ring-2 ring-[rgb(var(--bg-frame))]">
				{totalActiveCount}
			</span>
		{:else}
			<Download class="h-3.5 w-3.5" strokeWidth={2} />
			{#if recentHistory.length > 0}
				<span class="absolute right-0.5 top-0.5 h-1.5 w-1.5 rounded-full bg-brand-400 ring-1 ring-[rgb(var(--bg-frame))]"></span>
			{/if}
		{/if}
	</button>

	{#if open}
		<div
			data-solid-popover
			transition:fly={{ y: -6, duration: 140, easing: cubicOut }}
			role="dialog"
			aria-label={uiText("tasksPopover.title")}
			class="tasks-popover absolute right-0 top-[calc(100%+8px)] z-[9500] w-[348px] overflow-hidden rounded-[14px] border border-fg/[0.12] bg-bg-elevated text-fg shadow-[0_24px_56px_-12px_rgb(0_0_0/0.68)]"
		>
			<header class="flex items-center justify-between gap-2.5 border-b border-fg/[0.08] bg-[rgb(var(--bg-frame)/0.65)] px-3.5 py-2.5">
				<div class="flex items-center gap-2">
					<span class="grid h-6 w-6 place-items-center rounded-[7px] bg-brand-500/14 text-brand-300">
						<Download class="h-3.5 w-3.5" strokeWidth={2.2} />
					</span>
					<h3 class="text-[13px] font-semibold tracking-[-0.01em] text-fg">{uiText("tasksPopover.title")}</h3>
					<span class="grid h-5 min-w-5 place-items-center rounded-[6px] px-1.5 font-mono text-[10.5px] font-bold leading-none tabular-nums {totalActiveCount > 0 ? 'border border-brand-400/40 bg-brand-500/16 text-brand-300' : 'border border-fg/[0.09] bg-fg/[0.05] text-fg-muted'}">
						{totalActiveCount}
					</span>
				</div>

				{#if totalActiveCount > 0 && downloadActivity.speedBps > 0}
					<span class="rounded-[6px] border border-brand-400/25 bg-brand-500/10 px-2 py-0.5 font-mono text-[10.5px] font-semibold text-brand-300 tabular-nums">
						{formatSpeed(downloadActivity.speedBps)}
					</span>
				{:else}
					<span class="inline-flex items-center gap-1.5 rounded-[6px] bg-fg/[0.045] px-2 py-0.5 text-[10.5px] font-medium text-fg-muted">
						<span class="h-1.5 w-1.5 rounded-full {totalActiveCount > 0 ? 'bg-brand-400' : 'bg-success'}"></span>
						{totalActiveCount > 0 ? uiText("tasksPopover.statusRunning") : uiText("tasksPopover.statusIdle")}
					</span>
				{/if}
			</header>

			<div class="custom-scrollbar max-h-[390px] overflow-y-auto p-3">
				{#if activeTasks.length > 0}
					<button
						type="button"
						onclick={() => (activeExpanded = !activeExpanded)}
						class="mb-2 flex w-full cursor-pointer items-center justify-between px-1 text-left text-[11px] font-semibold text-fg-muted transition-colors hover:text-fg"
					>
						<span class="inline-flex items-center gap-1.5">
							<ChevronDown class="h-3.5 w-3.5 transition-transform duration-150 {activeExpanded ? '' : '-rotate-90'}" />
							<span>{uiText("tasksPopover.inProgress")}</span>
						</span>
						<span class="font-mono text-[10px] text-fg-subtle tabular-nums">{activeTasks.length}</span>
					</button>

					{#if activeExpanded}
						<div class="space-y-2" transition:fade={{ duration: 100 }}>
							{#each activeTasks as task (task.id)}
								<div class="rounded-[12px] border border-brand-400/20 bg-bg-subtle/75 p-2.5">
									<div class="flex items-center gap-2.5">
										{#if task.iconUrl}
											<img
												src={task.iconUrl}
												alt={task.name}
												class="h-9 w-9 shrink-0 rounded-[9px] border border-fg/[0.1] bg-bg object-cover"
											/>
										{:else}
											<div class="grid h-9 w-9 shrink-0 place-items-center rounded-[9px] border border-fg/[0.1] bg-fg/[0.07] font-mono text-[11px] font-bold text-fg">
												{initials(task.name)}
											</div>
										{/if}
										<div class="min-w-0 flex-1">
											<div class="flex items-center justify-between gap-2">
												<p class="truncate text-[12.5px] font-semibold leading-tight text-fg">{task.name}</p>
												<span class="shrink-0 font-mono text-[11px] font-bold text-brand-300 tabular-nums">{task.percent}%</span>
											</div>
											<p class="mt-0.5 truncate text-[11px] text-fg-muted">{task.subtitle}</p>
										</div>
										{#if (task.pausable && task.onPause) || (task.cancellable && task.onCancel)}
											<div class="flex shrink-0 items-center gap-1">
												{#if task.pausable && task.onPause}
													<button
														type="button"
														onclick={task.onPause}
														aria-label={task.paused ? uiText("tasksPopover.resume") : uiText("tasksPopover.pause")}
														class="grid h-7 w-7 cursor-pointer place-items-center rounded-[8px] border border-fg/[0.08] bg-fg/[0.04] text-fg-muted transition-colors hover:border-fg/[0.16] hover:bg-fg/[0.1] hover:text-fg"
													>
														{#if task.paused}
															<Play class="h-3.5 w-3.5" />
														{:else}
															<Pause class="h-3.5 w-3.5" />
														{/if}
													</button>
												{/if}
												{#if task.cancellable && task.onCancel}
													<button
														type="button"
														onclick={task.onCancel}
														aria-label={uiText("tasksPopover.cancel")}
														class="grid h-7 w-7 cursor-pointer place-items-center rounded-[8px] border border-fg/[0.08] bg-fg/[0.04] text-fg-muted transition-colors hover:border-danger/35 hover:bg-danger/15 hover:text-danger"
													>
														<X class="h-3.5 w-3.5" />
													</button>
												{/if}
											</div>
										{/if}
									</div>
									<div class="mt-2.5 h-1.5 w-full overflow-hidden rounded-full bg-bg/90">
										<div
											class="h-full rounded-full bg-brand-400 transition-[width] duration-200 ease-out"
											style:width={`${task.percent}%`}
										></div>
									</div>
								</div>
							{/each}
						</div>
					{/if}
				{:else}
					<div class="flex items-center gap-3 rounded-[12px] border border-fg/[0.07] bg-bg/45 px-3.5 py-3">
						<span class="grid h-8 w-8 shrink-0 place-items-center rounded-[9px] border border-fg/[0.08] bg-fg/[0.04] text-fg-subtle">
							<Inbox class="h-4 w-4" strokeWidth={1.8} />
						</span>
						<div class="min-w-0">
							<p class="text-[12px] font-semibold leading-tight text-fg">{uiText("tasksPopover.emptyTitle")}</p>
							<p class="mt-0.5 text-[11px] leading-snug text-fg-muted">{uiText("tasksPopover.emptyDesc")}</p>
						</div>
					</div>
				{/if}

				{#if queuedJobs.length > 0}
					<div class="mt-3 border-t border-fg/[0.07] pt-2.5">
						<div class="mb-1.5 flex items-center justify-between px-1">
							<span class="text-[11px] font-semibold text-fg-muted">{uiText("tasksPopover.queued")}</span>
							<span class="font-mono text-[10px] text-fg-subtle tabular-nums">{queuedJobs.length}</span>
						</div>
						<div class="space-y-1">
							{#each queuedJobs as job (job.id)}
								<div class="flex items-center gap-2.5 rounded-[10px] border border-fg/[0.06] bg-bg-subtle/45 px-2.5 py-2">
									{#if job.item.iconUrl}
										<img src={job.item.iconUrl} alt={job.name} class="h-7 w-7 shrink-0 rounded-[7px] border border-fg/[0.08] object-cover" />
									{:else}
										<div class="grid h-7 w-7 shrink-0 place-items-center rounded-[7px] border border-fg/[0.08] bg-fg/[0.06] font-mono text-[10px] font-bold text-fg">
											{initials(job.name)}
										</div>
									{/if}
									<div class="min-w-0 flex-1">
										<p class="truncate text-[12px] font-semibold text-fg">{job.name}</p>
										<p class="text-[10.5px] text-fg-subtle">{job.status === "paused" ? uiText("tasksPopover.paused") : uiText("tasksPopover.waiting")}</p>
									</div>
									<Clock class="h-3.5 w-3.5 shrink-0 text-fg-subtle" />
								</div>
							{/each}
						</div>
					</div>
				{/if}

				{#if recentHistory.length > 0}
					<div class="mt-3 border-t border-fg/[0.07] pt-2.5">
						<div class="mb-1.5 flex items-center justify-between px-1">
							<span class="text-[11px] font-semibold text-fg-muted">{uiText("tasksPopover.recentlyDone")}</span>
							<span class="font-mono text-[10px] text-fg-subtle tabular-nums">{recentHistory.length}</span>
						</div>
						<div class="space-y-1">
							{#each recentHistory as item (item.id)}
								<div class="flex items-center gap-2.5 rounded-[10px] border border-transparent px-2 py-1.5 transition-[background-color,border-color] duration-120 hover:border-fg/[0.07] hover:bg-fg/[0.04]">
									{#if item.iconUrl}
										<img src={item.iconUrl} alt={item.name} class="h-7 w-7 shrink-0 rounded-[8px] border border-fg/[0.1] bg-bg object-cover" />
									{:else}
										<div class="grid h-7 w-7 shrink-0 place-items-center rounded-[8px] border border-fg/[0.1] bg-fg/[0.06] font-mono text-[10px] font-bold text-fg">
											{initials(item.name)}
										</div>
									{/if}
									<span class="min-w-0 flex-1 truncate text-[12px] font-medium text-fg">{item.name}</span>
									<span class="grid h-5 w-5 shrink-0 place-items-center rounded-[6px] bg-brand-500/12 text-brand-300" aria-label={uiText("tasksPopover.completed")}>
										<Check class="h-3 w-3" strokeWidth={2.5} />
									</span>
								</div>
							{/each}
						</div>
					</div>
				{/if}
			</div>
		</div>
	{/if}
</div>
