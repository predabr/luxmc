let importId = "";
import { instanceBeginImport, instanceEndImport, profilesDelete } from "$lib/api/instances";
import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
import { modsVersions, modsDownloadToTemp, instanceImportMrpack, instanceImportModpack, instanceImportFtb, instanceImportAtlauncher, instanceImportTechnic, instanceCancelImport, type ModSearchResultItem } from "$lib/api";
import { listen } from "$lib/api/client";
import { profiles } from "$lib/stores/profiles.svelte";
import { toast } from "$lib/stores/toasts.svelte";
import { fireModpackSuccessConfetti } from "$lib/utils/confetti";
import { installationQueueGet, installationQueueSave, verifyPackDownload, discardPackDownload, type InstallationJob as Job } from '$lib/api/experience';
import { z } from 'zod';
import { packReferenceVersion, instanceLinkPack } from '$lib/api/studio';
import { matchesContentLoader } from '$lib/utils/catalogCompatibility';
import { selectModpackFile } from '$lib/utils/modpackFileSelection';
import { normalizeModpackProgress, type ModpackProgressEvent } from '$lib/utils/installProgress';
import { contentActivity } from './contentActivity.svelte';
import { downloadActivity } from './downloadActivity.svelte';

let jobs = $state<Job[]>([]);
let current: Job | null = null;
let panelExpanded = $state(false);
let paused = false;
let initialization: Promise<void> | null = null;
let persistence = Promise.resolve();
let completionTimer: ReturnType<typeof setTimeout> | null = null;

function persist() {
    const snapshot = $state.snapshot(jobs);
    persistence = persistence.catch(() => {}).then(() => installationQueueSave(snapshot));
    void persistence.catch(error => toast(String(error), 'error'));
    return persistence;
}

async function initialize(): Promise<void> {
    if (!initialization) initialization = loadJobs();
    try { await initialization; } catch (error) { initialization = null; throw error; }
}

async function loadJobs() {
    try {
        const saved = await installationQueueGet();
        const schema = z.array(z.object({
            id: z.string(),
            name: z.string().min(1).max(200),
            ramMb: z.number().min(0).max(65536),
            selectedVersion: z.string(),
            modpackVersionId: z.string().optional(),
            selectedLoader: z.string().optional(),
            status: z.enum(['queued', 'running', 'paused', 'failed']),
            error: z.string().optional(),
            item: z.object({
                sourceId: z.string(), source: z.string(), title: z.string(), slug: z.string(),
                description: z.string(), downloads: z.number(), author: z.string().nullable(),
                versions: z.array(z.string()), categories: z.array(z.string()),
                iconUrl: z.string().nullable(), bannerUrl: z.string().nullable(),
            }).passthrough(),
        })).max(50);
        const result = schema.safeParse(saved);
        if (!result.success) throw new Error(uiText('workshop.invalidQueue'));
        const hadStale = result.data.length > 0;
        jobs = [];
        if (hadStale) {
            void persist();
        }
    } catch (error) { toast(String(error), 'error'); throw error; }
}

async function pump() {
    if (operation.busy || current || contentActivity.updateProfileId) return;
    const next = jobs.find(job => job.status === 'queued');
    if (!next) return;
    current = next;
    paused = false;
    next.status = 'running';
    persist();
    await run(next.item, next.name, next.ramMb, next.selectedVersion, next.modpackVersionId, next.selectedLoader);
    if (paused) next.status = 'paused';
    else if (operation.error) { next.status = 'failed'; next.error = operation.error; }
    else jobs = jobs.filter(job => job.id !== next.id);
    current = null;
    persist();
    if (!paused) void pump();
}

