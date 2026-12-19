<script lang="ts">
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { onMount, onDestroy } from "svelte";
	import { Trash2, Terminal, Search, Copy, Download, ArrowDown, Filter, Share2, Loader2 } from "lucide-svelte";
	import { gameLogs, type LogEntry } from "$lib/stores/app.svelte";
	import { listenGameExit, shareLogMclogs, type GameExitEvent } from "$lib/api";
	import { useTranslation } from "$lib/i18n/useTranslation.svelte";
	import { button as launcherButton } from "$lib/components/ui/button";
	import { toast } from "$lib/stores/toasts.svelte";
	import VirtualList from "$lib/components/ui/VirtualList.svelte";

	const { t } = useTranslation();

	type LevelFilter = "all" | "error" | "warn" | "system";

	let unlistenGameExit: (() => void) | null = null;
	let autoScroll = $state(true);
	let exitInfo = $state<GameExitEvent | null>(null);
	let searchQuery = $state("");
	let levelFilter = $state<LevelFilter>("all");
	let isSharing = $state(false);
	let lastUpdate = $state<Date | null>(null);
	let virtualListRef = $state<{ scrollToIndex: (idx: number) => void } | null>(null);
	let lastUiRefresh = 0;

	function isErrorEntry(entry: LogEntry): boolean {
		return entry.stream === "stderr" || /\[ERROR\]|\bexception\b|\bfatal\b/i.test(entry.message);
	}

	function isWarnEntry(entry: LogEntry): boolean {
		return /\[WARN\]|\bwarning\b/i.test(entry.message);
	}

	const errorCount = $derived(gameLogs.entries.filter(isErrorEntry).length);
	const warnCount = $derived(gameLogs.entries.filter(isWarnEntry).length);

	const filteredEntries = $derived.by(() => {
		const q = searchQuery.trim().toLowerCase();
		return gameLogs.entries.filter((entry) => {
			if (levelFilter === "error" && !isErrorEntry(entry)) return false;
			if (levelFilter === "warn" && !isWarnEntry(entry)) return false;
			if (levelFilter === "system" && entry.stream !== "system") return false;
			if (q && !entry.message.toLowerCase().includes(q)) return false;
			return true;
		});
	});

	function touchUpdate() {
		const now = Date.now();
		if (now - lastUiRefresh >= 500) {
			lastUiRefresh = now;
			lastUpdate = new Date();
		}
		if (autoScroll && filteredEntries.length > 0) {
			requestAnimationFrame(() => {
				virtualListRef?.scrollToIndex(filteredEntries.length - 1);
			});
		}
	}

	let disposed = false;

	async function registerListener(
		setup: () => Promise<() => void>,
		assign: (unlisten: () => void) => void
	) {
		try {
			const unlisten = await setup();
			if (disposed) unlisten();
			else assign(unlisten);
		} catch (e) {
			console.error("log listener registration failed", e);
		}
	}

	onMount(() => {
		if (gameLogs.entries.length === 0) {
			gameLogs.add("system", t("logs.viewerStarted"));
		}
		lastUpdate = new Date();

		void registerListener(
			() =>
				listenGameExit((event) => {
					exitInfo = event;
					const code = event.code;
					const msg = event.success
						? t("logs.exitNormal", { code })
						: t("logs.exitError", { code });
					gameLogs.add("system", msg);
					lastUpdate = new Date();
				}),
			(u) => (unlistenGameExit = u)
		);
	});

	$effect(() => {
		if (gameLogs.entries.length > 0) {
			touchUpdate();
		}
	});

	onDestroy(() => {
		disposed = true;
		unlistenGameExit?.();
	});

	function clearLogs() {
		gameLogs.clear();
		exitInfo = null;
		lastUpdate = null;
		gameLogs.add("system", t("logs.cleared"));
	}

	function copyAll() {
		const text = gameLogs.entries
			.map((e) => `[${e.timestamp.toLocaleTimeString()}] [${e.stream}] ${e.message}`)
			.join("\n");
		if (!text.trim()) {
			toast(t("logs.noLogs") || uiText("ui.45d2aec74778700a"), "error");
			return;
		}
		navigator.clipboard.writeText(text)
			.then(() => toast(t("logs.copied"), "success"))
			.catch((e) => toast(uiText("ui.135a395402e6e60f") + String(e), "error"));
	}

	function exportLogs() {
		const text = gameLogs.entries
			.map((e) => `[${e.timestamp.toLocaleTimeString()}] [${e.stream}] ${e.message}`)
			.join("\n");
		const blob = new Blob([text], { type: "text/plain" });
		const url = URL.createObjectURL(blob);
		const a = document.createElement("a");
		a.href = url;
		a.download = `luxmc-logs-${new Date().toISOString().slice(0, 19).replace(/:/g, "-")}.txt`;
		a.click();
		setTimeout(() => URL.revokeObjectURL(url), 1000);
	}

	async function handleShareMclogs() {
		const text = gameLogs.entries
			.map((e) => `[${e.timestamp.toLocaleTimeString()}] [${e.stream}] ${e.message}`)
			.join("\n");
		if (!text.trim()) {
			toast(uiText("ui.faf79cc06f684730"), "error");
			return;
		}
		isSharing = true;
		try {
			const url = await shareLogMclogs(text);
			await navigator.clipboard.writeText(url);
			toast(t("logs.mclogsShared", { url }), "success");
		} catch (e) {
			toast(uiText("ui.af7ed0f08fa536ca") + String(e), "error");
		} finally {
			isSharing = false;
		}
	}

	function scrollToBottom() {
		if (virtualListRef && filteredEntries.length > 0) {
			virtualListRef.scrollToIndex(filteredEntries.length - 1);
		}
	}

	function getLineClass(entry: LogEntry): string {
		if (isErrorEntry(entry)) return "log-error";
		if (entry.stream === "system") return "log-system";
		if (isWarnEntry(entry)) return "log-warn";
		if (entry.message.includes("[DEBUG]") || entry.message.includes("debug")) return "log-debug";
		return "log-info";
	}

	function getStreamTagClass(entry: LogEntry): string {
		if (entry.stream === "stderr") return "text-danger";
		if (entry.stream === "system") return "text-brand-300";
		return "text-fg-subtle";
	}

	function formatClock(date: Date): string {
		return date.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit" });
	}
