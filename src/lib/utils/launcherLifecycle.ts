import { settings } from "$lib/stores/settings.svelte";
import { appState } from "$lib/stores/app.svelte";
import { gameLaunchStatus } from "$lib/api/launch";
import { goto } from "$app/navigation";
import { launchTiming } from "$lib/utils/launchTiming";

export async function handlePostLaunchActions(pid: number): Promise<void> {
	if (settings.value.showLogsOnLaunch === "always") {
		goto("/logs").catch(() => {});
	}

    const hidesLauncher = () => settings.value.launcherActionOnLaunch === "hide_reopen" || settings.value.launcherActionOnLaunch === "close";
    if (!hidesLauncher()) return;
    const revision = appState.gameSessionRevision;
    const sessionId = appState.activeLaunchSessionId || undefined;
    const startedAt = Date.now();
    const deadline = startedAt + 180_000;
    const windowModule = import("@tauri-apps/api/window").catch(() => null);
    while (Date.now() < deadline && revision === appState.gameSessionRevision && appState.isGameRunning) {
        try {
            const status = await gameLaunchStatus(pid, sessionId);
            if (!status.running) return;
            if (status.windowReady) {
                launchTiming.mark("windowReady");
                const [windowApi, confirmed] = await Promise.all([
                    windowModule,
                    gameLaunchStatus(pid, sessionId),
                ]);
                if (!windowApi) return;
                if (revision !== appState.gameSessionRevision || !appState.isGameRunning) return;
                if (!confirmed.running || !confirmed.windowReady) return;
                if (!hidesLauncher()) return;
                const win = windowApi.getCurrentWindow();
                await win.hide();
                if (revision !== appState.gameSessionRevision || !appState.isGameRunning) await win.show();
                return;
            }
        } catch { return; }
        await new Promise(resolve => setTimeout(resolve, Date.now() - startedAt < 60_000 ? 300 : 1_000));
    }
}