async function start(item: ModSearchResultItem, name: string, ramMb: number, selectedVersion: string, modpackVersionId?: string, selectedLoader?: string) {
    try { await initialize(); } catch { return; }
    if (jobs.some(job => job.item.source === item.source && job.item.sourceId === item.sourceId && (job.status === 'queued' || job.status === 'running'))) {
        toast(`${name} já está na fila de download.`, 'info');
        return;
    }
    if (jobs.length >= 50) { toast(uiText('workshop.queueFull'), 'error'); return; }
    const id = crypto.randomUUID();
    jobs.push({ id, item, name, ramMb, selectedVersion, modpackVersionId, selectedLoader, status: 'queued' });
    try { await persist(); void pump(); }
    catch (error) { const job = jobs.find(job => job.id === id); if (job) { job.status = 'failed'; job.error = String(error); } }
}

const operation = $state({
    paused: false, busy: false, cancelling: false,
    item: null as ModSearchResultItem | null, name: '', text: '', error: '', profileId: '',
    phase: 'package', startedAt: 0, finishedAt: 0, percent: -1,
});

function scheduleAutoDismiss(): void {
    if (completionTimer) clearTimeout(completionTimer);
    completionTimer = setTimeout(() => {
        completionTimer = null;
        if (!operation.busy && !operation.error && operation.profileId) operation.item = null;
    }, 3000);
}

