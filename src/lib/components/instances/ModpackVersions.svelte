<script lang="ts">
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { untrack } from "svelte";
	import { modsVersions } from "$lib/api/mods";
	import { modpackVersionDiff } from "$lib/api/java";
	import { modpackUpdates } from "$lib/stores/modpackUpdates.svelte";
	import type { ModpackUpdateInfo, ModpackVersionDiff, ModVersion } from "$lib/api/types";
	import { appState } from "$lib/stores/app.svelte";
	import { button } from "$lib/components/ui/button";
	import GlassSelect from "$lib/components/ui/GlassSelect.svelte";
	import { ChevronDown, RefreshCw } from "lucide-svelte";

	let { profileId, info, onChanged }: { profileId: string; info: ModpackUpdateInfo; onChanged: () => Promise<void> } = $props();
	let versions = $state<ModVersion[]>([]);
	let selected = $state("");
	let busy = $state(false);
	let plan = $state<ModpackVersionDiff | null>(null);
	let pendingVersionId = $state("");
	let pendingVersionLabel = $state("");
	let error = $state("");
	let loadedProject = "";
	let selector: HTMLDetailsElement;
	let loadingRequest: Promise<void> | null = null;
	let loadingKey = "";
	let displayedProject = "";
	const sameVersion = $derived(Boolean(selected && (selected === info.currentVersionId || versions.find(version => version.id === selected)?.versionNumber === info.currentVersion)));
	const activeTask = $derived(modpackUpdates.task?.profileId === profileId ? modpackUpdates.task : null);
	const updating = $derived(modpackUpdates.task?.busy ?? false);
	const planWarnings = $derived([...new Set([...(plan?.risks ?? []), ...(plan?.dependencies ?? [])])]);
	const visibleWarnings = $derived(planWarnings.slice(0, 5));
	const hiddenWarnings = $derived(planWarnings.slice(5));

	$effect(() => {
		const key = `${profileId}:${info.source}:${info.projectId}`;
		untrack(() => {
			if (displayedProject === key) return;
			displayedProject = key;
			loadedProject = "";
			versions = [];
			selected = "";
			error = "";
			if (selector?.open) void load();
		});
	});

	async function load() {
		const projectId = info.projectId;
		if (!projectId) return;
		const key = `${profileId}:${info.source}:${projectId}`;
		if (loadedProject === key) return;
		if (loadingRequest) {
			await loadingRequest;
			if (loadedProject !== key) return load();
			return;
		}
		loadingKey = key;
		busy = true;
		error = "";
		const request = (async () => {
			try {
				const result = await modsVersions(projectId, "", info.source);
				if (key !== `${profileId}:${info.source}:${info.projectId}`) return;
				versions = result;
				selected = versions.find(version => version.id === info.currentVersionId || version.id === info.currentVersion || version.versionNumber === info.currentVersion)?.id || "";
				loadedProject = key;
			} catch (cause) {
				if (loadingKey === key && key === `${profileId}:${info.source}:${info.projectId}`) error = String(cause);
			} finally {
				busy = false;
				loadingRequest = null;
			}
		})();
		loadingRequest = request;
		return request;
	}

	async function applyVersion(versionId: string, versionLabel?: string) {
		if (busy || updating || !versionId || !info.projectId || appState.isGameRunning || appState.isLaunching) return;
		busy = true;
		error = "";
		plan = null;
		try {
			pendingVersionId = versionId;
			pendingVersionLabel = versionLabel || versions.find(version => version.id === versionId)?.versionNumber || versions.find(version => version.id === versionId)?.name || "";
			plan = await modpackVersionDiff(profileId, versionId, info.source);
		} catch (cause) {
			error = String(cause);
			pendingVersionId = "";
			pendingVersionLabel = "";
		} finally {
			busy = false;
		}
	}

	async function confirmApply() {
		if (busy || updating || !plan || !pendingVersionId || !info.projectId || appState.isGameRunning || appState.isLaunching) return;
		busy = true;
		error = "";
		try {
			const id = profileId;
			await modpackUpdates.apply(id, pendingVersionId, info.source, info.projectId, pendingVersionLabel);
			plan = null;
			pendingVersionId = "";
			pendingVersionLabel = "";
			if (profileId === id) await onChanged();
		} catch (cause) {
			error = String(cause);
		} finally {
			busy = false;
		}
	}

	function refreshStatus() {
		error = "";
		void modpackUpdates.check(profileId, true).catch(cause => error = String(cause));
	}
