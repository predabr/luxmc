<script lang="ts">
	import { onMount } from "svelte";
	import { fade, fly, scale } from "svelte/transition";
	import { cubicOut } from "svelte/easing";
	import { goto } from "$app/navigation";
	import { Check, History, RefreshCw, Sparkles, X } from "lucide-svelte";
	import { changelogGet, type ChangelogEntry } from "$lib/api";
	import { button as launcherButton } from "$lib/components/ui/button";
	import { useTranslation } from "$lib/i18n/useTranslation.svelte";
	import { focusTrap } from "$lib/utils/focusTrap";
	import { APP_VERSION } from "$lib/version";
	import {
		WHATS_NEW_OPEN_EVENT,
		decideWhatsNew,
		markWhatsNewSeen,
		normalizeWhatsNewVersion,
		readLastSeenWhatsNewVersion,
		selectRecentWhatsNewEntries
	} from "$lib/utils/whatsNew";

	const { t } = useTranslation();

	let {
		autoOpen = true,
		currentVersion,
		onClose
	}: { autoOpen?: boolean; currentVersion?: string; onClose?: () => void } = $props();

	let open = $state(false);
	let mode = $state<"auto" | "manual">("auto");
	let status = $state<"loading" | "ready" | "error" | "empty">("loading");
	let entries = $state<ChangelogEntry[]>([]);
	let omittedCount = $state(0);
	let resolvedVersion = $state("");
	let reducedMotion = $state(false);
	let destroyed = false;
	let entriesPromise: Promise<ChangelogEntry[]> | null = null;

	function loadEntries(): Promise<ChangelogEntry[]> {
		entriesPromise ??= changelogGet().catch((error) => {
			entriesPromise = null;
			throw error;
		});
		return entriesPromise;
	}

	async function resolveVersion(): Promise<string> {
		if (currentVersion) return normalizeWhatsNewVersion(currentVersion) ?? currentVersion;
		try {
			const { getVersion } = await import("@tauri-apps/api/app");
			return normalizeWhatsNewVersion(await getVersion()) ?? APP_VERSION;
		} catch {
			return APP_VERSION;
		}
	}

	async function waitForClearStage(): Promise<boolean> {
		for (let attempt = 0; attempt < 60; attempt += 1) {
			if (destroyed) return false;
			if (!document.querySelector('[aria-modal="true"]')) return true;
			await new Promise((resolve) => setTimeout(resolve, 400));
		}
		return !destroyed && !document.querySelector('[aria-modal="true"]');
	}

	async function checkAutoOpen() {
		try {
			const [version, allEntries] = await Promise.all([resolveVersion(), loadEntries()]);
			if (destroyed) return;
			resolvedVersion = version;
			const decision = decideWhatsNew({
				currentVersion: version,
				lastSeenVersion: readLastSeenWhatsNewVersion(),
				entries: allEntries
			});
			if (decision.action !== "show") return;
			if (!(await waitForClearStage())) return;
			if (open) return;
			mode = "auto";
			entries = decision.entries;
			omittedCount = decision.omittedCount;
			status = "ready";
			open = true;
		} catch {
			return;
		}
	}

	async function openManual() {
		mode = "manual";
		omittedCount = 0;
		status = "loading";
		open = true;
		try {
			const [version, allEntries] = await Promise.all([resolveVersion(), loadEntries()]);
			if (destroyed || !open) return;
			resolvedVersion = version;
			entries = selectRecentWhatsNewEntries(allEntries, version);
			status = entries.length > 0 ? "ready" : "empty";
		} catch {
			if (!destroyed && open) status = "error";
		}
	}

	function close() {
		if (mode === "auto" && resolvedVersion) markWhatsNewSeen(resolvedVersion);
		open = false;
		onClose?.();
	}

	function viewFullChangelog() {
		close();
		void goto("/news");
	}

	onMount(() => {
		reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
		const onOpenRequest = () => void openManual();
		window.addEventListener(WHATS_NEW_OPEN_EVENT, onOpenRequest);
		if (autoOpen) void checkAutoOpen();
		return () => {
			destroyed = true;
			window.removeEventListener(WHATS_NEW_OPEN_EVENT, onOpenRequest);
		};
	});
</script>

