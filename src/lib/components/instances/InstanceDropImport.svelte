<script lang="ts">
	import { onMount } from "svelte";
	import { page } from "$app/state";
	import { goto } from "$app/navigation";
	import { FolderDown, LoaderCircle, TriangleAlert, X } from "lucide-svelte";
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import {
		classifyDropPaths,
		importErrorMessage,
		inspectImportDirectory,
		isDropImportRoute,
		uniqueInstanceName,
		type ExternalInstance
	} from "$lib/api/importer";
	import { profiles } from "$lib/stores/profiles.svelte";
	import UniversalImporterModal from "$lib/components/instances/UniversalImporterModal.svelte";

	let dragging = $state(false);
	let inspecting = $state(false);
	let error = $state<string | null>(null);
	let pending = $state<ExternalInstance | null>(null);
	let renamedFrom = $state<string | null>(null);
	let modalOpen = $state(false);
	let importedName = $state<string | null>(null);
	let droppedFromHome = $state(false);

	const routeActive = $derived(isDropImportRoute(page.url.pathname));

	function anotherModalOpen(): boolean {
		return typeof document !== "undefined" && document.querySelector(".lux-modal-backdrop") !== null;
	}

	async function handleDrop(paths: string[]) {
		if (!routeActive || modalOpen || inspecting || anotherModalOpen()) return;
		const classified = classifyDropPaths(paths);
		if (classified.kind === "empty") return;
		if (classified.kind === "multiple") {
			error = uiText("importFolder.dropMultiple", { count: classified.count });
			return;
		}
		error = null;
		inspecting = true;
		droppedFromHome = page.url.pathname === "/";
		try {
			const inspected = await inspectImportDirectory(classified.path);
			const uniqueName = uniqueInstanceName(
				inspected.name,
				profiles.list.map((profile) => profile.name)
			);
			renamedFrom = uniqueName !== inspected.name.trim() ? inspected.name : null;
			pending = { ...inspected, name: uniqueName };
			importedName = null;
			modalOpen = true;
		} catch (cause) {
			error = importErrorMessage(cause) || uiText("importFolder.dropFailed");
		} finally {
			inspecting = false;
		}
	}

	function closeModal() {
		modalOpen = false;
		pending = null;
		renamedFrom = null;
		if (importedName && droppedFromHome) void goto("/instances");
		importedName = null;
		droppedFromHome = false;
	}

	onMount(() => {
		let unlisten: (() => void) | null = null;
		let disposed = false;
		void import("@tauri-apps/api/webview")
			.then(({ getCurrentWebview }) =>
				getCurrentWebview().onDragDropEvent((event) => {
					const payload = event.payload;
					if (payload.type === "enter") {
						dragging = routeActive && !modalOpen && !anotherModalOpen() && payload.paths.length > 0;
					} else if (payload.type === "over") {
						if (!routeActive || modalOpen) dragging = false;
					} else if (payload.type === "leave") {
						dragging = false;
					} else if (payload.type === "drop") {
						dragging = false;
						void handleDrop(payload.paths);
					}
				})
			)
			.then((stop) => {
				if (disposed) stop();
				else unlisten = stop;
			})
			.catch(() => {});
		return () => {
			disposed = true;
			unlisten?.();
		};
	});
</script>

{#if dragging && routeActive && !modalOpen}
	<div
		class="pointer-events-none fixed inset-0 z-[900] flex items-center justify-center bg-black/55 p-8 backdrop-blur-[2px]"
		role="status"
		aria-label={uiText("importFolder.dropTitle")}
	>
		<div
			class="flex w-full max-w-md flex-col items-center gap-3 rounded-3xl border-2 border-dashed border-brand-400/70 bg-bg-elevated/90 px-8 py-10 text-center shadow-2xl"
		>
			<div
				class="grid h-14 w-14 place-items-center rounded-2xl border border-brand-400/30 bg-brand-500/10 text-brand-300"
			>
				<FolderDown class="h-6 w-6" />
			</div>
			<p class="text-base font-bold text-fg">{uiText("importFolder.dropTitle")}</p>
			<p class="text-xs leading-relaxed text-fg-muted">{uiText("importFolder.dropHint")}</p>
		</div>
	</div>
{/if}

{#if inspecting}
	<div
		class="fixed bottom-6 left-1/2 z-[900] flex -translate-x-1/2 items-center gap-2.5 rounded-2xl border border-brand-400/30 bg-bg-elevated px-4 py-3 text-xs font-semibold text-fg shadow-2xl"
		role="status"
	>
		<LoaderCircle class="h-4 w-4 animate-spin text-brand-300" />
		<span>{uiText("importFolder.dropInspecting")}</span>
	</div>
{:else if error}
	<div
		class="fixed bottom-6 left-1/2 z-[900] flex w-[min(34rem,calc(100vw-3rem))] -translate-x-1/2 items-start gap-2.5 rounded-2xl border border-danger/40 bg-bg-elevated px-4 py-3 text-xs leading-relaxed text-fg shadow-2xl"
		role="alert"
	>
		<TriangleAlert class="mt-0.5 h-4 w-4 shrink-0 text-danger" />
		<span class="min-w-0 flex-1">{error}</span>
		<button
			type="button"
			class="shrink-0 cursor-pointer rounded-lg p-1 text-fg-muted transition hover:text-fg"
			aria-label={uiText("importFolder.dropDismiss")}
			onclick={() => (error = null)}
		>
			<X class="h-4 w-4" />
		</button>
	</div>
{/if}

{#if modalOpen && pending}
	<UniversalImporterModal
		open={true}
		initialInstance={pending}
		renamedFrom={renamedFrom}
		onImported={(name) => (importedName = name)}
		onClose={closeModal}
	/>
{/if}
