<script lang="ts">
    import { button as launcherButton } from "$lib/components/ui/button";
	import { Search, Trash2, RefreshCw, X, Copy, Download } from "lucide-svelte";
	import { onMount } from "svelte";
	import { launchLogsList, launchLogsGet, launchLogsSearch, launchLogsClear, type LaunchLogSummary, type LaunchLogLine } from "$lib/api";
	import { useTranslation } from "$lib/i18n/useTranslation.svelte";
	import { toast } from "$lib/stores/toasts.svelte";

	const { t } = useTranslation();

	let summaries = $state<LaunchLogSummary[]>([]);
	let selected = $state<LaunchLogSummary | null>(null);
	let lines = $state<LaunchLogLine[]>([]);
	let query = $state("");
	let minLevel = $state<"INFO" | "WARN" | "ERROR">("INFO");
	let statusFilter = $state<"all" | "ok" | "error">("all");
	let loading = $state(false);
	let searching = $state(false);
	let error = $state<string | null>(null);

	const filteredSummaries = $derived(
		summaries.filter((s) => {
			if (statusFilter === "ok") return s.exitCode === 0;
			if (statusFilter === "error") return s.exitCode !== 0;
			return true;
		})
	);

	async function copySelectedLog() {
		if (lines.length === 0) return;
		const text = lines.map((l) => `[${l.ts.substring(11, 19)}] [${l.level}] ${l.message}`).join("\n");
		try {
			await navigator.clipboard.writeText(text);
			toast("Log copiado para a área de transferência!", "success");
		} catch (e) {
			toast(String(e), "error");
		}
	}

	async function exportSelectedLog() {
		if (lines.length === 0) return;
		const text = lines.map((l) => `[${l.ts.substring(11, 19)}] [${l.level}] ${l.message}`).join("\n");
		try {
			const blob = new Blob([text], { type: "text/plain;charset=utf-8" });
			const url = URL.createObjectURL(blob);
			const a = document.createElement("a");
			a.href = url;
			a.download = `luxmc-log-${selected?.id ?? "search"}.txt`;
			document.body.appendChild(a);
			a.click();
			document.body.removeChild(a);
			URL.revokeObjectURL(url);
			toast("Log exportado!", "success");
		} catch (e) {
			toast(String(e), "error");
		}
	}

	async function loadList() {
		loading = true;
		try {
			summaries = await launchLogsList(100);
		} catch (e) {
			error = String(e);
		} finally {
			loading = false;
		}
	}

	async function loadLines(id: number) {
		try {
			lines = await launchLogsGet(id);
		} catch (e) {
			error = String(e);
		}
	}

	async function doSearch() {
		if (!query.trim()) {
			if (selected) await loadLines(selected.id);
			return;
		}
		searching = true;
		try {
			lines = await launchLogsSearch(query, minLevel, 500);
		} catch (e) {
			error = String(e);
		} finally {
			searching = false;
		}
	}

	async function clearAll() {
		try {
			await launchLogsClear();
			summaries = [];
			lines = [];
			selected = null;
		} catch (e) {
			error = String(e);
		}
	}

	function pickSummary(s: LaunchLogSummary) {
		selected = s;
		query = "";
		loadLines(s.id);
	}

	onMount(loadList);

	function levelColor(level: string): string {
		if (level === "ERROR") return "rgb(var(--danger))";
		if (level === "WARN") return "rgb(var(--warning))";
		return "rgb(145, 155, 180)";
	}
</script>

