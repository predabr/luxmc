<script lang="ts">
	import { goto } from "$app/navigation";
	import { fade, fly } from "svelte/transition";
	import { cubicOut } from "svelte/easing";
	import {
		Download,
		ChevronDown,
		Pause,
		Play,
		X,
		CheckCircle2,
		Loader2,
		ArrowUpRight
	} from "lucide-svelte";
	import { downloadActivity } from "$lib/stores/downloadActivity.svelte";
	import { modpackInstallation } from "$lib/stores/modpackInstallation.svelte";
	import { appState } from "$lib/stores/app.svelte";
	import { formatSpeed } from "$lib/utils/downloadFormat";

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
				subtitle: `${mp.text || "Baixando arquivos..."}${speed}`,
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
			const phaseLabel = cur?.phase ? cur.phase : "Baixando...";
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
				subtitle: appState.launchStage || "Preparando jogo...",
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
	const recentHistory = $derived(downloadActivity.history.slice(0, 3));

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
	{#if totalActiveCount > 0 && primaryTask}
		<button
			type="button"
			onclick={() => (open = !open)}
			aria-expanded={open}
			aria-label="Tarefas e downloads ativos"
			class="group inline-flex h-[30px] cursor-pointer items-center overflow-hidden rounded-lg border border-fg/[0.12] bg-bg-elevated/96 text-xs font-semibold text-fg shadow-sm transition-colors hover:border-fg/[0.22] hover:bg-bg-subtle"
		>
			<span class="flex max-w-[180px] items-center gap-2 px-2.5">
				<Loader2 class="h-3.5 w-3.5 shrink-0 animate-spin text-fg-muted" />
				<span class="truncate text-[12px] font-semibold text-fg">{primaryTask.name}</span>
			</span>
			<span class="h-4 w-px shrink-0 bg-fg/[0.12]"></span>
			<span class="flex items-center gap-1.5 px-2.5">
				<Download class="h-3.5 w-3.5 text-fg-muted" />
				<span class="grid h-[18px] min-w-[18px] place-items-center rounded-md border border-brand-500/60 bg-brand-500/15 px-1 font-mono text-[10px] font-bold leading-none text-brand-400">
					{totalActiveCount}
				</span>
			</span>
		</button>
	{:else}
		<button
			type="button"
			onclick={() => (open = !open)}
			aria-expanded={open}
			aria-label="Tarefas e downloads"
			title="Tarefas e downloads"
			class="inline-flex h-[28px] cursor-pointer items-center gap-1.5 rounded-lg border border-fg/[0.1] bg-bg-elevated/92 px-2.5 text-xs font-semibold text-fg-muted shadow-sm transition-colors hover:border-fg/[0.22] hover:bg-bg-subtle hover:text-fg"
		>
			<Download class="h-3.5 w-3.5" />
			{#if recentHistory.length > 0}
				<span class="h-1.5 w-1.5 rounded-full bg-brand-500"></span>
			{/if}
		</button>
	{/if}

	{#if open}
		<div
			transition:fly={{ y: -6, duration: 150, easing: cubicOut }}
			role="dialog"
			aria-label="Tarefas"
			class="absolute right-0 top-[calc(100%+8px)] z-[9500] w-[340px] overflow-hidden rounded-xl border border-fg/[0.13] bg-bg-elevated text-fg shadow-[0_20px_56px_rgb(0_0_0/0.62)]"
		>
			<header class="flex items-center justify-between gap-2 border-b border-fg/[0.08] px-4 py-3">
				<div class="flex items-center gap-2">
					<h3 class="text-[14px] font-bold tracking-tight text-fg">Tarefas</h3>
					<span class="grid h-5 min-w-5 place-items-center rounded-full border border-brand-500/75 bg-brand-500/15 px-1.5 font-mono text-[11px] font-bold leading-none text-brand-400">
						{totalActiveCount}
					</span>
				</div>
				<button
					type="button"
					onclick={() => {
						open = false;
						void goto("/downloads");
					}}
					class="inline-flex cursor-pointer items-center gap-1 rounded-lg px-2 py-1 text-[11px] font-semibold text-fg-muted transition-colors hover:bg-fg/[0.08] hover:text-fg"
				>
					<span>Downloads</span>
					<ArrowUpRight class="h-3 w-3" />
				</button>
			</header>

			<div class="max-h-[380px] overflow-y-auto p-3 custom-scrollbar">
				{#if activeTasks.length > 0}
					<button
						type="button"
						onclick={() => (activeExpanded = !activeExpanded)}
						class="mb-2 flex w-full cursor-pointer items-center gap-1.5 px-1 text-left text-xs font-semibold text-fg-muted transition-colors hover:text-fg"
					>
						<ChevronDown class="h-3.5 w-3.5 transition-transform duration-150 {activeExpanded ? '' : '-rotate-90'}" />
						<span>Ativas</span>
					</button>

					{#if activeExpanded}
						<div class="space-y-2.5" transition:fade={{ duration: 110 }}>
							{#each activeTasks as task (task.id)}
								<div class="rounded-xl bg-bg-subtle/60 p-3">
									<div class="flex items-center gap-3">
										{#if task.iconUrl}
											<img
												src={task.iconUrl}
												alt={task.name}
												class="h-9 w-9 shrink-0 rounded-xl border border-fg/10 bg-bg object-cover"
											/>
										{:else}
											<div class="grid h-9 w-9 shrink-0 place-items-center rounded-xl border border-fg/10 bg-fg/[0.08] font-mono text-xs font-bold text-fg">
												{initials(task.name)}
											</div>
										{/if}
										<div class="min-w-0 flex-1">
											<p class="truncate text-[13px] font-bold leading-tight text-fg">{task.name}</p>
											<p class="mt-0.5 truncate text-[11.5px] text-fg-muted">{task.subtitle}</p>
										</div>
										<div class="flex shrink-0 items-center gap-1">
											{#if task.pausable && task.onPause}
												<button
													type="button"
													onclick={task.onPause}
													aria-label={task.paused ? "Retomar" : "Pausar"}
													class="grid h-7 w-7 cursor-pointer place-items-center rounded-lg text-fg-muted transition-colors hover:bg-fg/[0.1] hover:text-fg"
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
													aria-label="Cancelar"
													class="grid h-7 w-7 cursor-pointer place-items-center rounded-lg text-fg-muted transition-colors hover:bg-danger/15 hover:text-danger"
												>
													<X class="h-3.5 w-3.5" />
												</button>
											{/if}
										</div>
									</div>
									<div class="mt-2.5 h-1.5 w-full overflow-hidden rounded-full bg-bg">
										<div
											class="h-full rounded-full bg-brand-500 transition-[width] duration-200 ease-out"
											style:width={`${task.percent}%`}
										></div>
									</div>
								</div>
							{/each}
						</div>
					{/if}
				{:else}
					<div class="px-2 py-4 text-center">
						<p class="text-xs font-semibold text-fg-muted">Nenhuma tarefa ativa no momento</p>
						<p class="mt-1 text-[11px] text-fg-subtle">Downloads de modpacks, mods e Java aparecem aqui.</p>
					</div>
				{/if}

				{#if queuedJobs.length > 0}
					<div class="mt-3 border-t border-fg/[0.08] pt-3">
						<p class="mb-2 px-1 text-[11px] font-semibold text-fg-muted">Na fila ({queuedJobs.length})</p>
						<div class="space-y-1.5">
							{#each queuedJobs as job (job.id)}
								<div class="flex items-center gap-2.5 rounded-xl bg-bg-subtle/40 px-2.5 py-2">
									{#if job.item.iconUrl}
										<img src={job.item.iconUrl} alt={job.name} class="h-7 w-7 shrink-0 rounded-lg object-cover" />
									{:else}
										<div class="grid h-7 w-7 shrink-0 place-items-center rounded-lg bg-fg/[0.08] font-mono text-[10px] font-bold text-fg">
											{initials(job.name)}
										</div>
									{/if}
									<div class="min-w-0 flex-1">
										<p class="truncate text-xs font-semibold text-fg">{job.name}</p>
										<p class="text-[10.5px] text-fg-subtle">{job.status === "paused" ? "Pausado" : "Aguardando..."}</p>
									</div>
								</div>
							{/each}
						</div>
					</div>
				{/if}

				{#if recentHistory.length > 0}
					<div class="mt-3 border-t border-fg/[0.08] pt-3">
						<p class="mb-2 px-1 text-[11px] font-semibold text-fg-muted">Concluídos recentemente</p>
						<div class="space-y-1.5">
							{#each recentHistory as item (item.id)}
								<div class="flex items-center gap-2.5 rounded-xl px-2 py-1.5 transition-colors hover:bg-fg/[0.05]">
									{#if item.iconUrl}
										<img src={item.iconUrl} alt={item.name} class="h-7 w-7 shrink-0 rounded-lg object-cover" />
									{:else}
										<div class="grid h-7 w-7 shrink-0 place-items-center rounded-lg bg-fg/[0.08] font-mono text-[10px] font-bold text-fg">
											{initials(item.name)}
										</div>
									{/if}
									<span class="min-w-0 flex-1 truncate text-xs font-medium text-fg">{item.name}</span>
									<CheckCircle2 class="h-3.5 w-3.5 shrink-0 text-brand-400" />
								</div>
							{/each}
						</div>
					</div>
				{/if}
			</div>
		</div>
	{/if}
</div>
