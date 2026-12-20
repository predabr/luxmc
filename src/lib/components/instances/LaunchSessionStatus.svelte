<script lang="ts">
    import { onMount } from "svelte";
    import { goto } from "$app/navigation";
    import { AlertCircle, Copy, Loader2, Terminal, X } from "lucide-svelte";
    import { appState, gameLogs } from "$lib/stores/app.svelte";
    import { settings } from "$lib/stores/settings.svelte";
    import { launchSessionStatus, sanitizeLaunchDiagnostic, versionsList, type LaunchSession } from "$lib/api/launch";
    import { javaScan } from "$lib/api/java";
    import { listen } from "$lib/api/client";
    import { listenDownloadProgress } from "$lib/api/events";
    import { button } from "$lib/components/ui/button";
    import LaunchCancelButton from "$lib/components/instances/LaunchCancelButton.svelte";
    import { toast } from "$lib/stores/toasts.svelte";
    import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
    import { launchTiming, launchStageProgress, LAUNCH_STAGE_LABEL_KEYS } from "$lib/utils/launchTiming";
    import { scheduleLaunchPrewarm } from "$lib/utils/launchPrewarm";

    let session = $state<LaunchSession | null>(null);
    let now = $state(Date.now());
    const opening = $derived(appState.isLaunching);
    const waitingWindow = $derived(appState.isGameRunning && (appState.launchStage === "waitingForWindow" || appState.launchStage === "spawning"));
    const showProgress = $derived(opening || waitingWindow);
    const stageProgress = $derived(launchStageProgress(appState.launchStage));
    const downloadPercent = $derived(appState.launchDownloadPercent);
    const barPercent = $derived(downloadPercent !== null ? Math.min(100, Math.max(0, downloadPercent)) : Math.round(stageProgress.fraction * 100));
    const elapsedSeconds = $derived(appState.launchAttemptStartedAt ? Math.max(0, Math.floor((now - appState.launchAttemptStartedAt) / 1000)) : 0);
    const downloadLabelKeys: Record<string, string> = { assets: "download.phaseAssets", libraries: "ui.6de2d03fd96e5b9b", client: "ui.595883002f54bbf0", java: "ui.6839bd679d968a68", done: "ui.62ccae77aeae6db8" };
    const progressLabel = $derived(downloadPercent !== null
        ? `${uiText(downloadLabelKeys[appState.launchDownloadPhase] || "ui.29e59575e38eaf03")} · ${Math.round(downloadPercent)}%`
        : uiText(LAUNCH_STAGE_LABEL_KEYS[appState.launchStage] || "ui.dc0546b3e22c8f9e"));

    $effect(() => {
        if (!showProgress) return;
        now = Date.now();
        const timer = setInterval(() => { now = Date.now(); }, 500);
        return () => clearInterval(timer);
    });

    function receive(value: LaunchSession | null, restored = false) {
        if (!value || typeof value.sessionId !== "string" || typeof value.startedAt !== "string") return;
        if (restored && !appState.activeLaunchSessionId && !opening) return;
        if (opening && Date.parse(value.startedAt) < appState.launchAttemptStartedAt) return;
        if (appState.launchingProfileId && value.profileId !== appState.launchingProfileId) return;
        if (appState.activeLaunchSessionId && value.sessionId !== appState.activeLaunchSessionId) return;
        session = value;
        appState.activeLaunchSessionId = value.sessionId;
        if (value.error) appState.lastLaunchError = sanitizeLaunchDiagnostic(value.error);
        if (value.stage && appState.launchAttemptStartedAt && Date.parse(value.startedAt) >= appState.launchAttemptStartedAt - 5000) {
            appState.launchStage = value.stage;
            launchTiming.markStage(value.stage);
            if (value.stage === "running" || value.stage === "failed" || value.stage === "cancelled") {
                appState.launchDownloadPercent = null;
                appState.launchDownloadPhase = "";
            }
        }
    }

    onMount(() => {
        let disposed = false;
        let unlisten: (() => void) | undefined;
        let unlistenDownload: (() => void) | undefined;
        let fetching = false;
        launchTiming.setSink((line) => { console.info(line); gameLogs.add("system", line); });
        const cancelPrewarm = scheduleLaunchPrewarm({
            enabled: () => settings.value.preloadContentIcons !== false && !appState.performanceMode,
            busy: () => appState.isLaunching || appState.isGameRunning || document.hidden,
            tasks: [() => versionsList(), () => javaScan()],
        });
        async function refresh() {
            if (fetching) return;
            fetching = true;
            try { const value = await launchSessionStatus(); if (!disposed) receive(value, true); } catch {}
            finally { fetching = false; }
        }
        void refresh();
        void listen<LaunchSession>("launch-session", event => { if (!disposed) receive(event.payload); })
            .then(value => { if (disposed) value(); else unlisten = value; }).catch(() => {});
        void listenDownloadProgress(progress => {
            if (disposed || !appState.isLaunching) return;
            if (progress.phase === "done") {
                appState.launchDownloadPercent = null;
                appState.launchDownloadPhase = "";
                return;
            }
            const percent = progress.totalBytes > 0
                ? Math.min(100, progress.bytesDownloaded / progress.totalBytes * 100)
                : progress.total > 0 ? Math.min(100, progress.completed / progress.total * 100) : null;
            if (percent === null) return;
            const previous = appState.launchDownloadPercent;
            if (appState.launchDownloadPhase === progress.phase && previous !== null && Math.abs(previous - percent) < 1) return;
            appState.launchDownloadPhase = progress.phase;
            appState.launchDownloadPercent = percent;
            appState.launchStatusText = `${uiText(downloadLabelKeys[progress.phase] || "ui.29e59575e38eaf03")} · ${Math.round(percent)}%`;
        }).then(value => { if (disposed) value(); else unlistenDownload = value; }).catch(() => {});
        const timer = setInterval(() => {
            if (opening && !document.hidden) void refresh();
        }, 10000);
        return () => { disposed = true; clearInterval(timer); unlisten?.(); unlistenDownload?.(); cancelPrewarm(); };
    });

    async function copy() {
        const error = sanitizeLaunchDiagnostic(appState.lastLaunchError || session?.error || "");
        const diagnostic = session ? { ...session, error } : { error };
        try { await navigator.clipboard.writeText(JSON.stringify(diagnostic, null, 2));  }
        catch { toast("Não foi possível copiar o diagnóstico.", "error"); }
    }