<div class="flex h-full flex-col gap-3">
	<div class="flex items-center gap-2">
		<div class="relative flex-1">
			<Search
				class="absolute left-2 top-1/2 h-3.5 w-3.5 -translate-y-1/2"
				style="color: rgb(var(--fg-subtle));"
			/>
			<input
				type="text"
				class="h-8 w-full rounded-md pl-7 pr-2 text-sm outline-none"
				style="border: 1px solid rgb(var(--border)); background: rgb(var(--bg)); color: rgb(var(--fg));"
				placeholder={t("logs.searchSessions")}
				bind:value={query}
				onkeydown={(e) => e.key === "Enter" && doSearch()}
			/>
		</div>
		<select
			aria-label="Filtrar sessões por resultado"
			class="h-8 rounded-md px-2 text-xs outline-none"
			style="border: 1px solid rgb(var(--border)); background: rgb(var(--bg)); color: rgb(var(--fg));"
			bind:value={statusFilter}
		>
			<option value="all">Todas ({summaries.length})</option>
			<option value="ok">Sucesso</option>
			<option value="error">Erros / Crash</option>
		</select>
		<select
			aria-label={t("logs.minimumLevel")}
			class="h-8 rounded-md px-2 text-xs outline-none"
			style="border: 1px solid rgb(var(--border)); background: rgb(var(--bg)); color: rgb(var(--fg));"
			bind:value={minLevel}
			onchange={doSearch}
		>
			<option value="INFO">{t("logs.levelInfo")}</option>
			<option value="WARN">{t("logs.levelWarn")}</option>
			<option value="ERROR">{t("logs.levelError")}</option>
		</select>
		<button
			type="button"
			class={launcherButton({ variant: "ghost", size: "icon", class: "grid place-items-center" })}
			style="border: 1px solid rgb(var(--border)); color: rgb(var(--fg-muted));"
			onclick={loadList}
			aria-label={t("logs.refresh")}
		>
			<RefreshCw class="h-3.5 w-3.5" />
		</button>
		<button
			type="button"
			class={launcherButton({ variant: "ghost", size: "icon", class: "grid place-items-center" })}
			style="border: 1px solid rgb(var(--border)); color: rgb(var(--danger));"
			onclick={clearAll}
			aria-label={t("logs.clearAll")}
		>
			<Trash2 class="h-3.5 w-3.5" />
		</button>
	</div>

	{#if error}
		<p class="text-xs" style="color: rgb(var(--danger));">{error}</p>
	{/if}

	<div class="grid flex-1 grid-cols-1 gap-3 md:grid-cols-[20rem_1fr]">
		<div
			class="overflow-y-auto rounded-md"
			style="border: 1px solid rgb(var(--border)); background: rgb(var(--bg));"
		>
			{#if loading}
				<p class="p-3 text-xs" style="color: rgb(var(--fg-subtle));">{t("logs.loadingSessions")}</p>
			{:else if filteredSummaries.length === 0}
				<p class="p-3 text-xs" style="color: rgb(var(--fg-subtle));">{t("logs.noSessions")}</p>
			{:else}
				<ul>
					{#each filteredSummaries as s (s.id)}
						<li>
							<button
								type="button"
								class="flex w-full flex-col gap-1 border-b px-3 py-2 text-left text-xs transition-colors"
								style="border-color: rgb(var(--border)); background: {selected?.id === s.id
									? 'rgb(var(--brand-400) / 0.08)'
									: 'transparent'};"
								onclick={() => pickSummary(s)}
							>
								<span class="flex items-center justify-between">
									<span class="font-medium" style="color: rgb(var(--fg));">{s.versionId}</span>
									<span
										style="color: {s.exitCode === 0
											? 'rgb(var(--success))'
											: 'rgb(var(--danger))'};"
									>
										{t("logs.exit", { code: s.exitCode ?? "?" })}
									</span>
								</span>
								<span class="flex items-center justify-between text-[10px]" style="color: rgb(var(--fg-subtle));">
									<span>{new Date(s.startedAt).toLocaleString()}</span>
									<span>{t("logs.linesCountPlain", { count: s.lineCount })}</span>
								</span>
								{#if s.errorClassification}
									<span class="text-[10px] font-medium" style="color: rgb(var(--warning));">
										{s.errorClassification}
									</span>
								{/if}
							</button>
						</li>
					{/each}
				</ul>
			{/if}
		</div>

		<div
			class="flex min-h-0 flex-col overflow-hidden rounded-md"
			style="border: 1px solid rgb(var(--border)); background: rgb(var(--bg-overlay));"
		>
			<div
				class="flex items-center justify-between border-b px-3 py-1.5 text-[11px]"
				style="border-color: rgb(var(--border)); color: rgb(var(--fg-subtle));"
			>
				<span>
					{selected
						? `Log #${selected.id} — ${selected.versionId}`
						: searching
							? t("logs.searching")
							: t("logs.selectSessionOrSearch")}
				</span>
				{#if selected || lines.length > 0}
					<div class="flex items-center gap-1.5">
						{#if lines.length > 0}
							<button
								type="button"
								class={launcherButton({ variant: "secondary", size: "sm", class: "h-6 gap-1 px-2 text-[10px]" })}
								onclick={() => void copySelectedLog()}
								title="Copiar log inteiro"
							>
								<Copy class="h-3 w-3" />
								Copiar
							</button>
							<button
								type="button"
								class={launcherButton({ variant: "secondary", size: "sm", class: "h-6 gap-1 px-2 text-[10px]" })}
								onclick={() => void exportSelectedLog()}
								title="Exportar log para arquivo"
							>
								<Download class="h-3 w-3" />
								Exportar
							</button>
						{/if}
						{#if selected}
							<button
								type="button"
								class={launcherButton({ variant: "secondary", size: "icon", class: "grid place-items-center" })}
								onclick={() => {
									selected = null;
									lines = [];
								}}
								aria-label={t("logs.closeSession")}
							>
								<X class="h-3 w-3" />
							</button>
						{/if}
					</div>
				{/if}
			</div>
			<pre class="flex-1 overflow-y-auto p-3 font-mono text-[11px] leading-relaxed" style="color: rgb(var(--fg-muted));">
{#each lines as line (line.id)}<span style="color: {levelColor(line.level)};">{line.level.padEnd(5)}</span> <span style="color: rgb(var(--fg-subtle));">{line.ts.substring(11, 19)}</span> {line.message}
{/each}
			</pre>
		</div>
	</div>
</div>