async function run(item: ModSearchResultItem, name: string, ramMb: number, selectedVersion: string, modpackVersionId?: string, selectedLoader?: string) {
    if (operation.busy) return;
    if (completionTimer) { clearTimeout(completionTimer); completionTimer = null; }
    operation.paused = false;
    operation.item = item;
    operation.name = name;
    operation.error = "";
    operation.profileId = "";
    operation.cancelling = false;
    operation.phase = 'package';
    operation.startedAt = Date.now();
    operation.finishedAt = 0;
    operation.busy = true;
    operation.text = uiText("ui.5a4fa7bb57930284");
    operation.percent = -1;
    downloadActivity.beginLocal(name, { kind: "modpack", iconUrl: item.iconUrl || "" });

    let unlisten: (() => void) | null = null;
    let begun = false;
    try {
        importId = await instanceBeginImport();
        begun = true;
        if (operation.cancelling) throw new Error("Instalação cancelada");

        unlisten = await listen<ModpackProgressEvent>("modpack-progress", (ev) => {
            if (ev.payload.operationId && ev.payload.operationId !== importId) return;
            if (operation.cancelling && ev.payload.phase !== 'cancelled' && ev.payload.phase !== 'cancelling') return;

            if (ev.payload.phase === 'package'
                && typeof ev.payload.percent !== 'number'
                && operation.percent < 0) {
                operation.phase = 'package';
                operation.text = ev.payload.status || operation.text;
                return;
            }

            const previous = operation.percent < 0 ? 0 : operation.percent;
            const next = normalizeModpackProgress(ev.payload, previous, -1);
            operation.phase = next.phase;
            operation.text = next.status || operation.text;
            operation.percent = next.cancelled ? previous : next.percent;
        });

        const iconUrl = item.iconUrl || "";
        const detectedLoader = item.categories?.find(c => ["forge", "fabric", "neoforge", "quilt"].includes(c.toLowerCase()))?.toLowerCase()
            || (item.title.toLowerCase().includes("forge") && !item.title.toLowerCase().includes("neoforge") ? "forge" : "")
            || (item.title.toLowerCase().includes("neoforge") ? "neoforge" : "")
            || (item.title.toLowerCase().includes("fabric") ? "fabric" : "");

        let cp: Awaited<ReturnType<typeof instanceImportModpack>>;
        let installedVersion = { id: "", name: "", versionNumber: "" };
        let tempPath = "";

        if (item.source === "ftb" || item.source === "atlauncher" || item.source === "technic") {
            const providerLabel = item.source === "atlauncher" ? "ATLauncher" : item.source === "technic" ? "Technic" : "Feed The Beast";
            const ver = selectedVersion === "Qualquer Versão" || modpackVersionId ? "" : selectedVersion;
            let versions = await modsVersions(item.sourceId, ver, item.source);
            if (modpackVersionId) versions = versions.filter(version => version.id === modpackVersionId);
            if (selectedLoader) versions = versions.filter(version => matchesContentLoader(version.loaders || [], selectedLoader));
            versions = versions.filter(version => version.releaseType !== "archived");
            const chosen = versions[0] ?? (await modsVersions(item.sourceId, "", item.source))[0];
            if (!chosen) throw new Error(uiText("ui.c38446c7df13fc52", { arg0: item.title, arg1: providerLabel }));
            if (current && !current.modpackVersionId) { current.modpackVersionId = chosen.id; persist(); }
            operation.text = uiText("ui.18333ba6ce43048e", { arg0: item.title });
            if (operation.cancelling) throw new Error(uiText("ui.bb9811b14ec4fb48"));
            if (item.source === "atlauncher") {
                cp = await instanceImportAtlauncher(item.sourceId, chosen.id, name, iconUrl, ramMb, importId);
            } else if (item.source === "technic") {
                cp = await instanceImportTechnic(item.sourceId, chosen.id, name, iconUrl, ramMb, importId);
            } else {
                cp = await instanceImportFtb(item.sourceId, chosen.id, name, iconUrl, ramMb, importId);
            }
            installedVersion = { id: chosen.id, name: chosen.name, versionNumber: chosen.versionNumber || chosen.name };
        } else {
            const ver = selectedVersion === "Qualquer Versão" || modpackVersionId ? "" : selectedVersion;
            let versions = modpackVersionId
                ? [await packReferenceVersion({ source: item.source as 'modrinth' | 'curseforge', projectId: item.sourceId, versionId: modpackVersionId, name: item.title })]
                : await modsVersions(item.sourceId, ver, item.source);
            if (modpackVersionId) versions = versions.filter(version => version.id === modpackVersionId);
            if (selectedLoader) versions = versions.filter(version => matchesContentLoader(version.loaders || [], selectedLoader));
            if (versions.length === 0) throw new Error(uiText("ui.c38446c7df13fc52", { arg0: item.title, arg1: item.source === 'curseforge' ? 'CurseForge' : 'Modrinth' }));

            const selected = selectModpackFile(versions, item.source);
            if (!selected) throw new Error(uiText("ui.ebe5f9d75823b7c4"));
            const f = selected.file;
            if (current && !current.modpackVersionId) { current.modpackVersionId = selected.version.id; persist(); }
            operation.text = uiText("ui.18333ba6ce43048e", { arg0: f.filename });
            if (operation.cancelling) throw new Error(uiText("ui.bb9811b14ec4fb48"));

            tempPath = await modsDownloadToTemp(f.url, current ? `${current.id}${selected.isMrpack ? ".mrpack" : ".zip"}` : f.filename, importId);
            await verifyPackDownload(tempPath, f.size || 0, f.sha1 || '', importId);
            if (operation.cancelling) throw new Error(uiText("ui.bb9811b14ec4fb48"));

            operation.text = uiText("ui.cbc82784c96e08ef");
            operation.phase = 'preparing';
            operation.percent = Math.max(operation.percent < 0 ? 0 : operation.percent, 16);
            cp = !selected.isMrpack
                ? await instanceImportModpack(tempPath, name, item.versions[0] || "1.20.1", detectedLoader, iconUrl, ramMb, importId)
                : await instanceImportMrpack(tempPath, name, iconUrl, ramMb, importId);
            if (operation.cancelling) {
                if (cp.importedNew && !paused) await profilesDelete(cp.id);
                throw new Error("Instalação cancelada");
            }
            installedVersion = { id: selected.version.id, name: selected.version.name, versionNumber: selected.version.versionNumber || selected.version.name };
            await instanceLinkPack(cp.id, { source: item.source as 'modrinth' | 'curseforge', projectId: item.sourceId, versionId: selected.version.id, name: item.title });
        }

        const { modpackUpdates } = await import('./modpackUpdates.svelte');
        modpackUpdates.installed(cp.id, item.source, item.sourceId, installedVersion.id, installedVersion.versionNumber || installedVersion.name);
        if (operation.cancelling) {
            if (cp.importedNew && !paused) await profilesDelete(cp.id);
            throw new Error("Instalação cancelada");
        }

        profiles.add({
            id: cp.id,
            name: cp.name,
            icon: iconUrl || "default",
            banner: undefined,
            mcVersion: cp.mcVersion,
            loader: (cp.loader || detectedLoader || "fabric") as "vanilla" | "fabric" | "forge" | "neoforge" | "quilt",
            loaderVersion: cp.loaderVersion ?? undefined,
            gameDir: cp.gameDir,
            ramMb: ramMb,
            createdAt: Date.now(),
            updatedAt: Date.now(),
        });
        if (item.bannerUrl) profiles.setCatalogBanner(cp.id, item.bannerUrl);
        profiles.activeId = cp.id;

        operation.profileId = cp.id;
        operation.phase = 'complete';
        operation.percent = 100;
        operation.text = uiText("downloadsDesign.complete");
        downloadActivity.completeInstall(name, cp.id, item.iconUrl || "", "modpack");
        if (tempPath) await discardPackDownload(tempPath, importId).catch(() => {});
        void import('$lib/utils/contentPrefetch').then(({ prefetchInstanceContent }) => prefetchInstanceContent(cp.id, true));
        void profiles.refresh().catch(() => {});
        fireModpackSuccessConfetti();
        toast(uiText("ui.1b6566167e91c704", { arg0: name }), "success");
        scheduleAutoDismiss();
    } catch (e) {
        if (paused) { operation.paused = true; operation.text = uiText('workshop.paused'); return; }
        const cancelled = operation.cancelling || String(e).toLowerCase().includes("cancelad");
        if (cancelled) {
            operation.error = '';
            operation.text = '';
            operation.percent = 0;
            operation.item = null;
            operation.name = '';
            operation.profileId = '';
            operation.phase = '';
            operation.paused = false;
            downloadActivity.cancelActive();
        } else {
            operation.error = String(e);
            downloadActivity.finishLocal();
        }
        toast(
            cancelled ? uiText("ui.e6c50b7bfe042bcf") : uiText("ui.66f69086d7d99519", { arg0: e instanceof Error ? e.message : String(e) }),
            cancelled ? "info" : "error",
        );
    } finally {
        if (begun) {
            try { await instanceEndImport(importId); }
            catch (error) {
                if (operation.phase !== 'complete') operation.error = String(error);
            }
        }
        if (unlisten) unlisten();
        operation.busy = false;
        operation.cancelling = false;
        importId = "";
        operation.finishedAt = Date.now();
    }
}

