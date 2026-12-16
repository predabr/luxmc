<script lang="ts">
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { untrack } from "svelte";
	import { button as launcherButton } from "$lib/components/ui/button";
	import { quintOut } from "svelte/easing";
	import { fade, slide } from "svelte/transition";
	import { focusTrap } from "$lib/utils/focusTrap";
	import { portal } from "$lib/actions/portal";
	import FilterableVersionSelect from "$lib/components/ui/FilterableVersionSelect.svelte";
	import LoaderLogo from "$lib/components/mods/LoaderLogo.svelte";
	import {
		Plus,
		Check,
		X,
		AlertTriangle,
		Sparkles,
		Cpu,
		ChevronDown,
		ChevronUp,
		Sliders,
		Upload,
		Shuffle,
		Palette,
		Users,
		Wrench,
		FolderOpen,
		Monitor,
		Maximize
	} from "lucide-svelte";
	import { toast } from "$lib/stores/toasts.svelte";
	import { settings } from "$lib/stores/settings.svelte";
	import { open } from "@tauri-apps/plugin-dialog";
	import { convertFileSrc } from "@tauri-apps/api/core";
	import { getIconSrc } from "$lib/utils/icons";
	import { loadersVersions } from "$lib/api/launch";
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
		return availableLoaderVersions.filter((item) => {
			if (loaderVersionFilter === "stable" && !item.stable) return false;
			if (q && !item.id.toLowerCase().includes(q)) return false;
			return true;
		});
	});
	const stableLoaderCount = $derived(availableLoaderVersions.filter((item) => item.stable).length);
	let newIcon = $state("grass_block");
	let iconCustomized = $state(false);
	let showIconPicker = $state(false);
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
	const iconPresets = $derived([
		{ id: "grass_block", label: uiText("ui.5ceea7c54da592b2"), src: "/grass_block.png" },
		{ id: "modpack_fo", label: uiText("ui.91ad8c25ff27e75e"), src: "/modpack_fo_icon.png" },
		{ id: "modpack_better_mc", label: uiText("ui.0ac0494022a49a66"), src: "/modpack_bmc_icon.webp" },
		{ id: "modpack_cobblemon", label: uiText("ui.7f1c6e0fb0701436"), src: "/modpack_cobblemon_icon.png" },
		{ id: "logo", label: uiText("ui.3e3da60bcc8c4452"), src: "/logo.png" },
		{ id: "grass_head", label: "Steve", src: "/grass_head.png" }
	]);
	async function handleCustomIconUpload() {
		try {
			const file = await open({
				title: uiText("ui.d59c8a2192bc82cd"),
				multiple: false,
				filters: [{ name: "Imagens", extensions: ["png", "jpg", "jpeg", "webp"] }]
			});
			if (file && typeof file === "string") {
				newIcon = convertFileSrc(file);
				iconCustomized = true;
				showIconPicker = false;
			}
		} catch (e) {
			toast(uiText("ui.30db10065a2fd909") + String(e), "error");
		}
	}
	function handleRandomizeIcon() {
		const list = ["grass_block", "modpack_fo", "modpack_better_mc", "modpack_cobblemon", "logo", "grass_head"];
		const currentIdx = list.indexOf(newIcon);
		const nextIdx = (currentIdx + 1 + Math.floor(Math.random() * (list.length - 1))) % list.length;
		newIcon = list[nextIdx];
		iconCustomized = true;
	}
	async function chooseJavaPath() {
		try {
			const path = await open({ title: "Selecionar Java", multiple: false });
			if (typeof path === "string") customJavaPath = path;
		} catch (error) {
			toast(`Não foi possível selecionar o Java: ${String(error)}`, "error");
		}
	}
	async function chooseGameDirectory() {
		try {
			const path = await open({ title: "Selecionar pasta do jogo", directory: true, multiple: false });
			if (typeof path === "string") customGameDir = path;
		} catch (error) {
			toast(`Não foi possível selecionar a pasta: ${String(error)}`, "error");
		}
	}
	const primaryLoaders = [
		{ id: "vanilla", name: "Vanilla", tag: "Oficial", logoKey: "vanilla" },
		{ id: "fabric", name: "Fabric", tag: "Leve & Rápido", logoKey: "fabric" },
		{ id: "neoforge", name: "NeoForge", tag: "Moderno", logoKey: "neoforge" },
		{ id: "forge", name: "Forge", tag: "Clássico", logoKey: "forge" },
		{ id: "quilt", name: "Quilt", tag: "Modular", logoKey: "quilt" }
	] as const;
	const legacyLoaders = [
		{ id: "legacyfabric", name: "Legacy Fabric", tag: "Versões antigas", logoKey: "fabric" },
		{ id: "babric", name: "Babric", tag: "Beta 1.7.3", logoKey: "fabric" }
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
				if (!result.versions.some((candidate) => candidate.id === selectedLoaderVersion)) {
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
		if (!isOpen || loader === "vanilla" || supportedLoader !== loader || !supportedVersions?.length) return;
		if (supportedVersions.includes(currentVersion)) return;
		const compatibleVersion = versions
			.filter((version) => supportedVersions.includes(version.id))
			.toSorted((a, b) => b.releaseTime.localeCompare(a.releaseTime))[0];
		if (!compatibleVersion) return;
		newVersion = compatibleVersion.id;
		handleVersionChange(compatibleVersion.id);
	});
	let nameCustomized = $state(false);
	function selectLoader(ldrId: string) {
		versionTouched = true;
		newLoader = ldrId;
		loaderVersionSearch = "";
		loaderVersionFilter = "all";
		if (!iconCustomized) {
			newIcon = loaderDefaultIcon(ldrId);
		}
		if (!nameCustomized) {
			const ldr = allLoaders.find((l) => l.id === ldrId);
			const ldrName = ldr?.name || "Vanilla";
			newName = ldrId === "vanilla" ? `Vanilla ${newVersion}` : `${ldrName} ${newVersion}`;
		}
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
	let versionTouched = false;
	$effect(() => {
		if (isOpen && !wasOpen) {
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
		showIconPicker = false;
		showLegacyLoaders = false;
		showAdvanced = false;
	}
	function handleClose() {
		resetForm();
		onClose?.();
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
	const selectedLoaderMeta = $derived(allLoaders.find((l) => l.id === newLoader) ?? primaryLoaders[0]);
	const maxRamGb = $derived(Math.max(8, Math.min(32, Math.floor(systemRamMb / 1024))));
</script>
{#if isOpen}
	<div
		use:portal
		class="create-backdrop fixed inset-0 z-[1000] flex min-h-dvh items-center justify-center overflow-y-auto p-4 backdrop-blur-md"
		transition:fade={{ easing: quintOut, duration: 220 }}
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
			class="create-modal relative m-auto flex w-full flex-col overflow-hidden rounded-3xl border border-fg/12 bg-bg-elevated font-sans select-none {createSuccess ? 'h-[min(70dvh,560px)] max-w-[560px]' : 'h-[min(92dvh,920px)] max-w-[1120px]'}"
			in:fade={{ easing: quintOut, duration: 220 }}
		>
			<div class="relative flex items-center justify-between gap-4 border-b border-fg/[0.08] px-6 py-4">
				<div class="flex min-w-0 items-center gap-3">
					<div class="min-w-0">
						<div class="flex items-center gap-2.5">
							<h3 class="truncate text-lg font-bold tracking-tight text-fg">
								Nova instância Java
							</h3>
						</div>
						<p class="mt-0.5 text-xs text-fg-muted">Personalize o nome, escolha o loader e selecione a versão ideal.</p>
					</div>
				</div>
				<button
					type="button"
					class="grid h-9 w-9 shrink-0 cursor-pointer place-items-center rounded-lg border border-fg/12 bg-bg-subtle/70 text-fg-muted transition-colors hover:border-fg/25 hover:bg-fg/10 hover:text-fg"
					onclick={handleClose}
					title={uiText("statusBanner.dismiss")}
					aria-label={uiText("statusBanner.dismiss")}
				>
					<X class="h-4 w-4" />
				</button>
			</div>
			<div class="create-content-grid custom-scrollbar min-h-0 flex-1 overflow-y-auto px-6 py-5" class:is-vanilla={newLoader === "vanilla"} class:is-success={createSuccess}>
				{#if createSuccess}
					<div class="create-success-screen flex min-h-full items-center justify-center py-8" role="status" aria-live="polite">
						<section class="w-full max-w-[520px] overflow-hidden rounded-2xl border border-success/20 bg-bg-subtle/85 shadow-[0_24px_70px_rgb(0_0_0/0.28)]" transition:fade={{ easing: quintOut, duration: 220 }}>
							<div class="h-1 bg-success/80"></div>
							<div class="p-6 sm:p-8">
								<div class="mb-6 flex items-center gap-4">
									<div class="relative grid h-[76px] w-[76px] shrink-0 place-items-center rounded-xl border border-fg/10 bg-bg-elevated p-2.5">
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
							<div class="create-grid-identity space-y-4">
								<div class="flex items-start gap-4">
									<button
										type="button"
										onclick={() => (showIconPicker = !showIconPicker)}
										class="group relative grid h-[108px] w-[108px] shrink-0 cursor-pointer place-items-center overflow-hidden rounded-2xl border border-fg/[0.1] bg-bg-subtle p-3 transition-colors hover:border-brand-500/60"
										title="Trocar ícone da instância"
									>
										<img
											loading="lazy"
											decoding="async"
											src={getIconSrc(newIcon)}
											alt={uiText("ui.f15f8f19139853cf")}
											class="h-16 w-16 object-contain transition-transform duration-150 group-hover:scale-105"
											onerror={(e) => {
												(e.currentTarget as HTMLImageElement).src = "/grass_block.png";
											}}
										/>
									</button>
									<div class="flex flex-col gap-2">
										<button
											type="button"
											onclick={handleCustomIconUpload}
											class="inline-flex h-8 w-[140px] cursor-pointer items-center justify-center gap-2 rounded-xl border border-fg/[0.11] bg-bg-subtle px-3.5 text-xs font-semibold text-fg transition-colors hover:border-fg/[0.22] hover:bg-fg/[0.1]"
										>
											<Upload class="h-3.5 w-3.5 text-fg-muted" />
											{uiText("ui.e1d12d1a29a77b00")}
										</button>
										<button
											type="button"
											onclick={handleRandomizeIcon}
											class="inline-flex h-8 w-[140px] cursor-pointer items-center justify-center gap-2 rounded-xl border border-fg/[0.11] bg-bg-subtle px-3.5 text-xs font-semibold text-fg transition-colors hover:border-fg/[0.22] hover:bg-fg/[0.1]"
										>
											<Shuffle class="h-3.5 w-3.5 text-fg-muted" />
											{uiText("ui.b095078f355b4721")}
										</button>
										<button
											type="button"
											onclick={() => (showIconPicker = !showIconPicker)}
											aria-expanded={showIconPicker}
											class="inline-flex h-8 w-[140px] cursor-pointer items-center justify-center gap-2 rounded-md border px-3.5 text-xs font-semibold transition-colors {showIconPicker
												? 'border-brand-500 bg-brand-500/[0.16] text-brand-400'
												: 'border-fg/[0.11] bg-bg-subtle text-fg hover:border-fg/[0.22] hover:bg-fg/[0.1]'}"
										>
											<Palette class="h-3.5 w-3.5 {showIconPicker ? 'text-brand-400' : 'text-fg-muted'}" />
											Personalizar
										</button>
									</div>
								</div>
								{#if showIconPicker}
									<div
										class="rounded-2xl border border-fg/[0.08] bg-bg-subtle/60 p-3"
										transition:slide={{ easing: quintOut, duration: 180 }}
									>
										<span class="mb-2 block text-xs font-semibold text-fg-muted">
											{uiText("ui.3b640f8f1bd94d4b")}
										</span>
										<div class="flex flex-wrap items-center gap-2">
											{#each iconPresets as ip}
												<button
													type="button"
													onclick={() => {
														newIcon = ip.id;
														iconCustomized = true;
														showIconPicker = false;
													}}
													class="grid h-11 w-11 cursor-pointer place-items-center rounded-xl border p-1.5 transition-all {newIcon === ip.id
														? 'border-brand-500 bg-brand-500/[0.16]'
														: 'border-fg/[0.1] bg-bg-elevated hover:border-fg/[0.25]'}"
													title={ip.label}
												>
													<img
														loading="lazy"
														decoding="async"
														src={ip.src}
														alt={ip.label}
														class="h-7 w-7 object-contain [image-rendering:pixelated]"
													/>
												</button>
											{/each}
										</div>
									</div>
								{/if}
								<div>
									<label for="instance-name" class="mb-1.5 block text-[13.5px] font-bold text-fg">
										{uiText("instances.sortName")}
									</label>
									<input
										id="instance-name"
										type="text"
										bind:value={newName}
										oninput={() => (nameCustomized = true)}
										class="h-10 w-full rounded-xl border border-fg/[0.1] bg-bg-subtle px-3.5 text-sm font-medium text-fg outline-none placeholder:text-fg-subtle transition-colors focus:border-brand-500/75"
										placeholder={uiText("ui.9169b7ddb239cac2")}
									/>
								</div>
							</div>
							<div class="create-grid-loader space-y-2.5">
								<div class="flex items-center justify-between gap-2">
									<span class="text-[13.5px] font-bold text-fg">
										{uiText("instances.loader")}
									</span>
									<button
										type="button"
										onclick={() => (showLegacyLoaders = !showLegacyLoaders)}
										class="inline-flex cursor-pointer items-center gap-1 rounded-lg px-2 py-1 text-[11px] font-semibold text-fg-subtle transition-colors hover:bg-fg/[0.06] hover:text-fg"
									>
										<Wrench class="h-3 w-3" />
										{showLegacyLoaders ? "Ocultar legados" : "Loaders legados"}
										{#if showLegacyLoaders}
											<ChevronUp class="h-3 w-3" />
										{:else}
											<ChevronDown class="h-3 w-3" />
										{/if}
									</button>
								</div>
								<div class="loader-choice-grid">
									{#each primaryLoaders as ldr, index}
										{@const isSelected = newLoader === ldr.id}
										<button
											type="button"
											onclick={() => selectLoader(ldr.id)}
											aria-pressed={isSelected}
											class:col-span-2={index === primaryLoaders.length - 1}
											class="relative flex min-h-[60px] cursor-pointer items-center gap-3 rounded-lg border px-3 py-2.5 text-left transition-colors {isSelected
													? 'border-brand-500 bg-brand-500 text-brand-foreground'
												: 'border-fg/[0.1] bg-bg-subtle text-fg hover:border-fg/[0.22] hover:bg-fg/[0.04]'}"
										>
											<LoaderLogo loader={ldr.logoKey} size={20} />
											<span class="min-w-0 flex-1">
												<span class="block truncate text-[13px] font-semibold">{ldr.name}</span>
												<span class="mt-0.5 block truncate text-[10px] {isSelected ? 'text-brand-foreground/70' : 'text-fg-subtle'}">{ldr.tag}</span>
											</span>
											{#if isSelected}
												<Check class="h-4 w-4 shrink-0 stroke-[2.75] text-brand-foreground" />
											{/if}
										</button>
									{/each}
								</div>
								{#if showLegacyLoaders || newLoader === "legacyfabric" || newLoader === "babric"}
									<div
										class="loader-choice-grid pt-0.5"
										transition:slide={{ easing: quintOut, duration: 160 }}
									>
										{#each legacyLoaders as ldr}
											{@const isSelected = newLoader === ldr.id}
											<button
												type="button"
												onclick={() => selectLoader(ldr.id)}
												aria-pressed={isSelected}
												class="relative flex min-h-[60px] cursor-pointer items-center gap-3 rounded-lg border px-3 py-2.5 text-left text-fg transition-colors {isSelected
													? 'border-brand-500 bg-brand-500 text-brand-foreground'
													: 'border-fg/[0.1] bg-bg-subtle hover:border-fg/[0.22] hover:bg-fg/[0.04]'}"
											>
												<LoaderLogo loader={ldr.logoKey} size={20} />
												<span class="min-w-0 flex-1 text-left">
													<span class="block truncate text-[13px] font-semibold">{ldr.name}</span>
													<span class="mt-0.5 block truncate text-[10px] {isSelected ? 'text-brand-foreground/70' : 'text-fg-subtle'}">{ldr.tag}</span>
												</span>
												{#if isSelected}
													<Check class="h-4 w-4 shrink-0 stroke-[2.75] text-brand-foreground" />
												{/if}
											</button>
										{/each}
									</div>
								{/if}
							</div>
						</div>
						<div class="create-grid-advanced rounded-lg border border-fg/12 bg-bg-subtle/45">
							<button
								type="button"
								onclick={() => (showAdvanced = !showAdvanced)}
								aria-expanded={showAdvanced}
								aria-controls="instance-advanced-options"
								class="flex w-full cursor-pointer items-center justify-between px-4 py-3 text-left text-xs font-semibold text-fg-muted transition-colors hover:bg-fg/[0.03] hover:text-fg"
							>
								<span class="flex items-center gap-2">
									<Sliders class="h-3.5 w-3.5 text-brand-400" />
									<span>{uiText("ui.50889396f5bb48f1")}</span>
								</span>
								{#if showAdvanced}
									<ChevronUp class="h-4 w-4" />
								{:else}
									<ChevronDown class="h-4 w-4" />
								{/if}
							</button>
							{#if showAdvanced}
								<div
									id="instance-advanced-options"
									role="region"
									aria-label={uiText("ui.50889396f5bb48f1")}
									class="advanced-fields grid grid-cols-1 gap-4 border-t border-fg/10 px-4 py-4"
									transition:slide={{ easing: quintOut, duration: 200 }}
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
											<span><span class="block text-xs font-semibold text-fg">Otimização automática</span><span class="mt-0.5 block text-[10px] leading-4 text-fg-subtle">Aplica ajustes seguros para a inicialização.</span></span>
										</label>
										<label class="flex cursor-pointer items-start gap-2.5 rounded-md border border-fg/10 bg-bg-elevated/70 px-3 py-2.5">
											<input type="checkbox" bind:checked={newUseVulkan} class="mt-0.5 h-4 w-4 accent-[rgb(var(--brand-500))]" />
											<span><span class="block text-xs font-semibold text-fg">Vulkan / Zink</span><span class="mt-0.5 block text-[10px] leading-4 text-fg-subtle">Usa a camada Vulkan, quando disponível.</span></span>
										</label>
									</div>
									<div class="space-y-2 rounded-md border border-fg/10 bg-bg-elevated/70 p-3">
										<div class="flex items-center gap-2 text-xs font-semibold text-fg"><Monitor class="h-3.5 w-3.5 text-brand-400" />Resolução do jogo</div>
										<div class="grid grid-cols-[1fr_auto_1fr] items-center gap-2">
											<input aria-label="Largura da resolução" type="number" min="640" max="7680" step="1" bind:value={customResW} class="h-9 min-w-0 border border-fg/12 bg-bg px-2.5 font-mono text-xs text-fg outline-none focus:border-brand-400" />
											<span class="text-fg-subtle">×</span>
											<input aria-label="Altura da resolução" type="number" min="480" max="4320" step="1" bind:value={customResH} class="h-9 min-w-0 border border-fg/12 bg-bg px-2.5 font-mono text-xs text-fg outline-none focus:border-brand-400" />
										</div>
										<label class="flex cursor-pointer items-center gap-2 text-xs text-fg-muted"><input type="checkbox" bind:checked={customFullscreen} class="h-4 w-4 accent-[rgb(var(--brand-500))]" /><Maximize class="h-3.5 w-3.5" />Iniciar em tela cheia</label>
									</div>
									<label class="block space-y-1.5">
										<span class="block text-[11px] font-semibold text-fg-muted">Java personalizado</span>
										<span class="flex gap-1.5"><input aria-label="Caminho do Java" type="text" bind:value={customJavaPath} placeholder="Automático" class="h-9 min-w-0 flex-1 border border-fg/12 bg-bg px-2.5 font-mono text-[11px] text-fg outline-none placeholder:text-fg-subtle focus:border-brand-400" /><button type="button" class="grid h-9 w-9 shrink-0 place-items-center border border-fg/12 bg-bg-elevated text-fg-muted transition-colors hover:border-brand-400 hover:text-brand-300" onclick={chooseJavaPath} aria-label="Procurar Java"><FolderOpen class="h-4 w-4" /></button></span>
									</label>
									<label class="block space-y-1.5">
										<span class="block text-[11px] font-semibold text-fg-muted">Argumentos JVM extras</span>
										<input type="text" bind:value={customJvmArgs} placeholder="Ex.: -XX:+UseG1GC" class="h-9 w-full border border-fg/12 bg-bg px-2.5 font-mono text-[11px] text-fg outline-none placeholder:text-fg-subtle focus:border-brand-400" />
									</label>
									<label class="block space-y-1.5">
										<span class="block text-[11px] font-semibold text-fg-muted">Pasta do jogo personalizada</span>
										<span class="flex gap-1.5"><input aria-label="Pasta do jogo" type="text" bind:value={customGameDir} placeholder="Padrão da instância" class="h-9 min-w-0 flex-1 border border-fg/12 bg-bg px-2.5 font-mono text-[11px] text-fg outline-none placeholder:text-fg-subtle focus:border-brand-400" /><button type="button" class="grid h-9 w-9 shrink-0 place-items-center border border-fg/12 bg-bg-elevated text-fg-muted transition-colors hover:border-brand-400 hover:text-brand-300" onclick={chooseGameDirectory} aria-label="Procurar pasta"><FolderOpen class="h-4 w-4" /></button></span>
									</label>
									{#if ["fabric", "quilt", "neoforge"].includes(newLoader)}
										<label class="flex cursor-pointer items-center justify-between gap-3 rounded-md border border-fg/10 bg-bg-elevated/70 px-3.5 py-2.5">
											<div>
												<span class="block text-xs font-semibold text-fg">Instalar Pacote de FPS (Sodium / Lithium / FerriteCore)</span>
												<span class="mt-0.5 block text-[11px] text-fg-subtle">
													Instala os mods de desempenho compatíveis com esta versão.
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
						<div class="create-grid-version space-y-1.5">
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
									<span>{versions.length ? "Não foi possível atualizar as versões. A lista salva continua disponível." : "Não foi possível carregar as versões. Confira a conexão e tente novamente."}</span>
									{#if onRetryVersions}
										<button type="button" class="shrink-0 font-semibold text-warning hover:text-fg disabled:opacity-50" disabled={versionsLoading} onclick={onRetryVersions}>Tentar novamente</button>
									{/if}
								</div>
							{:else if !versionsLoading && versions.length === 0}
								<p class="rounded-md border border-danger/25 bg-danger/10 px-3.5 py-3 text-xs text-danger" role="alert">Nenhuma versão válida foi recebida. Tente atualizar o catálogo antes de criar a instância.</p>
							{/if}
						</div>
						{#if newLoader !== "vanilla"}
							<div class="create-grid-loader-versions space-y-3 rounded-lg border border-fg/12 bg-bg-subtle/50 p-4">
								<div class="flex flex-wrap items-center justify-between gap-2">
									<span class="inline-flex items-center gap-2 text-[11px] font-bold uppercase tracking-[0.12em] text-fg-muted">
										<LoaderLogo loader={selectedLoaderMeta.logoKey} size={16} />
										{uiText("instances.loaderVersion")} ({selectedLoaderMeta.name})
										{#if availableLoaderVersions.length > 0}
										<span class="rounded-sm bg-fg/10 px-1.5 py-0.5 font-mono text-[10px] text-fg-muted">{availableLoaderVersions.length}</span>
										{/if}
									</span>
									{#if loaderVersionsLoading}
										<span class="text-[11px] text-brand-300">{uiText("ui.39928af4a13cacba")}</span>
									{:else if selectedLoaderVersion}
										<span class="rounded-sm border border-brand-400/35 bg-brand-500/12 px-2 py-0.5 font-mono text-[11px] font-semibold text-brand-300">
											{selectedLoaderVersion}
										</span>
									{/if}
								</div>
								{#if availableLoaderVersions.length > 0}
									<div class="flex flex-wrap items-center gap-2">
										<input
											type="search"
											bind:value={loaderVersionSearch}
											aria-label={`Buscar versão do ${selectedLoaderMeta.name}`}
											placeholder={`Filtrar versões do ${selectedLoaderMeta.name}...`}
											class="h-9 min-w-[160px] flex-1 rounded-sm border border-fg/12 bg-bg/80 px-3 text-xs text-fg outline-none placeholder:text-fg-subtle focus:border-brand-400"
										/>
										<div class="inline-flex gap-1 rounded-sm border border-fg/12 bg-bg/70 p-0.5">
											<button
												type="button"
												onclick={() => (loaderVersionFilter = "all")}
												aria-pressed={loaderVersionFilter === "all"}
												class="cursor-pointer rounded-xs px-2.5 py-1.5 text-[11px] font-semibold transition-colors {loaderVersionFilter === 'all' ? 'bg-brand-500 text-brand-foreground' : 'text-fg-muted hover:bg-fg/[0.05] hover:text-fg'}"
											>
												Todas ({availableLoaderVersions.length})
											</button>
											{#if stableLoaderCount > 0}
												<button
													type="button"
													onclick={() => (loaderVersionFilter = "stable")}
													aria-pressed={loaderVersionFilter === "stable"}
													class="cursor-pointer rounded-xs px-2.5 py-1.5 text-[11px] font-semibold transition-colors {loaderVersionFilter === 'stable' ? 'bg-brand-500 text-brand-foreground' : 'text-fg-muted hover:bg-fg/[0.05] hover:text-fg'}"
												>
													Estáveis ({stableLoaderCount})
												</button>
											{/if}
										</div>
									</div>
									<div
										role="listbox"
										aria-label={`Versões disponíveis do ${selectedLoaderMeta.name}`}
									class="custom-scrollbar grid h-0 min-h-0 max-h-none flex-[1_1_0%] grid-cols-2 gap-1.5 overflow-y-auto rounded-md border border-fg/10 bg-bg/60 p-2 sm:grid-cols-3"
									>
										{#each filteredLoaderVersions as lv (lv.id)}
											{@const isPicked = selectedLoaderVersion === lv.id}
											<button
												type="button"
												role="option"
												aria-selected={isPicked}
												onclick={() => (selectedLoaderVersion = lv.id)}
												class="flex cursor-pointer items-center justify-between gap-2 rounded-sm border px-2.5 py-2 text-left text-xs transition-all {isPicked
													? 'border-brand-400/75 bg-brand-500/16 font-bold text-fg'
													: 'border-fg/[0.08] bg-bg-elevated/70 text-fg-muted hover:border-fg/25 hover:text-fg'}"
											>
												<span class="min-w-0 flex-1 truncate font-mono text-[11.5px]">{lv.id}</span>
												{#if isPicked}
													<Check class="h-3.5 w-3.5 shrink-0 text-brand-400 stroke-[3]" />
												{/if}
											</button>
										{:else}
											<p class="col-span-full py-4 text-center text-xs text-fg-muted">Nenhuma versão encontrada para "{loaderVersionSearch}".</p>
										{/each}
									</div>
							{:else}
								<div class="flex min-h-[160px] flex-1 items-center justify-center gap-2 rounded-lg border border-dashed border-fg/10 bg-bg/30 px-4 text-center text-xs text-fg-muted">
									{#if loaderVersionsLoading}
										<div class="h-4 w-4 animate-spin rounded-full border-2 border-brand-400 border-t-transparent"></div>
										<span>{uiText("ui.39928af4a13cacba")}</span>
									{:else}
										<span>Nenhuma versão de loader encontrada para {newVersion}.</span>
									{/if}
								</div>
								{/if}
								{#if loaderVersionError}
									<div class="flex items-center justify-between gap-2 rounded-lg border border-danger/30 bg-danger/10 px-3 py-2 text-xs text-danger" role="alert">
										<span>{loaderVersionError}</span>
										<button
											type="button"
											class={launcherButton({ variant: "secondary", size: "sm" })}
											onclick={() => loaderRetry++}
										>
											{uiText("loaderCompatibility.retry")}
										</button>
									</div>
								{/if}
								{#if loaderCompatibilityMessage}
									<div role="status" class="space-y-2.5 rounded-lg border border-warning/30 bg-warning/10 p-3">
										<p class="text-xs leading-relaxed text-fg">{loaderCompatibilityMessage}</p>
										{#if compatibleGameVersions.length && supportedGameVersions}
											<div class="flex flex-wrap items-center gap-1.5">
												<span class="text-[11px] text-fg-muted">{uiText("loaderCompatibility.chooseVersion")}</span>
												{#each compatibleGameVersions.slice(0, 3) as version}
													<button
														type="button"
														class="cursor-pointer rounded-full border border-fg/15 bg-bg-elevated px-2.5 py-1 font-mono text-xs font-semibold text-fg hover:border-brand-400"
														onclick={() => {
															newVersion = version.id;
															handleVersionChange(version.id);
														}}
													>
														{version.id}
													</button>
												{/each}
											</div>
										{/if}
									</div>
								{/if}
							</div>
						{/if}
				{/if}
				{#if lastError}
					<div class="create-grid-error flex items-center justify-between gap-3 rounded-lg border border-danger/30 bg-danger/10 px-4 py-2.5 text-xs font-semibold text-danger">
						<div class="flex items-center gap-2">
							<AlertTriangle class="h-4 w-4 shrink-0" />
							<span>{lastError}</span>
						</div>
						<button
							type="button"
							class="grid h-7 w-7 shrink-0 cursor-pointer place-items-center rounded-full hover:bg-danger/15"
							onclick={() => (lastError = null)}
						>
							<X class="h-3.5 w-3.5" />
						</button>
					</div>
				{/if}
			</div>
			{#if !createSuccess}
				<div class="flex flex-wrap items-center justify-between gap-3 border-t border-fg/10 bg-bg-subtle/60 px-6 py-4">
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
							disabled={creating ||
								versionsLoading ||
								!newVersion ||
								!newName.trim() ||
								(newLoader !== "vanilla" && (loaderVersionsLoading || availableLoaderVersions.length === 0))}
							onclick={handleCreate}
							class={launcherButton({ variant: "primary", size: "md", class: "px-5 shadow-[0_6px_20px_rgb(var(--brand-500)/0.28)]" })}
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
	</div>
{/if}
<style>
	.create-modal {
		--bg: 18 20 20;
		--bg-frame: 23 25 25;
		--bg-canvas: 16 17 17;
		--bg-elevated: 29 31 31;
		--bg-subtle: 36 39 39;
		--bg-overlay: 8 9 9;
		--fg: 239 240 236;
		--fg-muted: 174 178 171;
		--fg-subtle: 130 135 126;
		--border: 68 72 70;
		--border-strong: 96 100 97;
		--brand-50: 255 249 230;
		--brand-100: 255 240 194;
		--brand-200: 255 224 148;
		--brand-300: 255 207 105;
		--brand-400: 255 192 77;
		--brand-500: 229 164 54;
		--brand-600: 198 136 33;
		--brand-700: 158 103 20;
		--brand-foreground: 16 17 15;
		--brand-action: 229 164 54;
		--surface-shine: 255 255 255;
		color-scheme: dark;
		font-family: inherit;
		background: linear-gradient(145deg, rgb(var(--bg-frame)), rgb(var(--bg-elevated)) 55%, rgb(var(--bg-frame)));
		border-color: rgb(var(--border) / 0.78);
		border-radius: 1.5rem;
		box-shadow: 0 28px 90px rgb(0 0 0 / 0.52), 0 0 0 1px rgb(var(--surface-shine) / 0.035);
	}
	.create-modal :global(input:not([type="range"]):not([type="checkbox"])) {
		border-radius: 0.375rem;
	}
	.create-backdrop {
		--bg-overlay: 8 9 8;
		background: rgb(var(--bg-overlay) / 0.9);
	}
	.create-content-grid {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		align-content: start;
		gap: 1rem;
	}
	.create-content-grid.is-success {
		grid-template-columns: minmax(0, 1fr);
	}
	.create-grid-setup {
		display: flex;
		min-width: 0;
		flex-direction: column;
		gap: 1rem;
	}
	.loader-choice-grid {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: 0.5rem;
	}
	.create-grid-loader-versions {
		align-self: stretch;
		display: flex;
		flex-direction: column;
		min-height: 0;
	}
	.create-grid-loader-versions [role="listbox"] {
		flex: 1 1 0%;
		height: 0;
		min-height: 0;
		max-height: none;
	}
	.create-grid-identity,
	.create-grid-loader,
	.create-grid-version,
	.create-grid-loader-versions,
	.create-grid-advanced,
	.create-grid-error {
		min-width: 0;
	}
	@media (min-width: 900px) {
		.create-content-grid { grid-template-columns: minmax(300px, 0.88fr) minmax(0, 1.12fr); grid-template-areas: "setup version" "advanced loaderVersions" "error error"; align-items: stretch; gap: 1rem 1.25rem; }
		.create-grid-setup { grid-area: setup; }
		.create-grid-setup,
		.create-grid-version { align-self: start; }
		.create-grid-version { grid-area: version; }
		.create-grid-advanced { grid-area: advanced; }
		.create-grid-loader-versions { grid-area: loaderVersions; }
		.create-grid-error { grid-area: error; }
		.create-content-grid.is-vanilla { grid-template-areas: "setup version" "advanced advanced" "error error"; }
		.create-content-grid.is-vanilla .advanced-fields { grid-template-columns: repeat(2, minmax(0, 1fr)); }
		.create-content-grid.is-vanilla .advanced-fields > :nth-child(-n + 2) { grid-column: 1 / -1; }
	}
	.loader-card:hover {
		translate: 0 -1px;
	}
	.instance-icon-pedestal {
		background: rgb(var(--bg-subtle));
		box-shadow: none;
	}
	:global(html.no-ui-motion) .loader-card,
	:global(html.no-anim) .loader-card {
		transition: none;
		translate: none;
	}
	@media (prefers-reduced-motion: reduce) {
		:global(html:not(.force-ui-motion)) .loader-card {
			transition: none;
			translate: none;
		}
	}
</style>
