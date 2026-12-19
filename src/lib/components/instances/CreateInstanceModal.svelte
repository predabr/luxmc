<script lang="ts">
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { tick, untrack } from "svelte";
	import { button as launcherButton } from "$lib/components/ui/button";
	import { quintOut } from "svelte/easing";
	import { fade, slide } from "svelte/transition";
	import { focusTrap } from "$lib/utils/focusTrap";
	import { portal } from "$lib/actions/portal";
	import FilterableVersionSelect from "$lib/components/ui/FilterableVersionSelect.svelte";
	import SegmentedControl from "$lib/components/ui/SegmentedControl.svelte";
	import IconEditorModal from "$lib/components/instances/IconEditorModal.svelte";
	import LoaderLogo from "$lib/components/mods/LoaderLogo.svelte";
	import {
		Plus,
		Check,
		X,
		AlertTriangle,
		Cpu,
		ChevronDown,
		Sliders,
		Upload,
		Shuffle,
		Palette,
		Wrench,
		FolderOpen,
		Monitor,
		Maximize,
		ArrowLeft
	} from "lucide-svelte";
	import { toast } from "$lib/stores/toasts.svelte";
	import { settings } from "$lib/stores/settings.svelte";
	import { open } from "@tauri-apps/plugin-dialog";
	import { convertFileSrc } from "@tauri-apps/api/core";
	import { getIconSrc } from "$lib/utils/icons";
	import { pushIconRecent, randomIconDataUrl } from "$lib/utils/iconEditor";
	import { loadersVersions } from "$lib/api/launch";
	import { resolveLoaderGameVersion } from "$lib/utils/loaderGameVersion";
	interface Props {
		isOpen: boolean;
		onClose?: () => void;
		versions: Array<{ id: string; versionType: string; releaseTime: string }>;
		versionsLoading?: boolean;
		versionsError?: string;
		onRetryVersions?: () => void;
		systemRamMb?: number;
		onCreate?: (input: CreateInput) => Promise<void>;
	}
	interface CreateInput {
		name: string;
		version: string;
		loader: string;
		loaderVersion?: string;
		icon: string;
		ramGb: number;
		autoOptimize: boolean;
		useVulkan: boolean;
		installPerfPack: boolean;
		resolutionW?: number;
		resolutionH?: number;
		fullscreen?: boolean;
		javaPath?: string;
		jvmArgs?: string;
		gameDir?: string;
	}
	let {
		isOpen = $bindable(false),
		onClose,
		versions = [],
		versionsLoading = false,
		versionsError = "",
		onRetryVersions,
		systemRamMb = 8192,
		onCreate
	}: Props = $props();
	let newName = $state("Vanilla");
	let newVersion = $state("");
	let newLoader = $state("vanilla");
	let availableLoaderVersions = $state<Array<{ id: string; stable: boolean }>>([]);
	let selectedLoaderVersion = $state("");
	let loaderVersionSearch = $state("");
	let loaderVersionFilter = $state<"all" | "stable">("all");
	let loaderVersionMode = $state<"stable" | "latest" | "other">("latest");
	let loaderVersionsLoading = $state(false);
	let loaderVersionError = $state("");
	let loaderCompatibilityMessage = $state("");
	let supportedGameVersions = $state<string[] | null>(null);
	let supportedLoader = $state("");
	let loaderRetry = $state(0);
	const compatibleGameVersions = $derived(
		supportedLoader === newLoader && supportedGameVersions
			? versions.filter((version) => supportedGameVersions!.includes(version.id))
			: versions
	);
	const filteredLoaderVersions = $derived.by(() => {
		const q = loaderVersionSearch.trim().toLowerCase();
		return [...new Map(availableLoaderVersions.map((item) => [item.id, item])).values()].filter((item) => {
			if (loaderVersionFilter === "stable" && !item.stable) return false;
			if (q && !item.id.toLowerCase().includes(q)) return false;
			return true;
		});
	});
	const stableLoaderCount = $derived(availableLoaderVersions.filter((item) => item.stable).length);
	let newIcon = $state("grass_block");
	let iconCustomized = $state(false);
	let showIconEditor = $state(false);
	let loaderVersionPickerOpen = $state(false);
	let loaderVersionPickerRoot: HTMLDivElement | undefined = $state(undefined);
	let loaderVersionFilterInput: HTMLInputElement | undefined = $state(undefined);
	let showLegacyLoaders = $state(false);
	function loaderDefaultIcon(ldrId: string): string {
		switch (ldrId) {
			case "fabric":
			case "legacyfabric":
			case "babric":
				return "/branding/loaders/fabric.png";
			case "neoforge":
				return "/branding/loaders/neoforge.png";
			case "forge":
				return "/branding/loaders/forge.png";
			case "quilt":
				return "/branding/loaders/quilt.png";
			default:
				return "grass_block";
		}
	}
	let selectedRamGb = $state(4);
	let newAutoOptimize = $state(true);
	let newUseVulkan = $state(false);
	let newInstallPerfPack = $state(false);
	let showAdvanced = $state(false);
	let customResW = $state(settings.value.defaultResWidth ?? 1920);
	let customResH = $state(settings.value.defaultResHeight ?? 1080);
	let customFullscreen = $state(settings.value.startFullscreen ?? true);
	let customJavaPath = $state("");
	let customJvmArgs = $state("");
	let customGameDir = $state("");
	let creating = $state(false);
	let lastError = $state<string | null>(null);
	let createSuccess = $state(false);
	async function normalizeUploadedIcon(assetSrc: string): Promise<string> {
		const img = await new Promise<HTMLImageElement>((resolve, reject) => {
			const image = new Image();
			const timer = setTimeout(() => reject(new Error("icon load timed out")), 8000);
			image.onload = () => {
				clearTimeout(timer);
				resolve(image);
			};
			image.onerror = () => {
				clearTimeout(timer);
				reject(new Error("icon load failed"));
			};
			image.src = assetSrc;
		});
		const size = 256;
		const canvas = document.createElement("canvas");
		canvas.width = size;
		canvas.height = size;
		const ctx = canvas.getContext("2d");
		if (!ctx) throw new Error("canvas 2d context unavailable");
		const scale = Math.max(size / img.naturalWidth, size / img.naturalHeight);
		const width = img.naturalWidth * scale;
		const height = img.naturalHeight * scale;
		ctx.drawImage(img, (size - width) / 2, (size - height) / 2, width, height);
		return canvas.toDataURL("image/png");
	}
	async function handleCustomIconUpload() {
		try {
			const file = await open({
				title: uiText("ui.d59c8a2192bc82cd"),
				multiple: false,
				filters: [{ name: uiText("createInstance.images"), extensions: ["png", "jpg", "jpeg", "webp"] }]
			});
			if (file && typeof file === "string") {
				const assetSrc = convertFileSrc(file);
				try {
					newIcon = await normalizeUploadedIcon(assetSrc);
					pushIconRecent(newIcon);
				} catch {
					newIcon = assetSrc;
				}
				iconCustomized = true;
				showIconEditor = false;
			}
		} catch (e) {
			toast(uiText("ui.30db10065a2fd909") + String(e), "error");
		}
	}
	async function handleRandomizeIcon() {
		try {
			newIcon = await randomIconDataUrl();
			pushIconRecent(newIcon);
			iconCustomized = true;
		} catch (e) {
			toast(uiText("createInstance.iconFailed") + String(e), "error");
		}
	}
	function handleIconEditorSave(dataUrl: string) {
		newIcon = dataUrl;
		iconCustomized = true;
	}
	async function chooseJavaPath() {
		try {
			const path = await open({ title: uiText("createInstance.selectJava"), multiple: false });
			if (typeof path === "string") customJavaPath = path;
		} catch (error) {
			toast(uiText("createInstance.selectJavaFailed", { error: String(error) }), "error");
		}
	}
	async function chooseGameDirectory() {
		try {
			const path = await open({ title: uiText("createInstance.selectGameFolder"), directory: true, multiple: false });
			if (typeof path === "string") customGameDir = path;
		} catch (error) {
			toast(uiText("createInstance.selectGameFolderFailed", { error: String(error) }), "error");
		}
	}
	const primaryLoaders = [
		{ id: "vanilla", name: "Vanilla", logoKey: "vanilla" },
		{ id: "fabric", name: "Fabric", logoKey: "fabric" },
		{ id: "neoforge", name: "NeoForge", logoKey: "neoforge" },
		{ id: "forge", name: "Forge", logoKey: "forge" },
		{ id: "quilt", name: "Quilt", logoKey: "quilt" }
	] as const;
	const legacyLoaders = [
		{ id: "legacyfabric", name: "Legacy Fabric", logoKey: "fabric" },
		{ id: "babric", name: "Babric", logoKey: "fabric" }
	] as const;
	const allLoaders = [...primaryLoaders, ...legacyLoaders];
	$effect(() => {
		const loader = newLoader;
		const version = newVersion;
		loaderRetry;
		if (untrack(() => supportedLoader) !== loader) {
			supportedGameVersions = null;
			supportedLoader = loader;
		}
		loaderCompatibilityMessage = "";
		if (!isOpen || loader === "vanilla" || !version) {
			availableLoaderVersions = [];
			loaderVersionsLoading = false;
			loaderVersionError = "";
			return;
		}
		let active = true;
		availableLoaderVersions = [];
		loaderVersionsLoading = true;
		loaderVersionError = "";
		void loadersVersions(loader, version)
			.then((result) => {
				if (!active) return;
				availableLoaderVersions = result.versions;
				supportedGameVersions = result.supportedGameVersions ?? null;
				if (loaderVersionMode === "stable") {
					selectedLoaderVersion = result.versions.find((candidate) => candidate.stable)?.id ?? result.versions[0]?.id ?? "";
				} else if (loaderVersionMode === "latest" || !result.versions.some((candidate) => candidate.id === selectedLoaderVersion)) {
					selectedLoaderVersion = result.versions[0]?.id ?? "";
				}
				if (!result.versions.length) {
					loaderCompatibilityMessage = uiText("loaderCompatibility.unavailable", {
						loader: allLoaders.find((option) => option.id === loader)?.name || loader,
						version
					});
				}
			})
			.catch(() => {
				if (active) loaderVersionError = uiText("loaderCompatibility.requestFailed");
			})
			.finally(() => {
				if (active) loaderVersionsLoading = false;
			});
		return () => {
			active = false;
		};
	});
	$effect(() => {
		const loader = newLoader;
		const currentVersion = newVersion;
		const supportedVersions = supportedGameVersions;
		if (!isOpen || loader === "vanilla" || supportedLoader !== loader) return;
		const compatibleVersion = resolveLoaderGameVersion(currentVersion, supportedVersions, versions);
		if (!compatibleVersion) return;
		newVersion = compatibleVersion;
		handleVersionChange(compatibleVersion);
	});
	$effect(() => {
		if (!loaderVersionPickerOpen) return;
		const outside = (event: PointerEvent) => {
			const target = event.target;
			if (target instanceof Node && loaderVersionPickerRoot && !loaderVersionPickerRoot.contains(target)) {
				loaderVersionPickerOpen = false;
			}
		};
		document.addEventListener("pointerdown", outside);
		return () => document.removeEventListener("pointerdown", outside);
	});
	let nameCustomized = $state(false);
	function selectLoader(ldrId: string) {
		versionTouched = true;
		newLoader = ldrId;
		loaderVersionSearch = "";
		loaderVersionFilter = "all";
		loaderVersionMode = "latest";
		if (!iconCustomized) {
			newIcon = loaderDefaultIcon(ldrId);
		}
		if (!nameCustomized) {
			const ldr = allLoaders.find((l) => l.id === ldrId);
			const ldrName = ldr?.name || "Vanilla";
			newName = ldrId === "vanilla" ? `Vanilla ${newVersion}` : `${ldrName} ${newVersion}`;
		}
	}
	function selectLoaderVersionMode(mode: "stable" | "latest" | "other") {
		loaderVersionMode = mode;
		loaderVersionFilter = "all";
		loaderVersionPickerOpen = mode === "other";
		if (mode === "other") {
			void tick().then(() => {
				setTimeout(() => {
					// Scroll only enough to reveal the filter input. Scrolling the
					// whole picker (button + dropdown) into view pushed the icon
					// and name fields off the top of the modal.
					loaderVersionFilterInput?.scrollIntoView({
						block: "nearest",
						behavior: window.matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth"
					});
				}, 260);
			});
		}
		if (mode === "latest") selectedLoaderVersion = availableLoaderVersions[0]?.id ?? selectedLoaderVersion;
		if (mode === "stable") selectedLoaderVersion = availableLoaderVersions.find((candidate) => candidate.stable)?.id ?? selectedLoaderVersion;
	}
	function handleVersionChange(ver: string) {
		versionTouched = true;
		if (!nameCustomized) {
			const ldr = allLoaders.find((l) => l.id === newLoader);
			const ldrName = ldr?.name || "Vanilla";
			newName = newLoader === "vanilla" ? `Vanilla ${ver}` : `${ldrName} ${ver}`;
		}
	}
	let wasOpen = false;
	let closeResetTimer: ReturnType<typeof setTimeout> | undefined;
	let versionTouched = false;
	$effect(() => {
		if (isOpen && !wasOpen) {
			if (closeResetTimer) clearTimeout(closeResetTimer);
			resetForm();
			versionTouched = false;
		}
		if (isOpen && !versionTouched && newLoader === "vanilla") {
			const latest = versions
				.filter((version) => version.versionType === "release")
				.toSorted((a, b) => b.releaseTime.localeCompare(a.releaseTime))[0]?.id;
			if (latest) {
				newVersion = latest;
				newName = `Vanilla ${latest}`;
			}
		}
		wasOpen = isOpen;
	});
	function resetForm() {
		newVersion =
			versions
				.filter((version) => version.versionType === "release")
				.toSorted((a, b) => b.releaseTime.localeCompare(a.releaseTime))[0]?.id || "";
		newLoader = "vanilla";
		newName = newVersion ? `Vanilla ${newVersion}` : "Vanilla";
		nameCustomized = false;
		newIcon = "grass_block";
		iconCustomized = false;
		loaderVersionSearch = "";
		loaderVersionFilter = "all";
		loaderVersionMode = "latest";
		selectedLoaderVersion = "";
		newAutoOptimize = true;
		newUseVulkan = false;
		newInstallPerfPack = false;
		customResW = settings.value.defaultResWidth ?? 1920;
		customResH = settings.value.defaultResHeight ?? 1080;
		customFullscreen = settings.value.startFullscreen ?? true;
		customJavaPath = "";
		customJvmArgs = "";
		customGameDir = "";
		lastError = null;
		createSuccess = false;
		showIconEditor = false;
		loaderVersionPickerOpen = false;
		showLegacyLoaders = false;
		showAdvanced = false;
	}
	function handleClose() {
		onClose?.();
		if (closeResetTimer) clearTimeout(closeResetTimer);
		closeResetTimer = setTimeout(() => resetForm(), motionReduced() ? 0 : 200);
	}
	async function handleCreate() {
		if (!newName.trim() || !newVersion || versionsLoading) return;
		const chosenLoaderVersion =
			selectedLoaderVersion ||
			availableLoaderVersions.find((candidate) => candidate.stable)?.id ||
			availableLoaderVersions[0]?.id;
		if (newLoader !== "vanilla" && !chosenLoaderVersion) {
			lastError = loaderVersionError || uiText("ui.53a3efc325fa11fd");
			return;
		}
		creating = true;
		lastError = null;
		createSuccess = false;
		try {
			await onCreate?.({
				name: newName.trim(),
				version: newVersion,
				loader: newLoader,
				loaderVersion: newLoader === "vanilla" ? undefined : chosenLoaderVersion,
				icon: newIcon,
				ramGb: selectedRamGb,
				autoOptimize: newAutoOptimize,
				useVulkan: newUseVulkan,
				installPerfPack: newInstallPerfPack && ["fabric", "quilt", "neoforge"].includes(newLoader),
				resolutionW: customResW,
				resolutionH: customResH,
				fullscreen: customFullscreen,
				javaPath: customJavaPath.trim() || undefined,
				jvmArgs: customJvmArgs.trim() || undefined,
				gameDir: customGameDir.trim() || undefined
			});
			createSuccess = true;
			setTimeout(() => handleClose(), 1800);
		} catch (e) {
			lastError = uiText("ui.ba3d218390288dc6") + String(e);
			toast(lastError, "error");
		} finally {
			creating = false;
		}
	}
	function motionReduced() {
		if (typeof window === "undefined") return true;
		const rootEl = document.documentElement;
		if (rootEl.classList.contains("no-ui-motion") || rootEl.classList.contains("no-anim")) return true;
		return window.matchMedia("(prefers-reduced-motion: reduce)").matches && !rootEl.classList.contains("force-ui-motion");
	}
	function modalPanel(_node: HTMLElement, { duration = 240 }: { duration?: number } = {}) {
		return {
			duration: motionReduced() ? 0 : duration,
			easing: quintOut,
			css: (t: number) => `opacity: ${t}; transform: translateY(${(1 - t) * 12}px) scale(${0.985 + t * 0.015});`
		};
	}
	const selectedLoaderMeta = $derived(allLoaders.find((l) => l.id === newLoader) ?? primaryLoaders[0]);
	const maxRamGb = $derived(Math.max(8, Math.min(32, Math.floor(systemRamMb / 1024))));
