<script lang="ts">
	import { onMount } from "svelte";
	import { fade } from "svelte/transition";
	import { quintOut } from "svelte/easing";
	import {
		ShieldCheck,
		Archive,
		RefreshCw,
		RotateCcw,
		Trash2,
		Clock,
		Minus,
		Plus,
		AlertCircle
	} from "lucide-svelte";
	import { confirm as confirmDialog } from "@tauri-apps/plugin-dialog";
	import { button as launcherButton } from "$lib/components/ui/button";
	import {
		worldBackupSettingsGet,
		worldBackupSettingsSet,
		instanceBackupAllWorlds,
		instanceListWorldBackups,
		instanceRestoreWorldBackup,
		instanceDeleteWorldBackup,
		type WorldBackupEntry
	} from "$lib/api/worldBackup";
	import { profiles } from "$lib/stores/profiles.svelte";
	import { toast } from "$lib/stores/toasts.svelte";
	import { playSound } from "$lib/utils/sound";
	import { useTranslation } from "$lib/i18n/useTranslation.svelte";

	const translation = useTranslation();
	const t = translation.t;

	const RETENTION_MIN = 1;
	const RETENTION_MAX = 50;

	let settingsLoading = $state(true);
	let settingsError = $state<string | null>(null);
	let saving = $state(false);
	let enabled = $state(false);
	let retentionCount = $state(5);
	let retentionDraft = $state("5");

	let selectedProfileId = $state("");
	let backups = $state<WorldBackupEntry[]>([]);
	let backupsLoading = $state(false);
	let backupsError = $state<string | null>(null);
	let backingUp = $state(false);
	let restoringFile = $state<string | null>(null);
	let deletingFile = $state<string | null>(null);
	let listRequest = 0;

	const busy = $derived(
		backingUp || restoringFile !== null || deletingFile !== null
	);
	const controlsDisabled = $derived(settingsLoading || saving || settingsError !== null);

	onMount(() => {
		void loadSettings();
	});

	$effect(() => {
		if (!selectedProfileId && profiles.list.length > 0) {
			selectedProfileId = profiles.list[0].id;
		}
	});

	$effect(() => {
		const profileId = selectedProfileId;
		if (profileId) void loadBackups(profileId);
	});

	async function loadSettings() {
		settingsLoading = true;
		settingsError = null;
		try {
			const current = await worldBackupSettingsGet();
			enabled = current.enabled;
			retentionCount = clampRetention(current.retentionCount);
			retentionDraft = String(retentionCount);
		} catch (error) {
			settingsError = String(error);
		} finally {
			settingsLoading = false;
		}
	}

	function clampRetention(value: number): number {
		if (!Number.isFinite(value)) return retentionCount;
		return Math.min(RETENTION_MAX, Math.max(RETENTION_MIN, Math.round(value)));
	}

	async function persist(nextEnabled: boolean, nextRetention: number) {
		const previousEnabled = enabled;
		const previousRetention = retentionCount;
		enabled = nextEnabled;
		retentionCount = nextRetention;
		retentionDraft = String(nextRetention);
		saving = true;
		try {
			const saved = await worldBackupSettingsSet(nextEnabled, nextRetention);
			enabled = saved.enabled;
			retentionCount = clampRetention(saved.retentionCount);
			retentionDraft = String(retentionCount);
			return true;
		} catch (error) {
			enabled = previousEnabled;
			retentionCount = previousRetention;
			retentionDraft = String(previousRetention);
			toast(t("worldBackup.saveFailed", { error: String(error) }), "error");
			return false;
		} finally {
			saving = false;
		}
	}

	async function toggleEnabled() {
		if (controlsDisabled) return;
		const next = !enabled;
		if (await persist(next, retentionCount)) {
			toast(
				next ? t("worldBackup.enabledToast") : t("worldBackup.disabledToast"),
				"success"
			);
			playSound("click");
		}
	}

	async function commitRetention(value: number) {
		if (controlsDisabled) return;
		const next = clampRetention(value);
		retentionDraft = String(next);
		if (next === retentionCount) return;
		if (await persist(enabled, next)) {
			toast(t("worldBackup.retentionSaved", { count: next }), "success");
		}
	}

	function commitRetentionDraft() {
		const parsed = Number.parseInt(retentionDraft, 10);
		if (Number.isNaN(parsed)) {
			retentionDraft = String(retentionCount);
			return;
		}
		void commitRetention(parsed);
	}

	async function loadBackups(profileId: string) {
		const request = ++listRequest;
		backupsLoading = true;
		backupsError = null;
		try {
			const entries = await instanceListWorldBackups(profileId);
			if (request !== listRequest) return;
			backups = [...entries].sort((a, b) => b.createdAt.localeCompare(a.createdAt));
		} catch (error) {
			if (request !== listRequest) return;
			backups = [];
			backupsError = String(error);
		} finally {
			if (request === listRequest) backupsLoading = false;
		}
	}

	async function backupNow() {
		if (!selectedProfileId || busy) return;
		backingUp = true;
		try {
			const created = await instanceBackupAllWorlds(selectedProfileId);
			if (created.length === 0) {
				toast(t("worldBackup.backupNowEmpty"), "warning");
			} else {
				toast(t("worldBackup.backupNowDone", { count: created.length }), "success");
				playSound("achievement");
			}
			await loadBackups(selectedProfileId);
		} catch (error) {
			toast(t("worldBackup.backupNowFailed", { error: String(error) }), "error");
		} finally {
			backingUp = false;
		}
	}

	async function restoreBackup(entry: WorldBackupEntry) {
		if (!selectedProfileId || busy) return;
		const confirmed = await confirmDialog(
			t("worldBackup.restoreConfirm", {
				world: entry.worldName,
				date: formatDate(entry.createdAt)
			}),
			{ title: t("worldBackup.restoreTitle"), kind: "warning" }
		);
		if (!confirmed) return;
		restoringFile = entry.fileName;
		try {
			const result = await instanceRestoreWorldBackup(selectedProfileId, entry.fileName);
			toast(
				result.safetyBackup
					? t("worldBackup.restoreDoneSafety", { world: result.worldName })
					: t("worldBackup.restoreDone", { world: result.worldName }),
				"success"
			);
			playSound("achievement");
			await loadBackups(selectedProfileId);
		} catch (error) {
			toast(t("worldBackup.restoreFailed", { error: String(error) }), "error");
		} finally {
			restoringFile = null;
		}
	}

	async function deleteBackup(entry: WorldBackupEntry) {
		if (!selectedProfileId || busy) return;
		const confirmed = await confirmDialog(
			t("worldBackup.deleteConfirm", { file: entry.fileName }),
			{ title: t("worldBackup.deleteTitle"), kind: "warning" }
		);
		if (!confirmed) return;
		deletingFile = entry.fileName;
		try {
			await instanceDeleteWorldBackup(selectedProfileId, entry.fileName);
			backups = backups.filter((item) => item.fileName !== entry.fileName);
			toast(t("worldBackup.deleteDone"), "info");
		} catch (error) {
			toast(t("worldBackup.deleteFailed", { error: String(error) }), "error");
		} finally {
			deletingFile = null;
		}
	}

	function formatDate(value: string): string {
		const date = new Date(value);
		if (Number.isNaN(date.getTime())) return value;
		return date.toLocaleString(translation.currentLanguage, {
			day: "2-digit",
			month: "2-digit",
			year: "numeric",
			hour: "2-digit",
			minute: "2-digit"
		});
	}

	function formatSize(bytes: number): string {
		if (bytes < 1024 * 1024) return `${Math.max(1, Math.round(bytes / 1024))} KB`;
		return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
	}