</script>

<section data-modpack-update class="overflow-hidden rounded-2xl border border-border bg-bg-elevated">
	<header class="flex flex-wrap items-center justify-between gap-4 px-5 py-4">
		<div class="flex min-w-0 items-center gap-2.5">
			<span class="h-2.5 w-2.5 shrink-0 rounded-full {info.hasUpdate ? 'bg-brand-400' : 'bg-success'}" aria-hidden="true"></span>
			<div class="min-w-0">
				<h3 class="text-sm font-semibold text-fg">{uiText(info.hasUpdate ? "updateCenter.available" : "updateCenter.current")}</h3>
				<p class="mt-1 text-[13px] text-fg-muted">
					{uiText("updateCenter.installed")}: <span class="font-medium text-fg">{info.currentVersion || "—"}</span>
					{#if info.hasUpdate}<span class="mx-1.5 text-fg-subtle" aria-hidden="true">→</span>{uiText("updateCenter.availableVersion")}: <span class="font-medium text-brand-400">{info.latestVersion || "—"}</span>{/if}
				</p>
			</div>
		</div>
		<div class="flex shrink-0 items-center gap-2">
			{#if info.hasUpdate}
				<button type="button" class={button({ variant: "primary", size: "lg", class: "h-11 px-6 text-sm rounded-xl" })} disabled={busy || updating || appState.isLaunching || appState.isGameRunning} onclick={() => void applyVersion(info.versionId || "", info.latestVersion || undefined)}>
					{#if busy || updating}<span class="h-4 w-4 shrink-0 animate-spin rounded-full border-2 border-current border-t-transparent motion-reduce:animate-none"></span>{/if}
					{busy || updating ? uiText("packFollowup.updating") : uiText("updateCenter.review")}
				</button>
			{/if}
			<button type="button" class={button({ variant: "ghost", size: "icon", class: "h-11 w-11" })} aria-label={uiText("updateCenter.check")} title={uiText("updateCenter.check")} disabled={busy || updating || modpackUpdates.forProfile(profileId)?.checking} onclick={refreshStatus}>
				<RefreshCw class="h-5 w-5 {modpackUpdates.forProfile(profileId)?.checking ? 'animate-spin motion-reduce:animate-none' : ''}" />
			</button>
		</div>
	</header>

	{#if activeTask?.busy}
		<div class="animate-fade-in space-y-3 border-t border-border px-5 py-4">
			<div class="flex items-center justify-between gap-3 text-[13px]">
				<span class="truncate font-medium text-fg">{activeTask.text || uiText("packFollowup.updating")}</span>
				<span class="shrink-0 font-mono text-sm font-bold tabular-nums text-brand-400">{Math.round(activeTask.percent || 0)}%</span>
			</div>
			<div role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.round(activeTask.percent || 0)} class="h-2.5 w-full overflow-hidden rounded-full bg-bg-subtle"><div class="h-full rounded-full bg-brand-500 transition-[width] duration-500 ease-out motion-reduce:transition-none" style="width: {Math.max(4, Math.min(100, activeTask.percent || 0))}%"></div></div>
		</div>
	{/if}


	{#if plan}
		<div class="animate-fade-in space-y-4 border-t border-border px-5 py-5">
			<p class="text-[13px] leading-relaxed text-fg-muted">{uiText("updateCenter.backup")}</p>
			<div class="flex flex-wrap gap-2 text-xs font-semibold">
				<span class="rounded-full border border-border bg-bg-subtle px-3 py-1 tabular-nums text-fg-muted">+{plan.added.length}</span>
				<span class="rounded-full border border-border bg-bg-subtle px-3 py-1 tabular-nums text-fg-muted">-{plan.removed.length}</span>
				<span class="rounded-full border border-border bg-bg-subtle px-3 py-1 tabular-nums text-fg-muted">~{plan.updated.length}</span>
				{#if plan.targetMinecraft}<span class="rounded-full border border-border bg-bg-subtle px-3 py-1 tabular-nums text-fg-muted">{plan.targetMinecraft}{plan.targetLoader ? ` · ${plan.targetLoader}` : ""}</span>{/if}
				{#if plan.worlds}<span class="rounded-full border border-border bg-bg-subtle px-3 py-1 tabular-nums text-fg-muted">{uiText("updateCenter.backupShort")}: {plan.worlds}</span>{/if}
			</div>
			{#each visibleWarnings as risk (risk)}
				<p class="rounded-xl border border-warning/25 bg-warning/10 px-4 py-3 text-[13px] leading-relaxed text-fg-muted break-words">{risk}</p>
			{/each}
			{#if hiddenWarnings.length}
				<details class="group">
					<summary class="flex min-h-11 cursor-pointer list-none items-center gap-2 rounded-xl px-2 text-[13px] font-semibold text-brand-400 transition-colors duration-150 motion-reduce:transition-none hover:bg-bg-subtle focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70">
						<ChevronDown class="h-4 w-4 shrink-0 transition-transform duration-200 motion-reduce:transition-none group-open:rotate-180" />
						{uiText("updateCenter.moreWarnings", { count: hiddenWarnings.length })}
					</summary>
					<div class="mt-2 space-y-4">
						{#each hiddenWarnings as risk (risk)}
							<p class="rounded-xl border border-warning/25 bg-warning/10 px-4 py-3 text-[13px] leading-relaxed text-fg-muted break-words">{risk}</p>
						{/each}
					</div>
				</details>
			{/if}
			{#if plan.configuration?.length}
				<p class="text-[13px] leading-relaxed text-fg-muted break-words">{plan.configuration.slice(0, 6).join(", ")}{plan.configuration.length > 6 ? ` +${plan.configuration.length - 6}` : ""}</p>
			{/if}
			<div class="flex flex-wrap justify-end gap-2.5 border-t border-border pt-4">
				<button type="button" class={button({ variant: "secondary", size: "lg", class: "h-12 px-6 text-sm rounded-xl" })} disabled={busy || updating} onclick={() => { plan = null; pendingVersionId = ""; pendingVersionLabel = ""; }}>{uiText("common.cancel")}</button>
				<button type="button" class={button({ variant: "primary", size: "xl", class: "h-12 min-w-52 px-7 text-[15px] rounded-xl" })} disabled={busy || updating || appState.isGameRunning || appState.isLaunching} onclick={() => void confirmApply()}>
					{#if busy || updating}<span class="h-4 w-4 shrink-0 animate-spin rounded-full border-2 border-current border-t-transparent motion-reduce:animate-none"></span>{/if}
					{uiText("ui.092559626a31ce6b")}
				</button>
			</div>
		</div>
	{/if}
	{#if error}<p role="alert" class="border-t border-border px-5 py-3.5 text-[13px] leading-relaxed text-danger break-words">{error}</p>{/if}

	<details bind:this={selector} class="border-t border-border" ontoggle={event => { if (event.currentTarget.open) void load(); }}>
		<summary class="flex min-h-12 cursor-pointer list-none items-center gap-2.5 px-5 py-3 text-sm font-semibold text-fg-muted transition-colors duration-150 motion-reduce:transition-none hover:bg-bg-subtle hover:text-fg focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-brand-400/70">
			<ChevronDown class="h-5 w-5 shrink-0 transition-transform duration-200 motion-reduce:transition-none details-chevron" />
			{uiText("updateCenter.otherVersions")}
		</summary>
		<div class="animate-fade-in flex flex-wrap items-center gap-3 border-t border-border px-5 py-4">
			{#if error && versions.length === 0}
				<button type="button" class={button({ variant: "secondary", size: "md", class: "h-11 px-6 text-sm" })} disabled={busy} onclick={() => void load()}>{uiText("ui.b9e10688be012d8b")}</button>
			{:else}
				<div class="min-w-[240px] flex-1">
					<GlassSelect bind:value={selected} options={versions.map(version => ({ value: version.id, label: version.name.includes(version.versionNumber) ? version.name : `${version.versionNumber} · ${version.name}` }))} label={uiText("ui.021cac6a15e13564")} disabled={busy || updating} />
				</div>
				<button type="button" class={button({ variant: "secondary", size: "lg", class: "h-11 px-6 text-sm rounded-xl" })} disabled={busy || updating || !selected || sameVersion || appState.isGameRunning || appState.isLaunching} onclick={() => void applyVersion(selected)}>
					{busy || updating ? uiText("packFollowup.updating") : sameVersion ? uiText("updateCenter.alreadyInstalled") : uiText("studio.planUpdate")}
				</button>
			{/if}
		</div>
	</details>
</section>

<style>
	:global(details[open] > summary .details-chevron) { transform: rotate(180deg); }
	@media (prefers-reduced-motion: reduce) { :global(details > summary .details-chevron) { transition: none; } }
</style>