</script>

<div class="lux-page-enter mx-auto flex h-full w-full max-w-6xl flex-col gap-4 text-left">
	<div class="flex flex-wrap items-center justify-between gap-3">
		<div class="flex items-center gap-3">
			<span class="grid h-12 w-12 shrink-0 place-items-center rounded-xl border border-brand-500/30 bg-brand-500/15 text-brand-400">
				<Terminal class="h-6 w-6" />
			</span>
			<div>
				<h1 class="text-[20px] font-bold tracking-[-0.02em] text-fg">{t("logs.title")}</h1>
				<p class="text-xs text-fg-muted">{t("logs.gameOutput")}</p>
			</div>
		</div>

		<div class="flex flex-wrap items-center gap-2">
			{#if exitInfo}
				<span class="rounded-[8px] border px-2.5 py-1 font-mono text-[11px] font-semibold {exitInfo.success ? 'border-success/35 bg-success/12 text-success' : 'border-danger/35 bg-danger/12 text-danger'}">
					{t("logs.lastExit", { code: exitInfo.code })}
				</span>
			{/if}
			<span data-solid-surface class="rounded-lg border border-border bg-surface-raised px-3 py-1.5 font-mono text-xs font-semibold text-fg-muted tabular-nums">
				{t("logs.linesCount", { count: filteredEntries.length })}
			</span>
		</div>
	</div>

	<section data-solid-surface class="flex min-h-0 flex-1 flex-col overflow-hidden rounded-2xl border border-border bg-surface-card shadow-soft">
		<div data-solid-surface class="space-y-3 border-b border-border bg-surface-raised px-4 py-4 sm:px-5">
			<div class="flex flex-wrap items-center gap-2">
				<div class="relative min-w-[200px] flex-1">
					<Search class="pointer-events-none absolute left-3.5 top-1/2 h-5 w-5 -translate-y-1/2 text-fg-subtle" />
					<input
						type="search"
						bind:value={searchQuery}
						placeholder={t("logs.filterPlaceholder")}
						data-solid-surface class="h-[42px] w-full rounded-[11px] border border-border bg-surface-input pl-11 pr-3.5 text-left text-sm text-fg placeholder:text-fg-subtle outline-none transition-colors hover:border-border-strong focus:border-brand-400 focus-visible:ring-2 focus-visible:ring-brand-400/70"
					/>
				</div>

				<div class="flex flex-wrap items-center gap-1.5">
					<button
						type="button"
						onclick={copyAll}
						class={launcherButton({ variant: "secondary", size: "md" })}
					>
						<Copy class="h-5 w-5 shrink-0" />
						<span>{t("logs.copyAll")}</span>
					</button>
					<button
						type="button"
						onclick={exportLogs}
						class={launcherButton({ variant: "secondary", size: "md" })}
					>
						<Download class="h-5 w-5 shrink-0" />
						<span>{t("logs.export")}</span>
					</button>
					<button
						type="button"
						data-solid-cta
						aria-busy={isSharing} disabled={isSharing}
						onclick={handleShareMclogs}
						class={launcherButton({ variant: "primary", size: "lg" })}
					>
						{#if isSharing}
							<Loader2 class="h-5 w-5 shrink-0 animate-spin" />
						{:else}
							<Share2 class="h-5 w-5 shrink-0" />
						{/if}
						<span>{uiText("ui.0b9e28ba7cefdf8d")}</span>
					</button>
					<button
						type="button"
						onclick={clearLogs}
						class={launcherButton({ variant: "danger", size: "md" })}
					>
						<Trash2 class="h-5 w-5 shrink-0" />
						<span>{t("logs.clear")}</span>
					</button>
				</div>
			</div>

			<div class="flex flex-wrap items-center gap-1.5">
				<button
					type="button"
					onclick={() => (levelFilter = "all")}
					aria-pressed={levelFilter === "all"} class="lux-chip"
				>
					{t("logs.linesCountPlain", { count: gameLogs.entries.length })}
				</button>
				<button
					type="button"
					onclick={() => (levelFilter = "error")}
					aria-pressed={levelFilter === "error"} class="lux-chip"
				>
					<span>ERROR</span>
					<span class="font-mono text-[10px] opacity-80 tabular-nums">{errorCount}</span>
				</button>
				<button
					type="button"
					onclick={() => (levelFilter = "warn")}
					aria-pressed={levelFilter === "warn"} class="lux-chip"
				>
					<span>WARN</span>
					<span class="font-mono text-[10px] opacity-80 tabular-nums">{warnCount}</span>
				</button>
				<button
					type="button"
					onclick={() => (levelFilter = "system")}
					aria-pressed={levelFilter === "system"} class="lux-chip"
				>
					SYSTEM
				</button>
			</div>
		</div>

		<div class="min-h-0 flex-1 p-3.5 sm:p-4">
			{#if filteredEntries.length === 0}
				<div role="status" data-solid-surface class="flex h-full min-h-[260px] flex-col items-start justify-center rounded-xl border border-dashed border-border bg-machine-deep p-8 text-left">
					<Terminal class="mb-3 h-7 w-7 text-fg-subtle" />
					<p class="text-sm font-medium text-fg-muted">{t("logs.noLogs")}</p>
				</div>
			{:else}
				<div class="relative h-full min-h-0">
					<VirtualList
						bind:this={virtualListRef}
						items={filteredEntries}
						itemHeight={25}
						height="100%"
						class="custom-scrollbar h-full select-text rounded-xl border border-border bg-machine-deep p-3 text-left font-mono text-xs leading-relaxed"
					>
						{#snippet children(entry)}
							<div class="flex items-baseline gap-2.5 rounded-[5px] px-1.5 py-0.5 hover:bg-fg/[0.06] {getLineClass(entry)}">
								<span class="w-[62px] shrink-0 text-right text-[10px] text-fg-subtle/70 tabular-nums">
									{formatClock(entry.timestamp)}
								</span>
								<span class="w-14 shrink-0 text-right text-[10.5px] font-bold {getStreamTagClass(entry)}">
									[{entry.stream}]
								</span>
								<span class="break-all text-fg/85">{entry.message}</span>
							</div>
						{/snippet}
					</VirtualList>
				</div>
			{/if}
		</div>

		<footer data-solid-surface class="flex flex-wrap items-center justify-between gap-2 border-t border-border bg-surface-raised px-4 py-3 text-xs text-fg-muted sm:px-5">
			<div class="flex items-center gap-3">
				<span class="font-mono tabular-nums">{t("logs.linesCountPlain", { count: filteredEntries.length })}</span>
				{#if searchQuery.trim() || levelFilter !== "all"}
					<span class="inline-flex items-center gap-1 rounded-[6px] bg-brand-500/14 px-2 py-0.5 text-[10.5px] font-semibold text-brand-300">
						<Filter class="h-3 w-3" />
						{t("logs.filterActive")}
					</span>
				{/if}
			</div>
			<div class="flex items-center gap-3">
				{#if lastUpdate}
					<span class="font-mono text-[10.5px] text-fg-subtle">{t("logs.lastUpdate", { time: lastUpdate.toLocaleTimeString() })}</span>
				{/if}
				<button
					type="button"
					aria-pressed={autoScroll} class="lux-chip"
					onclick={() => {
						autoScroll = !autoScroll;
						if (autoScroll) scrollToBottom();
					}}
				>
					<ArrowDown class="h-4 w-4 shrink-0" />
					<span>{t("logs.autoScroll", { status: autoScroll ? t("logs.on") : t("logs.off") })}</span>
				</button>
			</div>
		</footer>
	</section>
</div>