</script>
{#if isOpen}
	<div
		use:portal
		class="create-backdrop fixed inset-0 z-[1000] flex min-h-dvh items-center justify-center overflow-y-auto p-4"
		in:fade={{ easing: quintOut, duration: motionReduced() ? 0 : 200 }}
		out:fade={{ easing: quintOut, duration: motionReduced() ? 0 : 160 }}
		use:focusTrap
		onclick={(e) => {
			if (e.target === e.currentTarget) handleClose();
		}}
		onkeydown={(e) => {
			if (e.key === "Escape") {
				e.stopPropagation();
				handleClose();
			}
		}}
		role="dialog"
		tabindex="-1"
		aria-modal="true"
		aria-label={uiText("mods.createInstance")}
	>
		<div
			class="create-modal relative m-auto flex w-full flex-col overflow-hidden rounded-xl border border-border bg-bg-elevated font-sans select-none {createSuccess ? 'h-[min(70dvh,560px)] max-w-[560px]' : 'h-[min(94dvh,780px)] max-w-[560px]'}"
			in:modalPanel={{ duration: 240 }}
			out:modalPanel={{ duration: 180 }}
		>
			<div class="relative flex shrink-0 items-center justify-between gap-4 border-b border-border px-5 py-3">
				<div class="flex min-w-0 items-center gap-3">
					<div class="min-w-0">
						<div class="flex items-center gap-2.5">
							<h3 class="truncate text-lg font-bold tracking-tight text-fg">{uiText("mods.createInstance")}</h3>
						</div>
						<p class="mt-0.5 text-xs text-fg-muted">{uiText("createInstance.subtitle")}</p>
					</div>
				</div>
				<button
					type="button"
					class="grid h-9 w-9 shrink-0 cursor-pointer place-items-center rounded-lg border border-fg/12 bg-bg-subtle/70 text-fg-muted transition-[border-color,background-color,color,transform] duration-150 ease-out hover:border-fg/25 hover:bg-fg/10 hover:text-fg active:scale-90"
					onclick={handleClose}
					title={uiText("statusBanner.dismiss")}
					aria-label={uiText("statusBanner.dismiss")}
				>
					<X class="h-4 w-4" />
				</button>
			</div>
			<div class="create-content-grid custom-scrollbar min-h-0 flex-1 overflow-y-auto overscroll-contain px-5 py-4" class:is-vanilla={newLoader === "vanilla"} class:has-loader={newLoader !== "vanilla"} class:is-success={createSuccess}>
				{#if createSuccess}
					<div class="create-success-screen flex min-h-full items-center justify-center py-8" role="status" aria-live="polite">
						<section class="create-success-card w-full max-w-[520px] overflow-hidden rounded-2xl border border-success/20 bg-bg-subtle/85 shadow-[0_24px_70px_rgb(0_0_0/0.28)]">
							<div class="h-1 bg-success/80"></div>
							<div class="p-6 sm:p-8">
								<div class="mb-6 flex items-center gap-4">
									<div class="relative grid h-[84px] w-[84px] shrink-0 place-items-center rounded-xl border border-fg/10 bg-bg-elevated p-3">
										<img src={getIconSrc(newIcon)} alt="" class="h-full w-full object-contain [image-rendering:pixelated]" />
										<span class="absolute -bottom-2 -right-2 grid h-7 w-7 place-items-center rounded-full border-2 border-bg-subtle bg-success text-bg">
											<Check class="h-4 w-4 stroke-[3]" />
										</span>
									</div>
									<div class="min-w-0">
										<p class="mb-1 text-[11px] font-bold uppercase tracking-[0.14em] text-success">{uiText("instances.createdTitle")}</p>
										<h4 class="break-words text-xl font-bold tracking-tight text-fg">{newName}</h4>
										<p class="mt-1 text-sm text-fg-muted">{uiText("instances.createdDescription")}</p>
									</div>
								</div>
								<div class="grid grid-cols-3 divide-x divide-fg/10 rounded-lg border border-fg/10 bg-bg-elevated/60 py-3">
									<div class="min-w-0 px-3 text-center">
										<span class="block text-[10px] font-semibold uppercase tracking-wide text-fg-subtle">{uiText("instances.version")}</span>
										<span class="mt-1 block truncate font-mono text-xs font-semibold text-fg">{newVersion}</span>
									</div>
									<div class="min-w-0 px-3 text-center">
										<span class="block text-[10px] font-semibold uppercase tracking-wide text-fg-subtle">{uiText("instances.loader")}</span>
										<span class="mt-1 block truncate text-xs font-semibold text-fg">{selectedLoaderMeta.name}</span>
									</div>
									<div class="min-w-0 px-3 text-center">
										<span class="block text-[10px] font-semibold uppercase tracking-wide text-fg-subtle">RAM</span>
										<span class="mt-1 block truncate font-mono text-xs font-semibold text-fg">{selectedRamGb} GB</span>
									</div>
								</div>
								<div class="mt-5 flex items-center justify-center gap-2 text-xs text-fg-muted">
									<span class="h-2 w-2 animate-pulse rounded-full bg-brand-400"></span>
									{uiText("instances.createdOpening")}
								</div>
							</div>
						</section>
					</div>
				{:else}
						<div class="create-grid-setup">
							<div class="create-grid-identity space-y-3">
								<div class="flex items-stretch gap-4">
									<button
										type="button"
										onclick={() => (showIconEditor = true)}
										class="group relative grid h-[104px] w-[104px] shrink-0 cursor-pointer place-items-center overflow-hidden rounded-[14px] border border-border bg-bg-subtle p-2 transition-[border-color,transform] duration-150 ease-out hover:border-brand-500/60 active:scale-[0.98] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 min-[480px]:h-[120px] min-[480px]:w-[120px]"
										title={uiText("createInstance.changeIcon")}
										aria-label={uiText("createInstance.changeIcon")}
									>
										<img
											loading="lazy"
											decoding="async"
											src={getIconSrc(newIcon)}
											alt={uiText("ui.f15f8f19139853cf")}
											class={newIcon.startsWith("data:")
												? "h-full w-full rounded-[10px] object-cover"
												: "h-[72px] w-[72px] object-contain transition-transform duration-150 group-hover:scale-105"}
											onerror={(e) => {
												(e.currentTarget as HTMLImageElement).src = "/grass_block.png";
											}}
										/>
									</button>
									<div class="flex min-w-0 flex-1 flex-col gap-1.5 min-[480px]:max-w-[196px]">
										<button
											type="button"
											onclick={handleCustomIconUpload}
											class="inline-flex min-h-9 w-full flex-1 cursor-pointer items-center justify-start gap-2.5 rounded-[10px] border border-border bg-transparent px-3.5 text-[13px] font-medium text-fg transition-[border-color,background-color,transform] duration-150 ease-out hover:border-border-strong hover:bg-fg/[0.05] active:scale-[0.98] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70"
										>
											<Upload class="h-4 w-4 shrink-0 text-fg-muted" />
											{uiText("ui.e1d12d1a29a77b00")}
										</button>
										<button
											type="button"
											onclick={handleRandomizeIcon}
											class="inline-flex min-h-9 w-full flex-1 cursor-pointer items-center justify-start gap-2.5 rounded-[10px] border border-border bg-transparent px-3.5 text-[13px] font-medium text-fg transition-[border-color,background-color,transform] duration-150 ease-out hover:border-border-strong hover:bg-fg/[0.05] active:scale-[0.98] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70"
										>
											<Shuffle class="h-4 w-4 shrink-0 text-fg-muted" />
											{uiText("ui.b095078f355b4721")}
										</button>
										<button
											type="button"
											onclick={() => (showIconEditor = true)}
											aria-haspopup="dialog"
											class="inline-flex min-h-9 w-full flex-1 cursor-pointer items-center justify-start gap-2.5 rounded-[10px] border border-border bg-transparent px-3.5 text-[13px] font-medium text-fg transition-[border-color,background-color,transform] duration-150 ease-out hover:border-border-strong hover:bg-fg/[0.05] active:scale-[0.98] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70"
										>
											<Palette class="h-4 w-4 shrink-0 text-fg-muted" />
											{uiText("createInstance.customize")}
										</button>
									</div>
								</div>
								<div>
									<label for="instance-name" class="mb-1.5 block text-[13.5px] font-bold text-fg">
										{uiText("instances.sortName")}
									</label>
									<input
										id="instance-name"
										type="text"
										bind:value={newName}
										oninput={() => (nameCustomized = true)}
										class="h-10 w-full rounded-md border border-fg/[0.1] bg-bg-subtle px-3.5 text-sm font-medium text-fg outline-none placeholder:text-fg-subtle transition-colors focus:border-brand-500/75"
										placeholder={uiText("ui.9169b7ddb239cac2")}
									/>
								</div>
							</div>
							<div class="create-grid-loader space-y-2.5">
								<div class="flex items-center justify-between gap-2">
									<span class="text-[13.5px] font-bold text-fg">{uiText("instances.loader")}</span>
									<button
										type="button"
										onclick={() => (showLegacyLoaders = !showLegacyLoaders)}
										aria-expanded={showLegacyLoaders}
										class="inline-flex cursor-pointer items-center gap-1 rounded-md px-2 py-1 text-[11px] font-semibold text-fg-subtle transition-[background-color,color,transform] duration-150 ease-out hover:bg-fg/[0.06] hover:text-fg active:scale-[0.97]"
									>
										<Wrench class="h-3 w-3" />
										{showLegacyLoaders ? uiText("createInstance.hideLegacyLoaders") : uiText("createInstance.legacyLoaders")}
										<ChevronDown class="h-3 w-3 transition-transform duration-200 ease-out {showLegacyLoaders ? 'rotate-180' : ''}" />
									</button>
								</div>
								<SegmentedControl
									options={primaryLoaders.map((ldr) => ({ value: ldr.id, label: ldr.name }))}
									value={newLoader}
									ariaLabel={uiText("instances.loader")}
									onChange={selectLoader}
								>
									{#snippet icon(option)}
										<LoaderLogo loader={option.value} size={16} />
									{/snippet}
								</SegmentedControl>
								{#if showLegacyLoaders || newLoader === "legacyfabric" || newLoader === "babric"}
									<div transition:slide={{ easing: quintOut, duration: motionReduced() ? 0 : 220 }}>
										<SegmentedControl
											options={legacyLoaders.map((ldr) => ({ value: ldr.id, label: ldr.name }))}
											value={newLoader}
											ariaLabel={uiText("createInstance.legacyLoaders")}
											onChange={selectLoader}
										>
											{#snippet icon()}
												<LoaderLogo loader="fabric" size={16} />
											{/snippet}
										</SegmentedControl>
									</div>
								{/if}
							</div>
						</div>
						<div class="create-grid-version max-w-[308px] space-y-1.5">
							<span class="block text-[13.5px] font-bold text-fg">
								{uiText("ui.be772845450077f0")}
							</span>
							<FilterableVersionSelect
								versions={compatibleGameVersions}
								onlySupported={supportedGameVersions !== null}
								bind:value={newVersion}
								loading={versionsLoading}
								onChange={handleVersionChange}
							/>
							{#if versionsError}
								<div class="flex flex-wrap items-center justify-between gap-3 rounded-md border border-warning/25 bg-warning/10 px-3.5 py-3 text-xs text-fg-muted" role="status">
									<span>{versions.length ? uiText("createInstance.versionsUpdateFailed") : uiText("createInstance.versionsLoadFailed")}</span>
									{#if onRetryVersions}
										<button type="button" class="shrink-0 font-semibold text-warning hover:text-fg disabled:opacity-50" disabled={versionsLoading} onclick={onRetryVersions}>{uiText("createInstance.retry")}</button>
									{/if}
								</div>
							{:else if !versionsLoading && versions.length === 0}
								<p class="rounded-md border border-danger/25 bg-danger/10 px-3.5 py-3 text-xs text-danger" role="alert">{uiText("createInstance.noVersionsReceived")}</p>
							{/if}
						</div>
						{#if newLoader !== "vanilla"}
							<div class="create-grid-loader-versions space-y-2.5" transition:slide={{ easing: quintOut, duration: motionReduced() ? 0 : 240 }}>
								<div class="flex flex-wrap items-center justify-between gap-2">
									<span class="inline-flex items-center gap-2 text-[13px] font-semibold text-fg"><LoaderLogo loader={selectedLoaderMeta.logoKey} size={17} />{uiText("instances.loaderVersion")}</span>
									<span class="truncate font-mono text-[11px] text-fg-muted">{loaderVersionsLoading ? uiText("ui.39928af4a13cacba") : uiText("createInstance.loaderVersionsCount", { count: availableLoaderVersions.length })}</span>
								</div>
								{#if availableLoaderVersions.length > 0}
									<SegmentedControl
										options={[
											...(stableLoaderCount > 0
												? [{ value: "stable", label: uiText("createInstance.loaderVersionStable") }]
												: []),
											{ value: "latest", label: uiText("createInstance.loaderVersionLatest") },
											{ value: "other", label: uiText("createInstance.loaderVersionOther") }
										]}
										value={loaderVersionMode}
										ariaLabel={uiText("instances.loaderVersion")}
										class="max-w-[320px]"
									onChange={(mode) => selectLoaderVersionMode(mode as "stable" | "latest" | "other")}
									/>
									{#if loaderVersionMode === "other"}
										<div
										class="space-y-1.5"
										role="group"
										aria-label={uiText("instances.loaderVersion")}
										bind:this={loaderVersionPickerRoot}
									>
											<button
												type="button"
												aria-haspopup="listbox"
												aria-expanded={loaderVersionPickerOpen}
												aria-label={uiText("createInstance.loaderVersionsAvailable", { loader: selectedLoaderMeta.name })}
												onclick={() => (loaderVersionPickerOpen = !loaderVersionPickerOpen)}
												onkeydown={(event) => {
													if (event.key === "Escape" && loaderVersionPickerOpen) { event.stopPropagation(); loaderVersionPickerOpen = false; }
													if (event.key === "ArrowDown") {
														event.preventDefault();
														loaderVersionPickerOpen = true;
													}
												}}
												class="flex h-10 w-full items-center justify-between gap-3 rounded-md border bg-bg px-3.5 text-left transition-[border-color,background-color,transform] duration-150 ease-out hover:border-border-strong hover:bg-fg/[0.03] active:translate-y-px focus-visible:outline-2 focus-visible:outline-brand-400 {loaderVersionPickerOpen ? 'border-brand-400/70' : 'border-border'}"
											>
												<span class="min-w-0 truncate font-mono text-[13px] font-semibold text-fg">
													{selectedLoaderVersion || "—"}{#if availableLoaderVersions.find((candidate) => candidate.id === selectedLoaderVersion)?.stable}<span class="ml-1.5 font-sans text-[11px] font-medium text-brand-400">{uiText("createInstance.loaderVersionStableSuffix")}</span>{/if}
												</span>
												<ChevronDown class="h-4 w-4 shrink-0 text-fg-muted transition-transform duration-200 ease-out {loaderVersionPickerOpen ? 'rotate-180' : ''}" />
											</button>
											{#if loaderVersionPickerOpen}
												<div
													class="loader-version-panel overflow-hidden rounded-lg border border-border bg-bg-elevated"
													transition:slide={{ easing: quintOut, duration: motionReduced() ? 0 : 240 }}
												>
													<div class="border-b border-border p-2">
														<input
															type="search"
															bind:this={loaderVersionFilterInput}
															bind:value={loaderVersionSearch}
															aria-label={uiText("createInstance.searchLoaderVersion", { loader: selectedLoaderMeta.name })}
															placeholder={uiText("createInstance.filterLoaderVersions", { loader: selectedLoaderMeta.name })}
															onkeydown={(event) => {
																if (event.key === "Escape") {
																	event.stopPropagation();
																	loaderVersionPickerOpen = false;
																}
															}}
															class="h-9 w-full min-w-0 rounded-md border border-border bg-bg px-3 text-xs text-fg outline-none placeholder:text-fg-subtle focus:border-brand-400"
														/>
													</div>
													<div
														role="listbox"
														aria-label={uiText("createInstance.loaderVersionsAvailable", { loader: selectedLoaderMeta.name })}
														class="custom-scrollbar max-h-44 overflow-y-auto p-1.5"
													>
														{#each filteredLoaderVersions as version (version.id)}
															{@const isSelected = selectedLoaderVersion === version.id}
															<button
																type="button"
																role="option"
																aria-selected={isSelected}
																onclick={() => {
																	selectedLoaderVersion = version.id;
																	loaderVersionPickerOpen = false;
																}}
																class="flex w-full min-w-0 items-center justify-between gap-3 rounded-md px-3 py-2 text-left text-[13px] transition-[background-color,color,transform] duration-150 ease-out active:scale-[0.995] {isSelected
																	? 'bg-brand-500/15 font-semibold text-brand-400'
																	: 'font-medium text-fg hover:bg-fg/[0.04]'}"
															>
																<span class="min-w-0 truncate font-mono">{version.id}{#if version.stable}<span class="ml-1.5 font-sans text-[11px] font-medium text-brand-400">{uiText("createInstance.loaderVersionStableSuffix")}</span>{/if}</span>
																{#if isSelected}<Check class="create-check-in h-4 w-4 shrink-0 text-brand-400" />{/if}
															</button>
														{:else}
															<p class="py-4 text-center text-xs text-fg-muted">
																{uiText("createInstance.noLoaderVersionFound", { search: loaderVersionSearch })}
															</p>
														{/each}
													</div>
												</div>
											{/if}
										</div>
									{/if}
								{:else if loaderVersionsLoading}
									<div class="flex items-center gap-2 py-2 text-xs text-fg-muted"><span class="h-4 w-4 animate-spin rounded-full border-2 border-brand-400 border-t-transparent"></span>{uiText("ui.39928af4a13cacba")}</div>
								{:else}
									<p class="text-xs text-fg-muted">{uiText("createInstance.noLoaderVersionAvailable", { version: newVersion })}</p>
								{/if}
								{#if loaderVersionError}
									<div class="flex items-center justify-between gap-2 rounded-md border border-danger/30 bg-danger/10 px-3 py-2 text-xs text-danger" role="alert"><span>{loaderVersionError}</span><button type="button" class={launcherButton({ variant: "secondary", size: "sm" })} onclick={() => loaderRetry++}>{uiText("loaderCompatibility.retry")}</button></div>
								{/if}
								{#if loaderCompatibilityMessage}
									<div role="status" class="space-y-2 rounded-md border border-warning/30 bg-warning/10 p-3">
										<p class="text-xs leading-relaxed text-fg">{loaderCompatibilityMessage}</p>
										{#if compatibleGameVersions.length && supportedGameVersions}<div class="flex flex-wrap items-center gap-1.5"><span class="text-[11px] text-fg-muted">{uiText("loaderCompatibility.chooseVersion")}</span>{#each compatibleGameVersions.slice(0, 3) as version}<button type="button" class="rounded-sm border border-border bg-bg-elevated px-2.5 py-1 font-mono text-xs font-semibold text-fg hover:border-brand-400" onclick={() => { newVersion = version.id; handleVersionChange(version.id); }}>{version.id}</button>{/each}</div>{/if}
									</div>
								{/if}
							</div>
						{/if}
						<div class="create-grid-advanced rounded-lg border border-fg/12 bg-bg-subtle/45">
							<button
								type="button"
								onclick={() => (showAdvanced = !showAdvanced)}
								aria-expanded={showAdvanced}
								aria-controls="instance-advanced-options"
								class="flex w-full cursor-pointer items-center justify-between px-4 py-3 text-left text-xs font-semibold text-fg-muted transition-[background-color,color] duration-150 ease-out hover:bg-fg/[0.03] hover:text-fg active:bg-fg/[0.05]"
							>
								<span class="flex items-center gap-2">
									<Sliders class="h-3.5 w-3.5 text-brand-400" />
									<span>{uiText("ui.50889396f5bb48f1")}</span>
								</span>
								<ChevronDown class="h-4 w-4 transition-transform duration-200 ease-out {showAdvanced ? 'rotate-180' : ''}" />
							</button>
							{#if showAdvanced}
								<div
									id="instance-advanced-options"
									role="region"
									aria-label={uiText("ui.50889396f5bb48f1")}
									class="advanced-fields grid grid-cols-1 gap-4 border-t border-fg/10 px-4 py-4"
									transition:slide={{ easing: quintOut, duration: motionReduced() ? 0 : 260 }}
								>
									<div class="space-y-2">
										<div class="flex items-center justify-between text-xs">
											<span class="inline-flex items-center gap-1.5 font-semibold text-fg">
												<Cpu class="h-3.5 w-3.5 text-brand-400" />
												{uiText("ui.0b6c9817a5ae09a9")}
											</span>
										<span class="rounded-sm border border-brand-400/30 bg-brand-500/12 px-2 py-0.5 font-mono text-xs font-bold text-brand-300">
												{selectedRamGb} GB <span class="font-normal opacity-65">/ {Math.round(systemRamMb / 1024)} GB</span>
											</span>
										</div>
										<input
											type="range"
											min="2"
											max={maxRamGb}
											step="1"
											bind:value={selectedRamGb}
											class="h-2 w-full cursor-pointer accent-[rgb(var(--brand-500))]"
										/>
									</div>
									<div class="grid grid-cols-1 gap-2 sm:grid-cols-2">
										<label class="flex cursor-pointer items-start gap-2.5 rounded-md border border-fg/10 bg-bg-elevated/70 px-3 py-2.5">
											<input type="checkbox" bind:checked={newAutoOptimize} class="mt-0.5 h-4 w-4 accent-[rgb(var(--brand-500))]" />
											<span><span class="block text-xs font-semibold text-fg">{uiText("createInstance.autoOptimize")}</span><span class="mt-0.5 block text-[10px] leading-4 text-fg-subtle">{uiText("createInstance.autoOptimizeDesc")}</span></span>
										</label>
										<label class="flex cursor-pointer items-start gap-2.5 rounded-md border border-fg/10 bg-bg-elevated/70 px-3 py-2.5">
											<input type="checkbox" bind:checked={newUseVulkan} class="mt-0.5 h-4 w-4 accent-[rgb(var(--brand-500))]" />
											<span><span class="block text-xs font-semibold text-fg">Vulkan / Zink</span><span class="mt-0.5 block text-[10px] leading-4 text-fg-subtle">{uiText("createInstance.vulkanDesc")}</span></span>
										</label>
									</div>
									<div class="space-y-2 rounded-md border border-fg/10 bg-bg-elevated/70 p-3">
										<div class="flex items-center gap-2 text-xs font-semibold text-fg"><Monitor class="h-3.5 w-3.5 text-brand-400" />{uiText("createInstance.gameResolution")}</div>
										<div class="grid grid-cols-[1fr_auto_1fr] items-center gap-2">
											<input aria-label={uiText("createInstance.resolutionWidth")} type="number" min="640" max="7680" step="1" bind:value={customResW} class="h-9 min-w-0 border border-fg/12 bg-bg px-2.5 font-mono text-xs text-fg outline-none focus:border-brand-400" />
											<span class="text-fg-subtle">×</span>
											<input aria-label={uiText("createInstance.resolutionHeight")} type="number" min="480" max="4320" step="1" bind:value={customResH} class="h-9 min-w-0 border border-fg/12 bg-bg px-2.5 font-mono text-xs text-fg outline-none focus:border-brand-400" />
										</div>
										<label class="flex cursor-pointer items-center gap-2 text-xs text-fg-muted"><input type="checkbox" bind:checked={customFullscreen} class="h-4 w-4 accent-[rgb(var(--brand-500))]" /><Maximize class="h-3.5 w-3.5" />{uiText("createInstance.startFullscreen")}</label>
									</div>
									<label class="block space-y-1.5">
										<span class="block text-[11px] font-semibold text-fg-muted">{uiText("createInstance.customJava")}</span>
										<span class="flex gap-1.5"><input aria-label={uiText("createInstance.javaPath")} type="text" bind:value={customJavaPath} placeholder={uiText("createInstance.automatic")} class="h-9 min-w-0 flex-1 border border-fg/12 bg-bg px-2.5 font-mono text-[11px] text-fg outline-none placeholder:text-fg-subtle focus:border-brand-400" /><button type="button" class="grid h-9 w-9 shrink-0 place-items-center border border-fg/12 bg-bg-elevated text-fg-muted transition-colors hover:border-brand-400 hover:text-brand-300" onclick={chooseJavaPath} aria-label={uiText("createInstance.browseJava")}><FolderOpen class="h-4 w-4" /></button></span>
									</label>
									<label class="block space-y-1.5">
										<span class="block text-[11px] font-semibold text-fg-muted">{uiText("createInstance.extraJvmArgs")}</span>
										<input type="text" bind:value={customJvmArgs} placeholder={uiText("createInstance.extraJvmArgsPlaceholder")} class="h-9 w-full border border-fg/12 bg-bg px-2.5 font-mono text-[11px] text-fg outline-none placeholder:text-fg-subtle focus:border-brand-400" />
									</label>
									<label class="block space-y-1.5">
										<span class="block text-[11px] font-semibold text-fg-muted">{uiText("createInstance.customGameFolder")}</span>
										<span class="flex gap-1.5"><input aria-label={uiText("createInstance.gameFolder")} type="text" bind:value={customGameDir} placeholder={uiText("createInstance.instanceDefault")} class="h-9 min-w-0 flex-1 border border-fg/12 bg-bg px-2.5 font-mono text-[11px] text-fg outline-none placeholder:text-fg-subtle focus:border-brand-400" /><button type="button" class="grid h-9 w-9 shrink-0 place-items-center border border-fg/12 bg-bg-elevated text-fg-muted transition-colors hover:border-brand-400 hover:text-brand-300" onclick={chooseGameDirectory} aria-label={uiText("createInstance.browseFolder")}><FolderOpen class="h-4 w-4" /></button></span>
									</label>
									{#if ["fabric", "quilt", "neoforge"].includes(newLoader)}
										<label class="flex cursor-pointer items-center justify-between gap-3 rounded-md border border-fg/10 bg-bg-elevated/70 px-3.5 py-2.5">
											<div>
												<span class="block text-xs font-semibold text-fg">{uiText("createInstance.installPerfPack")}</span>
												<span class="mt-0.5 block text-[11px] text-fg-subtle">
													{uiText("createInstance.installPerfPackDesc")}
												</span>
											</div>
											<input
												type="checkbox"
												bind:checked={newInstallPerfPack}
												class="h-4 w-4 cursor-pointer rounded accent-[rgb(var(--brand-500))]"
											/>
										</label>
									{/if}
								</div>
							{/if}
						</div>

				{/if}
				{#if lastError}
					<div class="create-grid-error flex items-center justify-between gap-3 rounded-lg border border-danger/30 bg-danger/10 px-4 py-2.5 text-xs font-semibold text-danger" transition:slide={{ easing: quintOut, duration: motionReduced() ? 0 : 200 }}>
						<div class="flex items-center gap-2">
							<AlertTriangle class="h-4 w-4 shrink-0" />
							<span>{lastError}</span>
						</div>
						<button
							type="button"
							class="grid h-7 w-7 shrink-0 cursor-pointer place-items-center rounded-full transition-[background-color,transform] duration-150 ease-out hover:bg-danger/15 active:scale-90"
							onclick={() => (lastError = null)}
						>
							<X class="h-3.5 w-3.5" />
						</button>
					</div>
				{/if}
			</div>
			{#if !createSuccess}
				<div class="flex shrink-0 flex-wrap items-center justify-between gap-3 border-t border-fg/10 bg-bg-subtle/60 px-5 py-3.5">
					<div class="hidden items-center gap-2 text-xs text-fg-muted sm:flex">
						{#if selectedLoaderMeta.logoKey === "vanilla"}
							<img src="/grass_block.png" alt="" width="16" height="16" class="h-4 w-4 object-contain [image-rendering:pixelated]" />
						{:else}
							<LoaderLogo loader={selectedLoaderMeta.logoKey} size={16} />
						{/if}
						<span class="font-semibold text-fg">{selectedLoaderMeta.name}</span>
						<span class="opacity-40">·</span>
						<span class="font-mono">{newVersion || "—"}</span>
						<span class="opacity-40">·</span>
						<span class="font-mono">{selectedRamGb} GB</span>
					</div>
					<div class="ml-auto flex items-center gap-2.5">
						<button
							type="button"
							onclick={handleClose}
							class={launcherButton({ variant: "secondary", size: "md", class: "hover:-translate-y-px active:translate-y-0" })}
						>
							<ArrowLeft class="h-4 w-4" />
							{uiText("common.back")}
						</button>
						<button
							type="button"
							disabled={creating ||
								versionsLoading ||
								!newVersion ||
								!newName.trim() ||
								(newLoader !== "vanilla" && (loaderVersionsLoading || availableLoaderVersions.length === 0))}
							onclick={handleCreate}
							class={launcherButton({ variant: "primary", size: "md", class: "px-5 shadow-[0_6px_20px_rgb(var(--brand-500)/0.28)] hover:-translate-y-px active:translate-y-0" })}
						>
							{#if creating}
								<div class="h-4 w-4 animate-spin rounded-full border-2 border-brand-foreground border-t-transparent"></div>
								{uiText("ui.7000cd83756f9135")}
							{:else}
								<Plus class="h-4 w-4 stroke-[2.5]" />
								{uiText("mods.createInstance")}
							{/if}
						</button>
					</div>
				</div>
			{/if}
		</div>
		<IconEditorModal bind:isOpen={showIconEditor} onSave={handleIconEditorSave} />
	</div>
{/if}
<style>
	.create-modal {
		transition: height 260ms cubic-bezier(0.16, 1, 0.3, 1);
		color-scheme: dark;
		font-family: inherit;
		background: rgb(var(--bg-elevated));
		border-color: rgb(var(--border));
		border-radius: 0.75rem;
		box-shadow: 0 18px 48px rgb(0 0 0 / 0.38);
	}
	.create-modal :global(input:not([type="range"]):not([type="checkbox"])) {
		border-radius: 0.375rem;
	}
	.create-backdrop {
		--bg-overlay: 8 9 8;
		background: rgb(var(--bg-overlay) / 0.9);
	}
	/* Single-column flow. This used to be a grid whose rows could shrink
	   below their content (loader-versions had min-height: 0), so the
	   expanded "Other" dropdown overflowed its row and the Advanced
	   Options block painted over the version filter. A flex column with
	   non-shrinking children always reserves the dropdown's real height
	   and scrolls instead of overlapping. */
	.create-content-grid {
		display: flex;
		flex-direction: column;
		gap: 0.875rem;
	}
	.create-content-grid > * {
		flex-shrink: 0;
		min-width: 0;
	}
	.create-content-grid.is-success .create-success-screen {
		flex: 1 0 auto;
		min-height: 0;
	}
	.create-grid-setup {
		display: flex;
		min-width: 0;
		flex-direction: column;
		gap: 0.875rem;
	}
	.create-grid-setup > *,
	.create-grid-loader-versions > * {
		flex-shrink: 0;
		min-width: 0;
	}
	.create-grid-loader-versions {
		display: flex;
		flex-direction: column;
	}
	.create-grid-identity,
	.create-grid-loader,
	.create-grid-version,
	.create-grid-loader-versions,
	.create-grid-advanced,
	.create-grid-error {
		min-width: 0;
	}
	@media (min-width: 600px) {
		.create-content-grid.is-vanilla .advanced-fields { grid-template-columns: repeat(2, minmax(0, 1fr)); }
		.create-content-grid.is-vanilla .advanced-fields > :nth-child(-n + 2) { grid-column: 1 / -1; }
	}
	.instance-icon-pedestal {
		background: rgb(var(--bg-subtle));
		box-shadow: none;
	}
	.loader-version-panel > * { animation: create-panel-reveal 220ms cubic-bezier(0.16, 1, 0.3, 1); }
	.create-success-card { animation: create-success-in 260ms cubic-bezier(0.16, 1, 0.3, 1); }
	.create-check-in { animation: create-check-in 160ms cubic-bezier(0.16, 1, 0.3, 1); }
	@keyframes create-panel-reveal { from { opacity: 0; transform: translateY(-6px); } to { opacity: 1; transform: translateY(0); } }
	@keyframes create-success-in { from { opacity: 0; transform: translateY(8px) scale(0.98); } to { opacity: 1; transform: translateY(0) scale(1); } }
	@keyframes create-check-in { from { opacity: 0; transform: scale(0.6); } to { opacity: 1; transform: scale(1); } }
	:global(.no-ui-motion) .create-modal, :global(.no-anim) .create-modal { transition: none; }
	:global(.no-ui-motion) .loader-version-panel > *, :global(.no-anim) .loader-version-panel > *,
	:global(.no-ui-motion) .create-success-card, :global(.no-anim) .create-success-card,
	:global(.no-ui-motion) .create-check-in, :global(.no-anim) .create-check-in { animation: none; }
	@media (prefers-reduced-motion: reduce) {
		.create-modal * { scroll-behavior: auto !important; }
		:global(html:not(.force-ui-motion)) .create-modal { transition: none; }
		:global(html:not(.force-ui-motion)) .loader-version-panel > *,
		:global(html:not(.force-ui-motion)) .create-success-card,
		:global(html:not(.force-ui-motion)) .create-check-in { animation: none; }
	}
</style>
