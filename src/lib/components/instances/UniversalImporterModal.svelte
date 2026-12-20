<script lang="ts">
import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { instanceExportShareCode } from "$lib/api/instances";
	import { 
		Download, 
		Package, 
		Check, 
		RefreshCw, 
		HardDrive, 
		ExternalLink, 
		Layers, 
		Boxes, 
		FolderOpen,
		Sparkles
	} from "lucide-svelte";
	import { api } from "$lib/api/client";
    import { chooseImportDirectory, importErrorMessage } from '$lib/api/importer';
	import { profiles } from "$lib/stores/profiles.svelte";
	import Modal from "$lib/components/ui/Modal.svelte";
	import Button from "$lib/components/ui/Button.svelte";

	type ExternalInstance = {
		launcher: string;
		name: string;
		path: string;
		mcVersion: string;
		loader: string;
		modCount: number;
		hasSaves: boolean;
		icon?: string | null;
		ramMb?: number | null;
	};

	type ImportResult = {
		success: boolean;
		profileId: string;
		name: string;
		message: string;
	};

	type Props = {
		open: boolean;
		onClose: () => void;
		initialInstance?: ExternalInstance | null;
		renamedFrom?: string | null;
		onImported?: (name: string) => void;
	};

	let { open, onClose, initialInstance = null, renamedFrom = null, onImported }: Props = $props();

	const importedSourcesKey = "luxmc.importedSources";
	function readImportedSources(): Set<string> {
		try { const raw = localStorage.getItem(importedSourcesKey); const list = raw ? JSON.parse(raw) : []; return new Set(Array.isArray(list) ? list.filter((value): value is string => typeof value === "string") : []); } catch { return new Set(); }
	}
	function rememberImportedSource(path: string) {
		const next = new Set(importedPaths); next.add(path); importedPaths = next;
		try { localStorage.setItem(importedSourcesKey, JSON.stringify([...next])); } catch {}
	}
	let importedPaths = $state<Set<string>>(new Set());
	let showAlreadyImported = $state(false);
	let lastImported = $state<string | null>(null);
	let detected = $state<ExternalInstance[]>([]);
	const importedNameSet = $derived(new Set(profiles.list.map((p) => p.name.trim().toLowerCase())));
	function isAlreadyImported(inst: ExternalInstance): boolean {
		return importedPaths.has(inst.path) || importedNameSet.has(inst.name.trim().toLowerCase());
	}
	const hiddenImportedCount = $derived(detected.filter((inst) => isAlreadyImported(inst)).length);
	const visibleDetected = $derived(showAlreadyImported ? detected : detected.filter((inst) => !isAlreadyImported(inst)));
	let loading = $state(false);
	let importingPath = $state<string | null>(null);
    let manual = $state<ExternalInstance | null>(null);
    let choosing = $state(false);
    let importError = $state<string | null>(null);
    let scanError = $state<string | null>(null);
    const manualNameTaken = $derived(
        manual !== null &&
        manual.name.trim() !== '' &&
        profiles.list.some((profile) => profile.name.trim().toLowerCase() === manual!.name.trim().toLowerCase())
    );
    async function chooseFolder() {
        if (choosing) return;
        choosing = true;
        importError = null;
        try { manual = await chooseImportDirectory(); }
        catch (cause) { importError = importErrorMessage(cause) || uiText('importFolder.dropFailed'); }
        finally { choosing = false; }
    }
    let exportProfileId = $state("");
    let exportCode = $state("");
    let exporting = $state(false);
    async function generateCode() {
        if (!exportProfileId || exporting) return;
        exporting = true; exportCode = "";
        try { exportCode = await instanceExportShareCode(exportProfileId); await navigator.clipboard.writeText(exportCode); }
        catch (error) { console.error(String(error)); }
        finally { exporting = false; }
    }

	async function scanLaunchers() {
		loading = true;
		scanError = null;
		try {
			detected = await api.invoke<ExternalInstance[]>("importer_detect_launchers");
		} catch (e) {
			scanError = importErrorMessage(e) || uiText('importFolder.dropFailed');
		} finally {
			loading = false;
		}
	}

	$effect(() => {
		if (open) {
			importedPaths = readImportedSources();
			lastImported = null;
			importError = null;
			if (initialInstance) manual = { ...initialInstance };
			scanLaunchers();
		}
	});

	async function handleImport(inst: ExternalInstance) {
        if (!inst.name.trim()) { importError = uiText('importFolder.nameRequired'); return; }
        if (!inst.mcVersion.trim()) { manual = {...inst}; return; }
		importError = null;
		importingPath = inst.path;

		try {
			const res = await api.invoke<ImportResult>("importer_execute_import", {
				sourcePath: inst.path,
				targetName: inst.name,
				mcVersion: inst.mcVersion,
				loader: inst.loader,
				icon: inst.icon || null,
				ramMb: inst.ramMb || null
			});

			if (res.success) {
				rememberImportedSource(inst.path);
				lastImported = res.name || inst.name;
				onImported?.(lastImported);
				await profiles.refresh();
			} else {
				importError = res.message || uiText('importFolder.dropFailed');
			}
		} catch (e) {
			importError = importErrorMessage(e) || uiText('importFolder.dropFailed');
		} finally {
			importingPath = null;
		}
	}