</script>

{#if showProgress}
    <aside aria-label={uiText("launchProgress.label")} class="fixed bottom-5 right-5 z-[120] w-[340px] max-w-[calc(100vw-40px)] overflow-hidden rounded-2xl border border-border bg-bg-elevated text-fg shadow-elevated">
        <div class="flex items-center gap-3 px-4 pt-3.5">
            <Loader2 class="h-4 w-4 shrink-0 animate-spin text-brand-400" />
            <p role="status" class="min-w-0 flex-1 truncate text-[13px] font-medium">{progressLabel}</p>
            <LaunchCancelButton expanded={false} />
        </div>
        <div class="px-4 pb-3.5 pt-2.5">
            <div role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow={barPercent} aria-label={progressLabel} class="h-1.5 overflow-hidden rounded-full bg-bg-subtle">
                <div class="h-full rounded-full bg-brand-500 transition-[width] duration-300 ease-out motion-reduce:transition-none" style="width: {barPercent}%"></div>
            </div>
            <p class="mt-2 text-[11px] text-fg-muted">{uiText("launchProgress.step", { arg0: stageProgress.step, arg1: stageProgress.total })} · {uiText("launchProgress.elapsed", { arg0: elapsedSeconds })}</p>
        </div>
    </aside>
{/if}

{#if !showProgress && appState.lastLaunchError && !appState.wasManuallyTerminated}
    <aside aria-label="Inicialização do Minecraft" class="fixed bottom-5 right-5 z-[120] w-[420px] max-w-[calc(100vw-40px)] overflow-hidden rounded-2xl border border-border bg-bg-elevated text-fg shadow-elevated">
        <div class="flex items-start gap-3 p-4">
            <AlertCircle class="mt-1 h-5 w-5 shrink-0 text-danger" />
            <div class="min-w-0 flex-1">
                <p class="text-sm font-semibold">{session?.failedStage === 'running' ? 'O Minecraft encerrou inesperadamente' : 'O Minecraft não iniciou corretamente'}</p>
                <p role="status" class="mt-2 max-h-40 overflow-y-auto whitespace-pre-wrap break-words text-xs leading-relaxed text-fg-muted">{appState.lastLaunchError}</p>
            </div>
            <button type="button" class={button({ variant: "ghost", size: "icon" })} aria-label="Fechar diagnóstico" onclick={() => appState.lastLaunchError = ""}><X class="h-4 w-4" /></button>
        </div>
        <div class="flex flex-wrap items-center gap-2 border-t border-border px-4 py-3">
            <button type="button" class={button({ variant: "secondary", size: "sm" })} onclick={() => goto("/logs")}><Terminal class="h-4 w-4" />Ver logs</button>
            <button type="button" class={button({ variant: "secondary", size: "sm" })} onclick={copy}><Copy class="h-4 w-4" />Copiar diagnóstico</button>
        </div>
    </aside>
{/if}
