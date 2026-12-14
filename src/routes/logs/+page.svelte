<script lang="ts">
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { onMount, onDestroy } from "svelte";
	import { Trash2, Terminal, Search, Copy, Download, ArrowDown, Filter, Share2, Loader2 } from "lucide-svelte";
	import { gameLogs, type LogEntry } from "$lib/stores/app.svelte";
	import { listenGameExit, shareLogMclogs, type GameExitEvent } from "$lib/api";
	import { useTranslation } from "$lib/i18n/useTranslation.svelte";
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

<div class="mx-auto flex h-full w-full max-w-6xl flex-col gap-4">
	<div class="flex flex-wrap items-center justify-between gap-3">
		<div class="flex items-center gap-3">
			<span class="grid h-10 w-10 place-items-center rounded-[12px] border border-brand-400/28 bg-brand-500/14 text-brand-300">
				<Terminal class="h-4.5 w-4.5" />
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
			<span class="rounded-[8px] border border-fg/[0.1] bg-bg-elevated/90 px-2.5 py-1 font-mono text-[11px] font-semibold text-fg-muted tabular-nums">
				{t("logs.linesCount", { count: filteredEntries.length })}
			</span>
		</div>
	</div>

	<section class="flex min-h-0 flex-1 flex-col overflow-hidden rounded-[18px] border border-fg/[0.1] bg-[rgb(var(--bg-elevated)/0.94)] shadow-[0_18px_42px_-18px_rgb(0_0_0/0.55)]">
		<!-- Toolbar -->
		<div class="space-y-3 border-b border-fg/[0.08] bg-[rgb(var(--bg-frame)/0.5)] px-4 py-3.5 sm:px-5">
			<div class="flex flex-wrap items-center gap-2">
				<div class="relative min-w-[200px] flex-1">
					<Search class="pointer-events-none absolute left-3 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-fg-subtle" />
					<input
						type="search"
						bind:value={searchQuery}
						placeholder={t("logs.filterPlaceholder")}
						class="h-9 w-full rounded-[10px] border border-fg/[0.1] bg-bg/75 pl-9 pr-3 text-xs text-fg placeholder:text-fg-subtle outline-none transition-colors focus:border-brand-400/60"
					/>
				</div>

				<div class="flex flex-wrap items-center gap-1.5">
					<button
						type="button"
						onclick={copyAll}
						class="inline-flex h-9 cursor-pointer items-center gap-1.5 rounded-[10px] border border-fg/[0.1] bg-fg/[0.04] px-3 text-xs font-semibold text-fg transition-colors hover:border-fg/[0.2] hover:bg-fg/[0.08]"
					>
						<Copy class="h-3.5 w-3.5 text-fg-muted" />
						<span>{t("logs.copyAll")}</span>
					</button>
					<button
						type="button"
						onclick={exportLogs}
						class="inline-flex h-9 cursor-pointer items-center gap-1.5 rounded-[10px] border border-fg/[0.1] bg-fg/[0.04] px-3 text-xs font-semibold text-fg transition-colors hover:border-fg/[0.2] hover:bg-fg/[0.08]"
					>
						<Download class="h-3.5 w-3.5 text-fg-muted" />
						<span>{t("logs.export")}</span>
					</button>
					<button
						type="button"
						data-solid-cta
						disabled={isSharing}
						onclick={handleShareMclogs}
						class="inline-flex h-9 cursor-pointer items-center gap-1.5 rounded-[10px] bg-brand-500 px-3.5 text-xs font-bold text-brand-foreground transition-[background-color,transform] duration-140 hover:bg-brand-400 active:scale-[0.98] disabled:opacity-60"
					>
						{#if isSharing}
							<Loader2 class="h-3.5 w-3.5 animate-spin" />
						{:else}
							<Share2 class="h-3.5 w-3.5" />
						{/if}
						<span>{uiText("ui.0b9e28ba7cefdf8d")}</span>
					</button>
					<button
						type="button"
						onclick={clearLogs}
						class="inline-flex h-9 cursor-pointer items-center gap-1.5 rounded-[10px] border border-fg/[0.1] bg-fg/[0.04] px-3 text-xs font-semibold text-fg-muted transition-colors hover:border-danger/35 hover:bg-danger/12 hover:text-danger"
					>
						<Trash2 class="h-3.5 w-3.5" />
						<span>{t("logs.clear")}</span>
					</button>
				</div>
			</div>

			<!-- Quick Level Filter Chips -->
			<div class="flex flex-wrap items-center gap-1.5">
				<button
					type="button"
					onclick={() => (levelFilter = "all")}
					class="h-7 cursor-pointer rounded-[7px] border px-2.5 text-[11px] font-semibold transition-colors {levelFilter === 'all' ? 'border-brand-400/40 bg-brand-500/15 text-fg' : 'border-transparent bg-fg/[0.04] text-fg-muted hover:text-fg'}"
				>
					{t("logs.linesCountPlain", { count: gameLogs.entries.length })}
				</button>
				<button
					type="button"
					onclick={() => (levelFilter = "error")}
					class="inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-[7px] border px-2.5 text-[11px] font-semibold transition-colors {levelFilter === 'error' ? 'border-danger/45 bg-danger/15 text-danger' : 'border-transparent bg-fg/[0.04] text-fg-muted hover:text-fg'}"
				>
					<span>ERROR</span>
					<span class="font-mono text-[10px] opacity-80 tabular-nums">{errorCount}</span>
				</button>
				<button
					type="button"
					onclick={() => (levelFilter = "warn")}
					class="inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-[7px] border px-2.5 text-[11px] font-semibold transition-colors {levelFilter === 'warn' ? 'border-warning/45 bg-warning/15 text-warning' : 'border-transparent bg-fg/[0.04] text-fg-muted hover:text-fg'}"
				>
					<span>WARN</span>
					<span class="font-mono text-[10px] opacity-80 tabular-nums">{warnCount}</span>
				</button>
				<button
					type="button"
					onclick={() => (levelFilter = "system")}
					class="h-7 cursor-pointer rounded-[7px] border px-2.5 text-[11px] font-semibold transition-colors {levelFilter === 'system' ? 'border-brand-400/40 bg-brand-500/15 text-brand-300' : 'border-transparent bg-fg/[0.04] text-fg-muted hover:text-fg'}"
				>
					SYSTEM
				</button>
			</div>
		</div>

		<!-- Terminal Viewport -->
		<div class="min-h-0 flex-1 p-3.5 sm:p-4">
			{#if filteredEntries.length === 0}
				<div class="flex h-full min-h-[260px] flex-col items-center justify-center rounded-[12px] border border-fg/[0.07] bg-[#080a0f] p-8 text-center">
					<Terminal class="mb-2.5 h-6 w-6 text-fg-subtle/50" />
					<p class="text-xs font-medium text-fg-muted">{t("logs.noLogs")}</p>
				</div>
			{:else}
				<div class="relative h-full min-h-0">
					<VirtualList
						bind:this={virtualListRef}
						items={filteredEntries}
						itemHeight={25}
						height="100%"
						class="custom-scrollbar h-full select-text rounded-[12px] border border-fg/[0.08] bg-[#080a0f] p-3 font-mono text-[11.5px] leading-relaxed"
					>
						{#snippet children(entry)}
							<div class="flex items-baseline gap-2.5 rounded-[5px] px-1.5 py-0.5 hover:bg-white/[0.04] {getLineClass(entry)}">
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

		<!-- Status Footer -->
		<footer class="flex flex-wrap items-center justify-between gap-2 border-t border-fg/[0.07] bg-[rgb(var(--bg-frame)/0.45)] px-4 py-2.5 text-[11px] text-fg-muted sm:px-5">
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
					class="inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-[8px] border px-2.5 text-[11px] font-semibold transition-colors {autoScroll ? 'border-brand-400/35 bg-brand-500/15 text-brand-300' : 'border-fg/[0.09] bg-fg/[0.04] text-fg-muted hover:text-fg'}"
					onclick={() => {
						autoScroll = !autoScroll;
						if (autoScroll) scrollToBottom();
					}}
				>
					<ArrowDown class="h-3 w-3" />
					<span>{t("logs.autoScroll", { status: autoScroll ? t("logs.on") : t("logs.off") })}</span>
				</button>
			</div>
		</footer>
	</section>
</div>