</script>

<div class="space-y-4 py-4">
	<div class="flex flex-wrap items-start justify-between gap-4">
		<div class="min-w-0">
			<div class="flex flex-wrap items-center gap-2">
				<ShieldCheck class="h-5 w-5 shrink-0 text-brand-400" />
				<span class="text-sm font-semibold text-fg">{t("worldBackup.title")}</span>
				<span
					class="inline-flex items-center rounded-full border px-2 py-0.5 text-[11px] font-medium {enabled
						? 'border-brand-500/40 bg-brand-500/10 text-brand-400'
						: 'border-border bg-bg-subtle text-fg-muted'}"
				>
					{settingsLoading
						? t("worldBackup.loading")
						: enabled
							? t("worldBackup.statusOn")
							: t("worldBackup.statusOff")}
				</span>
			</div>
			<p class="mt-1 max-w-xl text-xs leading-relaxed text-fg-muted">
				{t("worldBackup.description")}
			</p>
		</div>
		<button
			type="button"
			role="switch"
			aria-checked={enabled}
			aria-label={t("worldBackup.title")}
			disabled={controlsDisabled}
			onclick={() => void toggleEnabled()}
			class="relative shrink-0 cursor-pointer disabled:cursor-not-allowed disabled:opacity-45"
		>
			<span></span>
		</button>
	</div>

	{#if settingsError}
		<div
			class="flex flex-wrap items-center justify-between gap-3 rounded-[12px] border border-danger/35 bg-danger/10 px-4 py-3"
			in:fade={{ duration: 180, easing: quintOut }}
		>
			<p class="flex min-w-0 items-center gap-2 text-sm text-danger">
				<AlertCircle class="h-5 w-5 shrink-0" />
				<span class="min-w-0">{t("worldBackup.loadFailed", { error: settingsError })}</span>
			</p>
			<button
				type="button"
				class={launcherButton({ variant: "secondary", size: "lg" })}
				onclick={() => void loadSettings()}
			>
				<RefreshCw class="h-5 w-5" />
				{t("worldBackup.retry")}
			</button>
		</div>
	{:else}
		<div class="flex flex-wrap items-center justify-between gap-4">
			<div class="min-w-0">
				<label for="world-backup-retention" class="text-sm font-semibold text-fg">
					{t("worldBackup.retentionLabel")}
				</label>
				<p class="mt-0.5 text-xs leading-relaxed text-fg-muted">
					{t("worldBackup.retentionHelp", { min: RETENTION_MIN, max: RETENTION_MAX })}
				</p>
			</div>
			<div class="flex shrink-0 items-center gap-2">
				<button
					type="button"
					aria-label={t("worldBackup.retentionDecrease")}
					disabled={controlsDisabled || !enabled || retentionCount <= RETENTION_MIN}
					onclick={() => void commitRetention(retentionCount - 1)}
					class={launcherButton({ variant: "secondary", size: "icon", class: "h-12 w-12" })}
				>
					<Minus class="h-5 w-5" />
				</button>
				<input
					id="world-backup-retention"
					type="number"
					min={RETENTION_MIN}
					max={RETENTION_MAX}
					step="1"
					inputmode="numeric"
					bind:value={retentionDraft}
					disabled={controlsDisabled || !enabled}
					onchange={commitRetentionDraft}
					onblur={commitRetentionDraft}
					class="h-12 w-20 rounded-[12px] border border-border bg-bg-subtle px-3 text-center text-base font-semibold text-fg outline-none transition-colors duration-150 focus:border-brand-400 disabled:cursor-not-allowed disabled:opacity-45"
				/>
				<button
					type="button"
					aria-label={t("worldBackup.retentionIncrease")}
					disabled={controlsDisabled || !enabled || retentionCount >= RETENTION_MAX}
					onclick={() => void commitRetention(retentionCount + 1)}
					class={launcherButton({ variant: "secondary", size: "icon", class: "h-12 w-12" })}
				>
					<Plus class="h-5 w-5" />
				</button>
				{#if saving}
					<RefreshCw class="h-5 w-5 animate-spin text-brand-400" aria-hidden="true" />
				{/if}
			</div>
		</div>
	{/if}

	<div class="space-y-3 border-t border-border/60 pt-4">
		<div class="flex flex-wrap items-center justify-between gap-3">
			<div class="flex min-w-0 flex-wrap items-center gap-2">
				<Archive class="h-5 w-5 shrink-0 text-brand-400" />
				<span class="text-sm font-semibold text-fg">{t("worldBackup.listTitle")}</span>
				{#if !backupsLoading && !backupsError && selectedProfileId}
					<span
						class="inline-flex items-center rounded-full border border-border bg-bg-subtle px-2 py-0.5 text-[11px] font-medium text-fg-muted"
					>
						{t("worldBackup.listCount", { count: backups.length })}
					</span>
				{/if}
			</div>
			<div class="flex flex-wrap items-center gap-2">
				<label class="sr-only" for="world-backup-instance">
					{t("worldBackup.instanceLabel")}
				</label>
				<select
					id="world-backup-instance"
					bind:value={selectedProfileId}
					disabled={profiles.list.length === 0 || busy}
					class="h-12 max-w-56 rounded-[12px] border border-border bg-bg-subtle px-3 text-sm font-semibold text-fg outline-none transition-colors duration-150 focus:border-brand-400 disabled:cursor-not-allowed disabled:opacity-45"
				>
					{#each profiles.list as profile (profile.id)}
						<option value={profile.id}>{profile.name}</option>
					{/each}
				</select>
				<button
					type="button"
					aria-label={t("worldBackup.refresh")}
					title={t("worldBackup.refresh")}
					disabled={!selectedProfileId || backupsLoading || busy}
					onclick={() => void loadBackups(selectedProfileId)}
					class={launcherButton({ variant: "secondary", size: "icon", class: "h-12 w-12" })}
				>
					<RefreshCw class="h-5 w-5 {backupsLoading ? 'animate-spin' : ''}" />
				</button>
				<button
					type="button"
					disabled={!selectedProfileId || busy}
					onclick={() => void backupNow()}
					class={launcherButton({ variant: "primary", size: "lg" })}
				>
					{#if backingUp}
						<RefreshCw class="h-5 w-5 animate-spin" />
						{t("worldBackup.backupNowRunning")}
					{:else}
						<Archive class="h-5 w-5" />
						{t("worldBackup.backupNow")}
					{/if}
				</button>
			</div>
		</div>

		{#if profiles.list.length === 0}
			<div class="rounded-[12px] border border-border bg-bg-subtle px-4 py-8 text-center">
				<p class="text-sm font-semibold text-fg">{t("worldBackup.noInstancesTitle")}</p>
				<p class="mt-1 text-xs leading-relaxed text-fg-muted">
					{t("worldBackup.noInstancesHelp")}
				</p>
			</div>
		{:else if backupsLoading}
			<div
				class="flex items-center justify-center gap-3 rounded-[12px] border border-border bg-bg-subtle px-4 py-8 text-fg-muted"
				aria-live="polite"
			>
				<RefreshCw class="h-6 w-6 animate-spin text-brand-400" />
				<span class="text-sm font-semibold">{t("worldBackup.listLoading")}</span>
			</div>
		{:else if backupsError}
			<div
				class="flex flex-wrap items-center justify-between gap-3 rounded-[12px] border border-danger/35 bg-danger/10 px-4 py-3"
				in:fade={{ duration: 180, easing: quintOut }}
			>
				<p class="flex min-w-0 items-center gap-2 text-sm text-danger">
					<AlertCircle class="h-5 w-5 shrink-0" />
					<span class="min-w-0">
						{t("worldBackup.listFailed", { error: backupsError })}
					</span>
				</p>
				<button
					type="button"
					class={launcherButton({ variant: "secondary", size: "lg" })}
					onclick={() => void loadBackups(selectedProfileId)}
				>
					<RefreshCw class="h-5 w-5" />
					{t("worldBackup.retry")}
				</button>
			</div>
		{:else if backups.length === 0}
			<div class="rounded-[12px] border border-border bg-bg-subtle px-4 py-8 text-center">
				<p class="text-sm font-semibold text-fg">{t("worldBackup.emptyTitle")}</p>
				<p class="mt-1 text-xs leading-relaxed text-fg-muted">{t("worldBackup.emptyHelp")}</p>
			</div>
		{:else}
			<ul class="space-y-2">
				{#each backups as entry (entry.filePath)}
					<li
						class="flex flex-wrap items-center justify-between gap-3 rounded-[12px] border border-border bg-bg-subtle px-4 py-3 transition-colors duration-150 hover:border-brand-500/40"
						in:fade={{ duration: 180, easing: quintOut }}
					>
						<div class="min-w-0">
							<div class="flex flex-wrap items-center gap-2">
								<span class="max-w-64 truncate text-sm font-semibold text-fg" title={entry.worldName}>
									{entry.worldName}
								</span>
								<span
									class="inline-flex items-center rounded-full border border-brand-500/35 bg-brand-500/10 px-2 py-0.5 font-mono text-[11px] font-medium text-brand-400"
								>
									{formatSize(entry.sizeBytes)}
								</span>
							</div>
							<p class="mt-1 flex min-w-0 items-center gap-1.5 text-xs text-fg-muted">
								<Clock class="h-3.5 w-3.5 shrink-0 text-fg-subtle" />
								<span class="shrink-0">{formatDate(entry.createdAt)}</span>
								<span aria-hidden="true">·</span>
								<span class="truncate font-mono" title={entry.fileName}>{entry.fileName}</span>
							</p>
						</div>
						<div class="flex shrink-0 items-center gap-2">
							<button
								type="button"
								disabled={busy}
								onclick={() => void restoreBackup(entry)}
								class={launcherButton({ variant: "primary", size: "lg" })}
							>
								{#if restoringFile === entry.fileName}
									<RefreshCw class="h-5 w-5 animate-spin" />
									{t("worldBackup.restoring")}
								{:else}
									<RotateCcw class="h-5 w-5" />
									{t("worldBackup.restore")}
								{/if}
							</button>
							<button
								type="button"
								aria-label={t("worldBackup.delete")}
								title={t("worldBackup.delete")}
								disabled={busy}
								onclick={() => void deleteBackup(entry)}
								class={launcherButton({ variant: "danger", size: "icon", class: "h-12 w-12" })}
							>
								{#if deletingFile === entry.fileName}
									<RefreshCw class="h-5 w-5 animate-spin" />
								{:else}
									<Trash2 class="h-5 w-5" />
								{/if}
							</button>
						</div>
					</li>
				{/each}
			</ul>
		{/if}
	</div>
</div>
