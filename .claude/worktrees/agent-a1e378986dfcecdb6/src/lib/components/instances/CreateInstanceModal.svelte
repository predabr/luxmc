<script lang="ts">
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { untrack } from "svelte";
	import { button as launcherButton } from "$lib/components/ui/button";
	import { quintOut } from "svelte/easing";
	import { fade, slide } from "svelte/transition";
	import { focusTrap } from "$lib/utils/focusTrap";
	import FilterableVersionSelect from "$lib/components/ui/FilterableVersionSelect.svelte";
	import LoaderLogo from "$lib/components/mods/LoaderLogo.svelte";
	import BedrockSetup from "./BedrockSetup.svelte";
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
		ArrowLeft,
		ArrowRight,
		Users,
		Wrench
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
		systemRamMb = 8192,
		onCreate
	}: Props = $props();

	let newName = $state("Vanilla");
	let edition = $state<"java" | "bedrock" | null>(null);
	$effect(() => {
		if (!isOpen) edition = null;
	});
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
			setTimeout(() => handleClose(), 1200);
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
		class="fixed inset-0 z-50 flex items-center justify-center overflow-y-auto bg-bg-overlay/85 p-4 backdrop-blur-md"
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
			class="create-modal relative my-auto flex max-h-[92vh] w-full max-w-[700px] flex-col overflow-hidden rounded-lg border border-fg/12 bg-bg-elevated font-sans shadow-elevated select-none"
			in:fade={{ easing: quintOut, duration: 220 }}
		>
			<div class="relative flex items-center justify-between gap-4 border-b border-fg/[0.08] px-6 py-4">
				<div class="flex min-w-0 items-center gap-3">
					{#if edition !== null}
						<button
							type="button"
							onclick={() => (edition = null)}
							class="grid h-9 w-9 shrink-0 cursor-pointer place-items-center rounded-sm border border-fg/12 bg-bg-subtle/80 text-fg-muted transition-colors hover:border-fg/25 hover:text-fg"
							title="Escolher edição"
							aria-label="Voltar para escolha de edição"
						>
							<ArrowLeft class="h-4 w-4" />
						</button>
					{/if}
					<div class="min-w-0">
						<div class="flex items-center gap-2.5">
							<h3 class="truncate text-lg font-bold tracking-tight text-fg">
								{#if edition === "java"}
									Nova instância Java
								{:else if edition === "bedrock"}
									Nova instância Bedrock
								{:else}
									{uiText("mods.createInstance")}
								{/if}
							</h3>
							<span class="rounded-xs border border-brand-400/30 bg-brand-500/12 px-2 py-0.5 text-[10px] font-bold uppercase tracking-[0.12em] text-brand-300">
								{edition === null ? "Etapa 1/2" : "Etapa 2/2"}
							</span>
						</div>
						<p class="mt-0.5 text-xs text-fg-muted">
							{#if edition === null}
								Escolha qual edição do Minecraft você quer adicionar à sua biblioteca.
							{:else if edition === "java"}
								Personalize o nome, escolha o loader e selecione a versão ideal.
							{:else}
								Gerencie versões do Minecraft Bedrock direto pelo Luxmc.
							{/if}
						</p>
					</div>
				</div>

				<button
					type="button"
					class="grid h-9 w-9 shrink-0 cursor-pointer place-items-center rounded-sm border border-fg/12 bg-bg-subtle/70 text-fg-muted transition-colors hover:border-fg/25 hover:bg-fg/10 hover:text-fg"
					onclick={handleClose}
					title={uiText("statusBanner.dismiss")}
					aria-label={uiText("statusBanner.dismiss")}
				>
					<X class="h-4 w-4" />
				</button>
			</div>

			<div class="custom-scrollbar flex-1 space-y-5 overflow-y-auto px-6 py-5">
				{#if edition === null}
					<div class="grid gap-4 sm:grid-cols-2">
						<button type="button" class="edition-card edition-java group" onclick={() => (edition = "java")}>
							<div class="flex items-start justify-between gap-3">
								<div class="edition-emblem edition-emblem-java">
									<img
										src="/grass_block.png"
										alt="Minecraft Java Edition"
										width="54"
										height="54"
										class="h-[54px] w-[54px] object-contain [image-rendering:pixelated] drop-shadow-[0_6px_14px_rgba(0,0,0,0.45)]"
									/>
								</div>
								<span class="inline-flex items-center gap-1.5 rounded-xs border border-success/35 bg-success/10 px-2.5 py-1 text-[10px] font-bold uppercase tracking-wider text-success">
									<Sparkles class="h-3 w-3" />
									Mais usado
								</span>
							</div>

							<div class="mt-7 flex-1">
								<strong class="block text-xl font-bold tracking-tight text-fg">Java Edition</strong>
								<p class="mt-2 text-xs leading-relaxed text-fg-muted">
									Experiência completa para mods, modpacks, shaders e servidores comunitários.
								</p>
							</div>

							<div class="edition-cta edition-cta-java mt-7">
								<span>Configurar Java</span>
								<ArrowRight class="h-4 w-4 transition-transform duration-200 group-hover:translate-x-1" />
							</div>
						</button>

						<button type="button" class="edition-card edition-bedrock group" onclick={() => (edition = "bedrock")}>
							<div class="flex items-start justify-between gap-3">
								<div class="edition-emblem edition-emblem-bedrock">
									<img
										src="/bedrock_block.png"
										alt="Minecraft Bedrock Edition"
										width="54"
										height="54"
										class="h-[54px] w-[54px] object-contain [image-rendering:pixelated] drop-shadow-[0_6px_14px_rgba(0,0,0,0.45)]"
									/>
								</div>
								<span class="inline-flex items-center gap-1.5 rounded-xs border border-info/35 bg-info/10 px-2.5 py-1 text-[10px] font-bold uppercase tracking-wider text-info">
									<Users class="h-3 w-3" />
									Cross-play
								</span>
							</div>

							<div class="mt-7 flex-1">
								<strong class="block text-xl font-bold tracking-tight text-fg">Bedrock Edition</strong>
								<p class="mt-2 text-xs leading-relaxed text-fg-muted">
									Jogue no Windows com controle, add-ons e amigos de console ou celular.
								</p>
							</div>

							<div class="edition-cta edition-cta-bedrock mt-7">
								<span>Configurar Bedrock</span>
								<ArrowRight class="h-4 w-4 transition-transform duration-200 group-hover:translate-x-1" />
							</div>
						</button>
					</div>
				{:else if edition === "bedrock"}
					<BedrockSetup onCreated={handleClose} />
				{:else if createSuccess}
					<div class="flex items-center gap-3 rounded-md border border-success/30 bg-success/10 p-5 text-sm font-bold text-success">
						<span class="grid h-8 w-8 shrink-0 place-items-center rounded-sm bg-success/20">
							<Check class="h-5 w-5" />
						</span>
						<span>{uiText("ui.c14dce9ce6cc09c2")}{newName}{uiText("ui.f9fbbf8636c544e7")}</span>
					</div>
				{:else}
					<div class="rounded-md border border-fg/12 bg-bg-subtle/55 p-4">
						<div class="flex flex-col gap-4 sm:flex-row sm:items-center">
							<button
								type="button"
								onclick={() => (showIconPicker = !showIconPicker)}
								class="instance-icon-pedestal group relative grid h-[84px] w-[84px] shrink-0 cursor-pointer place-items-center overflow-hidden rounded-sm border border-fg/[0.1] p-3 transition-all hover:border-brand-400/55"
								title="Trocar ícone da instância"
							>
								<img
									loading="lazy"
									decoding="async"
									src={getIconSrc(newIcon)}
									alt={uiText("ui.f15f8f19139853cf")}
									class="h-12 w-12 object-contain drop-shadow-[0_6px_12px_rgba(0,0,0,0.45)] transition-transform duration-200 group-hover:scale-105"
									onerror={(e) => {
										(e.currentTarget as HTMLImageElement).src = "/grass_block.png";
									}}
								/>
								<span class="absolute inset-x-0 bottom-0 bg-bg-overlay/85 py-0.5 text-center text-[9px] font-bold uppercase tracking-wider text-fg opacity-0 transition-opacity group-hover:opacity-100">
									Ícone
								</span>
							</button>

							<div class="min-w-0 flex-1 space-y-2.5">
								<div>
									<label for="instance-name" class="mb-1 block text-[11px] font-bold uppercase tracking-[0.12em] text-fg-muted">
										{uiText("instances.sortName")}
									</label>
									<input
										id="instance-name"
										type="text"
										bind:value={newName}
										oninput={() => (nameCustomized = true)}
										class="h-10 w-full rounded-sm border border-fg/14 bg-bg/80 px-3.5 text-sm font-semibold text-fg outline-none placeholder:text-fg-subtle transition-colors focus:border-brand-400/75 focus:bg-bg"
										placeholder={uiText("ui.9169b7ddb239cac2")}
									/>
								</div>

								<div class="flex flex-wrap items-center gap-1.5">
									<button
										type="button"
										onclick={handleCustomIconUpload}
										class="inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-xs border border-fg/12 bg-bg-elevated/85 px-2.5 text-[11px] font-semibold text-fg-muted transition-colors hover:border-fg/25 hover:text-fg"
									>
										<Upload class="h-3 w-3 text-brand-400" />
										{uiText("ui.e1d12d1a29a77b00")}
									</button>
									<button
										type="button"
										onclick={handleRandomizeIcon}
										class="inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-xs border border-fg/12 bg-bg-elevated/85 px-2.5 text-[11px] font-semibold text-fg-muted transition-colors hover:border-fg/25 hover:text-fg"
									>
										<Shuffle class="h-3 w-3 text-brand-400" />
										{uiText("ui.b095078f355b4721")}
									</button>
									<button
										type="button"
										onclick={() => (showIconPicker = !showIconPicker)}
										aria-expanded={showIconPicker}
										class="inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-xs border px-2.5 text-[11px] font-semibold transition-colors {showIconPicker
											? 'border-brand-400/60 bg-brand-500/15 text-brand-300'
											: 'border-fg/12 bg-bg-elevated/85 text-fg-muted hover:border-fg/25 hover:text-fg'}"
									>
										<Palette class="h-3 w-3" />
										Galeria
									</button>
								</div>
							</div>
						</div>

						{#if showIconPicker}
							<div
								class="mt-3.5 border-t border-fg/10 pt-3"
								transition:slide={{ easing: quintOut, duration: 200 }}
							>
								<span class="mb-2 block text-[10px] font-bold uppercase tracking-[0.12em] text-fg-subtle">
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
											class="grid h-11 w-11 cursor-pointer place-items-center rounded-sm border p-1.5 transition-all {newIcon === ip.id
												? 'border-brand-400 bg-brand-500/15 shadow-sm'
												: 'border-fg/12 bg-bg-elevated hover:border-fg/30'}"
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
					</div>

					<div class="space-y-2.5">
						<div class="flex items-center justify-between gap-2">
							<span class="text-[11px] font-bold uppercase tracking-[0.12em] text-fg-muted">
								{uiText("instances.loader")}
							</span>
							<button
								type="button"
								onclick={() => (showLegacyLoaders = !showLegacyLoaders)}
								class="inline-flex cursor-pointer items-center gap-1 rounded-xs px-2 py-1 text-[11px] font-semibold text-fg-subtle transition-colors hover:bg-fg/5 hover:text-brand-300"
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

						<div class="grid grid-cols-2 gap-2.5 sm:grid-cols-5">
							{#each primaryLoaders as ldr}
								{@const isSelected = newLoader === ldr.id}
								<button
									type="button"
									onclick={() => selectLoader(ldr.id)}
									aria-pressed={isSelected}
									class="loader-card group relative flex cursor-pointer flex-col items-start justify-between rounded-sm border p-3 text-left transition-all {isSelected
										? 'border-brand-400/80 bg-brand-500/16 shadow-[inset_0_1px_0_rgb(var(--brand-300)/0.25),0_6px_18px_rgb(var(--brand-500)/0.14)]'
										: 'border-fg/12 bg-bg-subtle/60 hover:border-fg/25 hover:bg-bg-subtle'}"
								>
									<div class="flex w-full items-start justify-between gap-2">
										<span class="loader-logo-box grid h-10 w-10 place-items-center rounded-xs border {isSelected ? 'border-brand-400/45 bg-bg/90' : 'border-fg/10 bg-bg/70'}">
											{#if ldr.logoKey === "vanilla"}
												<img
													src="/grass_block.png"
													alt=""
													width="26"
													height="26"
													class="h-[26px] w-[26px] object-contain [image-rendering:pixelated]"
												/>
											{:else}
												<LoaderLogo loader={ldr.logoKey} size={26} />
											{/if}
										</span>
										{#if isSelected}
											<span class="grid h-5 w-5 place-items-center rounded-xs bg-brand-500 text-brand-foreground shadow-sm">
												<Check class="h-3 w-3 stroke-[3]" />
											</span>
										{/if}
									</div>
									<div class="mt-3">
										<span class="block text-xs font-bold {isSelected ? 'text-fg' : 'text-fg/90 group-hover:text-fg'}">
											{ldr.name}
										</span>
										<span class="mt-0.5 block text-[10px] {isSelected ? 'text-brand-300' : 'text-fg-subtle'}">
											{ldr.tag}
										</span>
									</div>
								</button>
							{/each}
						</div>

						{#if showLegacyLoaders || newLoader === "legacyfabric" || newLoader === "babric"}
							<div
								class="grid grid-cols-2 gap-2.5 pt-0.5"
								transition:slide={{ easing: quintOut, duration: 180 }}
							>
								{#each legacyLoaders as ldr}
									{@const isSelected = newLoader === ldr.id}
									<button
										type="button"
										onclick={() => selectLoader(ldr.id)}
										aria-pressed={isSelected}
										class="flex cursor-pointer items-center justify-between rounded-sm border px-3 py-2.5 text-left transition-all {isSelected
											? 'border-brand-400/80 bg-brand-500/16'
											: 'border-fg/12 bg-bg-subtle/45 hover:border-fg/25 hover:bg-bg-subtle/85'}"
									>
										<div class="flex items-center gap-2.5">
											<span class="grid h-8 w-8 place-items-center rounded-xs border border-fg/10 bg-bg/75 opacity-90">
												<LoaderLogo loader={ldr.logoKey} size={20} />
											</span>
											<div>
												<span class="block text-xs font-bold text-fg">{ldr.name}</span>
												<span class="block text-[10px] text-fg-subtle">{ldr.tag}</span>
											</div>
										</div>
										{#if isSelected}
											<span class="grid h-5 w-5 place-items-center rounded-xs bg-brand-500 text-brand-foreground">
												<Check class="h-3 w-3 stroke-[3]" />
											</span>
										{/if}
									</button>
								{/each}
							</div>
						{/if}
					</div>

					<div class="space-y-2">
						<span class="block text-[11px] font-bold uppercase tracking-[0.12em] text-fg-muted">
							{uiText("ui.be772845450077f0")}
						</span>
						<FilterableVersionSelect
							versions={compatibleGameVersions}
							onlySupported={supportedGameVersions !== null}
							bind:value={newVersion}
							loading={versionsLoading}
							onChange={handleVersionChange}
						/>
					</div>

					{#if newLoader !== "vanilla"}
						<div class="space-y-3 rounded-md border border-fg/12 bg-bg-subtle/50 p-4">
							<div class="flex flex-wrap items-center justify-between gap-2">
								<span class="inline-flex items-center gap-2 text-[11px] font-bold uppercase tracking-[0.12em] text-fg-muted">
									<LoaderLogo loader={selectedLoaderMeta.logoKey} size={16} />
									{uiText("instances.loaderVersion")} ({selectedLoaderMeta.name})
									{#if availableLoaderVersions.length > 0}
										<span class="rounded-xs bg-fg/10 px-1.5 py-0.5 font-mono text-[10px] text-fg-muted">{availableLoaderVersions.length}</span>
									{/if}
								</span>
								{#if loaderVersionsLoading}
									<span class="text-[11px] text-brand-300">{uiText("ui.39928af4a13cacba")}</span>
								{:else if selectedLoaderVersion}
									<span class="rounded-xs border border-brand-400/35 bg-brand-500/12 px-2 py-0.5 font-mono text-[11px] font-semibold text-brand-300">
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
											class="cursor-pointer rounded-xs px-2.5 py-1 text-[11px] font-semibold transition-colors {loaderVersionFilter === 'all' ? 'bg-brand-500 text-brand-foreground' : 'text-fg-muted hover:text-fg'}"
										>
											Todas ({availableLoaderVersions.length})
										</button>
										{#if stableLoaderCount > 0}
											<button
												type="button"
												onclick={() => (loaderVersionFilter = "stable")}
												aria-pressed={loaderVersionFilter === "stable"}
												class="cursor-pointer rounded-xs px-2.5 py-1 text-[11px] font-semibold transition-colors {loaderVersionFilter === 'stable' ? 'bg-brand-500 text-brand-foreground' : 'text-fg-muted hover:text-fg'}"
											>
												Estáveis ({stableLoaderCount})
											</button>
										{/if}
									</div>
								</div>

								<div
									role="listbox"
									aria-label={`Versões disponíveis do ${selectedLoaderMeta.name}`}
									class="custom-scrollbar grid max-h-44 grid-cols-2 gap-1.5 overflow-y-auto rounded-sm border border-fg/10 bg-bg/60 p-2 sm:grid-cols-3"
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
											{#if lv.stable}
												<span class="shrink-0 rounded-xs border border-success/30 bg-success/12 px-1.5 py-0.5 text-[9px] font-bold uppercase text-success">Estável</span>
											{/if}
											{#if isPicked}
												<Check class="h-3.5 w-3.5 shrink-0 text-brand-400 stroke-[3]" />
											{/if}
										</button>
									{:else}
										<p class="col-span-full py-4 text-center text-xs text-fg-muted">Nenhuma versão encontrada para "{loaderVersionSearch}".</p>
									{/each}
								</div>
							{/if}

							{#if loaderVersionError}
								<div class="flex items-center justify-between gap-2 rounded-sm border border-danger/30 bg-danger/10 px-3 py-2 text-xs text-danger" role="alert">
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
								<div role="status" class="space-y-2.5 rounded-sm border border-warning/30 bg-warning/10 p-3">
									<p class="text-xs leading-relaxed text-fg">{loaderCompatibilityMessage}</p>
									{#if compatibleGameVersions.length && supportedGameVersions}
										<div class="flex flex-wrap items-center gap-1.5">
											<span class="text-[11px] text-fg-muted">{uiText("loaderCompatibility.chooseVersion")}</span>
											{#each compatibleGameVersions.slice(0, 3) as version}
												<button
													type="button"
													class="cursor-pointer rounded-xs border border-fg/15 bg-bg-elevated px-2.5 py-1 font-mono text-xs font-semibold text-fg hover:border-brand-400"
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

					<div class="overflow-hidden rounded-md border border-fg/12 bg-bg-subtle/45">
						<button
							type="button"
							onclick={() => (showAdvanced = !showAdvanced)}
							class="flex w-full cursor-pointer items-center justify-between px-4 py-3 text-left text-xs font-semibold text-fg-muted transition-colors hover:bg-fg/[0.03] hover:text-fg"
						>
							<span class="flex items-center gap-2">
								<Sliders class="h-3.5 w-3.5 text-brand-400" />
								<span>{uiText("ui.50889396f5bb48f1")}</span>
								<span class="rounded-xs border border-fg/10 bg-bg-elevated px-2 py-0.5 font-mono text-[10px] text-fg-subtle">
									{selectedRamGb} GB RAM
								</span>
							</span>
							{#if showAdvanced}
								<ChevronUp class="h-4 w-4" />
							{:else}
								<ChevronDown class="h-4 w-4" />
							{/if}
						</button>

						{#if showAdvanced}
							<div
								class="space-y-4 border-t border-fg/10 px-4 py-4"
								transition:slide={{ easing: quintOut, duration: 200 }}
							>
								<div class="space-y-2">
									<div class="flex items-center justify-between text-xs">
										<span class="inline-flex items-center gap-1.5 font-semibold text-fg">
											<Cpu class="h-3.5 w-3.5 text-brand-400" />
											{uiText("ui.0b6c9817a5ae09a9")}
										</span>
										<span class="rounded-xs border border-brand-400/30 bg-brand-500/12 px-2 py-0.5 font-mono text-xs font-bold text-brand-300">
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

								<label class="flex cursor-pointer items-center justify-between gap-3 rounded-sm border border-fg/10 bg-bg-elevated/70 px-3.5 py-2.5">
									<div>
										<span class="block text-xs font-semibold text-fg">{uiText("ui.4a00b64876baefdd")}</span>
										<span class="mt-0.5 block text-[11px] text-fg-subtle">
											Flags G1GC estáveis para menos travamentos ao gerar mundos.
										</span>
									</div>
									<input
										type="checkbox"
										bind:checked={newAutoOptimize}
										class="h-4 w-4 cursor-pointer rounded accent-[rgb(var(--brand-500))]"
									/>
								</label>

								{#if ["fabric", "quilt", "neoforge"].includes(newLoader)}
									<label class="flex cursor-pointer items-center justify-between gap-3 rounded-sm border border-fg/10 bg-bg-elevated/70 px-3.5 py-2.5">
										<div>
											<span class="block text-xs font-semibold text-fg">Instalar Pacote de FPS (Sodium / Lithium / FerriteCore)</span>
											<span class="mt-0.5 block text-[11px] text-fg-subtle">
												Baixa automaticamente os mods essenciais de desempenho para esta versão.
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
					<div class="flex items-center justify-between gap-3 rounded-sm border border-danger/30 bg-danger/10 px-4 py-2.5 text-xs font-semibold text-danger">
						<div class="flex items-center gap-2">
							<AlertTriangle class="h-4 w-4 shrink-0" />
							<span>{lastError}</span>
						</div>
						<button
							type="button"
							class="grid h-7 w-7 shrink-0 cursor-pointer place-items-center rounded-xs hover:bg-danger/15"
							onclick={() => (lastError = null)}
						>
							<X class="h-3.5 w-3.5" />
						</button>
					</div>
				{/if}
			</div>

			{#if edition === "java" && !createSuccess}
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
							onclick={() => (edition = null)}
							class={launcherButton({ variant: "secondary", size: "md" })}
						>
							<ArrowLeft class="h-3.5 w-3.5" />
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
		background:
			radial-gradient(ellipse 65% 40% at 15% 0%, rgb(var(--brand-500) / 0.1), transparent 65%),
			radial-gradient(ellipse 65% 40% at 85% 100%, rgb(var(--amethyst-500) / 0.08), transparent 65%),
			rgb(var(--bg-elevated) / 0.98);
	}
	.edition-card {
		position: relative;
		display: flex;
		flex-direction: column;
		min-width: 0;
		min-height: 286px;
		padding: 22px;
		text-align: left;
		border: 1px solid rgb(var(--fg) / 0.11);
		border-radius: 14px;
		background: linear-gradient(180deg, rgb(var(--bg-subtle) / 0.62), rgb(var(--bg) / 0.52));
		cursor: pointer;
		transition:
			border-color 180ms ease,
			background-color 180ms ease,
			translate 200ms cubic-bezier(0.16, 1, 0.3, 1);
	}
	.edition-java:hover {
		translate: 0 -2px;
		border-color: rgb(var(--success) / 0.5);
		background: linear-gradient(180deg, rgb(var(--bg-subtle) / 0.85), rgb(var(--bg-subtle) / 0.55));
	}
	.edition-bedrock:hover {
		translate: 0 -2px;
		border-color: rgb(var(--info) / 0.5);
		background: linear-gradient(180deg, rgb(var(--bg-subtle) / 0.85), rgb(var(--bg-subtle) / 0.55));
	}
	.edition-card:focus-visible {
		outline: 2px solid rgb(var(--brand-400));
		outline-offset: 3px;
	}
	.edition-emblem {
		display: grid;
		place-items: center;
		width: 72px;
		height: 72px;
		border-radius: 12px;
		border: 1px solid rgb(var(--fg) / 0.12);
		background: rgb(var(--bg) / 0.72);
		transition: border-color 180ms ease;
	}
	.edition-emblem-java {
		border-color: rgb(var(--success) / 0.35);
		box-shadow: 0 0 26px rgb(var(--success) / 0.16);
	}
	.edition-emblem-bedrock {
		border-color: rgb(var(--info) / 0.35);
		box-shadow: 0 0 26px rgb(var(--info) / 0.16);
	}
	.edition-cta {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
		padding: 10px 14px;
		border-radius: 10px;
		font-size: 13px;
		font-weight: 600;
		border: 1px solid rgb(var(--fg) / 0.12);
		background: rgb(var(--bg) / 0.55);
		transition: background-color 180ms ease, border-color 180ms ease;
	}
	.edition-cta-java {
		color: rgb(var(--success));
	}
	.edition-java:hover .edition-cta-java {
		background: rgb(var(--success) / 0.14);
		border-color: rgb(var(--success) / 0.45);
	}
	.edition-cta-bedrock {
		color: rgb(var(--info));
	}
	.edition-bedrock:hover .edition-cta-bedrock {
		background: rgb(var(--info) / 0.14);
		border-color: rgb(var(--info) / 0.45);
	}
	.loader-card:hover {
		translate: 0 -1px;
	}
	.instance-icon-pedestal {
		background:
			radial-gradient(ellipse 80% 70% at 50% 30%, rgb(var(--success) / 0.16), transparent 72%),
			linear-gradient(180deg, rgb(var(--bg-elevated) / 0.95), rgb(var(--bg) / 0.92));
		box-shadow: inset 0 1px 0 rgb(var(--fg) / 0.06);
	}
	:global(html.no-ui-motion) .edition-card,
	:global(html.no-anim) .edition-card,
	:global(html.no-ui-motion) .loader-card,
	:global(html.no-anim) .loader-card {
		transition: none;
		translate: none;
	}
	@media (prefers-reduced-motion: reduce) {
		:global(html:not(.force-ui-motion)) .edition-card,
		:global(html:not(.force-ui-motion)) .loader-card {
			transition: none;
			translate: none;
		}
	}
</style>