</script>

<Modal isOpen={open} {onClose} title={uiText("ui.3818d977aa31f1ca")} maxWidth="max-w-4xl">
	<div class="flex flex-col gap-5 text-sm">
        <section class="space-y-3 rounded-2xl border border-border bg-bg-subtle p-5">
            <h3 class="font-semibold text-fg">{uiText('importFolder.title')}</h3>
            <p class="text-xs leading-relaxed text-fg-muted">{uiText('importFolder.description')}</p>
            <p class="text-xs leading-relaxed text-brand-300">{uiText('importFolder.dropHint')}</p>
            {#if renamedFrom}
                <p role="status" class="rounded-xl border border-brand-400/30 bg-brand-500/10 px-3 py-2 text-xs leading-relaxed text-fg">{uiText('importFolder.renamed', { name: renamedFrom })}</p>
            {/if}
            {#if importError}
                <p role="alert" class="rounded-xl border border-danger/40 bg-danger/10 px-3 py-2 text-xs leading-relaxed text-fg">{importError}</p>
            {/if}
            <Button variant="secondary" disabled={choosing || importingPath !== null} onclick={chooseFolder}><FolderOpen class="h-4 w-4" />{uiText('importFolder.choose')}</Button>
            {#if manual}
                <p class="break-all text-xs text-fg-muted">{manual.path}</p>
                <div class="grid gap-3 sm:grid-cols-3">
                    <label class="text-xs">{uiText('importFolder.name')}<input bind:value={manual.name} class="mt-2 w-full rounded-xl border border-border bg-bg-elevated p-3" /></label>
                    <label class="text-xs">{uiText('importFolder.version')}<input bind:value={manual.mcVersion} placeholder="1.21.1" class="mt-2 w-full rounded-xl border border-border bg-bg-elevated p-3" /></label>
                    <label class="text-xs">Loader<select bind:value={manual.loader} class="mt-2 w-full rounded-xl border border-border bg-bg-elevated p-3">{#each ['vanilla','fabric','quilt','forge','neoforge'] as loader}<option value={loader}>{loader}</option>{/each}</select></label>
                </div>
                {#if manualNameTaken}
                    <p role="alert" class="rounded-xl border border-danger/40 bg-danger/10 px-3 py-2 text-xs leading-relaxed text-fg">{uiText('importFolder.nameTaken')}</p>
                {/if}
                <Button variant="primary" disabled={!manual.name.trim() || !manual.mcVersion.trim() || manualNameTaken || importingPath !== null} onclick={() => manual && handleImport(manual)}><Download class="h-4 w-4" />{uiText('importFolder.import')}</Button>
            {/if}
        </section>
        <section class="rounded-2xl border border-border p-5 space-y-3" aria-label={uiText("ui.2b3376fa2c123da2")}>
            <h3 class="font-semibold text-fg">{uiText("ui.27be9ad2e803a73e")}</h3><p class="text-xs text-fg-muted">{uiText("ui.e349f5e5f06cf04d")}</p>
            <div class="flex flex-wrap gap-3"><select class="min-w-52 flex-1 rounded-xl border border-border bg-bg-elevated p-3" aria-label={uiText("ui.58b7180bb0814fda")} bind:value={exportProfileId}><option value="">{uiText("ui.2febc7ba48f6c044")}</option>{#each profiles.list as profile}<option value={profile.id}>{profile.name}</option>{/each}</select><Button variant="primary" size="lg" disabled={!exportProfileId || exporting} onclick={generateCode}>{exporting ? uiText("ui.7bf220a3c328954e") : uiText("ui.dde91d7f432a3e27")}</Button></div>
            {#if exportCode}<p role="status" class="select-all font-mono text-lg text-brand-400">{exportCode}</p>{/if}
        </section>
		<div class="flex flex-wrap items-center justify-between gap-2">
			<p class="text-fg/70 leading-relaxed max-w-md">
				Detectamos automaticamente instâncias do <strong>Prism Launcher</strong>, <strong>Modrinth App</strong>, <strong>MultiMC</strong>, <strong>CurseForge</strong>, <strong>Lunar</strong> e <strong>Badlion</strong> — trazendo capa, mods, mundos e configurações.
			</p>
			<div class="flex items-center gap-2">
				{#if hiddenImportedCount > 0}
					<button
						type="button"
						onclick={() => (showAlreadyImported = !showAlreadyImported)}
						class="rounded-xl border border-fg/10 bg-bg-subtle px-3 py-2 text-xs font-semibold text-fg-muted transition-colors hover:border-brand-400/40 hover:text-fg cursor-pointer"
					>
						{showAlreadyImported ? "Ocultar já importadas" : `Mostrar já importadas (${hiddenImportedCount})`}
					</button>
				{/if}
				<Button variant="secondary" size="lg" disabled={loading} onclick={scanLaunchers}>
					<RefreshCw class="w-3.5 h-3.5 {loading ? 'animate-spin' : ''}" />
					{uiText("ui.e7581d76fe678c99")}
				</Button>
			</div>
		</div>

		{#if scanError}
			<p role="alert" class="rounded-2xl border border-danger/40 bg-danger/10 px-4 py-3 text-xs leading-relaxed text-fg">{scanError}</p>
		{/if}
		{#if lastImported}
			<div role="status" class="flex items-center gap-2.5 rounded-2xl border border-emerald-500/30 bg-emerald-500/10 px-4 py-3 text-xs text-emerald-200">
				<Check class="h-4 w-4 shrink-0 text-emerald-400" />
				<span>{uiText("importer.importedOnce", { name: lastImported })}</span>
			</div>
		{/if}
		{#if loading}
			<div class="py-12 flex flex-col items-center justify-center gap-2 text-fg/50">
				<RefreshCw class="w-6 h-6 animate-spin text-brand-400" />
				<span>{uiText("ui.32c151f48cb7fc78")}</span>
			</div>
		{:else if visibleDetected.length === 0}
			<div class="py-10 flex flex-col items-center justify-center gap-2 text-center bg-bg-subtle rounded-2xl border border-fg/5 p-6">
				<HardDrive class="w-8 h-8 text-fg/30" />
				<h4 class="text-fg font-bold text-sm">
					{hiddenImportedCount > 0 ? "Todas as instâncias detectadas já foram importadas" : uiText("ui.205501bfb972dc53")}
				</h4>
				<p class="text-fg/50 text-[11px] max-w-xs">
					{hiddenImportedCount > 0 ? "Você pode exibir as já importadas no botão acima ou escolher outra pasta manualmente." : uiText("ui.78d13dba66dde833")}
				</p>
			</div>
		{:else}
			<div class="flex flex-col gap-2.5 max-h-[50vh] overflow-y-auto custom-scrollbar pr-1">
				{#each visibleDetected as inst (inst.path)}
					<div class="bg-bg-subtle border border-fg/10 hover:border-brand-400/40 rounded-2xl p-3.5 flex flex-wrap items-center justify-between gap-3 transition">
						<div class="flex items-center gap-3 min-w-0">
							<div class="w-11 h-11 rounded-xl bg-fg/5 border border-fg/10 overflow-hidden flex items-center justify-center shrink-0">
								{#if inst.icon && (inst.icon.startsWith("data:image/") || inst.icon.startsWith("http://") || inst.icon.startsWith("https://"))}
									<img src={inst.icon} alt={inst.name} class="h-full w-full object-cover" />
								{:else}
									<Boxes class="w-5 h-5 text-brand-400" />
								{/if}
							</div>
							<div class="min-w-0">
								<div class="flex items-center gap-2">
									<h4 class="text-fg font-bold text-xs truncate">{inst.name}</h4>
									<span class="text-[10px] font-bold px-2 py-0.5 rounded-full bg-brand-400/15 text-brand-400 border border-brand-400/30 shrink-0">
										{inst.launcher}
									</span>
									{#if isAlreadyImported(inst)}
										<span class="text-[10px] font-bold px-2 py-0.5 rounded-full bg-emerald-500/15 text-emerald-300 border border-emerald-500/30 shrink-0 flex items-center gap-1"><Check class="w-3 h-3" />{uiText("importer.alreadyImported")}</span>
									{/if}
								</div>
								<div class="flex items-center gap-3 text-[11px] text-fg/50 mt-1 font-mono">
									<span>{uiText("ui.ca34ab5c748c6607")} {inst.mcVersion || "Definir"}</span>
									<span>·</span>
									<span class="capitalize">{inst.loader}</span>
									{#if inst.modCount > 0}
										<span>·</span>
										<span>{inst.modCount} {uiText("ui.695073cb6649c0a4")}</span>
									{/if}
									{#if inst.hasSaves}
										<span>·</span>
										<span class="text-emerald-400 font-sans font-semibold">{uiText("ui.65d3f884ebda33f7")}</span>
									{/if}
								</div>
							</div>
						</div>

						<Button 
							variant="primary" 
							size="lg" 
							disabled={importingPath !== null} 
							onclick={() => handleImport(inst)}
						>
							{#if importingPath === inst.path}
								<RefreshCw class="w-3.5 h-3.5 animate-spin" />
								<span>{uiText("ui.eeb8c8bbcaab66e1")}</span>
							{:else}
								<Download class="w-3.5 h-3.5" />
								<span>{isAlreadyImported(inst) ? uiText("importer.importAgain") : uiText("settings.import")}</span>
							{/if}
						</Button>
					</div>
				{/each}
			</div>
		{/if}

		<div class="flex items-center justify-end pt-3 border-t border-fg/5">
			<Button variant="secondary" size="lg" onclick={onClose}>
				{uiText("statusBanner.dismiss")}
			</Button>
		</div>
	</div>
</Modal>
