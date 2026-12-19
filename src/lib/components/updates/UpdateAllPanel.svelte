<script lang="ts">
	import { untrack } from "svelte";
	import {
		AlertCircle,
		ArrowRight,
		Check,
		CheckCircle2,
		ChevronDown,
		LoaderCircle,
		Package,
		RefreshCw,
		ShieldCheck,
		TriangleAlert
	} from "lucide-svelte";
	import Modal from "$lib/components/ui/Modal.svelte";
	import Button from "$lib/components/ui/Button.svelte";
	import {
		exclusionsForFrozenNames,
		expectedModpackVersionsFromScan,
		instancesUpdateApply,
		instancesUpdateScan,
		listenInstancesUpdateProgress,
		type InstanceUpdateScan,
		type InstancesUpdateProgress,
		type InstancesUpdateScanReport
	} from "$lib/api/updateAll";
	import { toast } from "$lib/stores/toasts.svelte";
	import { profiles } from "$lib/stores/profiles.svelte";
	import { useTranslation } from "$lib/i18n/useTranslation.svelte";

	const { t } = useTranslation();

	interface Props {
		open: boolean;
		onClose: () => void;
	}

	let { open, onClose }: Props = $props();

	type Phase = "idle" | "loading" | "ready" | "error" | "applying" | "done";
	type ItemState = {
		phase: InstancesUpdateProgress["phase"] | "pending";
		percent: number;
		status: string;
		backupNote: string | null;
		error: string | null;
	};

	let phase = $state<Phase>("idle");
	let candidates = $state<InstanceUpdateScan[]>([]);
	let report = $state<InstancesUpdateScanReport | null>(null);
	let loadError = $state("");
	let selected = $state<Set<string>>(new Set());
	let expanded = $state<Set<string>>(new Set());
	let items = $state<Record<string, ItemState>>({});
	let wasOpen = false;

	const selectable = $derived(candidates.filter((candidate) => candidate.applicable && !candidate.error));
	const selectedCount = $derived(selectable.filter((candidate) => selected.has(candidate.profileId)).length);
	const allSelected = $derived(selectable.length > 0 && selectedCount === selectable.length);
	const failedIds = $derived(
		candidates.filter((candidate) => items[candidate.profileId]?.phase === "failed" || items[candidate.profileId]?.phase === "partial").map((candidate) => candidate.profileId)
	);
	const doneCount = $derived(
		candidates.filter((candidate) => items[candidate.profileId]?.phase === "updated").length
	);
	const overallPercent = $derived.by(() => {
		const active = candidates.filter((candidate) => items[candidate.profileId]);
		if (active.length === 0) return 0;
		const total = active.reduce((sum, candidate) => sum + items[candidate.profileId].percent, 0);
		return Math.round(total / active.length);
	});

	$effect(() => {
		if (open && !wasOpen) {
			wasOpen = true;
			untrack(() => void check());
		} else if (!open) {
			wasOpen = false;
		}
	});

	async function check() {
		phase = "loading";
		loadError = "";
		items = {};
		expanded = new Set();
		try {
			const result = await instancesUpdateScan(true);
			report = result;
			candidates = result.instances.filter((candidate) => candidate.hasUpdate || candidate.error);
			selected = new Set(candidates.filter((candidate) => candidate.applicable && !candidate.error).map((candidate) => candidate.profileId));
			phase = "ready";
		} catch (error) {
			loadError = String(error);
			phase = "error";
			toast(t("updateAll.checkFailed", { error: loadError }), "error");
		}
	}

	function toggleSelected(profileId: string) {
		const next = new Set(selected);
		if (next.has(profileId)) next.delete(profileId);
		else next.add(profileId);
		selected = next;
	}

	function toggleAll() {
		selected = allSelected
			? new Set()
			: new Set(selectable.map((candidate) => candidate.profileId));
	}

	function toggleExpanded(profileId: string) {
		const next = new Set(expanded);
		if (next.has(profileId)) next.delete(profileId);
		else next.add(profileId);
		expanded = next;
	}

	function frozenNamesByProfile(ids: string[]): Record<string, string[]> {
		const frozen: Record<string, string[]> = {};
		for (const id of ids) {
			try {
				const saved: unknown = JSON.parse(localStorage.getItem(`luxmc:frozen-mods:${id}`) ?? "[]");
				if (Array.isArray(saved)) frozen[id] = saved.filter((name): name is string => typeof name === "string");
			} catch {}
		}
		return frozen;
	}

	async function apply(ids: string[]) {
		if (ids.length === 0 || phase === "applying") return;
		phase = "applying";
		const initial: Record<string, ItemState> = { ...items };
		for (const id of ids) {
			initial[id] = { phase: "pending", percent: 0, status: "", backupNote: null, error: null };
		}
		items = initial;
		let unlisten: (() => void) | null = null;
		try {
			unlisten = await listenInstancesUpdateProgress((progress) => {
				const current = items[progress.profileId];
				if (!current) return;
				items = {
					...items,
					[progress.profileId]: {
						...current,
						phase: progress.phase,
						percent: Math.max(current.percent, Math.min(100, Math.max(0, progress.percent))),
						status: progress.itemName ?? current.status
					}
				};
			});
			const scan = report;
			const result = await instancesUpdateApply(ids, {
				exclusions: scan ? exclusionsForFrozenNames(scan, frozenNamesByProfile(ids)) : [],
				expectedModpackVersions: scan
					? expectedModpackVersionsFromScan(scan).filter((pin) => ids.includes(pin.profileId))
					: []
			});
			const next = { ...items };
			for (const entry of result.results) {
				const current = next[entry.profileId];
				if (!current) continue;
				const failureText = entry.failures.map((failure) => `${failure.name}: ${failure.error}`).join("; ");
				next[entry.profileId] = {
					...current,
					phase: entry.status,
					percent: entry.status === "updated" || entry.status === "skipped" ? 100 : current.percent,
					backupNote:
						entry.backupCreated === null
							? null
							: entry.backupCreated
								? t("updateAll.backupCreatedNote")
								: t("updateAll.backupMissingNote"),
					error:
						entry.status === "updated" || entry.status === "skipped"
							? null
							: (entry.error ?? (failureText || current.error) ?? t("updateAll.itemFailed"))
				};
			}
			items = next;
			const okCount = result.updatedInstances;
			const failCount = result.failedInstances + result.partialInstances;
			if (failCount === 0) toast(t("updateAll.doneToast", { count: okCount }), "success");
			else if (okCount === 0) toast(t("updateAll.failedToast", { count: failCount }), "error");
			else toast(t("updateAll.partialToast", { ok: okCount, failed: failCount }), "warning");
			if (okCount > 0) await profiles.refresh().catch(() => {});
		} catch (error) {
			const message = String(error);
			const next = { ...items };
			for (const id of ids) {
				if (next[id] && next[id].phase !== "updated") {
					next[id] = { ...next[id], phase: "failed", error: next[id].error ?? message };
				}
			}
			items = next;
			toast(t("updateAll.failedToast", { count: ids.length }), "error");
		} finally {
			unlisten?.();
			phase = "done";
		}
	}

	function close() {
		if (phase === "applying") return;
		onClose();
	}

	function phaseLabel(item: ItemState): string {
		if (item.phase === "pending") return t("updateAll.phasePending");
		if (item.phase === "checking") return t("updateAll.phaseChecking");
		if (item.phase === "backup") return t("updateAll.phaseBackup");
		if (item.phase === "updating") return t("updateAll.phaseApplying");
		if (item.phase === "updated") return t("updateAll.phaseDone");
		if (item.phase === "partial") return t("updateAll.phasePartial");
		if (item.phase === "skipped") return t("updateAll.phaseSkipped");
		return t("updateAll.phaseError");
	}

	function currentLabel(candidate: InstanceUpdateScan): string {
		return candidate.modpack?.currentVersion ?? `${candidate.mcVersion} · ${candidate.loader}`;
	}

	function latestLabel(candidate: InstanceUpdateScan): string {
		if (candidate.modpack?.latestVersion) return candidate.modpack.latestVersion;
		return t("updateAll.modsCount", { count: candidate.modUpdates.length });
	}