async function cancel() {
    if (!operation.busy || operation.cancelling) return;
    operation.cancelling = true;
    operation.text = uiText("downloadsDesign.cancelling");
    if (!importId) return;
    try { await instanceCancelImport(importId); }
    catch (error) { operation.cancelling = false; toast(String(error), 'error'); }
}

export const modpackInstallation = {
    continueQueue() { void pump(); },
    get state() { return operation; },
    get jobs() { return jobs; },
    get currentId() { return current?.id || ''; },
    get panelExpanded() { return panelExpanded; },
    togglePanel() { panelExpanded = !panelExpanded; },
    start,
    initialize,
    async cancel() {
        if (current) { jobs = jobs.filter(job => job.id !== current!.id); await persist().catch(() => {}); }
        downloadActivity.cancelActive();
        await cancel();
    },
    async pause() { if (!current) return; paused = true; await cancel(); },
    resume(id: string) {
        const job = jobs.find(job => job.id === id);
        if (job && job.status !== 'running') { job.status = 'queued'; job.error = ''; persist(); void pump(); }
    },
    prioritize(id: string) {
        const index = jobs.findIndex(job => job.id === id && job.status !== 'running');
        if (index >= 0) { const [job] = jobs.splice(index, 1); jobs.unshift(job); persist(); }
    },
    remove(id: string) { if (current?.id === id) { void this.cancel(); return; } jobs = jobs.filter(job => job.id !== id); persist(); },
    clearQueue() { jobs = jobs.filter(job => job.status === 'running'); persist(); },
    dismiss() { if (completionTimer) { clearTimeout(completionTimer); completionTimer = null; } if (!operation.busy) operation.item = null; },
};