{#if open}
	<div
		class="fixed inset-0 z-[120] flex items-center justify-center bg-black/70 p-4 backdrop-blur-sm"
		role="dialog"
		aria-modal="true"
		aria-labelledby="whats-new-title"
		tabindex="-1"
		use:focusTrap
		transition:fade={{ duration: reducedMotion ? 0 : 180 }}
		onclick={(event) => {
			if (event.target === event.currentTarget) close();
		}}
		onkeydown={(event) => {
			if (event.key === "Escape") close();
		}}
	>
		<div
			class="flex max-h-[calc(100dvh-2rem)] w-full max-w-[580px] flex-col overflow-hidden rounded-2xl border border-border bg-bg-elevated shadow-[0_28px_70px_rgb(0_0_0/0.6)]"
			transition:scale={{ start: reducedMotion ? 1 : 0.96, duration: reducedMotion ? 0 : 220, easing: cubicOut }}
		>
			<header class="flex shrink-0 items-start gap-4 border-b border-border px-6 py-5">
				<div
					class="grid h-12 w-12 shrink-0 place-items-center rounded-xl border border-brand-500/35 bg-brand-500/12 text-brand-400"
				>
					<Sparkles class="h-6 w-6" />
				</div>
				<div class="min-w-0 flex-1">
					<div class="flex flex-wrap items-center gap-2">
						<h2 id="whats-new-title" class="text-xl font-extrabold tracking-tight text-fg">
							{t("whatsNew.title")}
						</h2>
						{#if resolvedVersion}
							<span
								class="inline-flex items-center rounded-full border border-brand-500/35 bg-brand-500/10 px-2.5 py-0.5 font-mono text-[11px] font-semibold text-brand-400"
							>
								v{resolvedVersion}
							</span>
						{/if}
					</div>
					<p class="mt-1 text-sm leading-relaxed text-fg-muted">
						{mode === "auto" ? t("whatsNew.subtitle") : t("whatsNew.subtitleManual")}
					</p>
				</div>
				<button
					type="button"
					onclick={close}
					aria-label={t("common.close")}
					class="grid h-10 w-10 shrink-0 cursor-pointer place-items-center rounded-[11px] text-fg-subtle transition-colors hover:bg-fg/10 hover:text-fg focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70"
				>
					<X class="h-5 w-5" />
				</button>
			</header>

			<div class="min-h-0 flex-1 overflow-y-auto px-6 py-5">
				{#if status === "loading"}
					<div class="flex flex-col gap-3" aria-busy="true">
						<p class="text-sm text-fg-muted">{t("whatsNew.loading")}</p>
						<div class="h-24 animate-pulse rounded-xl border border-border bg-bg-subtle"></div>
						<div class="h-24 animate-pulse rounded-xl border border-border bg-bg-subtle"></div>
					</div>
				{:else if status === "error"}
					<div class="flex flex-col items-start gap-4 py-2">
						<p class="text-sm leading-relaxed text-fg-muted">{t("whatsNew.failed")}</p>
						<button
							type="button"
							onclick={() => void openManual()}
							class={launcherButton({ variant: "secondary", size: "lg", class: "gap-2 font-bold" })}
						>
							<RefreshCw class="h-5 w-5" />
							<span>{t("whatsNew.retry")}</span>
						</button>
					</div>
				{:else if status === "empty"}
					<p class="py-2 text-sm leading-relaxed text-fg-muted">{t("whatsNew.empty")}</p>
				{:else}
					<ol class="flex flex-col gap-4">
						{#each entries as entry, entryIndex (`${entry.version}:${entry.date}`)}
							<li
								class="rounded-xl border border-border bg-bg-subtle p-4"
								in:fly={{
									y: reducedMotion ? 0 : 10,
									duration: reducedMotion ? 0 : 260,
									delay: reducedMotion ? 0 : entryIndex * 70,
									easing: cubicOut
								}}
							>
								<div class="flex flex-wrap items-baseline gap-x-2.5 gap-y-1">
									<span class="font-mono text-sm font-bold text-brand-400">v{entry.version}</span>
									{#if entry.title}
										<h3 class="min-w-0 text-[15px] font-semibold leading-snug text-fg">{entry.title}</h3>
									{/if}
									{#if entry.date}
										<span class="ml-auto shrink-0 text-xs text-fg-subtle">{entry.date}</span>
									{/if}
								</div>
								{#if entry.highlights.length > 0}
									<ul class="mt-3 flex flex-col gap-2">
										{#each entry.highlights as highlight, highlightIndex (highlightIndex)}
											<li
												class="flex items-start gap-2.5 text-sm leading-relaxed text-fg-muted"
												in:fly={{
													x: reducedMotion ? 0 : -8,
													duration: reducedMotion ? 0 : 240,
													delay: reducedMotion ? 0 : entryIndex * 70 + highlightIndex * 40,
													easing: cubicOut
												}}
											>
												<span
													class="mt-0.5 grid h-5 w-5 shrink-0 place-items-center rounded-full bg-brand-500/12 text-brand-400"
												>
													<Check class="h-3 w-3" />
												</span>
												<span class="min-w-0">{highlight}</span>
											</li>
										{/each}
									</ul>
								{/if}
							</li>
						{/each}
					</ol>
					{#if omittedCount > 0}
						<p class="mt-4 text-sm text-fg-subtle">
							{t("whatsNew.omitted", { count: omittedCount })}
						</p>
					{/if}
				{/if}
			</div>

			<footer
				class="flex shrink-0 flex-col-reverse gap-2.5 border-t border-border px-6 py-4 sm:flex-row sm:items-center sm:justify-between"
			>
				<button
					type="button"
					onclick={viewFullChangelog}
					class={launcherButton({ variant: "ghost", size: "lg", class: "gap-2 font-semibold" })}
				>
					<History class="h-5 w-5" />
					<span>{t("whatsNew.viewFullChangelog")}</span>
				</button>
				<button
					type="button"
					onclick={close}
					class={launcherButton({ variant: "primary", size: "xl", class: "gap-2 px-8 font-bold" })}
				>
					<Check class="h-5 w-5" />
					<span>{t("whatsNew.confirm")}</span>
				</button>
			</footer>
		</div>
	</div>
{/if}