</script>

<Modal isOpen={open} onClose={close} title={t("updateAll.title")} maxWidth="max-w-3xl" showClose={phase !== "applying"}>
	<div class="flex flex-col gap-5">
		{#if phase === "loading" || phase === "idle"}
			<div role="status" aria-label={t("updateAll.checking")} class="flex flex-col gap-3">
				<p class="flex items-center gap-2.5 text-[15px] font-semibold text-fg">
					<LoaderCircle class="h-5 w-5 animate-spin text-brand-400 motion-reduce:animate-none" />
					{t("updateAll.checking")}
				</p>
				{#each [0, 1, 2] as row (row)}
					<div data-solid-surface class="h-[76px] animate-pulse rounded-2xl border border-border bg-bg-subtle motion-reduce:animate-none"></div>
				{/each}
			</div>
		{:else if phase === "error"}
			<div role="alert" data-solid-surface class="flex flex-col items-start gap-3 rounded-2xl border border-danger/35 bg-bg-subtle p-5">
				<p class="flex items-center gap-2.5 text-[15px] font-semibold text-fg">
					<AlertCircle class="h-5 w-5 shrink-0 text-danger" />
					{t("updateAll.checkErrorTitle")}
				</p>
				<p class="break-words text-sm leading-relaxed text-fg-muted">{loadError}</p>
				<Button variant="primary" size="lg" onclick={() => void check()}>
					<RefreshCw class="h-5 w-5" />
					{t("updateAll.retry")}
				</Button>
			</div>
		{:else if candidates.length === 0}
			<div data-solid-surface class="flex flex-col items-center gap-3 rounded-2xl border border-border bg-bg-subtle px-5 py-10 text-center">
				<span class="grid h-14 w-14 place-items-center rounded-2xl border border-success/35 bg-success/10 text-success">
					<CheckCircle2 class="h-7 w-7" />
				</span>
				<p class="text-base font-bold text-fg">{t("updateAll.emptyTitle")}</p>
				<p class="max-w-md text-sm leading-relaxed text-fg-muted">{t("updateAll.emptyBody")}</p>
				<Button variant="secondary" size="lg" data-solid-surface onclick={() => void check()}>
					<RefreshCw class="h-5 w-5" />
					{t("updateAll.recheck")}
				</Button>
			</div>
		{:else}
			<div class="flex flex-wrap items-center justify-between gap-3">
				<div class="min-w-0">
					<p class="text-lg font-bold tracking-tight text-fg">
						{t("updateAll.countTitle", { count: candidates.length })}
					</p>
					<p class="mt-0.5 text-sm text-fg-muted">{t("updateAll.countBody")}</p>
				</div>
				<Button
					variant="secondary"
					size="lg"
					data-solid-surface
					disabled={phase === "applying" || selectable.length === 0}
					onclick={toggleAll}
				>
					{allSelected ? t("updateAll.selectNone") : t("updateAll.selectAll")}
				</Button>
			</div>

			<ul class="flex flex-col gap-3">
				{#each candidates as candidate, index (candidate.profileId)}
					{@const item = items[candidate.profileId]}
					{@const isSelected = selected.has(candidate.profileId)}
					{@const isExpanded = expanded.has(candidate.profileId)}
					{@const diff = candidate.diff}
					<li
						data-solid-surface
						style:animation-delay={`${Math.min(index, 8) * 40}ms`}
						class="animate-slide-up overflow-hidden rounded-2xl border bg-bg-subtle transition-[border-color] duration-150 motion-reduce:animate-none {isSelected && !candidate.error
							? 'border-brand-500/45'
							: 'border-border'}"
					>
						<div class="flex items-center gap-3.5 p-4">
							<label
								class="grid h-11 w-11 shrink-0 place-items-center {candidate.error || phase === 'applying'
									? 'cursor-not-allowed opacity-45'
									: 'cursor-pointer'}"
							>
								<input
									type="checkbox"
									class="peer sr-only"
									checked={isSelected}
									disabled={!!candidate.error || phase === "applying"}
									aria-label={t("updateAll.selectInstance", { name: candidate.name })}
									onchange={() => toggleSelected(candidate.profileId)}
								/>
								<span
									aria-hidden="true"
									class="grid h-6 w-6 place-items-center rounded-[7px] border-2 transition-[background-color,border-color,transform] duration-150 peer-focus-visible:ring-2 peer-focus-visible:ring-brand-400/70 peer-focus-visible:ring-offset-2 peer-focus-visible:ring-offset-bg-subtle motion-reduce:transition-none {isSelected && !candidate.error
										? 'border-brand-500 bg-brand-500 text-brand-foreground'
										: 'border-border bg-bg-elevated text-transparent'}"
								>
									<Check class="h-4 w-4" strokeWidth={3} />
								</span>
							</label>

							{#if candidate.icon}
								<img src={candidate.icon} alt="" class="h-12 w-12 shrink-0 rounded-xl border border-border object-cover" />
							{:else}
								<span class="grid h-12 w-12 shrink-0 place-items-center rounded-xl border border-border bg-bg-elevated text-fg-muted">
									<Package class="h-6 w-6" />
								</span>
							{/if}

							<div class="min-w-0 flex-1">
								<p class="truncate text-[15px] font-bold text-fg" title={candidate.name}>{candidate.name}</p>
								{#if candidate.error}
									<p role="alert" class="mt-1 flex items-start gap-1.5 break-words text-[13px] leading-snug text-danger">
										<AlertCircle class="mt-0.5 h-4 w-4 shrink-0" />
										<span>{t("updateAll.itemCheckError", { error: candidate.error })}</span>
									</p>
								{:else}
									<p class="mt-1 flex flex-wrap items-center gap-x-2 gap-y-1 text-[13px] text-fg-muted">
										<span class="rounded-md border border-border bg-bg-elevated px-2 py-0.5 font-mono text-xs tabular-nums">
											{currentLabel(candidate)}
										</span>
										<ArrowRight class="h-4 w-4 shrink-0 text-brand-400" aria-hidden="true" />
										<span class="rounded-md border border-brand-500/40 bg-brand-500/10 px-2 py-0.5 font-mono text-xs font-semibold tabular-nums text-brand-400">
											{latestLabel(candidate)}
										</span>
										{#if diff}
											<span class="font-medium text-success">+{diff.addedCount}</span>
											<span class="font-medium text-danger">−{diff.removedCount}</span>
											<span class="font-medium text-brand-400">~{diff.updatedCount}</span>
											{#if diff && diff.risks.length > 0}
												<span class="flex items-center gap-1 font-medium text-warning">
													<TriangleAlert class="h-4 w-4" />
													{t("updateAll.risksCount", { count: diff.risks.length })}
												</span>
											{/if}
										{/if}
									</p>
								{/if}
							</div>

							{#if item}
								<span class="shrink-0 text-sm font-bold tabular-nums {(item.phase === 'failed' || item.phase === 'partial') ? 'text-danger' : item.phase === 'updated' ? 'text-success' : 'text-brand-400'}">
									{#if item.phase === "updated"}
										<CheckCircle2 class="h-6 w-6" aria-label={phaseLabel(item)} />
									{:else if item.phase === "failed" || item.phase === "partial"}
										<AlertCircle class="h-6 w-6" aria-label={phaseLabel(item)} />
									{:else}
										{Math.round(item.percent)}%
									{/if}
								</span>
							{/if}

							{#if (diff || candidate.modUpdates.length > 0 || candidate.diffError) && !candidate.error}
								<button
									type="button"
									aria-expanded={isExpanded}
									aria-label={t("updateAll.toggleDiff", { name: candidate.name })}
									onclick={() => toggleExpanded(candidate.profileId)}
									class="grid h-11 w-11 shrink-0 cursor-pointer place-items-center rounded-[11px] border border-transparent text-fg-muted transition-[background-color,color,transform] duration-150 hover:bg-fg/[0.08] hover:text-fg active:scale-95 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 motion-reduce:transition-none"
								>
									<ChevronDown class="h-5 w-5 transition-transform duration-200 motion-reduce:transition-none {isExpanded ? 'rotate-180' : ''}" />
								</button>
							{/if}
						</div>

						{#if isExpanded && (diff || candidate.modUpdates.length > 0 || candidate.diffError)}
							<div class="flex flex-col gap-3 border-t border-border px-4 py-4 pl-[76px] max-sm:pl-4">
								{#if candidate.diffError}
							<p role="alert" class="flex items-start gap-1.5 break-words text-[13px] leading-snug text-warning">
								<AlertCircle class="mt-0.5 h-4 w-4 shrink-0" />
								<span>{t("updateAll.diffFailed", { error: candidate.diffError })}</span>
							</p>
						{/if}
						{#if candidate.modUpdates.length > 0}
							<ul class="flex flex-col gap-1 text-[13px] leading-relaxed text-fg-muted">
								{#each candidate.modUpdates.slice(0, 12) as update (update.projectId)}
									<li class="break-words">{update.projectName} · {update.latestVersionNumber}</li>
								{/each}
								{#if candidate.modUpdates.length > 12}
									<li>{t("updateAll.diffMore", { count: candidate.modUpdates.length - 12 })}</li>
								{/if}
							</ul>
						{/if}
						{#if diff && (diff.targetMinecraft || diff.targetLoader || diff.worlds)}
									<p class="flex flex-wrap gap-x-4 gap-y-1 text-[13px] text-fg-muted">
										{#if diff.targetMinecraft}<span>{t("updateAll.targetMinecraft", { version: diff.targetMinecraft })}</span>{/if}
										{#if diff.targetLoader}<span>{t("updateAll.targetLoader", { loader: diff.targetLoader })}</span>{/if}
										{#if diff.worlds}<span>{t("updateAll.worldsCount", { count: diff.worlds })}</span>{/if}
									</p>
								{/if}
								{#each diff ? [{ key: "added", label: t("updateAll.diffAdded"), names: diff.added, count: diff.addedCount, tone: "text-success" }, { key: "removed", label: t("updateAll.diffRemoved"), names: diff.removed, count: diff.removedCount, tone: "text-danger" }, { key: "updated", label: t("updateAll.diffUpdated"), names: diff.updated, count: diff.updatedCount, tone: "text-brand-400" }] : [] as group (group.key)}
									{#if group.names.length > 0}
										<div>
											<p class="text-xs font-bold uppercase tracking-wider {group.tone}">
												{group.label} · {group.count}
											</p>
											<p class="mt-1 break-words text-[13px] leading-relaxed text-fg-muted">
												{group.names.slice(0, 12).join(", ")}{group.count > 12
													? ` ${t("updateAll.diffMore", { count: group.count - 12 })}`
													: ""}
											</p>
										</div>
									{/if}
								{/each}
								{#if diff && diff.risks.length > 0}
									<div>
										<p class="flex items-center gap-1.5 text-xs font-bold uppercase tracking-wider text-warning">
											<TriangleAlert class="h-4 w-4" />
											{t("updateAll.diffRisks")}
										</p>
										<ul class="mt-1 flex flex-col gap-1 text-[13px] leading-relaxed text-fg-muted">
											{#each diff.risks as risk (risk)}
												<li class="break-words">{risk}</li>
											{/each}
										</ul>
									</div>
								{/if}
							</div>
						{/if}

						{#if item}
							<div class="border-t border-border px-4 py-3.5">
								<div
									role="progressbar"
									aria-label={t("updateAll.progressLabel", { name: candidate.name })}
									aria-valuemin="0"
									aria-valuemax="100"
									aria-valuenow={Math.round(item.percent)}
									aria-valuetext={phaseLabel(item)}
									class="h-2.5 overflow-hidden rounded-full bg-bg-elevated"
								>
									<div
										class="h-full rounded-full transition-[width] duration-500 ease-out motion-reduce:transition-none {(item.phase === 'failed' || item.phase === 'partial')
											? 'bg-danger'
											: item.phase === 'updated'
												? 'bg-success'
												: 'bg-brand-400'}"
										style:width={`${item.percent}%`}
									></div>
								</div>
								<p role="status" class="mt-2 flex items-center gap-2 text-[13px] font-medium {(item.phase === 'failed' || item.phase === 'partial') ? 'text-danger' : 'text-fg-muted'}">
									{#if item.phase !== "updated" && item.phase !== "failed" && item.phase !== "partial" && item.phase !== "skipped"}
										<LoaderCircle class="h-4 w-4 shrink-0 animate-spin text-brand-400 motion-reduce:animate-none" />
									{/if}
									<span class="break-words">
										{phaseLabel(item)}{item.status ? ` — ${item.status}` : ""}
									</span>
								</p>
								{#if item.backupNote}
									<p class="mt-1.5 flex items-start gap-1.5 break-all text-xs leading-relaxed text-fg-subtle">
										<ShieldCheck class="mt-0.5 h-4 w-4 shrink-0 text-success" />
										<span>{item.backupNote}</span>
									</p>
								{/if}
								{#if item.error}
									<p role="alert" class="mt-1.5 break-words text-[13px] leading-relaxed text-danger">{item.error}</p>
								{/if}
							</div>
						{/if}
					</li>
				{/each}
			</ul>

			<div
				data-solid-surface
				class="flex items-center gap-3.5 rounded-2xl border border-success/40 bg-bg-subtle p-4"
			>
				<span
					aria-hidden="true"
					class="grid h-11 w-11 shrink-0 place-items-center rounded-xl border border-success/40 bg-success/10 text-success"
				>
					<ShieldCheck class="h-6 w-6" />
				</span>
				<span class="min-w-0 flex-1">
					<span class="block text-[15px] font-bold text-fg">{t("updateAll.backupTitle")}</span>
					<span class="mt-0.5 block text-[13px] leading-relaxed text-fg-muted">{t("updateAll.backupBody")}</span>
				</span>
			</div>
		{/if}
	</div>

	{#snippet footer()}
		{#if phase === "ready" || phase === "applying" || phase === "done"}
			<div class="mr-auto flex min-w-0 flex-col gap-0.5">
				{#if phase === "applying"}
					<span role="status" class="text-sm font-bold tabular-nums text-fg">
						{t("updateAll.applyingSummary", { percent: overallPercent })}
					</span>
					<span class="text-xs text-fg-muted">{t("updateAll.applyingHint")}</span>
				{:else if phase === "done"}
					<span role="status" class="text-sm font-bold text-fg">
						{t("updateAll.doneSummary", { done: doneCount, failed: failedIds.length })}
					</span>
				{:else if candidates.length > 0}
					<span class="text-sm font-bold tabular-nums text-fg">
						{t("updateAll.selectedSummary", { count: selectedCount })}
					</span>
				{/if}
			</div>
		{/if}
		<Button variant="ghost" size="lg" disabled={phase === "applying"} onclick={close}>
			{t("common.close")}
		</Button>
		{#if phase === "done" && failedIds.length > 0}
			<Button variant="brandOutline" size="lg" onclick={() => void apply(failedIds)}>
				<RefreshCw class="h-5 w-5" />
				{t("updateAll.retryFailed", { count: failedIds.length })}
			</Button>
		{/if}
		{#if phase === "ready" && candidates.length > 0}
			<Button
				variant="primary"
				size="lg"
				data-solid-cta
				disabled={selectedCount === 0}
				onclick={() => void apply(selectable.filter((candidate) => selected.has(candidate.profileId)).map((candidate) => candidate.profileId))}
			>
				<RefreshCw class="h-5 w-5" />
				{t("updateAll.apply", { count: selectedCount })}
			</Button>
		{:else if phase === "applying"}
			<Button variant="primary" size="lg" data-solid-cta loading disabled>
				{t("updateAll.applying")}
			</Button>
		{/if}
	{/snippet}
</Modal>
