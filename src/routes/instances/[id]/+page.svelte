<script lang="ts">
    import { contentImage } from '$lib/actions/contentImage';
    import { instanceContentEntries } from '$lib/utils/instanceContent';
    import { hydrateContentIcons, rememberContentIcons, subscribeContentIcons, warmContentImages } from '$lib/utils/contentPrefetch';
    import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
    import { settings } from '$lib/stores/settings.svelte';
    import ModpackVersions from "$lib/components/instances/ModpackVersions.svelte";
	import { runtimePlatform } from "$lib/stores/platform.svelte";
import { shieldThreatText } from "$lib/utils/shieldText";
	import { pageMotion } from "$lib/actions/pageMotion";
    import { loadersVersions } from '$lib/api/launch';
    import { button as launcherButton } from "$lib/components/ui/button";
	import { backOut, quintOut } from "svelte/easing";
    import InstanceHero from "$lib/components/instances/InstanceHero.svelte";
    import IconEditorModal from "$lib/components/instances/IconEditorModal.svelte";
    import Modal from "$lib/components/ui/Modal.svelte";
	import { button } from "$lib/components/ui/button";
	import { javaScan } from "$lib/api/java";
	import type { JavaInstallStatus } from "$lib/api/types";
	import { page } from "$app/state";
    import { goto } from "$app/navigation";
	import { fade, scale } from "svelte/transition";
	import { Portal } from "bits-ui";
	import { onMount, untrack } from "svelte";
	import {
		ArrowLeft,
		Download,
		Play,
		MoreVertical,
		Package,
		Globe2,
		Image,
		Folder,
		Search,
		RefreshCw,
		Plus,
		Layers,
		Sparkles,
		Box,
		Code,
		Check,
		FolderOpen,
		FileText,
		Trash2,
		ChevronRight,
		ArrowUp,
		File,
		Save,
		X,
		Copy,
		Share2,
		Puzzle,
		ToggleLeft,
		ToggleRight,
		Cpu,
		Zap,
		Gauge,
		Activity,
		ZoomIn,
		ZoomOut,
		RotateCcw,
		ShieldCheck,
		ShieldAlert,
		Compass,
		MapPin,
		Sliders,
		Radio,
		Terminal,
		Archive,
		ArrowUpCircle,
		AlertCircle,
		Keyboard,
		HardDrive,
		Skull,
		Disc,
		FolderPlus,
		ArrowLeftRight,
		Snowflake,
		Link,
        Wrench,
        List,
        LayoutGrid,
        Circle,
        Triangle,
        Square,
        Loader2,
        Upload,
        Shuffle
	} from "lucide-svelte";
	import RightSidebar from "$lib/components/layout/RightSidebar.svelte";
	import VirtualList from "$lib/components/ui/VirtualList.svelte";
	import WorldSnapshotsModal from "$lib/components/ui/WorldSnapshotsModal.svelte";
	import InstanceLab from "$lib/components/instances/InstanceLab.svelte";
	import InstanceConfigEditorModal from "$lib/components/ui/InstanceConfigEditorModal.svelte";
	import KeybindEditorModal from "$lib/components/instances/KeybindEditorModal.svelte";
	import ModConflictModal from "$lib/components/instances/ModConflictModal.svelte";
	import ModpackExportModal from "$lib/components/instances/ModpackExportModal.svelte";
	import WorldBackupModal from "$lib/components/instances/WorldBackupModal.svelte";
	import DeathDetectorModal from "$lib/components/instances/DeathDetectorModal.svelte";
	import JukeboxModal from "$lib/components/instances/JukeboxModal.svelte";
	import { profiles, isSafeBannerUrl, type Profile } from "$lib/stores/profiles.svelte";
	import { account } from "$lib/stores/account.svelte";
	import { activeSkinStore } from "$lib/stores/skin.svelte";
	import { getFullCapeDataUrl } from "$lib/utils/capeTextures";
	import { gamingStats } from "$lib/stores/gamingStats.svelte";
	import { toast } from "$lib/stores/toasts.svelte";
	import { appState } from "$lib/stores/app.svelte";
	import { resolveProfileBanner } from "$lib/utils/curatedBanners";
	import { open, save, confirm as confirmDialog } from "@tauri-apps/plugin-dialog";
	import { convertFileSrc } from "@tauri-apps/api/core";
	import { handlePostLaunchActions } from "$lib/utils/launcherLifecycle";
	import { launchTiming } from "$lib/utils/launchTiming";
	import {
		launchGame,
		stopGame,
		versionsCheckInstalled,
		instanceFileTree,
		instanceSyncModCount,
        instanceContentIcons,
		instancesScreenshots,
		instancesOpenFolder,
		screenshotsOpenFolder,
		screenshotDelete,
		authDevLogin,
		instanceWorldsList,
		instanceWorldDelete,
		instanceWorldImport,
		instanceModToggle,
		instanceModDelete,
		instanceModAdd,
		instanceModAddBytes,
		instanceModsOpenFolder,
		instancePackAdd,
		instancePackDelete,
		instancePackOpenFolder,
		profilesUpdate,
        profilesDelete,
		instancesDuplicate,
		discordSetActivity,
		instanceFileRead,
		instanceFileWrite,
		instanceFileDelete,
		p2pGetHostLink,
		instanceRepair,
		instanceRepairModpack,
		instanceExportZip,
		instanceExportShareCode,
		modsCheckUpdates,
		modsUpdate,
		modsFindDuplicates,
		modsResolveDuplicates,
		modsRollbackSnapshot,
		modsRollbackStatus,
		modsRollbackRestore,
		type DuplicateModGroup,
		type ModRollbackInfo,
		instanceBackupSaves,
		instanceRestoreSaves,
		jvmArgsValidate,
		getSystemSpecs,
		optimizerGetFlags,
		optimizerDetectGpu,
		modsResolveNames,

		type GpuInfo,
		type JvmValidationResult,
		type FileTreeEntry,
		type WorldDetail,
		type HostLinkInfo,
		instanceShieldScan,
		type ShieldScanResult,
		type ModpackUpdateInfo,
		type ModpackVersionDiff,
		doctorCheckInstanceConflicts,
		doctorInstanceReadiness,
		doctorRepairAll,
		type PreLaunchCheckResult,
		listen,
		upnpOpenPort,
		upnpClosePort,
		type UpnpPortMappingResult,
		type ModUpdateItem
	} from "$lib/api";
	import { achievements } from "$lib/stores/achievements.svelte";
	import { playSound } from "$lib/utils/sound";
	import { getIconSrc } from "$lib/utils/icons";

	const instanceId = $derived(page.params.id ?? "");
	let instanceAlive = $state(true);
	onMount(() => () => { instanceAlive = false; });
	const activeProfile = $derived(profiles.list.find(p => p.id === instanceId) ?? null);

	const settingsIcon = $derived(getIconSrc(activeProfile?.icon));

	const heroBanner = $derived(resolveProfileBanner(activeProfile));

    function handleTabKeys(event: KeyboardEvent) {
        if (!['ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(event.key)) return;
        const tabs = Array.from((event.currentTarget as HTMLElement).querySelectorAll<HTMLButtonElement>('[role="tab"]'));
        const index = tabs.indexOf(event.target as HTMLButtonElement);
        if (index < 0) return;
        event.preventDefault();
        const next = event.key === 'Home' ? 0 : event.key === 'End' ? tabs.length - 1 : (index + (event.key === 'ArrowRight' ? 1 : -1) + tabs.length) % tabs.length;
        tabs[next].focus();
        tabs[next].click();
    }

    function goToSection(section: typeof mainTab) {
        mainTab = section;

    }

	let mainTab = $state<"conteudo" | "mundos" | "galeria" | "ficheiros" | "quickplay" | "configuracoes">("conteudo");
	let settingsOpen = $state(false);
	let subTab = $state<"mods" | "resourcepacks" | "shaders" | "datapacks">("mods");
	const isVanillaInstance = $derived((activeProfile?.loader || "vanilla").toLowerCase() === "vanilla");
	const contentSectionOptions = [
		{ id: "mods", label: "Mods", icon: Puzzle },
		{ id: "resourcepacks", label: uiText("ui.906d0853ece30a11"), icon: Box },
		{ id: "shaders", label: "Shaders", icon: Sparkles },
		{ id: "datapacks", label: uiText("ui.f3260e4c97557038"), icon: Code },
		{ id: "mundos", label: uiText("files.saves"), icon: Globe2 },
		{ id: "galeria", label: uiText("ui.067348ce68943b63"), icon: Image }
	] as const;
	const instanceContentSections = $derived(
		contentSectionOptions.filter((section) => !isVanillaInstance || (section.id !== "mods" && section.id !== "shaders"))
	);
	const selectedContentSection = $derived(
		mainTab === "mundos" || mainTab === "galeria" ? mainTab : subTab
	);
	function openContentSection(section: (typeof contentSectionOptions)[number]["id"]) {
		if (section === "mundos" || section === "galeria") {
			mainTab = section;
			return;
		}
		subTab = section;
		mainTab = "conteudo";
	}
	let quickPlayAddress = $state("");
	let quickPlayRecent = $state<string[]>([]);
	let modsDragOver = $state(false);
	let isImportingDrop = $state(false);
	let modsDragDepth = 0;
	let searchQuery = $state("");
    type InstanceModView = "list" | "cards" | "circles" | "triangles";
    const instanceModViews: InstanceModView[] = ["list", "cards", "circles", "triangles"];
    let instanceModView = $state<InstanceModView>("list");
    let loadedModViewInstance = $state("");
    let modViewStorageFailedFor = $state("");
    $effect(() => {
        const id = instanceId;
        if (!id || typeof window === "undefined") return;
        try {
            const saved = localStorage.getItem(`luxmc:instance-mod-view:${id}`);
            instanceModView = instanceModViews.includes(saved as InstanceModView) ? saved as InstanceModView : "list";
            modViewStorageFailedFor = "";
        } catch {
            toast(uiText("ui.1a50574dacc105fc"), "warning");
            instanceModView = "list";
            modViewStorageFailedFor = id;
        }
        loadedModViewInstance = id;
    });
    $effect(() => {
        const id = instanceId;
        const view = instanceModView;
        if (!id || loadedModViewInstance !== id || modViewStorageFailedFor === id || typeof window === "undefined") return;
        try {
            localStorage.setItem(`luxmc:instance-mod-view:${id}`, view);
        } catch {
            toast(uiText("ui.1a50574dacc105fc"), "warning");
            modViewStorageFailedFor = id;
        }
    });
    let debouncedSearch = $state("");
    $effect(() => {
        const query = searchQuery;
        const timer = setTimeout(() => { debouncedSearch = query; }, 150);
        return () => clearTimeout(timer);
    });

    import { modpackUpdates } from '$lib/stores/modpackUpdates.svelte';
    const modpackEntry = $derived(modpackUpdates.forProfile(instanceId));
    const modpackUpdate = $derived(modpackEntry?.info ?? null);
    const updateTask = $derived(modpackUpdates.task?.profileId === instanceId ? modpackUpdates.task : null);
    $effect(() => {
        const complete = updateTask?.complete;
        if (complete) untrack(() => { void refreshAllData(); });
    });

    let deletingInstance = $state(false);
    async function deleteCurrentInstance() {
        const profile = activeProfile;
        if (!profile || deletingInstance || appState.isGameRunning) return;
        deletingInstance = true;
        try {
        const approved = await confirmDialog(uiText("ui.3e8cdb2fdd295340", {arg0: (profile.name)}), { title: uiText("ui.79ef883cba2c401e"), kind: "warning", okLabel: uiText("screenshots.deleteBtn"), cancelLabel: uiText("common.cancel") });
        if (!approved) return;
        await profilesDelete(profile.id); profiles.remove(profile.id); await goto("/instances"); }
        catch (error) { toast(uiText("ui.28ba246943f0d64d", {arg0: (String(error))}), "error"); }
        finally { deletingInstance = false; }
    }

    let duplicatingInstance = $state(false);
    async function duplicateCurrentInstance() {
        const profile = activeProfile;
        if (!profile || duplicatingInstance) return;
        duplicatingInstance = true;
        try {
            const p = await instancesDuplicate(profile.id);
            profiles.add({
                id: p.id, name: p.name, icon: p.icon, mcVersion: p.mcVersion,
                loader: p.loader as Profile["loader"],
                loaderVersion: p.loaderVersion ?? undefined,
                gameDir: p.gameDir,
                createdAt: new Date(p.createdAt).getTime(),
                updatedAt: new Date(p.updatedAt).getTime(),
            });
            toast(uiText("instances.createdSuccess"), "success");
            await goto(`/instances/${p.id}`);
        } catch (e) {
            toast(uiText("instances.failedDuplicate", { error: String(e) }), "error");
        } finally { duplicatingInstance = false; }
    }

    // Icon editing: saved immediately via profiles_update (same pattern as CreateInstanceModal upload/randomize).
    const instanceIconPresets = ["grass_block", "modpack_fo", "modpack_better_mc", "modpack_cobblemon", "modpack_vanilla_perfected", "/branding/luxmc-mark-512.png", "/home.png", "/mods.png", "/servers.png", "/skins.png", "/screenshot.png", "/instances.png"];
    let showIconEditor = $state(false);
    let savingInstanceIcon = $state(false);
    async function saveInstanceIcon(icon: string) {
        const profile = activeProfile;
        if (!profile || savingInstanceIcon || !icon) return;
        savingInstanceIcon = true;
        try {
            await profilesUpdate({ id: profile.id, icon });
            profiles.update(profile.id, { icon });
        } catch (e) {
            toast(uiText("ui.30db10065a2fd909") + String(e), "error");
        } finally { savingInstanceIcon = false; }
    }
    async function handleUploadInstanceIcon() {
        try {
            const file = await open({
                title: uiText("ui.d59c8a2192bc82cd"),
                multiple: false,
                filters: [{ name: "Imagens", extensions: ["png", "jpg", "jpeg", "webp"] }]
            });
            if (file && typeof file === "string") await saveInstanceIcon(convertFileSrc(file));
        } catch (e) {
            toast(uiText("ui.30db10065a2fd909") + String(e), "error");
        }
    }
    function handleRandomizeInstanceIcon() {
        const current = activeProfile?.icon ?? "";
        const choices = instanceIconPresets.filter((preset) => preset !== current);
        void saveInstanceIcon(choices[Math.floor(Math.random() * choices.length)]);
    }


	let showModConflictModal = $state(false);
	let pendingLaunchConflicts = $state<PreLaunchCheckResult | null>(null);
	let showModpackExportModal = $state(false);
	let showWorldBackupModal = $state(false);
	let showKeybindEditorModal = $state(false);
    let toolsExpanded = $state(false);
	let showDeathDetectorModal = $state(false);
	let showJukeboxModal = $state(false);

	function getModBadge(name: string) {
		const clean = name.replace(/[^a-zA-Z0-9]/g, " ").trim();
		const parts = clean.split(/\s+/).filter(Boolean);
		let initials = "";
		if (parts.length >= 2) {
			initials = (parts[0][0] + parts[1][0]).toUpperCase();
		} else if (parts.length === 1) {
			initials = parts[0].slice(0, 2).toUpperCase();
		} else {
			initials = "MD";
		}
		let hash = 0;
		for (let i = 0; i < name.length; i++) {
			hash = name.charCodeAt(i) + ((hash << 5) - hash);
		}
		const gradients = [
			"from-violet-600 via-indigo-600 to-purple-800 text-violet-100 border-violet-400/30",
			"from-emerald-600 via-teal-600 to-cyan-800 text-emerald-100 border-emerald-400/30",
			"from-zinc-600 via-neutral-600 to-stone-800 text-zinc-100 border-zinc-400/30",
			"from-rose-600 via-pink-600 to-purple-800 text-rose-100 border-rose-400/30",
			"from-blue-600 via-cyan-600 to-sky-800 text-blue-100 border-blue-400/30",
			"from-fuchsia-600 via-pink-600 to-rose-800 text-fuchsia-100 border-fuchsia-400/30"
		];
		const theme = gradients[Math.abs(hash) % gradients.length];
		return { initials, theme };
	}

	const settingsVisible = $derived(!!activeProfile && settingsOpen);
    let savingInstanceSettings = $state(false);
	let labExpanded = $state(false);
	let instanceNameInput = $state("Latest Release");
	let instanceRamMb = $state(4096);
    let instanceBanner = $state("");
	let instanceMinRamMb = $state(1024);
	let javaRuntimes = $state<JavaInstallStatus[]>([]);
	let scanningJava = $state(false);
	async function detectJava() {
		scanningJava = true;
		try { javaRuntimes = (await javaScan()).runtimes.filter(runtime => runtime.installed); }
		catch (error) { toast(String(error), "error"); }
		finally { scanningJava = false; }
	}
	function applyJvmPreset(preset: "automatic" | "g1gc") {
        instanceAutoOptimize = preset === "automatic";
        instanceJvmArgs = preset === "g1gc" ? "-XX:+UseG1GC -XX:MaxGCPauseMillis=200" : "";
    }

	let instanceJvmArgs = $state("");
	let instanceLoaderType = $state<string>("vanilla");
	let instanceLoaderVersion = $state<string>("0.15.11");
    let instanceLoaderHint = $state('');
    let instanceLoaderError = $state('');
    let instanceLoaderChecking = $state(false);
    let instanceLoaderChoices = $state<Array<{id:string;stable:boolean}>>([]);
    $effect(() => {
        const loader = instanceLoaderType;
        const version = activeProfile?.mcVersion;
        instanceLoaderHint = ''; instanceLoaderError = ''; instanceLoaderChecking = false; instanceLoaderChoices = [];
        if (!settingsVisible || !version || !['legacyfabric','babric'].includes(loader)) return;
        let active = true;
        instanceLoaderChecking = true;
        void loadersVersions(loader,version).then(result => {
            if (!active) return;
            instanceLoaderChoices = result.versions;
            if (!result.versions.length) instanceLoaderHint = uiText('loaderCompatibility.unavailable',{loader:loader === 'legacyfabric' ? 'Legacy Fabric' : 'Babric',version}) + (result.supportedGameVersions?.length ? ` ${uiText('loaderCompatibility.supported')}: ${result.supportedGameVersions.slice(0,5).join(', ')}.` : '');
        }).catch(() => { if (active) instanceLoaderError = uiText('loaderCompatibility.requestFailed'); }).finally(() => { if (active) instanceLoaderChecking = false; });
        return () => { active = false; };
    });
	let instanceWindowWidth = $state(1280);
	let instanceWindowHeight = $state(720);
	let instanceStartFullscreen = $state(false);
	let instanceJavaPath = $state("");
	let instanceEnableVulkanOpt = $state(false);
	let instanceAutoOptimize = $state(true);
	let instanceUseGameMode = $state(false);
	let instanceUseMangoHud = $state(false);
	let instanceForceDedicatedGpu = $state(false);
	let instanceUseGamescope = $state(false);
	let instanceGamescopeWidth = $state<number | null>(null);
	let instanceGamescopeHeight = $state<number | null>(null);
	let instanceGamescopeFsr = $state(false);
	let instanceForceFullVerification = $state(false);
	let gpuInfo = $state<GpuInfo | null>(null);
	let generatedAikarFlags = $state<string[]>([]);
	let instancePreLaunchHook = $state("");
	let instancePostExitHook = $state("");
	let systemRamMb = $state(8192);

	const ramPresets = $derived.by(() => {
		const total = systemRamMb || 8192;
		const gb = Math.floor(total / 1024);
		const options: { mb: number; label: string; desc: string }[] = [];

		if (gb <= 4) {
			options.push({ mb: 1024, label: uiText("ui.6c31b63a02708634"), desc: uiText("ui.5d61b4a122c009e1") });
			options.push({ mb: 2048, label: uiText("ui.b2dd6247c7a0cd98"), desc: uiText("settings.resolutionDefault") });
			options.push({ mb: 3072, label: uiText("ui.485f66b700108977"), desc: uiText("ui.5fa7218b756e8f6d") });
		} else if (gb <= 8) {
			options.push({ mb: 2048, label: uiText("ui.b2dd6247c7a0cd98"), desc: "Vanilla" });
			options.push({ mb: 4096, label: uiText("ui.64a214401e793659"), desc: uiText("ui.4e3cfaa334cbafb5") });
			options.push({ mb: 6144, label: uiText("ui.ba344e24e41f5b5c"), desc: uiText("ui.b8c4be44934868d3") });
		} else if (gb <= 16) {
			options.push({ mb: 4096, label: uiText("ui.64a214401e793659"), desc: "Vanilla" });
			options.push({ mb: 6144, label: uiText("ui.ba344e24e41f5b5c"), desc: uiText("ui.2dd0dd57667f7e0b") });
			options.push({ mb: 8192, label: uiText("ui.64b29b62d14dd300"), desc: "Modpacks" });
			options.push({ mb: 12288, label: uiText("ui.f2d32ef1e01403f8"), desc: uiText("ui.f8c78cf86fbff9cc") });
		} else {
			options.push({ mb: 4096, label: uiText("ui.64a214401e793659"), desc: uiText("ui.ba68d32e9584a982") });
			options.push({ mb: 6144, label: uiText("ui.ba344e24e41f5b5c"), desc: uiText("ui.4e3cfaa334cbafb5") });
			options.push({ mb: 8192, label: uiText("ui.64b29b62d14dd300"), desc: "Modpacks" });
			options.push({ mb: 12288, label: uiText("ui.f2d32ef1e01403f8"), desc: uiText("ui.f8c78cf86fbff9cc") });
			options.push({ mb: 16384, label: uiText("ui.c854bb56c3dc2210"), desc: uiText("ui.50ad1b4f7002320c") });
		}
		return options;
	});

	let instanceSettingsSection = $state<'general' | 'performance' | 'runtime' | 'window' | 'advanced' | 'maintenance'>('general');
    const instanceSettingsSections = [
        { id: 'general', icon: Box, group: 'instance', labelKey: 'settings.general' },
        { id: 'runtime', icon: Cpu, group: 'instance', labelKey: 'ui.c30103f0b0461371' },
        { id: 'maintenance', icon: Wrench, group: 'instance', labelKey: 'instanceSettingsNav.maintenance' },
        { id: 'performance', icon: Gauge, group: 'game', labelKey: 'settings.javaMemory' },
        { id: 'window', icon: Image, group: 'game', labelKey: 'instanceSettingsNav.window' },
        { id: 'advanced', icon: Code, group: 'game', labelKey: 'ui.b9dac8db6dc5de93' }
    ] as const;
    let settingsModalSyncedFor = $state<string | null>(null);
    let instanceSettingsScrollEl = $state<HTMLDivElement | null>(null);
    function selectInstanceSettingsSection(id: typeof instanceSettingsSection) {
        instanceSettingsSection = id;
        instanceSettingsScrollEl?.scrollTo({ top: 0 });
    }
	$effect(() => {
		const open = settingsVisible;
		const profileId = activeProfile?.id ?? null;
		if (!open) {
			settingsModalSyncedFor = null;
			return;
		}
		if (settingsModalSyncedFor === profileId) return;
		settingsModalSyncedFor = profileId;
		if (activeProfile) {
			instanceNameInput = activeProfile.name || "Latest Release";
            instanceBanner = activeProfile.banner || "";
			instanceRamMb = activeProfile.ramMb || 4096;
			instanceJvmArgs = activeProfile.jvmArgs || "";
			const minimum = (activeProfile.jvmArgs || "").match(/-Xms(\d+)([mMgG])/);
			instanceMinRamMb = minimum ? Number(minimum[1]) * (minimum[2].toLowerCase() === "g" ? 1024 : 1) : Math.min(1024, activeProfile.ramMb || 4096);
			instanceAutoOptimize = activeProfile.autoOptimize !== false;
			instanceEnableVulkanOpt = activeProfile.useVulkan === true;
			instanceUseGameMode = activeProfile.useGamemode === true;
			instanceUseMangoHud = activeProfile.useMangohud === true;
			instanceForceDedicatedGpu = activeProfile.forceDedicatedGpu === true;
			instanceUseGamescope = activeProfile.useGamescope === true;
			instanceGamescopeWidth = activeProfile.gamescopeWidth ?? null;
			instanceGamescopeHeight = activeProfile.gamescopeHeight ?? null;
			instanceGamescopeFsr = activeProfile.gamescopeFsr === true;
			instanceForceFullVerification = activeProfile.forceFullVerification === true;
		instancePreLaunchHook = activeProfile.preLaunchHook || "";
		instancePostExitHook = activeProfile.postExitHook || "";
			instanceLoaderType = activeProfile.loader || "vanilla";
			instanceLoaderVersion = activeProfile.loaderVersion || "";
			instanceWindowWidth = activeProfile.resolutionW || activeProfile.resolution?.width || 1280;
			instanceWindowHeight = activeProfile.resolutionH || activeProfile.resolution?.height || 720;
			instanceStartFullscreen = activeProfile.fullscreen === true || activeProfile.resolution?.fullscreen === true;
			instanceJavaPath = activeProfile.javaPath || "";
		}
	});

	let aikarTimer: ReturnType<typeof setTimeout> | null = null;
	$effect(() => {
		const ram = instanceRamMb;
		const opt = instanceAutoOptimize;
		if (aikarTimer) clearTimeout(aikarTimer);
		aikarTimer = setTimeout(() => {
			optimizerGetFlags(ram, opt)
				.then(flags => generatedAikarFlags = flags ?? [])
				.catch(() => {});
		}, 300);
		return () => {
			if (aikarTimer) clearTimeout(aikarTimer);
		};
	});

	async function saveInstanceSettings() {
        if (savingInstanceSettings) return;
        const profile = activeProfile;
		if (profile) {
			if (instanceMinRamMb > instanceRamMb || instanceRamMb > systemRamMb) { toast(uiText("ui.064548a1a2e44056"), "error"); return; }

			const bannerValue = instanceBanner.trim();
            const bannerChanged = bannerValue !== (profile.banner || "").trim();
			if (bannerChanged && bannerValue && !isSafeBannerUrl(bannerValue)) {
				toast(uiText("ui.78acfb25f932a189"), "error");
				return;
			}

            const changes = {
                    id: profile.id,
					name: instanceNameInput,
					ramMb: instanceRamMb,
					jvmArgs: instanceJvmArgs,
					autoOptimize: instanceAutoOptimize,
					useVulkan: instanceEnableVulkanOpt,
					useGamemode: instanceUseGameMode,
					useMangohud: instanceUseMangoHud,
					forceDedicatedGpu: instanceForceDedicatedGpu,
					useGamescope: instanceUseGamescope,
					gamescopeWidth: instanceGamescopeWidth,
					gamescopeHeight: instanceGamescopeHeight,
					gamescopeFsr: instanceGamescopeFsr,
					forceFullVerification: instanceForceFullVerification,
					loader: instanceLoaderType,
					loaderVersion: instanceLoaderVersion || null,
					resolutionW: instanceWindowWidth,
					resolutionH: instanceWindowHeight,
					fullscreen: instanceStartFullscreen,
					javaPath: instanceJavaPath || null,
					preLaunchHook: instancePreLaunchHook,
					postExitHook: instancePostExitHook,
            };
			savingInstanceSettings = true;
            try {
                const validation = await jvmArgsValidate(changes.jvmArgs, { minRamMb: instanceMinRamMb, ramMb: instanceRamMb });
                if (!validation.valid) throw new Error(validation.rejected.join(', '));
                changes.jvmArgs = validation.normalized;
                instanceJvmArgs = validation.normalized;
                if (changes.loader !== profile.loader || (changes.loaderVersion || '') !== (profile.loaderVersion || '')) {
                    if (changes.loader !== 'vanilla') {
                        const available = await loadersVersions(changes.loader,profile.mcVersion);
                        if (!available.versions.length) throw new Error(uiText('loaderCompatibility.unavailable',{loader:changes.loader === 'legacyfabric' ? 'Legacy Fabric' : changes.loader === 'babric' ? 'Babric' : changes.loader,version:profile.mcVersion}));
                        if (changes.loaderVersion && !available.versions.some(version => version.id === changes.loaderVersion)) throw new Error(uiText('loaderCompatibility.selectLoaderVersion'));
                    }
                }
                await profilesUpdate(changes);
                profiles.update(profile.id, {
                    ...changes,
                    loader: changes.loader as Profile["loader"],
                    loaderVersion: changes.loaderVersion ?? undefined,
                    resolution: { width: changes.resolutionW, height: changes.resolutionH, fullscreen: changes.fullscreen },
                    preLaunchHook: changes.preLaunchHook || null,
                    postExitHook: changes.postExitHook || null
                });
                if (bannerChanged) profiles.setBanner(profile.id, bannerValue);
                toast("Configurações da instância salvas!", "success");
			} catch (e) {
				toast(uiText("ui.6900afcd83738036") + String(e), "error");
				return;
			} finally { savingInstanceSettings = false; }
		}
		settingsModalSyncedFor = null;
	}


	let jvmValidation = $state<JvmValidationResult | null>(null);
	let isRepairing = $state(false);
	let isRepairingAll = $state(false);
	let isBackingUp = $state(false);
	let isExporting = $state(false);

	let jvmValidateTimer: ReturnType<typeof setTimeout> | null = null;
	$effect(() => {
		const args = instanceJvmArgs;
		if (jvmValidateTimer) clearTimeout(jvmValidateTimer);
		if (!args.trim()) {
			jvmValidation = null;
			return;
		}
		jvmValidateTimer = setTimeout(async () => {
			try {
				jvmValidation = await jvmArgsValidate(args);
			} catch {}
		}, 250);
		return () => {
			if (jvmValidateTimer) clearTimeout(jvmValidateTimer);
		};
	});

	async function handleRepairInstance() {
		if (!activeProfile) return;
		isRepairing = true;
		try {
			toast(uiText("ui.5691b2f0233aec20"), "info");
			await instanceRepair(activeProfile.id);
			toast(uiText("ui.bf6fa5ceff7715e1"), "success");
		} catch (e) {
			toast(uiText("ui.2da9423a63e2c0d8") + String(e), "error");
		} finally {
			isRepairing = false;
		}
	}

	async function handleRepairAll() {
		if (!activeProfile || isRepairingAll) return;
		isRepairingAll = true;
		try {
			toast(uiText("ui.9862d364182d7ac8"), "info");
			const outcome = await doctorRepairAll(activeProfile.id);
			const detail = outcome.repairedMods > 0 ? ` ${outcome.repairedMods} mod(s) recuperado(s).` : "";
			toast(uiText("ui.2564886d38d3a6f2", {arg0: (detail)}), "success");
			for (const warning of outcome.warnings) toast(warning, "info");
			await refreshAllData();
		} catch (e) {
			toast(uiText("ui.85465570a78c6a06") + String(e), "error");
		} finally {
			isRepairingAll = false;
		}
	}

	async function handleBackupSaves() {
		if (!activeProfile) return;
		isBackingUp = true;
		try {
			const safeName = activeProfile.name.toLowerCase().replace(/[^a-z0-9]/g, "_");
			const path = await save({
				defaultPath: `${safeName}_saves_backup.zip`,
				filters: [{ name: "Arquivo ZIP", extensions: ["zip"] }]
			});
			if (!path) {
				isBackingUp = false;
				return;
			}
			toast(uiText("ui.dff69f0e92b7de31"), "info");
			await instanceBackupSaves(activeProfile.id, path);
			toast(uiText("ui.bd713228121fc570", {arg0: (path)}), "success");
		} catch (e) {
			toast(uiText("ui.b75153e767c784f6") + String(e), "error");
		} finally {
			isBackingUp = false;
		}
	}

	async function handleExportZip() {
		if (!activeProfile) return;
		isExporting = true;
		try {
			const safeName = activeProfile.name.toLowerCase().replace(/[^a-z0-9]/g, "_");
			const path = await save({
				defaultPath: `${safeName}_export.zip`,
				filters: [{ name: "Arquivo ZIP", extensions: ["zip"] }]
			});
			if (!path) {
				isExporting = false;
				return;
			}
			toast(uiText("ui.13cf2456c0828d9b"), "info");
			await instanceExportZip(activeProfile.id, path);
			toast(uiText("ui.927050bd0e44fcd7", {arg0: (path)}), "success");
		} catch (e) {
			toast(uiText("ui.4028f2f1323faf44") + String(e), "error");
		} finally {
			isExporting = false;
		}
	}

	let generatedShareCode = $state<string | null>(null);
	let showShareCodeModal = $state(false);
	let isGeneratingShareCode = $state(false);

	async function handleExportShareCode() {
		if (!activeProfile) return;
		isGeneratingShareCode = true;
		try {
			const code = await instanceExportShareCode(activeProfile.id);
			generatedShareCode = code;
			showShareCodeModal = true;
			if (navigator?.clipboard) {
				await navigator.clipboard.writeText(code);
			}
			achievements.unlock("share_code");
			playSound("chime");
			toast(uiText("ui.a0e0eb21133c533e", {arg0: (code)}), "success");
		} catch (e) {
			toast(uiText("ui.5c2df8114e58e959") + String(e), "error");
		} finally {
			isGeneratingShareCode = false;
		}
	}

	let isCheckingUpdates = $state(false);
	let availableModUpdates = $state<ModUpdateItem[]>([]);
	let isUpdatingAllMods = $state(false);
	let updatingModProjects = $state<string[]>([]);
	let updateBatchTotal = $state(0);
	let updateBatchDone = $state(0);
	let updateBatchFailed = $state(0);
	let updateBatchCurrentName = $state("");

	let lastModCheck = 0;
	async function handleCheckModUpdates(silent = false) {
		if (!instanceId || isCheckingUpdates) return;
		const id = instanceId;
		isCheckingUpdates = true;
		if (!silent) toast(uiText("ui.b007b33cf6aea8c4"), "info");
		try {
			const updates = await modsCheckUpdates(id);
			if (!instanceAlive || id !== instanceId) return;
			lastModCheck = Date.now();
			const previous = new Set(availableModUpdates.map(update => update.projectId));
			availableModUpdates = updates || [];
			const fresh = availableModUpdates.filter(update => !previous.has(update.projectId));
			if (silent) {
				if (fresh.length) { playSound("chime"); toast(uiText("ui.c535dc1fd400aa4d", {arg0: (fresh.length)}), "info"); }
			} else if (availableModUpdates.length === 0) {
				toast(uiText("ui.ec926c5c381f50e2"), "success");
			} else {
				playSound("chime");
				toast(uiText("ui.c535dc1fd400aa4d", {arg0: (availableModUpdates.length)}), "info");
			}
		} catch (e) {
			if (!silent) toast(uiText("ui.bf3e6e55e38be20f") + String(e), "error");
		} finally {
			isCheckingUpdates = false;
		}
	}

	const instanceTabSections = [
		{ id: "conteudo", label: "Conteúdo", icon: Package },
		{ id: "ficheiros", label: uiText("ui.c11445cb4fe129bf"), icon: Folder },
		{ id: "quickplay", label: "Quickplay", icon: Radio }
	] as const;

	$effect(() => {
		if (isVanillaInstance && mainTab === 'conteudo' && (subTab === 'mods' || subTab === 'shaders')) {
			subTab = 'resourcepacks';
		}
	});

	let duplicateModGroups = $state<DuplicateModGroup[]>([]);
	let isResolvingDuplicates = $state(false);
	let showDuplicateDetails = $state(false);
	let modRollbackInfo = $state<ModRollbackInfo | null>(null);
	let isRestoringRollback = $state(false);

	async function scanDuplicateMods(id: string) {
		try {
			const groups = await modsFindDuplicates(id);
			if (instanceAlive && id === instanceId) duplicateModGroups = groups;
		} catch {
			if (instanceAlive && id === instanceId) duplicateModGroups = [];
		}
	}

	async function handleResolveDuplicates() {
		if (!instanceId || isResolvingDuplicates || duplicateModGroups.length === 0) return;
		isResolvingDuplicates = true;
		try {
			const removed = await modsResolveDuplicates(instanceId);
			duplicateModGroups = [];
			showDuplicateDetails = false;
			playSound("achievement");
			toast(
				removed.length > 0
					? `${removed.length} mod(s) duplicado(s) antigo(s) removido(s) com segurança (backup salvo em .luxmc/removed-duplicates).`
					: "Nenhum mod duplicado encontrado.",
				"success"
			);
			await refreshAllData();
		} catch (err) {
			toast("Falha ao limpar mods duplicados: " + String(err), "error");
		} finally {
			isResolvingDuplicates = false;
		}
	}

	$effect(() => {
		const id = instanceId;
		if (!id) {
			modRollbackInfo = null;
			duplicateModGroups = [];
			return;
		}
		let active = true;
		void modsRollbackStatus(id)
			.then((info) => { if (active) modRollbackInfo = info; })
			.catch(() => { if (active) modRollbackInfo = null; });
		void scanDuplicateMods(id);
		return () => { active = false; };
	});

	async function handleRollbackMods() {
		if (!instanceId || isRestoringRollback || isUpdatingAllMods) return;
		const confirmed = await confirmDialog(
			`Reverter os mods desta instância para o snapshot salvo em ${modRollbackInfo?.createdAt ?? "anterior"} (${modRollbackInfo?.modCount ?? 0} arquivos)?`,
			{ title: "Reverter Atualização de Mods", kind: "warning" }
		);
		if (!confirmed) return;
		isRestoringRollback = true;
		try {
			const restored = await modsRollbackRestore(instanceId);
			modRollbackInfo = null;
			toast(`Rollback concluído: ${restored} mods restaurados.`, "success");
			playSound("achievement");
			await refreshAllData();
		} catch (err) {
			toast("Falha ao reverter mods: " + String(err), "error");
		} finally {
			isRestoringRollback = false;
		}
	}

	async function handleUpdateAllMods() {
		if (!instanceId || availableModUpdates.length === 0 || isUpdatingAllMods) return;
		const id = instanceId;
		const toUpdate = availableModUpdates.filter(update => !isUpdateFrozen(update));
		if (!toUpdate.length) { toast(uiText("ui.3c4b5076f892bd3c"), "info"); return; }
		isUpdatingAllMods = true;
		updateBatchTotal = toUpdate.length;
		updateBatchDone = 0;
		updateBatchFailed = 0;
		updateBatchCurrentName = "";
		try {
			modRollbackInfo = await modsRollbackSnapshot(id);
		} catch {}
		toast(`Snapshot salvo · Atualizando ${toUpdate.length} mods em 3 threads...`, "info");
		let count = 0;
		let cursor = 0;
		const concurrency = Math.min(3, toUpdate.length);
		const worker = async () => {
			while (true) {
				if (!instanceAlive || id !== instanceId) break;
				const idx = cursor++;
				if (idx >= toUpdate.length) break;
				const u = toUpdate[idx];
				updateBatchCurrentName = u.projectName || u.projectTitle || u.projectId;
				try {
					await modsUpdate(u.projectId, u.latestVersionId, id);
					count++;
					if (instanceAlive && id === instanceId) {
						availableModUpdates = availableModUpdates.filter(x => x.projectId !== u.projectId);
					}
				} catch (err) {
					updateBatchFailed++;
					console.error(uiText("ui.3d6be3dde1520cbd"), u.projectId, err);
				} finally {
					updateBatchDone++;
				}
			}
		};
		await Promise.all(Array.from({ length: concurrency }, () => worker()));
		isUpdatingAllMods = false;
		updateBatchCurrentName = "";
		if (!instanceAlive || id !== instanceId) return;
		if (count > 0) {
			playSound("achievement");
			const suffix = updateBatchFailed > 0 ? ` (${updateBatchFailed} falharam)` : "";
			toast(`${uiText("ui.680c180aa27692cc", {arg0: (count)})}${suffix}`, "success");
			await refreshAllData();
		} else {
			toast(uiText("ui.a316761ebd86ecb9"), "warning");
		}
	}

	async function handleUpdateSingleMod(update: ModUpdateItem) {
		if (!instanceId || updatingModProjects.includes(update.projectId) || isUpdatingAllMods) return;
		if (isUpdateFrozen(update)) { toast(uiText("ui.2bc9659ccd079dda"), "info"); return; }
		updatingModProjects = [...updatingModProjects, update.projectId];
		try {
			toast(`Atualizando ${update.projectName || update.projectTitle || 'mod'}...`, "info");
			await modsUpdate(update.projectId, update.latestVersionId, instanceId);
			playSound("chime");
			availableModUpdates = availableModUpdates.filter(x => x.projectId !== update.projectId);
			await refreshAllData();
		} catch (e) {
			toast(uiText("ui.f7262db82ed3f50a") + String(e), "error");
		} finally {
			updatingModProjects = updatingModProjects.filter(id => id !== update.projectId);
		}
	}

	let isRepairingModpack = $state(false);

	async function handleRepairModpack() {
		if (!instanceId) return;
		isRepairingModpack = true;
		try {
			toast(uiText("ui.aa1e8e9534687c4d"), "info");
			const count = await instanceRepairModpack(instanceId);
			if (count > 0) {
				toast(`Modpack reparado! ${count} mod(s) baixado(s).`, "success");
				playSound("achievement");
				await refreshAllData();
			} else {
				toast(uiText("ui.7e4c450d953a94b7"), "success");
			}
		} catch (e) {
			toast(uiText("ui.35c425e04f2b57c8") + String(e), "error");
		} finally {
			isRepairingModpack = false;
		}
	}

	let showHostModal = $state(false);
	let hostLinkInfo = $state<HostLinkInfo | null>(null);
	let customHostPort = $state(25565);
	let isCopiedHostLink = $state(false);
	let isCopiedDirectAddress = $state(false);
	let upnpResult = $state<UpnpPortMappingResult | null>(null);
	let isOpeningUpnp = $state(false);

	async function attemptUpnpOpen() {
		isOpeningUpnp = true;
		try {
			const res = await upnpOpenPort(customHostPort);
			upnpResult = res;
			if (res.success) {
				toast(uiText("ui.8960ce11b29dc29d"), "success");
			}
		} catch (e) {
			console.warn("UPnP automatic opening failed:", e);
		} finally {
			isOpeningUpnp = false;
		}
	}

	async function openHostWorldModal() {
		try {
			hostLinkInfo = await p2pGetHostLink(customHostPort);
			showHostModal = true;
			attemptUpnpOpen();
		} catch (e) {
			toast(uiText("ui.b41df1ca12481eb2") + String(e), "error");
		}
	}

	async function refreshHostLink() {
		try {
			hostLinkInfo = await p2pGetHostLink(customHostPort);
			await attemptUpnpOpen();
			toast(uiText("ui.8da72df805e1a937") + customHostPort, "success");
		} catch (e) {
			toast(uiText("ui.63825fe75c4da989") + String(e), "error");
		}
	}

	function copyHostLink() {
		if (!hostLinkInfo) return;
		navigator.clipboard.writeText(hostLinkInfo.shareLink);
		isCopiedHostLink = true;
		setTimeout(() => (isCopiedHostLink = false), 2500);
	}

	function copyDirectAddress() {
		if (!hostLinkInfo) return;
		const addr = upnpResult?.externalIp ? `${upnpResult.externalIp}:${customHostPort}` : hostLinkInfo.directAddress;
		navigator.clipboard.writeText(addr);
		isCopiedDirectAddress = true;
		setTimeout(() => (isCopiedDirectAddress = false), 2000);
	}

	// Launch & Install state
	let isLaunching = $derived(appState.isLaunching && appState.launchingProfileId === instanceId);
	let isInstalled = $state(true);
	let launchStatusText = $derived(appState.launchStatusText);
	let downloadProgressPercent = $derived(appState.launchDownloadPercent ?? 0);

	// Real Data from File System & Backend
	let worldsList = $state<WorldDetail[]>([]);
    let datapackWorld = $state("");
	let screenshotsList = $state<Array<{ name: string; path: string; modified: string; dataUrl?: string | null; thumbPath?: string | null }>>([]);
	let previewScreenshot = $state<{ name: string; path: string; dataUrl?: string | null } | null>(null);
	let screenshotZoom = $state(1);

	function zoomInScreenshot() {
		screenshotZoom = Math.min(3, +(screenshotZoom + 0.25).toFixed(2));
	}

	function zoomOutScreenshot() {
		screenshotZoom = Math.max(0.5, +(screenshotZoom - 0.25).toFixed(2));
	}

	function resetScreenshotZoom() {
		screenshotZoom = 1;
	}

	async function copyScreenshotImage(target?: { name: string; path: string; dataUrl?: string | null } | null) {
		const shot = target ?? previewScreenshot;
		if (!shot) return;
		try {
			const src = shot.dataUrl || convertFileSrc(shot.path);
			const res = await fetch(src);
			const blob = await res.blob();
			const pngBlob = blob.type === "image/png" ? blob : new Blob([blob], { type: "image/png" });
			await navigator.clipboard.write([
				new ClipboardItem({ "image/png": pngBlob })
			]);
			playSound("chime");
			toast("Captura de tela copiada para a área de transferência!", "success");
		} catch {
			try {
				await navigator.clipboard.writeText(shot.path);
				toast("Caminho da captura copiado!", "info");
			} catch (e) {
				toast(String(e), "error");
			}
		}
	}

	$effect(() => {
		const id = instanceId;
		const fastWatch = appState.isGameRunning || mainTab === "galeria";
		if (!id || !fastWatch) return;
		let active = true;
		let polling = false;
		const syncScreenshots = async () => {
			if (!active || polling || document.hidden) return;
			polling = true;
			try {
				const latest = await instancesScreenshots(id);
				if (!active || id !== instanceId) return;
				const prevPaths = new Set(screenshotsList.map((s) => s.path));
				const newlyCaptured = screenshotsList.length > 0 || appState.isGameRunning
					? latest.filter((s) => !prevPaths.has(s.path))
					: [];
				if (latest.length !== screenshotsList.length || newlyCaptured.length > 0) {
					screenshotsList = latest;
					if (newlyCaptured.length > 0 && (appState.isGameRunning || prevPaths.size > 0)) {
						playSound("chime");
						toast(
							newlyCaptured.length === 1
								? `Nova captura de tela (F2): ${newlyCaptured[0].name}`
								: `${newlyCaptured.length} novas capturas de tela detectadas!`,
							"success"
						);
					}
				}
			} catch {
			} finally {
				polling = false;
			}
		};
		const timer = setInterval(() => void syncScreenshots(), 1800);
		return () => {
			active = false;
			clearInterval(timer);
		};
	});

	$effect(() => {
		if (!previewScreenshot) return;
		function onKey(e: KeyboardEvent) {
			if (e.key === "Escape") {
				previewScreenshot = null;
			} else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "c") {
				e.preventDefault();
				copyScreenshotImage();
			} else if (e.key === "+" || e.key === "=") {
				zoomInScreenshot();
			} else if (e.key === "-") {
				zoomOutScreenshot();
			}
		}
		window.addEventListener("keydown", onKey);
		return () => window.removeEventListener("keydown", onKey);
	});
	let fileTree = $state<FileTreeEntry[]>([]);
	let instanceMods = $state<FileTreeEntry[]>([]);
	let resourcePacks = $state<FileTreeEntry[]>([]);
	let shaderPacks = $state<FileTreeEntry[]>([]);
	let dataPacks = $state<FileTreeEntry[]>([]);
	let isLoadingData = $state(false);

	// In-launcher File Manager states
	let fileSubPath = $state("");
	let fileBreadcrumbs = $state<string[]>([]);
	let activeEditorFile = $state<{ path: string; name: string; content: string } | null>(null);
	let isSavingEditor = $state(false);

	let selectedSnapshotWorld = $state<{ name: string; folder: string } | null>(null);
	let showConfigEditor = $state(false);
	let shieldResult = $state<ShieldScanResult | null>(null);
	let isScanningShield = $state(false);
	const shieldCritical = $derived((shieldResult?.threats ?? []).filter((threat) => threat.severity === "critical"));
	const shieldWarnings = $derived((shieldResult?.threats ?? []).filter((threat) => threat.severity !== "critical"));
	const modAlertsVisible = $derived(
		shieldCritical.length > 0 ||
		shieldWarnings.length > 0 ||
		duplicateModGroups.length > 0 ||
		!!modRollbackInfo ||
		availableModUpdates.length > 0 ||
		isUpdatingAllMods
	);

	async function runShieldScan() {
		if (!instanceId || isScanningShield) return;
		isScanningShield = true;
		try {
			shieldResult = await instanceShieldScan(instanceId);
			if (shieldResult.purged) {
				shieldResult = null;
				await profiles.refresh();
				goto("/instances");
				return;
			}
			const criticalThreats = shieldResult.threats.filter((threat) => threat.severity === "critical");
			const warningThreats = shieldResult.threats.filter((threat) => threat.severity !== "critical");
			if (criticalThreats.length > 0) {
				toast(uiText("shield.criticalToast", { count: criticalThreats.length }), "error");
			} else if (warningThreats.length > 0) {
				toast(uiText("shield.warningToast", { count: warningThreats.length }), "info");
			}
		} catch {
			// Silent scan: do not show error toast when clean or idle
		} finally {
			isScanningShield = false;
		}
	}

	let hasAutoScannedShield = $state(false);
	$effect(() => {
		if (mainTab === "conteudo" && subTab === "mods" && instanceMods.length > 0 && !shieldResult && !isScanningShield && !hasAutoScannedShield) {
            const timer = setTimeout(() => { hasAutoScannedShield = true; void runShieldScan(); }, 1200);
            return () => clearTimeout(timer);
        }
	});

    const packGroups = $derived([
        { id: 'resourcepacks', type: 'resourcepacks', label: uiText("ui.906d0853ece30a11"), icon: Box, items: resourcePacks },
        { id: 'shaders', type: 'shaderpacks', label: 'Shaders', icon: Sparkles, items: shaderPacks },
        { id: 'datapacks', type: 'datapacks', label: uiText("ui.f3260e4c97557038"), icon: Code, items: dataPacks }
    ] as const);
    const contentCatalogUrl = $derived(`/mods?instance=${encodeURIComponent(instanceId)}&type=mod`);
    const worldsCatalogUrl = $derived(`/mods?instance=${encodeURIComponent(instanceId)}&type=World`);
    const enabledModCount = $derived(instanceMods.filter(mod => !mod.name.endsWith('.disabled')).length);
    const normalizedSearch = $derived(debouncedSearch.trim().toLowerCase());
    const filteredMods = $derived(normalizedSearch ? instanceMods.filter(mod =>
        mod.name.toLowerCase().includes(normalizedSearch) || modRowInfo.get(mod.name)?.displayName.toLowerCase().includes(normalizedSearch)) : instanceMods);
    let isChangingMods = $state(false);

    async function toggleSelectedMods(enabled: boolean) {
        if (isChangingMods) return;
        const id = instanceId;
        const selected = instanceMods.filter(mod => selectedModSet.has(mod.name) && mod.name.endsWith('.disabled') === enabled);
        isChangingMods = true;
        let failed = 0;
        try {
            for (const mod of selected) {
                try { await instanceModToggle(id, mod.name, enabled); }
                catch { failed++; }
            }
            if (!instanceAlive || id !== instanceId) return;
            selectedModNames = [];
            await loadSection('mods', true);
            if (failed) toast(uiText("ui.b610fee7d4ca3c7e", {arg0: (failed)}), 'error');
        } finally { isChangingMods = false; }
    }

	let selectedModNames = $state<string[]>([]);
	let frozenModNames = $state<string[]>([]);
	let activeMenuMod = $state<string | null>(null);
	let modMenuAbove = $state(false);

	const allModsSelected = $derived(
		filteredMods.length > 0 && filteredMods.every(m => selectedModSet.has(m.name))
	);

	function toggleSelectAllMods() {
		if (allModsSelected) {
			const visible = new Set(filteredMods.map(mod => mod.name));
			selectedModNames = selectedModNames.filter(name => !visible.has(name));
		} else {
			selectedModNames = [...new Set([...selectedModNames, ...filteredMods.map(mod => mod.name)])];
		}
	}

	function toggleModSelection(name: string) {
		if (selectedModNames.includes(name)) {
			selectedModNames = selectedModNames.filter(n => n !== name);
		} else {
			selectedModNames = [...selectedModNames, name];
		}
	}

	function handleToggleFreeze(mod: FileTreeEntry) {
		const name = mod.name.replace(/\.disabled$/, '');
		if (frozenModNames.includes(name)) {
			frozenModNames = frozenModNames.filter(n => n !== name);
		} else {
			frozenModNames = [...frozenModNames, name];
		}
		try { localStorage.setItem(`luxmc:frozen-mods:${instanceId}`, JSON.stringify(frozenModNames)); }
		catch { toast(uiText("ui.1a50574dacc105fc"), "warning"); }
	}

	function isUpdateFrozen(update: ModUpdateItem) {
		return instanceMods.some(mod => frozenModSet.has(mod.name.replace(/\.disabled$/, '')) && modRowInfo.get(mod.name)?.update?.projectId === update.projectId);
	}

	function handleCopyModLink(mod: FileTreeEntry) {
		const raw = mod.name.replace(/\.disabled$/, '').replace(/\.(jar|zip)$/, '');
		const url = `https://modrinth.com/mods?q=${encodeURIComponent(parseModMeta(mod.name).title)}`;
		if (navigator.clipboard) {
			navigator.clipboard.writeText(url).then(() => {
				toast("Link do mod copiado!", "success");
			}).catch(() => {
				toast(`Mod: ${raw}`, "info");
			});
		}
	}

	function handleShowModFile(_mod: FileTreeEntry) {
		if (instanceId) {
			instanceModsOpenFolder(instanceId).catch(() => {});
		}
	}

	async function handleSyncMod(_mod: FileTreeEntry) {
		toast("Sincronizando mod...", "info");
		await refreshAllData();
	}

	function handleSwapVersion(mod: FileTreeEntry) {
		const raw = mod.name.replace(/\.disabled$/, '').replace(/\.(jar|zip)$/, '');
		import("$app/navigation").then(({ goto }) => {
			goto(`${contentCatalogUrl}&search=${encodeURIComponent(raw)}`);
		});
	}

	function parseModMeta(fileName: string) {
		const clean = fileName.replace(/\.disabled$/, '').replace(/\.(jar|zip|mrpack)$/, '');
		const match = clean.match(/^(.*?)[-_+vV]?((\d+\.[\d.]+[a-zA-Z0-9_-]*))$/);
		if (match && match[1] && match[2]) {
			const title = match[1].replace(/[-_]/g, ' ').trim() || clean;
			return {
				title,
				version: match[2],
				author: "Mod Developer"
			};
		}
		return {
			title: clean.replace(/[-_]/g, ' '),
			version: "1.0.0",
			author: "Mod Developer"
		};
	}

	const selectedModSet = $derived(new Set(selectedModNames));
	const frozenModSet = $derived(new Set(frozenModNames));

	function findModUpdate(fileName: string, displayName: string): ModUpdateItem | null {
		const lowerName = displayName.toLowerCase();
		for (const u of availableModUpdates) {
			if (
				(u.fileName &&
					(fileName === u.fileName ||
						fileName === u.fileName + ".disabled" ||
						fileName.startsWith(u.fileName.replace(".jar", "")))) ||
				(u.projectName && lowerName.includes(u.projectName.toLowerCase())) ||
				(u.projectId && lowerName.includes(u.projectId.toLowerCase()))
			) {
				return u;
			}
		}
		return null;
	}

	interface ModRowInfo {
		displayName: string;
		author: string;
		version: string;
		badge: { initials: string; theme: string };
		update: ModUpdateItem | null;
	}

	const modRowInfo = $derived.by(() => {
		const map = new Map<string, ModRowInfo>();
		for (const mod of instanceMods) {
			const meta = parseModMeta(mod.name);
			const rawName = mod.name.replace(".disabled", "").replace(".jar", "");
			const displayName =
				rawName.includes("_") && /^\d+_\d+$/.test(rawName)
					? "Mod #" + rawName.split("_")[0]
					: meta.title;
			map.set(mod.name, {
				displayName,
				author: meta.author,
				version: meta.version,
				badge: getModBadge(displayName),
				update: findModUpdate(mod.name, displayName)
			});
		}
		return map;
	});

    type DataSection = "mods" | "resourcepacks" | "shaders" | "datapacks" | "mundos" | "galeria" | "ficheiros" | "configuracoes";
    const loadedSections = new Set<string>();
    const sectionRequests = new Map<string, Promise<void>>();
    const sectionRefreshes = new Set<string>();
    const resolvedMetadata = new Set<string>();
    let dataGeneration = 0;
    let pendingLoads = 0;
    let loadingWorlds = $state(false);
    const worldRequests = new Map<string, Promise<WorldDetail[]>>();
    function readWorlds(id: string) {
        const pending = worldRequests.get(id);
        if (pending) return pending;
        const request = instanceWorldsList(id).finally(() => worldRequests.delete(id));
        worldRequests.set(id, request);
        return request;
    }
    let metadataTimer: ReturnType<typeof setTimeout> | undefined;

    const iconQueue = new Map<string, { name: string; folder: string; id: string; key: string }>();
    const iconEntries = new WeakMap<FileTreeEntry[], Map<string, FileTreeEntry>>();
    function applyIconEntries(entries: FileTreeEntry[], icons: Array<{ iconKey: string; icon: string | null; resolved: boolean }>) {
        if (!entries.length) return;
        let byKey = iconEntries.get(entries);
        const expected = entries.reduce((total, entry) => total + (entry.iconKey ? 1 : 0), 0);
        if (!byKey || byKey.size !== expected || icons.some(icon => !byKey!.has(icon.iconKey))) {
            byKey = new Map(entries.filter(entry => entry.iconKey).map(entry => [entry.iconKey!, entry]));
            iconEntries.set(entries, byKey);
        }
        for (const icon of icons) {
            const entry = byKey.get(icon.iconKey);
            if (!entry || entry.icon === icon.icon && entry.iconResolved === icon.resolved) continue;
            if (!icon.icon && entry.icon) continue;
            entry.icon = icon.icon;
            entry.iconResolved = icon.resolved;
        }
    }
    onMount(() => subscribeContentIcons(icons => {
        for (const entries of [instanceMods, resourcePacks, shaderPacks, dataPacks]) applyIconEntries(entries, icons);
    }));
    const iconRequested = new Set<string>();
    let iconTimer: ReturnType<typeof setTimeout> | undefined;
    let iconBusy = false;
    const iconLookups: Array<{ id: string; folder: string; names: string[]; apply: (icons: Awaited<ReturnType<typeof instanceContentIcons>>) => void }> = [];
    let lookupBusy = false;
    async function flushIconLookups() {
        if (lookupBusy) return;
        lookupBusy = true;
        try {
            await Promise.all(Array.from({ length: 2 }, async () => {
                while (iconLookups.length) {
                    const lookup = iconLookups.shift()!;
                    if (!instanceAlive || lookup.id !== instanceId) continue;
                    await instanceContentIcons(lookup.id, lookup.folder, lookup.names, true).then(lookup.apply).catch(() => {});
                }
            }));
        } finally { lookupBusy = false; }
    }
    function queueContentIcons(entries: FileTreeEntry[], folder: string) {
        for (const entry of entries) {
            if (!entry.iconKey || entry.iconResolved || entry.icon || iconRequested.has(entry.iconKey)) continue;
            iconRequested.add(entry.iconKey);
            iconQueue.set(entry.iconKey, { name: entry.name, folder, id: instanceId, key: entry.iconKey });
        }
        clearTimeout(iconTimer);
        iconTimer = setTimeout(() => void flushContentIcons(), 0);
    }
    function warmIcons(icons: Array<{icon?: string | null}>) {
        warmContentImages(icons);
    }
    async function flushContentIcons() {
        if (iconBusy) return;
        iconBusy = true;
        try {
            await Promise.all(Array.from({ length: 2 }, async () => {
            while (iconQueue.size) {
                const first = iconQueue.values().next().value!;
                const batch = [...iconQueue.values()].filter(entry => entry.id === first.id && entry.folder === first.folder).slice(0, 32);
                for (const entry of batch) iconQueue.delete(entry.key);
                const apply = (icons: Awaited<ReturnType<typeof instanceContentIcons>>) => {
                    if (!instanceAlive || instanceId !== first.id) return;
                    rememberContentIcons(icons);
                    warmIcons(icons);
                    const entries = first.folder === 'mods' ? instanceMods : first.folder === 'resourcepacks' ? resourcePacks : first.folder === 'shaderpacks' ? shaderPacks : first.folder === `saves/${datapackWorld}/datapacks` ? dataPacks : [];
                    applyIconEntries(entries, icons);
                };
                try {
                    const local = await instanceContentIcons(first.id, first.folder, batch.map(entry => entry.name));
                    apply(local);
                    const missing = local.filter(entry => !entry.resolved).map(entry => entry.name);
                    if (missing.length) { iconLookups.push({ id: first.id, folder: first.folder, names: missing, apply }); void flushIconLookups(); }
                } catch { for (const entry of batch) iconRequested.delete(entry.key); }
            }
            }));
        } finally { iconBusy = false; void flushIconLookups(); }
    }
    function loadContentIcon(node: HTMLElement, initial: { entry: FileTreeEntry; folder: string }) {
        let value = initial;
        const request = () => {
            const { entry, folder } = value;
            if (!entry.iconKey || entry.iconResolved || entry.icon) return;
            if (iconRequested.has(entry.iconKey)) {
                const queued = iconQueue.get(entry.iconKey);
                if (queued) { iconQueue.delete(entry.iconKey); const rest = [...iconQueue]; iconQueue.clear(); iconQueue.set(entry.iconKey,queued); for (const [key,value] of rest) iconQueue.set(key,value); }
                else {
                    const index = iconLookups.findIndex(lookup => lookup.id === instanceId && lookup.folder === folder && lookup.names.includes(entry.name));
                    if (index > 0) iconLookups.unshift(iconLookups.splice(index, 1)[0]);
                }
                return;
            }
            iconRequested.add(entry.iconKey);
            iconQueue.set(entry.iconKey, { name: entry.name, folder, id: instanceId, key: entry.iconKey });
            clearTimeout(iconTimer);
            iconTimer = setTimeout(() => void flushContentIcons(), 30);
        };
        const observer = new IntersectionObserver(entries => { if (entries.some(entry => entry.isIntersecting)) request(); }, { rootMargin: '100px' });
        observer.observe(node);
        return { update(next: typeof initial) { value = next; if (node.getBoundingClientRect().top < window.innerHeight + 100) request(); }, destroy() { observer.disconnect(); } };
    }

    async function loadSection(section: DataSection, force = false) {
        const id = instanceId;
        if (!id) return;
        const path = fileSubPath;
        const world = datapackWorld;
        const key = `${id}:${section}:${section === "ficheiros" ? path : section === "datapacks" ? world : ""}`;
        const generation = dataGeneration;
        const pending = sectionRequests.get(key);
        if (pending) { if (force) sectionRefreshes.add(key); await pending; return; }
        if (generation !== dataGeneration || (!force && loadedSections.has(key))) return;
        pendingLoads++;
        isLoadingData = true;
        if (section === "mundos") loadingWorlds = true;
        const request = (async () => {
            const current = () => instanceAlive && generation === dataGeneration && id === instanceId && (section !== "ficheiros" || path === fileSubPath);
            if (section === "configuracoes") {
                const specs = await getSystemSpecs();
                if (!current()) return;
                if (specs?.totalRamMb > 0) systemRamMb = specs.totalRamMb;
                gpuInfo = await optimizerDetectGpu();
                if (!current()) return;
                if (!current()) return;
                await detectJava();
            } else if (section === "mundos") {
                const data = await readWorlds(id);
                if (current()) worldsList = data;
            } else if (section === "galeria") {
                const data = await instancesScreenshots(id);
                if (current()) screenshotsList = data;
            } else {
                if (section === "datapacks") {
                    const worlds = await readWorlds(id);
                    if (!current() || (world && world !== datapackWorld)) return;
                    worldsList = worlds;
                    if (!worldsList.some(world => world.folderName === datapackWorld)) datapackWorld = worldsList[0]?.folderName || "";
                    if (!datapackWorld) { dataPacks = []; loadedSections.add(key); return; }
                }
                const folder = section === "datapacks" ? `saves/${datapackWorld}/datapacks` : section === "ficheiros" ? path || undefined : section === "shaders" ? "shaderpacks" : section;
                const tree = await instanceFileTree(id, folder);
                const data = hydrateContentIcons(section === 'ficheiros' ? tree : instanceContentEntries(tree, folder || ''));
                if (!current() || (section === "datapacks" && folder !== `saves/${datapackWorld}/datapacks`)) return;
                if (section === "mods") {
                    instanceMods = data;
                    if (!resolvedMetadata.has(id)) {
                        resolvedMetadata.add(id);
                        metadataTimer = setTimeout(() => {
                            void (async () => {
                                const results = await Promise.allSettled([
                                    data.some(mod => /^\d+(_\d+)?\.jar$/.test(mod.name.replace('.disabled', ''))) ? modsResolveNames(id) : Promise.resolve(0),
                                    Promise.resolve(0)
                                ]);
                                const changed = results.reduce((total,result) => total + (result.status === "fulfilled" ? result.value : 0), 0);
                                if (current() && changed > 0) await loadSection("mods", true);
                            })().catch(() => {});
                        }, 0);
                    }
                } else if (section === "resourcepacks") resourcePacks = data;
                else if (section === "shaders") shaderPacks = data;
                else if (section === "datapacks") dataPacks = data;
                else fileTree = data;
                if (folder && (['mods', 'resourcepacks', 'shaderpacks'].includes(folder) || section === 'datapacks') && settings.value.preloadContentIcons !== false) { warmIcons(data); queueContentIcons(data, folder); }
            }
            if (current()) loadedSections.add(key);
        })().catch(error => {
            if (generation === dataGeneration) toast(uiText("ui.24951c37dc7ac3cd") + String(error), "error");
        }).finally(() => {
            const refresh = sectionRequests.get(key) === request && sectionRefreshes.delete(key);
            if (sectionRequests.get(key) === request) sectionRequests.delete(key);
            pendingLoads--;
            isLoadingData = pendingLoads > 0;
            if (section === "mundos" && generation === dataGeneration) loadingWorlds = false;
            if (refresh && instanceAlive && generation === dataGeneration && id === instanceId && (section !== "ficheiros" || path === fileSubPath) && (section !== "datapacks" || !world || world === datapackWorld)) void loadSection(section, true);
        });
        sectionRequests.set(key, request);
        await request;
    }

    $effect(() => {
        const id = instanceId;
        untrack(() => {
            dataGeneration++;
            iconQueue.clear(); iconLookups.length = 0; iconRequested.clear(); clearTimeout(iconTimer);
            loadedSections.clear();
            sectionRequests.clear();
            sectionRefreshes.clear();
            resolvedMetadata.clear();
            mainTab = "conteudo"; subTab = "mods";
            searchQuery = ""; debouncedSearch = ""; selectedModNames = []; activeMenuMod = null; availableModUpdates = [];
            try {
                const saved: unknown = JSON.parse(localStorage.getItem(`luxmc:frozen-mods:${id}`) ?? '[]');
                frozenModNames = Array.isArray(saved) ? saved.filter((name): name is string => typeof name === 'string').slice(0, 10000) : [];
            } catch { frozenModNames = []; }
            instanceMods = []; resourcePacks = []; shaderPacks = []; dataPacks = [];
            worldsList = []; loadingWorlds = false; datapackWorld = ""; screenshotsList = []; fileTree = [];
            fileSubPath = ""; fileBreadcrumbs = [];
            shieldResult = null; hasAutoScannedShield = false;
            const generation = dataGeneration;
            const version = activeProfile?.mcVersion;
            if (id && version) void versionsCheckInstalled(version).then(value => {
                if (generation === dataGeneration) isInstalled = value;
            }).catch(() => {});
        });
        return () => { dataGeneration++; clearTimeout(metadataTimer); };
    });

    $effect(() => {
        if (settingsOpen && instanceId) untrack(() => { void loadSection("configuracoes"); });
    });

    $effect(() => {
        const id = instanceId;
		if (mainTab === "quickplay") return;
        const section: DataSection = mainTab === "conteudo" ? subTab : mainTab;
        if (section === "ficheiros") fileSubPath;
        if (id) untrack(() => { void loadSection(section, section === "mundos"); });
    });

    let lastGameRunning = false;
    $effect(() => {
        const running = appState.isGameRunning;
        const exited = lastGameRunning && !running;
        lastGameRunning = running;
        if (exited) untrack(() => {
            loadedSections.clear();
            if (mainTab === "mundos" || mainTab === "conteudo" && subTab === "datapacks") void loadSection(mainTab === "mundos" ? "mundos" : "datapacks", true);
        });
    });

    onMount(() => {
        const refresh = () => {
            if (document.hidden) return;
            if (mainTab === "mundos" || mainTab === "conteudo" && subTab === "datapacks") void loadSection(mainTab === "mundos" ? "mundos" : "datapacks", true);
        };
        window.addEventListener('focus', refresh);
        document.addEventListener('visibilitychange', refresh);
        return () => { window.removeEventListener('focus', refresh); document.removeEventListener('visibilitychange', refresh); };
    });

    const syncedModCounts = new Set<string>();
    $effect(() => {
        const id = instanceId;
        if (!id || syncedModCounts.has(id)) return;
        syncedModCounts.add(id);
        void instanceSyncModCount(id).then(count => {
            if (!instanceAlive || id !== instanceId) return;
            profiles.update(id, { modCount: count });
        }).catch(() => {});
    });

    async function refreshAllData() {
        loadedSections.clear();
        if (!instanceId) return;
        await Promise.allSettled((["mods", "resourcepacks", "shaders", "datapacks", "mundos", "galeria", "ficheiros"] as const).map(section => loadSection(section, true)));
    }

	async function handleToggleMod(mod: FileTreeEntry) {
		if (isChangingMods) return;
		isChangingMods = true;
		const id = instanceId;
		const isCurrentlyDisabled = mod.name.endsWith(".disabled");
		try {
			await instanceModToggle(id, mod.name, isCurrentlyDisabled);
			if (!instanceAlive || id !== instanceId) return;
			await loadSection("mods", true);
		} catch (e) {
			toast(uiText("ui.602701edd10dcc87") + String(e), "error");
		} finally { isChangingMods = false; }
	}

	async function handleDeleteMod(mod: FileTreeEntry) {
		try {
			await instanceModDelete(instanceId, mod.name);
			playSound("delete");
			await loadSection("mods", true);
			void profiles.refresh();
		} catch (e) {
			toast(uiText("ui.882c8bee40eaf46f") + String(e), "error");
		}
	}

	async function handleAddModFile() {
		try {
			const selected = await open({
				title: uiText("ui.1811d33a8372f4f0"),
				multiple: true,
				filters: [{ name: "Mod do Minecraft (.jar)", extensions: ["jar"] }]
			});
			if (!selected) return;
			const paths = Array.isArray(selected) ? selected : [selected];
			let added = 0;
			const failed: string[] = [];
			for (const p of paths) {
				try {
					await instanceModAdd(instanceId, p);
					added++;
				} catch (error) {
					console.error("instance_mod_add failed:", p, error);
					failed.push(`${p.split(/[\\/]/).pop()}: ${String(error)}`);
				}
			}
			await refreshAllData();
			if (added) toast(uiText("ui.130c4ba5e16f85ca", {arg0: (added)}), "success");
			if (failed.length) toast(uiText("ui.a10afc7c4031c1c0", {arg0: (failed.length), arg1: (failed.slice(0, 2).join("; "))}), "error");
		} catch (e) {
			toast(uiText("ui.6de32492351b3bfe") + String(e), "error");
		}
	}

	async function handleOpenModsFolder() {
		try {
			await instanceModsOpenFolder(instanceId);
		} catch (e) {
			toast(uiText("ui.251b9aac7e9713f4") + String(e), "error");
		}
	}

	function isModsFileDrag(e: DragEvent): boolean {
		if (subTab !== "mods" || isImportingDrop) return false;
		const types = e.dataTransfer?.types;
		if (!types) return false;
		return Array.from(types).includes("Files");
	}

	function handleModsDragEnter(e: DragEvent) {
		if (!isModsFileDrag(e)) return;
		e.preventDefault();
		modsDragDepth += 1;
		modsDragOver = true;
	}

	function handleModsDragOver(e: DragEvent) {
		if (!isModsFileDrag(e)) return;
		e.preventDefault();
		if (e.dataTransfer) e.dataTransfer.dropEffect = "copy";
	}

	function handleModsDragLeave() {
		if (!modsDragOver) return;
		modsDragDepth = Math.max(0, modsDragDepth - 1);
		if (modsDragDepth === 0) modsDragOver = false;
	}

	function fileToBase64(file: Blob): Promise<string> {
		return new Promise((resolve, reject) => {
			const reader = new FileReader();
			reader.onload = () => {
				const raw = String(reader.result ?? "");
				const sep = raw.indexOf(",");
				resolve(sep >= 0 ? raw.slice(sep + 1) : raw);
			};
			reader.onerror = () => reject(reader.error ?? new Error(uiText("ui.4a07e3a9501f9478")));
			reader.readAsDataURL(file);
		});
	}

	async function handleModsDrop(e: DragEvent) {
		e.preventDefault();
		modsDragDepth = 0;
		modsDragOver = false;
		if (subTab !== "mods" || isImportingDrop) return;

		const files = Array.from(e.dataTransfer?.files ?? []);
		const jars = files.filter((f) => f.name.toLowerCase().endsWith(".jar"));
		if (!jars.length) {
			toast(uiText("ui.43da397ce0b54e88"), "error");
			return;
		}

		isImportingDrop = true;
		let added = 0;
		const failed: string[] = [];
		try {
			for (const file of jars) {
				if (file.size > 128 * 1024 * 1024) {
					failed.push(`${file.name}: maior que 128 MB`);
					continue;
				}
				try {
					const direct = (file as unknown as { path?: string }).path;
					let ok = false;
					if (direct) {
						try {
							await instanceModAdd(instanceId, direct);
							ok = true;
						} catch (err) {
							console.warn(uiText("ui.8f7680e47215af89"), err);
						}
					}
					if (!ok) {
						const data = await fileToBase64(file);
						await instanceModAddBytes(instanceId, file.name, data);
					}
					added += 1;
				} catch (error) {
					console.error("drop import failed:", file.name, error);
					failed.push(`${file.name}: ${String(error)}`);
				}
			}
			await refreshAllData();
			if (added) toast(uiText("ui.130c4ba5e16f85ca", {arg0: (added)}), "success");
			if (failed.length) toast(uiText("ui.a10afc7c4031c1c0", {arg0: (failed.length), arg1: (failed.slice(0, 2).join("; "))}), "error");
		} finally {
			isImportingDrop = false;
		}
	}

	async function navigateToFolder(folderName: string) {
		fileBreadcrumbs = [...fileBreadcrumbs, folderName];
		fileSubPath = fileBreadcrumbs.join("/");
		await loadSection("ficheiros", true);
	}

	async function navigateBreadcrumb(index: number) {
		if (index < 0) {
			fileBreadcrumbs = [];
			fileSubPath = "";
		} else {
			fileBreadcrumbs = fileBreadcrumbs.slice(0, index + 1);
			fileSubPath = fileBreadcrumbs.join("/");
		}
		await loadSection("ficheiros", true);
	}

	async function navigateUp() {
		if (fileBreadcrumbs.length > 0) {
			fileBreadcrumbs = fileBreadcrumbs.slice(0, -1);
			fileSubPath = fileBreadcrumbs.join("/");
			await loadSection("ficheiros", true);
		}
	}

	async function handleOpenFile(file: FileTreeEntry) {
		if (file.isDir) {
			await navigateToFolder(file.name);
		} else {
			if (file.size > 300000) {
				toast(uiText("ui.21f8ab933ab2229b", {arg0: (Math.round(file.size / 1024))}), "info");
				return;
			}
			const isText = /\.(txt|json|properties|toml|log|cfg|mcmeta|yaml|yml|ini|csv|md|sh|lock|json5)$/i.test(file.name);
			if (isText) {
				try {
					const content = await instanceFileRead(instanceId, file.path);
					activeEditorFile = { path: file.path, name: file.name, content };
				} catch (e) {
					toast(uiText("ui.536cc065f204a1c1") + String(e), "error");
				}
			} else {
				toast(uiText("ui.e3785c74af0bd42f", {arg0: (Math.round(file.size / 1024))}), "info");
			}
		}
	}

	async function handleSaveEditorFile() {
		if (!activeEditorFile) return;
		isSavingEditor = true;
		try {
			await instanceFileWrite(instanceId, activeEditorFile.path, activeEditorFile.content);
			toast("Arquivo salvo com sucesso!", "success");
		} catch (e) {
			toast(uiText("ui.18e5596b3983ad06") + String(e), "error");
		} finally {
			isSavingEditor = false;
		}
	}

	let pendingDeleteConfirm = $state<{
		kind: "file" | "world";
		label: string;
		target: string;
	} | null>(null);
	let confirmingDeleteBusy = $state(false);

	function handleDeleteFileEntry(file: FileTreeEntry) {
		pendingDeleteConfirm = {
			kind: "file",
			label: uiText("ui.3d4f9b19fb69e3dc", { arg0: file.name }),
			target: file.path
		};
	}

	function handleDeleteWorld(folderName: string) {
		if (!instanceId) return;
		pendingDeleteConfirm = {
			kind: "world",
			label: uiText("ui.2538b779c071153e", { arg0: folderName }),
			target: folderName
		};
	}

	async function executePendingDelete() {
		const item = pendingDeleteConfirm;
		if (!item || confirmingDeleteBusy) return;
		confirmingDeleteBusy = true;
		try {
			if (item.kind === "file") {
				await instanceFileDelete(instanceId, item.target);
				playSound("delete");
				fileTree = await instanceFileTree(instanceId, fileSubPath || undefined).catch(() => []);
				toast("Arquivo excluído.", "success");
			} else {
				await instanceWorldDelete(instanceId, item.target);
				playSound("delete");
				worldsList = worldsList.filter((w) => w.folderName !== item.target);
				toast("Mundo excluído.", "success");
			}
			pendingDeleteConfirm = null;
		} catch (e) {
			const prefix = item.kind === "file" ? uiText("ui.f1e8ee7a5d4f9972") : uiText("ui.6cea4ae536ae622b");
			toast(prefix + String(e), "error");
		} finally {
			confirmingDeleteBusy = false;
		}
	}

	let isImportingWorld = $state(false);

	async function handleImportWorld() {
		if (!instanceId || isImportingWorld) return;
		try {
			const selected = await open({
				multiple: false,
				directory: false,
				title: uiText("ui.c2a914f873589639"),
				filters: [
					{ name: uiText("ui.fb1184809a30129e"), extensions: ["zip"] },
					{ name: uiText("ui.d2385f159b9df3d6"), extensions: ["*"] }
				]
			});
			if (!selected) return;
			const filePath = typeof selected === "string" ? selected : selected[0];
			if (!filePath) return;

			isImportingWorld = true;
			toast(uiText("ui.dfdec63dbc7386d1"), "info");
			const imported = await instanceWorldImport(instanceId, filePath);
			playSound("achievement");
			toast(uiText("ui.33f1b4853e2883a1", {arg0: (imported.name)}), "success");
			worldsList = await instanceWorldsList(instanceId);
		} catch (e) {
			toast(uiText("ui.3df571bd0d6c5ef9") + String(e), "error");
		} finally {
			isImportingWorld = false;
		}
	}

	async function handleImportWorldFolder() {
		if (!instanceId || isImportingWorld) return;
		try {
			const selected = await open({
				multiple: false,
				directory: true,
				title: uiText("ui.5e4b17f0588ebccd")
			});
			if (!selected) return;
			const folderPath = typeof selected === "string" ? selected : selected[0];
			if (!folderPath) return;

			isImportingWorld = true;
			toast(uiText("ui.3a897767fb77dda4"), "info");
			const imported = await instanceWorldImport(instanceId, folderPath);
			playSound("achievement");
			toast(uiText("ui.33f1b4853e2883a1", {arg0: (imported.name)}), "success");
			worldsList = await instanceWorldsList(instanceId);
		} catch (e) {
			toast(uiText("ui.3df571bd0d6c5ef9") + String(e), "error");
		} finally {
			isImportingWorld = false;
		}
	}

	async function checkDoctorConflictsManual() {
		const targetProfileId = activeProfile?.id || instanceId || "";
		try {
			const res = await doctorCheckInstanceConflicts(targetProfileId);
			if (res.hasConflicts) {
				pendingLaunchConflicts = res;
				showModConflictModal = true;
			} else {
				toast(uiText("ui.102a8ab0170c6104"), "success");
			}
		} catch (e) {
			toast(uiText("ui.3f8f4932b9580466") + String(e), "error");
		}
	}

	let launchResetTimer: ReturnType<typeof setTimeout> | null = null;
	let launchGuard = false;

	$effect(() => {
		const profileId = instanceId;
		if (!profileId || typeof localStorage === "undefined") return;
		try {
			const saved = JSON.parse(localStorage.getItem(`luxmc-quickplay-${profileId}`) || "[]");
			quickPlayRecent = Array.isArray(saved) ? [...new Set(saved.filter((value): value is string => typeof value === "string"))].slice(0, 5) : [];
		} catch {
			quickPlayRecent = [];
		}
	});

	async function handleQuickPlay(address = quickPlayAddress) {
		const match = address.trim().match(/^(\[[0-9a-f:]+\]|[a-z0-9](?:[a-z0-9.-]*[a-z0-9])?)(?::(\d{1,5}))?$/i);
		const port = match?.[2] ? Number(match[2]) : 25565;
		if (!match || !match[1] || port < 1 || port > 65535) {
			toast("Informe um endereço de servidor válido, por exemplo: mc.exemplo.net:25565.", "error");
			return;
		}
		const host = match[1];
		const normalizedAddress = `${match[1]}${match[2] ? `:${port}` : ""}`;
		quickPlayAddress = normalizedAddress;
		quickPlayRecent = [normalizedAddress, ...quickPlayRecent.filter((saved) => saved !== normalizedAddress)].slice(0, 5);
		try { localStorage.setItem(`luxmc-quickplay-${instanceId}`, JSON.stringify(quickPlayRecent)); } catch {}
		await handlePlay(false, undefined, { host, port });
	}

	async function handlePlay(skipConflictCheck: boolean = false, quickPlayWorld?: string, quickPlayServer?: { host: string; port: number }) {
		if (launchGuard || appState.isLaunching) return;
		launchGuard = true;
		try {
			await runPlay(skipConflictCheck, quickPlayWorld, quickPlayServer);
		} finally {
			launchGuard = false;
		}
	}

	async function runPlay(skipConflictCheck: boolean = false, quickPlayWorld?: string, quickPlayServer?: { host: string; port: number }) {
		if (launchResetTimer) {
			clearTimeout(launchResetTimer);
			launchResetTimer = null;
		}
		if (appState.isLaunching) return;

		const launchProfile = activeProfile;
		const targetProfileId = launchProfile?.id || instanceId || "";
		appState.launchingProfileId = targetProfileId;
		appState.isLaunching = true;
		appState.launchStatusText = uiText("launchProgress.checkingInstance");
		const stopLaunchFeedback = () => {
			appState.isLaunching = false;
			appState.launchingProfileId = null;
			appState.launchStatusText = "";
		};
		const accountPromise = (async () => {
			let userUuid = account.value?.uuid;
			let userAccId = account.value?.id || userUuid;
			if (!userUuid) {
				const devAcc = await authDevLogin();
				account.value = {
					id: devAcc.id,
					username: devAcc.username,
					uuid: devAcc.uuid,
					minecraftToken: devAcc.accessToken,
					expiresAt: devAcc.expiresAt ? (devAcc.expiresAt < 1e11 ? devAcc.expiresAt * 1000 : devAcc.expiresAt) : 0
				};
				userUuid = devAcc.uuid;
				userAccId = devAcc.id;
			}
			return { userUuid, userAccId };
		})();
		accountPromise.catch(() => {});
		if (!skipConflictCheck) {
			try {
				let readiness = await doctorInstanceReadiness(targetProfileId);
				if (!readiness.ready && readiness.conflicts.hasConflicts) {
					pendingLaunchConflicts = readiness.conflicts;
					showModConflictModal = true;
					stopLaunchFeedback();
					return;
				}
				if (!readiness.ready && readiness.repairable && !readiness.preparationRequired) {
					appState.launchingProfileId = targetProfileId;
					appState.isLaunching = true;
					appState.launchStatusText = uiText("ui.b6d484d52a57df94");
					toast(uiText("ui.5d2502a90ec845c1"), "info");
					try {
						const outcome = await doctorRepairAll(targetProfileId);
						for (const warning of outcome.warnings) toast(warning, "warning");
					} catch (repairError) {
						console.error("Auto repair failed:", repairError);
						toast(uiText("ui.793b29f6f9f9c6e2") + String(repairError), "error");
						stopLaunchFeedback();
						return;
					}
					readiness = await doctorInstanceReadiness(targetProfileId);
					if (!readiness.ready) {
						toast(readiness.blockers[0] || uiText("ui.0a6aaa8e4cd3261f"), "error");
						stopLaunchFeedback();
						return;
					}
				}
				if (!readiness.ready && !readiness.preparationRequired) {
					toast(uiText("ui.bb62da2d79a47c08", {arg0: (readiness.blockers[0] || uiText("ui.9e8298233a54f645"))}), "error");
					stopLaunchFeedback();
					return;
				}
				for (const warning of readiness.warnings) toast(warning, "info");
				const conflicts = readiness.conflicts;
				if (conflicts.hasConflicts) {
					pendingLaunchConflicts = conflicts;
					showModConflictModal = true;
					stopLaunchFeedback();
					return;
				}
			} catch (e) {
				toast(String(e), "error");
				stopLaunchFeedback();
				return;
			}
		}

		launchTiming.mark("readinessDone");
		appState.launchingProfileId = targetProfileId;
		appState.isLaunching = true;
		appState.launchStatusText = uiText("ui.21e7c4817452bf68");

		try {
			const { userUuid } = await accountPromise;

			const verId = launchProfile?.mcVersion || "1.20.4";



			const globalVulkan = typeof window !== "undefined" && localStorage.getItem("luxmc_enable_vulkan") === "true";
			const isVulkan = globalVulkan || launchProfile?.useVulkan === true;
			const skinToPass = activeSkinStore.current.skinUrl || account.value?.skinUrl || null;
			const effectiveCape = activeSkinStore.current.hasCape
				? (activeSkinStore.current.customCapeUrl || (activeSkinStore.current.capeType && activeSkinStore.current.capeType !== "none" ? getFullCapeDataUrl(activeSkinStore.current.capeType) : null))
				: (account.value?.capeUrl || null);
			const result = await launchGame({
				versionId: verId,
				accountId: userUuid || "",
				profileId: targetProfileId,
				enableVulkan: isVulkan,
				skinUrl: skinToPass,
				skinVariant: activeSkinStore.current.type === "alex" ? "slim" : "classic",
				capeUrl: effectiveCape,
				quickPlaySingleplayer: quickPlayWorld || null,
				serverIp: quickPlayServer?.host ?? null,
				serverPort: quickPlayServer?.port ?? null
			});

			if (launchProfile) {
				const nextCount = (launchProfile.launchCount || 0) + 1;
				profiles.update(launchProfile.id, { launchCount: nextCount });
				profilesUpdate({
					id: launchProfile.id,
					lastPlayed: new Date().toISOString(),
					launchCount: nextCount,
				}).catch(() => {});
			}

			const pNameLower = (launchProfile?.name || "").toLowerCase();
			const modpackCover = (launchProfile?.icon && (launchProfile.icon.startsWith("http") || launchProfile.icon.startsWith("data:")))
				? launchProfile.icon
				: pNameLower.includes("better mc") || pNameLower.includes("bmc")
				? "https://raw.githubusercontent.com/predabr/luxmc/main/build/modpack_better_mc.webp"
				: pNameLower.includes("pixelmon") || pNameLower.includes("cobblemon")
				? "https://raw.githubusercontent.com/predabr/luxmc/main/build/modpack_cobblemon.webp"
				: pNameLower.includes("fabulously optimized") || pNameLower.includes("fo")
				? "https://raw.githubusercontent.com/predabr/luxmc/main/build/modpack_fo.webp"
				: "https://luxmc-official-3.sldz.shop/assets/logo.png?v=4.1.8";

			const loaderText = launchProfile?.loader ? launchProfile.loader.toUpperCase() : "Vanilla";
			const activeModCount = enabledModCount || launchProfile?.modCount || 0;
			const modCountText = activeModCount > 0 ? ` (${activeModCount} mods)` : "";

			if (settings.value.discordRpc !== false) {
				const privateMode = Boolean(settings.value.hideDiscordDetails || settings.value.streamerMode);
				discordSetActivity({
					inGame: true,
					details: privateMode ? "Jogando Minecraft" : (launchProfile?.name || "Minecraft"),
					state: privateMode ? "Luxmc Launcher" : `Minecraft ${verId} · ${loaderText}${modCountText}`,
					largeText: privateMode ? "Minecraft via Luxmc" : (launchProfile?.name || `Minecraft ${verId}`),
					largeImage: privateMode ? "https://luxmc-official-3.sldz.shop/assets/logo.png?v=4.1.8" : modpackCover,
					smallImage: "grass",
					smallText: `Luxmc · ${loaderText}`,
					startTime: Math.floor(Date.now() / 1000),
					clientId: settings.value.discordClientId || undefined,
					buttons: [
						{ label: uiText("ui.4c8757fab2a21345"), url: "https://luxmc-official-3.sldz.shop" },
						{ label: "Discord Oficial", url: "https://discord.gg/8EJyMWg59e" }
					]
				}).catch(() => {});
			}

			gamingStats.onGameStart(targetProfileId);
			appState.isGameRunning = true;
			appState.activeGameDetails = {
				profileId: targetProfileId,
				name: launchProfile?.name || "Minecraft",
				version: verId,
				loader: launchProfile?.loader || "vanilla"
			};
			if (launchProfile?.id) profiles.setLastPlayed(launchProfile.id);
			appState.launchStatusText = uiText("ui.56374a8d934236e2", {arg0: (result.pid)});
            void handlePostLaunchActions(result.pid);
		} catch (e) {
			console.error("Launch error:", e);
			toast(uiText("ui.ea9a9c9188e1f662") + String(e), "error");
			appState.launchStatusText = "";
			appState.isGameRunning = false;
		} finally {
			appState.isLaunching = false;
			appState.launchingProfileId = null;
			appState.launchStatusText = "";
		}
	}

	async function handleStopGame() {
		try {
			appState.isStopping = true;
			appState.wasManuallyTerminated = true;
			await stopGame();
			appState.isGameRunning = false;
			gamingStats.onGameExit();
		} catch (e) {
			appState.isGameRunning = false;
			gamingStats.onGameExit();
			toast(uiText("ui.f635cd0acfe6def9") + String(e), "error");
		} finally {
			appState.isStopping = false;
		}
	}

	async function handleAddResourcePack(packType: "shaderpacks" | "datapacks" | "resourcepacks" = "resourcepacks") {
		const label = packType === 'shaderpacks' ? 'Shader' : packType === 'datapacks' ? 'Datapack' : uiText("ui.963f78de2df74f50");
		try {
			const selected = await open({
				title: uiText("ui.3afa608d3f7b29df", {arg0: (label)}),
				multiple: true,
				filters: [{ name: "Arquivo Compactado (.zip)", extensions: ["zip"] }]
			});
			if (!selected) return;
			const paths = Array.isArray(selected) ? selected : [selected];
			for (const p of paths) {
				await instancePackAdd(instanceId, packType, p, packType === "datapacks" ? datapackWorld : undefined);
			}
			toast(uiText("ui.fd5be19f7f80fe28", {arg0: (paths.length), arg1: (label.toLowerCase())}), "success");
			await refreshAllData();
		} catch (e) {
			toast(uiText("ui.9723ec0453e0c16f") + String(e), "error");
		}
	}

	async function handleDeletePack(fileName: string, packType: "shaderpacks" | "datapacks" | "resourcepacks") {
		try {
			await instancePackDelete(instanceId, packType, fileName, packType === "datapacks" ? datapackWorld : undefined);
			playSound("delete");
			await refreshAllData();
		} catch (e) {
			toast(uiText("ui.22fc4b84ee52a446") + String(e), "error");
		}
	}

	async function handleOpenPackFolder(packType: "shaderpacks" | "datapacks" | "resourcepacks") {
		try {
			await instancePackOpenFolder(instanceId, packType, packType === "datapacks" ? datapackWorld : undefined);
		} catch (e) {
			toast(uiText("ui.b9f5a23e16422403") + String(e), "error");
		}
	}

	async function handleDeleteScreenshot(path: string) {
		try {
			await screenshotDelete(path);
			playSound("delete");
			screenshotsList = screenshotsList.filter(s => s.path !== path);
		} catch (e) {
			toast(uiText("ui.2132eacd3690c6de") + String(e), "error");
		}
	}

	async function checkModpackUpdate() {
        await modpackUpdates.check(instanceId, true).catch(() => {});
	}


	async function openInstanceFolder() {
		if (!instanceId) return;
		try {
			await instancesOpenFolder(instanceId);
		} catch (e) {
			toast(uiText("ui.b9f5a23e16422403") + String(e), "error");
		}
	}

	async function openScreenshotsFolder() {
		if (!instanceId) return;
		try {
			await screenshotsOpenFolder(instanceId);
		} catch (e) {
			toast(uiText("ui.4a03c8f6feb5584d") + String(e), "error");
		}
	}
</script>

<div class="lux-inst-page flex w-full select-none">

	<div class="flex min-w-0 flex-1 flex-col space-y-6 px-6 py-6">

		<a href="/instances" class={button({ variant: "ghost", size: "sm", class: "-ml-2 w-fit" })}>
			<ArrowLeft class="h-3.5 w-3.5" /> {uiText("common.back")}
		</a>

        <InstanceHero profile={activeProfile} banner={heroBanner} launching={isLaunching} running={appState.isGameRunning} stopping={appState.isStopping} status={launchStatusText} progress={downloadProgressPercent}
            javaLabel={javaRuntimes.find(runtime => runtime.path === activeProfile?.javaPath)?.versionString || (activeProfile?.javaPath ? 'Personalizado' : uiText("ui.b803f24d52edd7bc"))}
            onPlay={() => handlePlay()} onStop={handleStopGame} onSettings={() => settingsOpen = !settingsOpen}>
            {#snippet actions()}
                <button type="button" class={button({ variant: toolsExpanded ? 'secondary' : 'ghost', size: 'icon', class: 'h-12 w-12 rounded-full transition-transform duration-200 hover:scale-105 active:scale-95 motion-reduce:transition-none' })} aria-expanded={toolsExpanded} aria-controls="instance-toolbox" aria-label={uiText("settings.refinement.instanceTools")} title={uiText("settings.refinement.instanceTools")} onclick={() => toolsExpanded = !toolsExpanded}><MoreVertical class="h-5 w-5" /></button>
            {/snippet}
        </InstanceHero>
        {#if toolsExpanded}
            <section id="instance-toolbox" class="ml-auto w-full max-w-3xl rounded-lg border border-border bg-bg-elevated shadow-elevated" aria-label={uiText("settings.refinement.instanceTools")} in:fade={{ duration: 200 }} out:fade={{ duration: 140 }}>
                <header class="flex items-start justify-between gap-4 border-b border-border px-5 py-4">
                    <div class="min-w-0">
                        <p class="text-[11px] font-semibold uppercase tracking-wide text-fg-subtle">{uiText("settings.refinement.instanceTools")}</p>
                        <h2 class="mt-1 text-[15px] font-semibold text-fg">{uiText("ui.fa18e9c316c39701")}</h2>
                        <p class="mt-0.5 text-xs text-fg-muted">{uiText("ui.5cccec99fd3f2ff4")}</p>
                    </div>
                    <button type="button" class={button({ variant: 'ghost', size: 'icon' })} aria-label={uiText("common.close")} onclick={() => toolsExpanded = false}><X class="h-4 w-4" /></button>
                </header>
                <div class="grid gap-2 p-4 sm:grid-cols-2">
                    <button type="button" class={button({ variant: "secondary", class: "h-auto justify-start whitespace-normal p-3 text-left" })} onclick={() => showKeybindEditorModal = true}><Keyboard class="h-4 w-4 shrink-0 text-fg-muted" /><span><span class="block text-[13px] font-semibold">{uiText("ui.66098554bb521658")}</span><span class="mt-0.5 block text-xs font-normal text-fg-muted">{uiText("ui.2ed6f8926780ee51")}</span></span></button>
                    <button type="button" class={button({ variant: "secondary", class: "h-auto justify-start whitespace-normal p-3 text-left" })} onclick={() => showConfigEditor = true}><Code class="h-4 w-4 shrink-0 text-fg-muted" /><span><span class="block text-[13px] font-semibold">{uiText("ui.4d54a8d687f8a2ff")}</span><span class="mt-0.5 block text-xs font-normal text-fg-muted">{uiText("ui.a7fbda48ffe03520")}</span></span></button>
                    <button type="button" class={button({ variant: "secondary", class: "h-auto justify-start whitespace-normal p-3 text-left" })} onclick={() => showJukeboxModal = true}><Disc class="h-4 w-4 shrink-0 text-fg-muted" /><span><span class="block text-[13px] font-semibold">{uiText("ui.b2ced5c6bc6abca1")}</span><span class="mt-0.5 block text-xs font-normal text-fg-muted">{uiText("ui.71031146a0ac2853")}</span></span></button>
                    <button type="button" class={button({ variant: "secondary", class: "h-auto justify-start whitespace-normal p-3 text-left" })} onclick={() => showModpackExportModal = true}><Package class="h-4 w-4 shrink-0 text-fg-muted" /><span><span class="block text-[13px] font-semibold">{uiText("ui.1cbf90a624d3ece6")}</span><span class="mt-0.5 block text-xs font-normal text-fg-muted">{uiText("ui.c2d63059db8afdbb")}</span></span></button>
                    <button type="button" class={button({ variant: "secondary", class: "h-auto justify-start whitespace-normal p-3 text-left" })} onclick={() => showWorldBackupModal = true}><HardDrive class="h-4 w-4 shrink-0 text-fg-muted" /><span><span class="block text-[13px] font-semibold">{uiText("ui.adc2b8d01a4c7a79")}</span><span class="mt-0.5 block text-xs font-normal text-fg-muted">{uiText("ui.eb9382115d772ec9")}</span></span></button>
                    <button type="button" class={button({ variant: "secondary", class: "h-auto justify-start whitespace-normal p-3 text-left" })} onclick={() => showDeathDetectorModal = true}><Skull class="h-4 w-4 shrink-0 text-fg-muted" /><span class="text-[13px] font-semibold">{uiText("ui.d88bf4aee9b1d26f")}</span></button>
                    <button type="button" class={button({ variant: "secondary", class: "h-auto justify-start whitespace-normal p-3 text-left" })} onclick={openInstanceFolder}><FolderOpen class="h-4 w-4 shrink-0 text-fg-muted" /><span><span class="block text-[13px] font-semibold">{uiText("screenshots.openFolderBtn")}</span><span class="mt-0.5 block text-xs font-normal text-fg-muted">{uiText("ui.780c409845e4aae2")}</span></span></button>
                </div>
                <details class="border-t border-border px-5 py-3" ontoggle={(event) => labExpanded = event.currentTarget.open}>
                    <summary class="flex cursor-pointer items-center gap-2.5 text-[13px] font-medium text-fg-muted transition-colors duration-150 hover:text-fg"><Activity class="h-4 w-4 shrink-0" />{uiText("ui.ff0415cca9ac2e70")}<span class="ml-auto text-xs font-normal text-fg-subtle">{uiText("ui.c57da88ed5af4812")}</span></summary>
                    {#if labExpanded}<div class="mt-4"><InstanceLab profileId={instanceId} /></div>{/if}
                </details>
            </section>
        {/if}
        {#if modpackUpdate?.projectId}<ModpackVersions profileId={instanceId} info={modpackUpdate} onChanged={refreshAllData} />{/if}

        <div class="custom-scrollbar sticky top-2 z-30 flex min-w-0 items-center gap-2 overflow-x-auto">
            <div class="lux-inst-tabs inline-flex min-w-full gap-1 rounded-full border border-border bg-bg-subtle p-1.5 shadow-elevated sm:min-w-0" role="tablist" tabindex="-1" onkeydown={handleTabKeys} aria-label={uiText("ui.afb02856c2b1242c")}>
                {#each instanceTabSections as section}
                    {@const selected = section.id === "conteudo" ? mainTab === "conteudo" || mainTab === "mundos" || mainTab === "galeria" : mainTab === section.id}
					<button type="button" role="tab" tabindex={selected ? 0 : -1} id={`instance-tab-${section.id}`} aria-selected={selected} aria-controls={section.id === "conteudo" ? mainTab === "mundos" ? "instance-mundos" : mainTab === "galeria" ? "instance-galeria" : "instance-conteudo" : `instance-${section.id}`} class="lux-inst-tab inline-flex min-h-11 shrink-0 cursor-pointer items-center gap-2 whitespace-nowrap rounded-full px-5 text-sm font-semibold {selected ? 'lux-inst-tab-active bg-brand-500/[0.22] text-brand-300' : 'text-fg-muted hover:bg-bg-elevated/70 hover:text-fg'}" onclick={() => goToSection(section.id)}><section.icon class="h-4 w-4 shrink-0" /><span>{section.label}</span></button>
                {/each}
                <a href="/logs" class="lux-inst-tab inline-flex min-h-11 shrink-0 items-center gap-2 whitespace-nowrap rounded-full px-5 text-sm font-semibold text-fg-muted hover:bg-bg-elevated/70 hover:text-fg"><Terminal class="h-4 w-4 shrink-0" />Logs</a>
                <button type="button" disabled={isGeneratingShareCode} aria-busy={isGeneratingShareCode} class="lux-inst-tab inline-flex min-h-11 shrink-0 cursor-pointer items-center gap-2 whitespace-nowrap rounded-full px-5 text-sm font-semibold text-fg-muted hover:bg-bg-elevated/70 hover:text-fg disabled:opacity-50" onclick={handleExportShareCode}><Share2 class="h-4 w-4 shrink-0" />{uiText("instanceContent.shareTab")}</button>
            </div>
        </div>
        {#if mainTab === "conteudo" || mainTab === "mundos" || mainTab === "galeria"}
            <div class="custom-scrollbar flex min-w-0 items-center overflow-x-auto" role="tablist" tabindex="-1" onkeydown={handleTabKeys} aria-label="Categorias de conteúdo">
                <div class="lux-inst-tabs inline-flex gap-1 rounded-full border border-border bg-bg-subtle p-1.5">
                {#each instanceContentSections as section}
                    {@const selected = selectedContentSection === section.id}
					<button type="button" role="tab" tabindex={selected ? 0 : -1} id={`instance-content-tab-${section.id}`} aria-selected={selected} aria-controls={section.id === "mundos" ? "instance-mundos" : section.id === "galeria" ? "instance-galeria" : "instance-conteudo"} class="lux-inst-tab inline-flex min-h-10 shrink-0 items-center gap-2 whitespace-nowrap rounded-full px-4 text-sm font-medium {selected ? 'lux-inst-tab-active bg-brand-500/[0.22] text-brand-300' : 'text-fg-muted hover:bg-bg-elevated/70 hover:text-fg'}" onclick={() => openContentSection(section.id)}><section.icon class="h-3.5 w-3.5 shrink-0" /><span>{section.label}</span></button>
                {/each}
                </div>
            </div>
        {/if}
        {#if mainTab === 'conteudo'}

		<div use:pageMotion={subTab} id="instance-conteudo" role="tabpanel" aria-labelledby={`instance-content-tab-${subTab}`} class="instance-overview-section">
			<div
				class="relative flex flex-col gap-4"
				in:fade={{ easing: quintOut, duration: 220 }}
				role="group"
				aria-label={uiText("ui.afb02856c2b1242c")}
				ondragenter={handleModsDragEnter}
				ondragover={handleModsDragOver}
				ondragleave={handleModsDragLeave}
				ondrop={handleModsDrop}
			>
				{#if modsDragOver || isImportingDrop}
					<div class="pointer-events-none absolute inset-0 z-40 flex flex-col items-center justify-center gap-3 rounded-lg border-2 border-dashed {isImportingDrop && !modsDragOver ? 'border-brand-400/40' : 'border-brand-400/70'} bg-bg-overlay/85">
						<div class="flex h-12 w-12 items-center justify-center rounded-md border border-border bg-bg-elevated text-brand-400">
							<Puzzle class="h-6 w-6" />
						</div>
						<p class="text-[13px] font-semibold text-fg">{isImportingDrop ? uiText("ui.ce5c1c3f264d0643") : uiText("ui.daed1ac225487b5d")}</p>
						<p class="max-w-sm text-center text-xs text-fg-muted">{isImportingDrop ? uiText("ui.cc81a4152cf3d83b") : uiText("ui.2f9ee9f26673dcd3")}</p>
					</div>
				{/if}
                {#if subTab === "mods"}
                <section class="overflow-hidden rounded-lg border border-border bg-bg-elevated" aria-labelledby="instance-mods-title">
                    <div class="border-b border-border px-4 py-3.5">
                        <header class="flex flex-wrap items-center justify-between gap-3">
                            <div class="min-w-0">
                                <div class="flex flex-wrap items-center gap-2">
                                    <h2 id="instance-mods-title" class="text-[15px] font-semibold text-fg">{uiText("home.installedMods")}</h2>
                                    {#if !isLoadingData}
                                        <span class="inline-flex items-center rounded-full border border-border bg-bg-subtle px-2 py-0.5 text-[11px] font-medium tabular-nums text-fg-muted">
                                            {enabledModCount} {uiText("ui.3ee1f063d3fea8fb")}
                                        </span>
                                        {#if instanceMods.length > enabledModCount}
                                            <span class="inline-flex items-center rounded-full border border-border bg-bg-subtle px-2 py-0.5 text-[11px] font-medium tabular-nums text-fg-subtle">
                                                {instanceMods.length - enabledModCount} {uiText("modsPanel.disabledCount")}
                                            </span>
                                        {/if}
                                    {/if}
                                </div>
                                <p class="mt-0.5 truncate text-xs text-fg-muted">
                                    {activeProfile?.name ?? uiText("ui.9c95cb0e794ba1f0")}{#if activeProfile} · MC {activeProfile.mcVersion} · {activeProfile.loader}{/if}
                                </p>
                            </div>
                            <a href={contentCatalogUrl} data-solid-cta class={button({ variant: 'primary', size: 'sm' })}>
                                <Download class="h-3.5 w-3.5" />
                                <span>{uiText("ui.491774c8d38fada1")}</span>
                            </a>
                        </header>

                        <div class="mt-3 flex flex-wrap items-center gap-2">
                            <div class="relative min-w-[200px] flex-1">
                                <Search class="pointer-events-none absolute left-3 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-fg-subtle" />
                                <input
                                    type="search"
                                    aria-label={uiText("ui.1bae8d6a32c4bf2f")}
                                    bind:value={searchQuery}
                                    placeholder={uiText("ui.958087c3687d84e7")}
                                    class="h-9 w-full rounded-md border border-border bg-bg-subtle pl-9 pr-3 text-[13px] text-fg outline-none transition-colors duration-150 placeholder:text-fg-subtle focus:border-border-strong"
                                />
                            </div>
                            <div class="flex flex-wrap items-center gap-2">
                                <button type="button" class={button({ variant: 'secondary', size: 'sm' })} title={uiText("screenshots.openFolderBtn")} onclick={handleOpenModsFolder}>
                                    <FolderOpen class="h-3.5 w-3.5" />
                                    <span class="hidden sm:inline">{uiText("screenshots.openFolderBtn")}</span>
                                </button>
                                <button type="button" class={button({ variant: 'secondary', size: 'sm' })} onclick={() => handleCheckModUpdates()} disabled={isCheckingUpdates || isLoadingData}>
                                    <RefreshCw class="h-3.5 w-3.5 {isCheckingUpdates ? 'animate-spin' : ''}" />
                                    <span>{isCheckingUpdates ? 'Verificando…' : uiText("mods.checkUpdates")}</span>
                                </button>
                                <button type="button" class={button({ variant: 'secondary', size: 'sm' })} disabled={isImportingDrop} onclick={handleAddModFile}>
                                    <Plus class="h-3.5 w-3.5" />
                                    <span>{uiText("ui.21ce7cc4e47f9c45")}</span>
                                </button>
                                <div class="inline-flex h-8 items-center gap-0.5 rounded-md border border-border bg-bg-subtle p-1" role="group" aria-label={uiText("instanceModsView.label")}>
                                    <button type="button" class="grid h-6 w-6 cursor-pointer place-items-center rounded transition-colors duration-150 {instanceModView === 'list' ? 'bg-bg-elevated text-fg shadow-sm' : 'text-fg-muted hover:text-fg'}" aria-label={uiText("instanceModsView.list")} title={uiText("instanceModsView.list")} aria-pressed={instanceModView === "list"} onclick={() => instanceModView = "list"}><List class="h-3.5 w-3.5" /></button>
                                    <button type="button" class="grid h-6 w-6 cursor-pointer place-items-center rounded transition-colors duration-150 {instanceModView === 'cards' ? 'bg-bg-elevated text-fg shadow-sm' : 'text-fg-muted hover:text-fg'}" aria-label={uiText("instanceModsView.cards")} title={uiText("instanceModsView.cards")} aria-pressed={instanceModView === "cards"} onclick={() => instanceModView = "cards"}><LayoutGrid class="h-3.5 w-3.5" /></button>
                                </div>
                            </div>
                        </div>
                    </div>

                    {#if normalizedSearch || isLoadingData}
                        <div class="flex items-center justify-between gap-2 border-b border-border px-4 py-2 text-[11px] text-fg-muted" aria-live="polite">
                            {#if isLoadingData}
                                <span>{uiText("ui.318209e40ba847c9")}</span>
                            {:else}
                                <span class="font-medium text-fg">{filteredMods.length} {uiText("modsPanel.filteredCount")}</span>
                            {/if}
                            <span class="hidden text-fg-subtle sm:inline">{uiText("ui.0129b013747c67a1")}</span>
                        </div>
                    {/if}

                    {#if selectedModNames.length > 0}
                    <div class="flex flex-wrap items-center gap-2 border-b border-border bg-bg-subtle px-4 py-2.5">
                        <span class="mr-auto text-xs font-medium text-fg">{selectedModNames.length} {uiText("ui.b86f90bb0eaec7af")}</span>
                        <button type="button" class={button({ variant: 'secondary', size: 'sm' })} disabled={isChangingMods} onclick={() => toggleSelectedMods(true)}><ToggleRight class="h-4 w-4" />{uiText("ui.631205572827d2f7")}</button>
                        <button type="button" class={button({ variant: 'secondary', size: 'sm' })} disabled={isChangingMods} onclick={() => toggleSelectedMods(false)}><ToggleLeft class="h-4 w-4" />{uiText("ui.67afbeec3df01c59")}</button>
                        <button type="button" class={button({ variant: 'ghost', size: 'sm' })} onclick={() => selectedModNames = []}>{uiText("ui.33a042c0fd071ccc")}</button>
                    </div>
                    {/if}


					{#if modAlertsVisible}
					<div class="flex flex-col gap-3 border-b border-border px-4 py-3">
					{#if shieldCritical.length > 0}
						<div class="rounded-md border border-danger/35 bg-danger/10 p-4 text-fg">
							<div class="flex items-center gap-3">
								<span class="h-2 w-2 shrink-0 rounded-full bg-danger" aria-hidden="true"></span>
								<div>
									<div class="text-[13px] font-semibold text-fg">{uiText("shield.criticalTitle", { count: shieldCritical.length })}</div>
									<div class="mt-0.5 text-xs text-fg-muted">{uiText("shield.blocked")}</div>
								</div>
							</div>
							<ul class="mt-3 space-y-2">
								{#each shieldCritical as threat, threatIndex (threat.filePath + threat.threatType + threatIndex)}
									<li class="rounded-md border border-danger/25 bg-danger/5 px-3 py-2">
										<p class="text-[11px] font-semibold break-all text-fg">{threat.fileName} · {shieldThreatText(threat)}</p>
										<p class="mt-0.5 text-[11px] leading-relaxed text-fg-muted">{shieldThreatText(threat, true)}</p>
									</li>
								{/each}
							</ul>
						</div>
					{:else if shieldWarnings.length > 0}
						<div class="rounded-md border border-warning/35 bg-warning/10 p-4 text-fg">
							<div class="flex items-center gap-3">
								<span class="h-2 w-2 shrink-0 rounded-full bg-warning" aria-hidden="true"></span>
								<div>
									<div class="text-[13px] font-semibold text-fg">{uiText("shield.warningTitle", { count: shieldWarnings.length })}</div>
									<div class="mt-0.5 text-xs text-fg-muted">{uiText("shield.warning")}</div>
								</div>
							</div>
							<ul class="mt-3 space-y-2">
								{#each shieldWarnings as threat, threatIndex (threat.filePath + threat.threatType + threatIndex)}
									<li class="rounded-md border border-warning/25 bg-warning/5 px-3 py-2">
										<p class="text-[11px] font-semibold break-all text-fg">{threat.fileName} · {shieldThreatText(threat)}</p>
										<p class="mt-0.5 text-[11px] leading-relaxed text-fg-muted">{shieldThreatText(threat, true)}</p>
									</li>
								{/each}
							</ul>
						</div>
					{/if}

					{#if duplicateModGroups.length > 0}
						<div class="space-y-3 rounded-md border border-danger/30 bg-danger/10 p-4">
							<div class="flex flex-wrap items-center justify-between gap-3">
								<div class="flex min-w-0 flex-1 items-center gap-3">
									<AlertCircle class="h-4 w-4 shrink-0 text-danger" />
									<div class="min-w-0">
										<h4 class="text-[13px] font-semibold text-fg">
											{duplicateModGroups.length} mod{duplicateModGroups.length > 1 ? 's' : ''} duplicado{duplicateModGroups.length > 1 ? 's' : ''} detectado{duplicateModGroups.length > 1 ? 's' : ''}
										</h4>
										<p class="mt-0.5 text-xs text-fg-muted">
											Versões antigas repetidas impedem o Minecraft de abrir. Clique para manter só os mais recentes (seus mundos não são afetados).
										</p>
									</div>
								</div>
								<div class="flex shrink-0 items-center gap-2">
									<button
										type="button"
										onclick={() => (showDuplicateDetails = !showDuplicateDetails)}
										class={launcherButton({ variant: "secondary", size: "sm" })}
									>
										{showDuplicateDetails ? "Ocultar lista" : "Ver quais são"}
									</button>
									<button
										type="button"
										disabled={isResolvingDuplicates}
										onclick={handleResolveDuplicates}
										class={launcherButton({ variant: "primary", size: "sm" })}
									>
										<Sparkles class="w-3.5 h-3.5 {isResolvingDuplicates ? 'animate-spin' : ''}" />
										<span>{isResolvingDuplicates ? "Limpando..." : "Limpar duplicados"}</span>
									</button>
								</div>
							</div>

							{#if showDuplicateDetails}
								<div class="custom-scrollbar max-h-56 space-y-2 overflow-y-auto border-t border-danger/20 pt-3">
									{#each duplicateModGroups as group (group.modId)}
										<div class="rounded-md border border-border bg-bg-elevated px-3 py-2 text-xs">
											<p class="mb-1.5 font-mono font-semibold text-fg">{group.modId}</p>
											<div class="space-y-1">
												{#each group.files as file (file.fileName)}
													<div class="flex items-center justify-between gap-2 text-[11px]">
														<span class="truncate font-mono text-fg-muted">{file.fileName}</span>
														<span class="shrink-0 rounded-full border px-2 py-0.5 text-[10px] font-medium {file.recommendedKeep ? 'border-success/30 bg-success/10 text-success' : 'border-danger/30 bg-danger/10 text-danger'}">
															{file.recommendedKeep ? "Manter (mais recente)" : "Remover (antigo)"}
														</span>
													</div>
												{/each}
											</div>
										</div>
									{/each}
								</div>
							{/if}
						</div>
					{/if}

					{#if modRollbackInfo}
						<div class="flex flex-wrap items-center justify-between gap-3 rounded-md border border-border bg-bg-subtle px-4 py-3">
							<div class="flex items-center gap-2.5 text-xs">
								<RotateCcw class="h-4 w-4 shrink-0 text-fg-muted" />
								<span class="text-fg-muted">
									Snapshot de rollback disponível ({modRollbackInfo.modCount} mods · {modRollbackInfo.createdAt})
								</span>
							</div>
							<button
								type="button"
								disabled={isRestoringRollback || isUpdatingAllMods}
								onclick={handleRollbackMods}
								class={launcherButton({ variant: "secondary", size: "sm" })}
							>
								<RotateCcw class="h-3.5 w-3.5 {isRestoringRollback ? 'animate-spin' : ''}" />
								<span>{isRestoringRollback ? "Revertendo..." : "Reverter atualização"}</span>
							</button>
						</div>
					{/if}

					{#if availableModUpdates.length > 0 || isUpdatingAllMods}
						{@const batchPercent = updateBatchTotal > 0 ? Math.round((updateBatchDone / updateBatchTotal) * 100) : 0}
						<div class="space-y-3 rounded-md border border-brand-500/30 bg-bg-subtle p-4">
							<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
								<div class="flex min-w-0 flex-1 items-center gap-3">
									{#if isUpdatingAllMods}
										<Loader2 class="h-4 w-4 shrink-0 animate-spin text-brand-400" />
									{:else}
										<ArrowUpCircle class="h-4 w-4 shrink-0 text-brand-400" />
									{/if}
									<div class="min-w-0">
										<div class="flex flex-wrap items-center gap-2">
											<h4 class="text-[13px] font-semibold text-fg">
												{#if isUpdatingAllMods}
													Atualizando mods ({updateBatchDone}/{updateBatchTotal})
												{:else}
													{availableModUpdates.length} {uiText("ui.2fe83d132e3db243")}{availableModUpdates.length > 1 ? 's' : ''} {uiText("ui.fd1ba6017af56df1")}
												{/if}
											</h4>
											<span class="rounded-full border border-border bg-bg-elevated px-2 py-0.5 text-[11px] font-medium text-fg-muted">3 threads</span>
										</div>
										<p class="mt-0.5 truncate text-xs text-fg-muted">
											{#if isUpdatingAllMods && updateBatchCurrentName}
												Baixando {updateBatchCurrentName}...
											{:else}
												{uiText("ui.c887f1209d82794b")}
											{/if}
										</p>
									</div>
								</div>
								<button
									type="button"
									class={launcherButton({ variant: "primary", size: "sm" })}
									disabled={isUpdatingAllMods}
									onclick={handleUpdateAllMods}
								>
									{#if isUpdatingAllMods}
										<Loader2 class="h-4 w-4 animate-spin" />
										<span>Atualizando ({batchPercent}%)</span>
									{:else}
										<Download class="h-4 w-4" />
										<span>{uiText("ui.b756d6a044e058bd", {arg0: (availableModUpdates.length)})}</span>
									{/if}
								</button>
							</div>
							{#if isUpdatingAllMods && updateBatchTotal > 0}
								<div class="h-1.5 w-full overflow-hidden rounded-full bg-fg/10">
									<div class="h-full rounded-full bg-brand-500 transition-[width] duration-200" style="width: {Math.max(4, batchPercent)}%"></div>
								</div>
							{/if}
						</div>
					{/if}

					</div>
					{/if}
                    {#if instanceMods.length > 0 && filteredMods.length === 0}
                        <div class="flex flex-col items-center gap-3 px-4 py-16 text-center">
                            <Puzzle class="h-10 w-10 text-fg-subtle" />
                            <p class="text-sm font-semibold text-fg">{uiText("ui.96eec50d7e6f654e")}</p>
                        </div>
                    {:else if instanceMods.length === 0 && !isLoadingData && !normalizedSearch}
                        <div class="lux-inst-empty flex flex-col items-center gap-3 px-4 py-20 text-center">
                            <Package class="h-16 w-16 text-fg-subtle" strokeWidth={1.25} />
                            <p class="mt-2 text-xl font-bold text-fg">{uiText("instanceContent.emptyModsTitle")}</p>
                            <p class="max-w-md text-sm text-fg-muted">{uiText("instanceContent.emptyModsDesc")}</p>
                            <div class="mt-3 flex flex-wrap items-center justify-center gap-3">
                                <button type="button" class={button({ variant: 'secondary', size: 'xl', class: 'rounded-xl px-6' })} disabled={isImportingDrop} onclick={handleAddModFile}><Upload class="h-4 w-4" />{uiText("instanceContent.uploadFiles")}</button>
                                <a href={contentCatalogUrl} data-solid-cta class={button({ variant: 'primary', size: 'xl', class: 'rounded-xl px-6' })}><Download class="h-4 w-4" />{uiText("instanceContent.browseContent")}</a>
                            </div>
                        </div>
                    {:else if instanceMods.length > 0}
                    <div>
						<div class="flex select-none items-center gap-3 border-b border-border px-4 py-2">
							<div class="flex min-w-0 flex-1 items-center gap-3">
								<input
									type="checkbox"
									checked={allModsSelected}
                                    aria-label={uiText("ui.ee74c55ed89254ee")}
									onchange={toggleSelectAllMods}
									class="h-3.5 w-3.5 cursor-pointer rounded border border-border bg-bg-subtle accent-brand-500"
								/>
								<span class="text-[11px] font-semibold uppercase tracking-wide text-fg-subtle">{uiText("ui.4c7877d7558fe41d")}</span>
							</div>
							<div class="ml-auto hidden text-[11px] font-semibold uppercase tracking-wide text-fg-subtle sm:block">{uiText("instances.sortVersion")}</div>
							<div class="hidden w-[168px] shrink-0 text-right text-[11px] font-semibold uppercase tracking-wide text-fg-subtle sm:block">{uiText("instances.actions")}</div>
						</div>

						<VirtualList items={filteredMods} getKey={(mod) => mod.name} itemHeight={instanceModView === "list" ? 68 : 76} overscan={4} height="600px">
							{#snippet children(mod: FileTreeEntry, _index: number)}
								{@const isDisabled = mod.name.endsWith('.disabled')}
								{@const info = modRowInfo.get(mod.name)}
								{@const displayName = info?.displayName ?? mod.name}
								{@const badge = info?.badge ?? { initials: "MD", theme: "" }}
								{@const isFrozen = frozenModSet.has(mod.name.replace(/\.disabled$/, ''))}
								{@const isSelected = selectedModSet.has(mod.name)}
								{@const modUpdate = info?.update ?? null}
								<div class="h-full">
								<div data-selected={isSelected} class="flex h-full items-center gap-3 px-4 py-3 transition-colors duration-150 hover:bg-fg/[0.03] {_index > 0 ? 'border-t border-border' : ''} {isSelected ? 'bg-brand-500/[0.06]' : ''} {isDisabled ? 'opacity-60' : ''}">
									<div class="flex min-w-0 flex-1 items-center gap-3">
										<input
											type="checkbox"
											checked={isSelected}
                                            aria-label={uiText("ui.cdcc8c2293d065b1", {arg0: (displayName)})}
											onchange={() => toggleModSelection(mod.name)}
											class="h-3.5 w-3.5 shrink-0 cursor-pointer rounded border border-border bg-bg-subtle accent-brand-500"
										/>
										<div use:loadContentIcon={{entry: mod, folder: "mods"}} class="relative grid h-11 w-11 shrink-0 place-items-center overflow-hidden rounded-md border border-border bg-bg-subtle {isDisabled ? 'grayscale' : ''}">
											<div aria-hidden="true" class="absolute inset-0 grid place-items-center">
												<span class="text-[11px] font-semibold text-fg-subtle">{badge.initials}</span>
											</div>
											{#if mod.icon}
												<img use:contentImage={{ profileId: instanceId, folder: 'mods', name: mod.name, iconKey: mod.iconKey }} decoding="async" referrerpolicy="no-referrer"
													src={mod.icon}
													alt={displayName}
													loading="eager"
													class="relative z-10 block h-full w-full rounded-[inherit] object-cover"
												/>
											{/if}
										</div>
										<div class="min-w-0 flex-1">
											<div class="flex min-w-0 items-center gap-2">
												<h5 class="truncate text-[13px] font-semibold text-fg" title={displayName}>
													{displayName}
												</h5>
												{#if isFrozen}<span class="shrink-0" title={uiText("ui.b37959a62adebf5c")}><Snowflake class="h-3.5 w-3.5 text-fg-subtle" /></span>{/if}
												{#if modUpdate}
													<span class="inline-flex shrink-0 items-center rounded-full border border-brand-500/30 bg-brand-500/10 px-2 py-0.5 font-mono text-[10px] font-medium text-brand-400" title={uiText("ui.b9ef98f7cd528e18", {arg0: (modUpdate.latestVersionNumber)})}>
														v{modUpdate.latestVersionNumber}
													</span>
												{/if}
											</div>
											<div class="mt-1 flex items-center gap-1.5 text-xs text-fg-muted">
												<span class="h-1.5 w-1.5 shrink-0 rounded-full {isDisabled ? 'bg-fg-subtle' : 'bg-success'}"></span>
												<span class="truncate">{uiText(isDisabled ? "modList.disabled" : "modList.enabled")} · {mod.size < 1048576 ? `${Math.ceil(mod.size / 1024)} KB` : `${(mod.size / 1048576).toFixed(2)} MB`}</span>
											</div>
										</div>
									</div>

									<div class="min-w-0">
										{#if info?.version}
											<span class="inline-flex max-w-full truncate rounded-full border border-border bg-bg-subtle px-2 py-0.5 font-mono text-[11px] font-medium text-fg-muted">{info.version}</span>
										{/if}
										<div class="mt-1 hidden max-w-[170px] truncate font-mono text-[10px] text-fg-subtle sm:block" title={mod.name}>
											{mod.name.replace('.disabled', '')}
										</div>
									</div>

									<div class="relative flex shrink-0 items-center justify-end gap-1.5">
										<button
											type="button"
											onclick={() => handleSwapVersion(mod)}
											class="grid h-8 w-8 cursor-pointer place-items-center rounded-lg border border-fg/10 bg-bg-subtle/60 text-fg-muted transition-colors hover:border-brand-400/40 hover:bg-bg-subtle hover:text-fg"
											title={uiText("ui.3a14ec141d94c628")}
										>
											<ArrowLeftRight class="h-3.5 w-3.5" />
										</button>

										<button
											type="button"
											onclick={() => handleToggleMod(mod)}
											class="relative flex h-[22px] w-10 shrink-0 cursor-pointer items-center rounded-full border p-0.5 transition-colors {isDisabled ? 'border-fg/[0.14] bg-fg/[0.14]' : 'border-brand-400/50 bg-brand-500'}"
											title={isDisabled ? uiText("ui.271352f466c82af2") : uiText("ui.c8452ddeb7bbcd26")}
											role="switch"
											aria-checked={!isDisabled}
                                            aria-label={`${isDisabled ? uiText("ui.631205572827d2f7") : uiText("ui.67afbeec3df01c59")} ${displayName}`}
                                            disabled={isChangingMods}
										>
											<span class="h-4 w-4 rounded-full bg-white shadow-sm transition-transform duration-150 {isDisabled ? 'translate-x-0' : 'translate-x-[18px]'}"></span>
										</button>

										<button
											type="button"
											onclick={() => handleDeleteMod(mod)}
											class="grid h-8 w-8 cursor-pointer place-items-center rounded-lg border border-transparent text-fg-muted transition-colors hover:border-danger/30 hover:bg-danger/12 hover:text-danger"
											title={uiText("ui.fd78244374fec86b")} aria-label={uiText("ui.a03c3b676aa5e5d1", {arg0: (displayName)})}
										>
											<Trash2 class="h-3.5 w-3.5" />
										</button>

										<div class="relative">
											<button
												type="button"
												onclick={(e) => {
													e.stopPropagation();
													const viewport = e.currentTarget.closest('[data-virtual-list]');
													modMenuAbove = !!viewport && e.currentTarget.getBoundingClientRect().bottom + 210 > viewport.getBoundingClientRect().bottom;
													activeMenuMod = activeMenuMod === mod.name ? null : mod.name;
												}}
												class="grid h-8 w-8 cursor-pointer place-items-center rounded-lg border border-fg/10 bg-bg-subtle/60 text-fg-muted transition-colors hover:border-fg/25 hover:bg-bg-subtle hover:text-fg"
												title={uiText("ui.5d951376c42f3cf3")}
											>
												<MoreVertical class="h-3.5 w-3.5" />
											</button>

											{#if activeMenuMod === mod.name}
												<div
													class="absolute right-0 {modMenuAbove ? 'bottom-full mb-1.5' : 'top-full mt-1.5'} w-44 rounded-2xl bg-bg-elevated border border-fg/10 p-1.5 shadow-2xl z-30 space-y-0.5"
													transition:scale={{ easing: backOut, duration: 180, start: 0.95 }}
												>
													<button
														type="button"
														onclick={() => {
															activeMenuMod = null;
															handleSyncMod(mod);
														}}
														class={launcherButton({ variant: "secondary", size: "sm", class: "w-full flex items-center gap-2 text-left" })}
													>
														<RefreshCw class="w-3.5 h-3.5 text-brand-400" /> {uiText("ui.87628281a7e1468e")}
													</button>
													<button
														type="button"
														onclick={() => {
															activeMenuMod = null;
															handleShowModFile(mod);
														}}
														class={launcherButton({ variant: "secondary", size: "sm", class: "w-full flex items-center gap-2 text-left" })}
													>
														<FolderOpen class="w-3.5 h-3.5 text-blue-400" /> {uiText("ui.364b8b026f67b5d6")}
													</button>
													<button
														type="button"
														onclick={() => {
															activeMenuMod = null;
															handleCopyModLink(mod);
														}}
														class={launcherButton({ variant: "secondary", size: "sm", class: "w-full flex items-center gap-2 text-left" })}
													>
														<Link class="w-3.5 h-3.5 text-fg-muted" /> {uiText("ui.411f814c83c97626")}
													</button>
													<button
														type="button"
														onclick={() => {
															activeMenuMod = null;
															handleToggleFreeze(mod);
														}}
														class={launcherButton({ variant: "secondary", size: "sm", class: "w-full flex items-center gap-2 text-left" })}
													>
														<Snowflake class="w-3.5 h-3.5 text-cyan-400" /> {isFrozen ? uiText("ui.f44db915d1c4f82a") : uiText("ui.384f1f4bf26edf60")}
													</button>
												</div>
											{/if}
										</div>
									</div>
								</div>
								</div>
							{/snippet}
						</VirtualList>
                    </div>
					{/if}
                </section>
                {/if}
                {#each packGroups.filter(group => group.id === subTab) as group (group.id)}
                    {@const packs = normalizedSearch ? group.items.filter(pack => pack.name.toLowerCase().includes(normalizedSearch)) : group.items}
                    <section class="overflow-hidden rounded-lg border border-border bg-bg-elevated" aria-label={group.label}>
                        <header class="flex flex-wrap items-center gap-3 p-4 border-border" class:border-b={packs.length > 0}>
                            <group.icon class="h-5 w-5 text-brand-400" /><h3 class="text-sm font-semibold text-fg">{group.label}</h3><span class="content-count text-xs text-fg-muted">{group.items.length}</span>
                            <div class="ml-auto flex flex-wrap gap-2">
                                <a class={button({ variant: 'ghost', size: 'sm' })} href={`/mods?instance=${encodeURIComponent(instanceId)}&type=${group.id === 'resourcepacks' ? 'resourcepack' : group.id === 'shaders' ? 'shader' : 'datapack'}`}><Download class="h-4 w-4" />{uiText("ui.aa56664d77c69c69")}</a>
                                <button type="button" class={button({ variant: 'secondary', size: 'sm' })} onclick={() => handleOpenPackFolder(group.type)}><FolderOpen class="h-4 w-4" />{uiText("screenshots.openFolderBtn")}</button>
                                <button type="button" class={button({ variant: 'secondary', size: 'sm' })} onclick={() => handleAddResourcePack(group.type)}><Plus class="h-4 w-4" />{uiText("ui.e517797b6ffe1f2c")}</button>
                            </div>
                        </header>
                        {#if group.items.length === 0 && !isLoadingData && !normalizedSearch}
                            <div class="lux-inst-empty flex flex-col items-center gap-3 px-4 py-20 text-center">
                                <group.icon class="h-16 w-16 text-fg-subtle" strokeWidth={1.25} />
                                <p class="mt-2 text-xl font-bold text-fg">{uiText("instanceContent.emptyPacksTitle")}</p>
                                <p class="max-w-md text-sm text-fg-muted">{uiText("instanceContent.emptyPacksDesc")}</p>
                                <div class="mt-3 flex flex-wrap items-center justify-center gap-3">
                                    <button type="button" class={button({ variant: 'secondary', size: 'xl', class: 'rounded-xl px-6' })} onclick={() => handleAddResourcePack(group.type)}><Upload class="h-4 w-4" />{uiText("instanceContent.uploadFiles")}</button>
                                    <a data-solid-cta class={button({ variant: 'primary', size: 'xl', class: 'rounded-xl px-6' })} href={`/mods?instance=${encodeURIComponent(instanceId)}&type=${group.id === 'resourcepacks' ? 'resourcepack' : group.id === 'shaders' ? 'shader' : 'datapack'}`}><Download class="h-4 w-4" />{uiText("instanceContent.browseContent")}</a>
                                </div>
                            </div>
                        {:else if packs.length > 0}
                            <div class="grid gap-2 p-3 sm:grid-cols-2">
                                {#each packs as pack (pack.name)}
                                    <div class="instance-pack-row flex min-w-0 items-center gap-3 rounded-lg border border-border p-3 transition-colors duration-150 hover:bg-fg/[0.03]">
                                        <div use:loadContentIcon={{entry: pack, folder: group.id === "shaders" ? "shaderpacks" : group.id === "datapacks" ? `saves/${datapackWorld}/datapacks` : "resourcepacks"}} class="relative flex h-12 w-12 shrink-0 items-center justify-center overflow-hidden rounded-md border border-border bg-bg-subtle">
                                            <group.icon class="absolute h-5 w-5 text-fg-muted" />
                                            {#if pack.icon}<img use:contentImage={{ profileId: instanceId, folder: group.id === "shaders" ? "shaderpacks" : group.id === "datapacks" ? `saves/${datapackWorld}/datapacks` : "resourcepacks", name: pack.name, iconKey: pack.iconKey }} src={pack.icon} referrerpolicy="no-referrer" alt={pack.name} loading="eager" decoding="async" class="relative h-full w-full object-contain" />{/if}
                                        </div>
                                        <div class="min-w-0 flex-1"><p class="truncate text-xs font-semibold text-fg" title={pack.name}>{pack.name}{#if pack.managed}<span class="ml-2 text-[10px] text-brand-400">{uiText('managedSkins.badge')}</span>{/if}</p><p class="mt-1 text-[10px] text-fg-muted">{pack.isDir ? uiText('updateCenter.extractedPack') : `${(pack.size / 1048576).toFixed(2)} MB`}</p></div>
                                        <button type="button" class={button({ variant: 'ghost', size: 'icon' })} aria-label={`${uiText("screenshots.openFolderBtn")}: ${pack.name}`} title={uiText("screenshots.openFolderBtn")} onclick={() => handleOpenPackFolder(group.type)}><FolderOpen class="h-4 w-4" /></button>
                                        <button type="button" disabled={pack.managed} title={pack.managed ? uiText('managedSkins.required') : undefined} class={button({ variant: 'ghostDanger', size: 'icon' })} aria-label={uiText("ui.a03c3b676aa5e5d1", {arg0: (pack.name)})} onclick={() => handleDeletePack(pack.name, group.type)}><Trash2 class="h-4 w-4" /></button>
                                    </div>
                                {/each}
                            </div>
                        {/if}
                    </section>
                {/each}

			</div>

        </div>
		{:else if mainTab === "quickplay"}
			<div use:pageMotion={mainTab} id="instance-quickplay" class="instance-overview-section">
				<section class="mx-auto w-full max-w-3xl overflow-hidden rounded-lg border border-border bg-bg-elevated">
					<header class="border-b border-border px-5 py-4">
						<p class="text-[11px] font-semibold uppercase tracking-wide text-fg-subtle">{activeProfile?.name}</p>
						<h2 class="mt-1 text-base font-semibold text-fg">Quickplay</h2>
						<p class="mt-1 text-xs text-fg-muted">Conecte-se a um servidor diretamente ao iniciar esta instância.</p>
					</header>
					<form class="space-y-3 p-5" onsubmit={(event) => { event.preventDefault(); void handleQuickPlay(); }}>
						<label for="quickplay-address" class="block text-[13px] font-semibold text-fg">Endereço do servidor</label>
						<div class="flex flex-wrap gap-2">
							<input id="quickplay-address" type="text" bind:value={quickPlayAddress} placeholder="mc.exemplo.net:25565" autocomplete="off" class="h-10 min-w-[200px] flex-1 rounded-md border border-border bg-bg-subtle px-3 text-[13px] text-fg outline-none placeholder:text-fg-subtle focus:border-brand-500" />
							<button type="submit" disabled={isLaunching || appState.isLaunching || appState.isGameRunning} class={button({ variant: 'primary', size: 'md' })}><Play class="h-4 w-4 fill-current" />Conectar</button>
						</div>
						<p class="text-xs text-fg-subtle">A porta padrão é 25565. Você pode informar outra no formato endereço:porta.</p>
					</form>
					{#if quickPlayRecent.length > 0}
						<div class="border-t border-border">
							<h3 class="px-5 pb-2 pt-4 text-xs font-semibold uppercase tracking-wide text-fg-subtle">Servidores recentes</h3>
							<div class="divide-y divide-border">
								{#each quickPlayRecent as address (address)}
									<div class="flex items-center gap-3 px-5 py-3 transition-colors hover:bg-fg/[0.03]">
										<Radio class="h-4 w-4 shrink-0 text-fg-subtle" />
										<span class="min-w-0 flex-1 truncate font-mono text-xs text-fg">{address}</span>
										<button type="button" disabled={isLaunching || appState.isLaunching || appState.isGameRunning} class={button({ variant: 'secondary', size: 'sm' })} onclick={() => void handleQuickPlay(address)}><Play class="h-3.5 w-3.5 fill-current" />Conectar</button>
									</div>
								{/each}
							</div>
						</div>
					{/if}
				</section>
			</div>
		{:else if mainTab === "mundos"}
        <div use:pageMotion={mainTab} id="instance-mundos" role="tabpanel" aria-labelledby="instance-content-tab-mundos" class="instance-overview-section" aria-label={uiText("ui.9ac3a6eca765a04a")}>
			<div class="space-y-4">
				<div class="flex items-center justify-between flex-wrap gap-2">
					<h3 class="text-sm font-bold text-fg">{uiText("ui.5df9580dc4ce92a4")}</h3>
					<div class="flex items-center flex-wrap gap-2">
						<button
							type="button"
							class={launcherButton({ variant: "primary", size: "sm", class: "flex items-center gap-1.5 disabled:opacity-50" })}
							onclick={handleImportWorld}
							disabled={isImportingWorld}
							title={uiText("ui.ef346900326a3128")}
						>
							<Download class="w-3.5 h-3.5" />
							<span>{isImportingWorld ? uiText("ui.eeb8c8bbcaab66e1") : uiText("ui.5825de6edcc4b718")}</span>
						</button>
						<button
							type="button"
							class={launcherButton({ variant: "secondary", size: "sm", class: "flex items-center gap-1.5 disabled:opacity-50" })}
							onclick={handleImportWorldFolder}
							disabled={isImportingWorld}
							title={uiText("ui.cf689b540d90f342")}
						>
							<FolderPlus class="w-3.5 h-3.5 text-fg-muted" />
							<span>{uiText("ui.88d40f96b904a0b4")}</span>
						</button>
						<a
							href={worldsCatalogUrl}
							class={launcherButton({ variant: "tinted", size: "sm", class: "flex items-center gap-1.5" })}
							title="Buscar mundos no catálogo (CurseForge e Modrinth)"
						>
							<Globe2 class="w-3.5 h-3.5" /> Buscar mundos
						</a>
						<button
							type="button"
							class={launcherButton({ variant: "secondary", size: "sm", class: "flex items-center gap-1.5" })}
							onclick={() => showWorldBackupModal = true}
							title={uiText("ui.521b761de5247db8")}
						>
							<HardDrive class="w-3.5 h-3.5 text-cyan-400" /> {uiText("ui.50c6370959cfedfa")}{worldsList.length})
						</button>
						<button class={launcherButton({ variant: "secondary", size: "sm", class: "flex items-center gap-1.5" })} onclick={openInstanceFolder}>
							<FolderOpen class="w-3.5 h-3.5 text-brand-400" /> {uiText("ui.0cac89af486b57d0")}
						</button>
					</div>
				</div>

				{#if loadingWorlds && worldsList.length === 0}
                    <div role="status" class="flex items-center justify-center gap-3 rounded-2xl border border-border bg-bg-elevated p-12 text-sm text-fg-muted"><RefreshCw class="h-5 w-5 animate-spin text-brand-400" />{uiText("ui.318209e40ba847c9")}</div>
                {:else if worldsList.length === 0}
					<div class="bg-bg-elevated border border-fg/5 rounded-3xl p-16 flex flex-col items-center justify-center text-center gap-4">
						<Globe2 class="w-12 h-12 text-fg/20" />
						<div>
							<h4 class="text-sm font-bold text-fg">{uiText("ui.ffb9bcfef0dec831")}</h4>
							<p class="text-xs text-fg/40 mt-1">{uiText("ui.38175563e63f18a2")}</p>
						</div>
						<div class="flex items-center gap-2 mt-2">
							<button
								type="button"
								class={launcherButton({ variant: "primary", size: "sm", class: "flex items-center gap-2" })}
								onclick={handleImportWorld}
							>
								<Download class="w-4 h-4" /> {uiText("ui.5825de6edcc4b718")}
							</button>
							<button
								type="button"
								class={launcherButton({ variant: "secondary", size: "sm", class: "flex items-center gap-2" })}
								onclick={handleImportWorldFolder}
							>
								<FolderPlus class="w-4 h-4 text-fg-muted" /> {uiText("ui.88d40f96b904a0b4")}
							</button>
						</div>
					</div>
				{:else}
					<div class="grid grid-cols-1 md:grid-cols-2 gap-3.5">
						{#each worldsList as world (world.folderName)}
							<div class="world-card bg-bg-elevated border border-fg/5 p-4 rounded-2xl flex flex-col justify-between hover:border-fg/15 transition-[color,background-color,border-color,box-shadow,transform,opacity] group gap-3 ">
								<div class="flex items-start gap-3.5 min-w-0">
									<div class="h-14 w-14 rounded-xl bg-bg-overlay/40 border border-fg/10 overflow-hidden flex items-center justify-center shrink-0 shadow-md">
										{#if world.iconBase64}
											<img loading="lazy" decoding="async" src={world.iconBase64} alt={world.name} class="w-full h-full object-cover [image-rendering:pixelated]" />
										{:else}
											<img loading="lazy" decoding="async" src="/grass_block.png" alt={uiText("ui.43c6d4bb0a0dbcff")} class="w-8 h-8 object-contain drop-shadow" />
										{/if}
									</div>
									<div class="min-w-0 flex-1">
										<div class="flex items-center gap-2">
											<h5 class="text-xs font-bold text-fg truncate">{world.name}</h5>
											{#if world.hardcore}
												<span class="px-1.5 py-0.5 rounded text-[9px] font-black bg-red-500/20 text-red-400 border border-red-500/30">{uiText("ui.cd67305f256ee549")}</span>
											{/if}
										</div>
										<div class="flex flex-wrap items-center gap-1.5 mt-1 text-[10px] text-fg/50">
											<span class="text-brand-400 font-semibold">{world.gameMode || uiText("ui.c7fb9a1ec7e64301")}</span>
											<span>·</span>
											<span>{(world.sizeBytes / (1024 * 1024)).toFixed(1)} MB</span>
											{#if world.versionName}
												<span>·</span>
												<span class="font-mono text-fg/40">{world.versionName}</span>
											{/if}
										</div>

										<div class="flex flex-wrap items-center gap-2 mt-2 pt-2 border-t border-fg/5 text-[10px] font-mono">
											{#if world.seed != null}
												<button
													type="button"
													class={launcherButton({ variant: "secondary", size: "sm", class: "flex items-center gap-1" })}
													onclick={() => {
														if (world.seed != null) {
															navigator.clipboard.writeText(world.seed.toString());
														}
													}}
													title={uiText("ui.92051bdae9a22112")}
												>
													<Compass class="w-3 h-3 text-brand-500" />
													<span>{uiText("ui.b784ffe8db315c0a")} {world.seed}</span>
													<Copy class="w-2.5 h-2.5 opacity-50" />
												</button>
											{/if}
											{#if world.spawnX != null && world.spawnZ != null}
												<div class="flex items-center gap-1 text-fg/40" title={uiText("ui.159b06a44a0d05ce")}>
													<MapPin class="w-3 h-3 text-brand-400" />
													<span>{uiText("ui.ea818c2605b6e30f")} {world.spawnX}, {world.spawnY ?? 64}, {world.spawnZ}</span>
												</div>
											{/if}
											{#if world.dayCount != null}
												<span class="text-fg-muted">{uiText("ui.8ed570950d8312cd")} {world.dayCount}</span>
											{/if}
											{#if world.playerHealth != null}
												<span class="text-rose-400 font-semibold">❤️ {Math.round(world.playerHealth)}/20</span>
											{/if}
											{#if world.playerLevel != null && world.playerLevel > 0}
												<span class="text-brand-300 font-semibold">{uiText("ui.6c82b07ec01cb52e")} {world.playerLevel}</span>
											{/if}
										</div>

										{#if world.playerInventory && world.playerInventory.length > 0}
											<div class="flex flex-wrap items-center gap-1.5 mt-2 pt-2 border-t border-fg/5">
												<span class="text-[9px] uppercase tracking-wider text-fg/40 font-bold mr-1">{uiText("ui.edf17c7751526329")}</span>
												{#each world.playerInventory.slice(0, 9) as item}
													<span class="inline-flex items-center gap-1 px-1.5 py-0.5 rounded bg-bg-overlay/40 border border-fg/10 text-[10px] font-mono text-fg/80" title={`Slot ${item.slot}: ${item.id} (x${item.count})`}>
														<span class="text-brand-400 font-bold">{item.id.replace(/^minecraft:/, '')}</span>
														{#if item.count > 1}
															<span class="text-[9px] px-1 rounded bg-brand-500/20 text-brand-300 font-bold">x{item.count}</span>
														{/if}
													</span>
												{/each}
												{#if world.playerInventory.length > 9}
													<span class="text-[9px] text-fg/40 font-mono">+{world.playerInventory.length - 9}</span>
												{/if}
											</div>
										{/if}
									</div>
								</div>

								<div class="flex flex-wrap items-center justify-between gap-2 pt-1 border-t border-fg/5">
									<div class="flex flex-wrap items-center gap-1.5">
										<button
											type="button"
											disabled={appState.isLaunching || appState.isGameRunning}
											class={launcherButton({ variant: "primary", size: "sm", class: "flex items-center gap-1.5 disabled:opacity-50" })}
											onclick={() => void handlePlay(false, world.folderName)}
											title={`Entrar diretamente no mundo ${world.name} (Minecraft 1.20+)`}
										>
											<Play class="w-3 h-3 fill-current" />
											<span>Jogar mundo</span>
										</button>
										<button
											type="button"
											class={launcherButton({ variant: "ghostBrand", size: "sm", class: "flex items-center gap-1.5" })}
											onclick={() => selectedSnapshotWorld = { name: world.name, folder: world.folderName }}
											title={uiText("ui.5b46d1550e2e65ae")}
										>
											<Archive class="w-3 h-3 text-brand-500" />
											<span>{uiText("ui.f187f78e07efb26e")} {world.snapshotsCount != null && world.snapshotsCount > 0 ? `(${world.snapshotsCount})` : ''}</span>
										</button>
										<button
											type="button"
											class={launcherButton({ variant: "secondary", size: "sm", class: "flex items-center gap-1.5" })}
											onclick={openHostWorldModal}
											title={uiText("ui.d5bb9c1b94510b4a")}
										>
											<Radio class="w-3 h-3 text-purple-400" />
											<span>{uiText("ui.79366e5761e99168")}</span>
										</button>
									</div>

									<div class="flex items-center gap-2">
										<button
											type="button"
											class={launcherButton({ variant: "primary", size: "sm", class: "flex items-center gap-1.5" })}
											onclick={() => handlePlay()}
											title={uiText("ui.0354cb2b38d6235c")}
										>
											<Play class="w-3 h-3 fill-current" /> {uiText("instances.play")}
										</button>
										<button
											type="button"
											class={launcherButton({ variant: "ghostDanger", size: "icon", class: "" })}
											onclick={() => handleDeleteWorld(world.folderName)}
											title={uiText("ui.36b29bbcb53deb0e")}
										>
											<Trash2 class="w-3.5 h-3.5" />
										</button>
									</div>
								</div>
							</div>
						{/each}
					</div>
				{/if}
			</div>

		</div>
        {:else if mainTab === "galeria"}
        <div use:pageMotion={mainTab} id="instance-galeria" role="tabpanel" aria-labelledby="instance-content-tab-galeria" class="instance-overview-section" aria-label={uiText("ui.c66873c6ffa75714")}>
			<div class="space-y-4">
				<div class="flex flex-wrap items-center justify-between gap-2">
					<h3 class="text-sm font-bold text-fg">{uiText("ui.2cbb69c6cee5108c")}</h3>
					<div class="flex items-center gap-2">
						<button type="button" class={launcherButton({ variant: "secondary", size: "sm", class: "flex items-center gap-1.5" })} onclick={() => void loadSection("galeria", true)}>
							<RefreshCw class="h-3.5 w-3.5" /> Atualizar
						</button>
						<button class={launcherButton({ variant: "ghost", size: "sm", class: "hover:underline flex items-center gap-1" })} style="color: rgb(var(--brand-500));" onclick={openScreenshotsFolder}>
							<FolderOpen class="w-3.5 h-3.5" /> {uiText("ui.c8afa99d42ab9309")}
						</button>
					</div>
				</div>

				{#if screenshotsList.length === 0}
					<div class="bg-bg-elevated border border-fg/5 rounded-3xl p-16 flex flex-col items-center justify-center text-center">
						<Image class="w-12 h-12 text-fg/20 mb-3" />
						<h4 class="text-sm font-bold text-fg">{uiText("ui.7758915dd2dea905")}</h4>
						<p class="text-xs text-fg/40 mt-1">{uiText("ui.997499ecbd594d77")}</p>
					</div>
				{:else}
					<div class="columns-2 gap-4 xl:columns-3">
						{#each screenshotsList as shot (shot.path)}
							<div
								class="mb-4 break-inside-avoid bg-bg-elevated border border-fg/5 rounded-2xl overflow-hidden group relative cursor-pointer hover:border-brand-500/30 transition-[color,background-color,border-color,box-shadow,transform,opacity] shadow-soft "
								onclick={() => previewScreenshot = shot}
								role="button"
								tabindex="0"
								onkeydown={(e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); previewScreenshot = shot; } }}
							>
								<div class="bg-bg-overlay/60 overflow-hidden">
									<img decoding="async"
										src={shot.thumbPath ? convertFileSrc(shot.thumbPath) : shot.dataUrl || convertFileSrc(shot.path)}
										alt={shot.name}
										class="w-full h-auto object-contain group-hover:scale-105 transition-transform duration-300"
										loading="lazy"
									/>
								</div>
								<div class="p-3 flex items-center justify-between gap-2 bg-bg-elevated/90">
									<span class="text-xs font-medium text-fg truncate flex-1">{shot.name}</span>
									<div class="flex shrink-0 items-center gap-1">
										<button
											type="button"
											class={launcherButton({ variant: "secondary", size: "icon", class: "" })}
											onclick={(e) => { e.stopPropagation(); void copyScreenshotImage(shot); }}
											title="Copiar imagem"
											aria-label="Copiar imagem"
										>
											<Copy class="w-3.5 h-3.5" />
										</button>
										<button
											type="button"
											class={launcherButton({ variant: "ghostDanger", size: "icon", class: "" })}
											onclick={(e) => { e.stopPropagation(); handleDeleteScreenshot(shot.path); }}
											title={uiText("screenshots.deleteTitle")}
											aria-label={uiText("screenshots.deleteTitle")}
										>
											<Trash2 class="w-3.5 h-3.5" />
										</button>
									</div>
								</div>
							</div>
						{/each}
					</div>
				{/if}
			</div>

		</div>
        {:else if mainTab === "ficheiros"}
        <div use:pageMotion={mainTab} id="instance-ficheiros" role="tabpanel" aria-labelledby="instance-tab-ficheiros" class="instance-overview-section" aria-label={uiText("ui.99c85eb6aa2966e3")}>
			<div class="space-y-4">
				<div class="flex items-center justify-between">
					<div class="flex items-center gap-2">
						<h3 class="text-sm font-bold text-fg">{uiText("ui.9a52d147c628ff95")}</h3>
						<span class="text-[10px] text-fg/40 font-mono">({fileTree.length} {uiText("ui.01839461d49555e3")}</span>
					</div>
					<button class={launcherButton({ variant: "ghost", size: "sm", class: "hover:underline flex items-center gap-1" })} style="color: rgb(var(--brand-500));" onclick={openInstanceFolder}>
						<FolderOpen class="w-3.5 h-3.5" /> {runtimePlatform.isWindows ? uiText("ui.ecc618681b1eadd0") : uiText("screenshots.openFolderBtn")}
					</button>
				</div>

				<div class="bg-bg-elevated border border-fg/10 rounded-2xl p-3 flex items-center justify-between gap-3 shadow-md">
					<div class="flex items-center gap-1 text-xs font-mono overflow-x-auto custom-scrollbar py-0.5">
						<button
							type="button"
							class={launcherButton({ variant: "secondary", size: "sm", class: "shrink-0" })}
							onclick={() => navigateBreadcrumb(-1)}
						>
							{uiText("ui.aec5f2db004d631f")}
						</button>
						{#each fileBreadcrumbs as seg, idx}
							<ChevronRight class="w-3.5 h-3.5 text-fg/30 shrink-0" />
							<button
								type="button"
								class="text-xs font-bold px-2.5 py-1 rounded-full transition-[color,background-color,border-color,box-shadow,transform,opacity] cursor-pointer shrink-0 {idx === fileBreadcrumbs.length - 1 ? 'bg-fg/10 text-fg' : 'text-fg/60 hover:text-fg hover:bg-fg/5'}"
								onclick={() => navigateBreadcrumb(idx)}
							>
								{seg}
							</button>
						{/each}
					</div>

					<div class="flex items-center gap-1 shrink-0">
						{#if fileBreadcrumbs.length > 0}
							<button
								type="button"
								class={launcherButton({ variant: "secondary", size: "icon", class: "" })}
								title={uiText("ui.c73dd525d1706a85")}
								onclick={navigateUp}
							>
								<ArrowUp class="w-4 h-4" />
							</button>
						{/if}
						<button
							type="button"
							class={launcherButton({ variant: "secondary", size: "icon", class: "" })}
							title={uiText("ui.65532457b454b2c6")}
							onclick={refreshAllData}
						>
							<RefreshCw class="w-4 h-4 {isLoadingData ? 'animate-spin' : ''}" />
						</button>
					</div>
				</div>

				<div class="bg-bg-elevated border border-fg/5 rounded-2xl p-2 space-y-1 shadow-md max-h-[500px] overflow-y-auto custom-scrollbar">
					{#if fileTree.length === 0}
						<div class="text-xs text-fg/40 py-8 text-center">{uiText("ui.04b603403f5f1b60")}</div>
					{:else}
						{#each fileTree as file (file.path)}
							<div
								class="flex items-center justify-between p-2.5 hover:bg-fg/5 rounded-xl text-xs transition-colors group cursor-pointer "
								onclick={() => handleOpenFile(file)}
								role="button"
								tabindex="0"
								onkeydown={(e) => { if (e.key === 'Enter') handleOpenFile(file); }}
							>
								<div class="flex items-center gap-3 min-w-0">
									{#if file.isDir}
										<Folder class="w-4 h-4 text-fg-muted shrink-0" />
									{:else}
										<FileText class="w-4 h-4 text-fg/40 shrink-0 group-hover:text-brand-400 transition-colors" />
									{/if}
									<span class="font-medium text-fg truncate">{file.name}</span>
								</div>

								<div class="flex items-center gap-3 shrink-0">
									<span class="text-[10px] text-fg/30 font-mono">
										{file.isDir ? uiText("ui.518e479153a320df") : `${Math.round(file.size / 1024)} KB`}
									</span>
									<button
										type="button"
										class={launcherButton({ variant: "danger", size: "icon", class: "opacity-0 group-hover:opacity-100" })}
										disabled={file.managed}
                                        onclick={(e) => { e.stopPropagation(); handleDeleteFileEntry(file); }}
										title={uiText("screenshots.deleteBtn")}
									>
										<Trash2 class="w-3.5 h-3.5" />
									</button>
								</div>
							</div>
						{/each}
					{/if}
				</div>
			</div>
        </div>

        {/if}
        {#if settingsOpen}
        <Portal to="body">
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div class="lux-settings-backdrop fixed inset-0 z-50 flex items-center justify-center bg-bg-overlay/80 p-3 backdrop-blur-sm sm:p-6" in:fade={{ duration: 200 }} out:fade={{ duration: 160 }} onclick={() => settingsOpen = false}>
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <!-- svelte-ignore a11y_no_noninteractive_element_to_interactive_role -->
            <section role="dialog" aria-modal="true" aria-label={uiText("ui.6c5b8d86c6726795")} class="lux-settings-panel instance-settings-editor flex h-[min(86dvh,720px)] w-full max-w-[880px] flex-col overflow-hidden rounded-2xl border border-border bg-bg-elevated text-left shadow-elevated" in:scale={{ duration: 240, start: 0.97, easing: quintOut }} out:scale={{ duration: 170, start: 0.98, easing: quintOut }} onclick={(e) => e.stopPropagation()}>
            <header class="flex shrink-0 items-center gap-3 border-b border-border bg-bg-subtle px-5 py-3.5 text-left sm:px-6">
                <nav class="flex min-w-0 flex-1 items-center gap-2 text-lg" aria-label={uiText("ui.6c5b8d86c6726795")}>
                    <span class="truncate font-semibold text-fg-muted">{instanceNameInput}</span>
                    <ChevronRight class="h-5 w-5 shrink-0 text-fg-subtle" />
                    <h2 class="shrink-0 font-bold tracking-tight text-fg">{uiText("ui.6c5b8d86c6726795")}</h2>
                </nav>
                <button type="button" class={button({ variant: 'secondary', size: 'icon', class: 'h-11 w-11 shrink-0 rounded-full transition-transform duration-200 hover:scale-105 active:scale-95 motion-reduce:transition-none' })} aria-label={uiText("common.close")} title={uiText("common.close")} onclick={() => settingsOpen = false}><X class="h-5 w-5" /></button>
            </header>
            <div bind:this={instanceSettingsScrollEl} class="instance-settings-scroll custom-scrollbar min-h-0 flex-1 overflow-y-auto overscroll-contain px-5 py-4 sm:px-6">
			<div inert={savingInstanceSettings} class="instance-settings-layout">
                <nav class="instance-settings-navigation" aria-label={uiText("instanceSettingsNav.navigation")}>
                    {#each instanceSettingsSections as section, index}
                        {#if index === 0 || instanceSettingsSections[index - 1].group !== section.group}
                            <p class="w-full px-2.5 pb-1 pt-3 text-[11px] font-semibold uppercase tracking-wide text-fg-subtle first:pt-0">{uiText(section.group === 'instance' ? "ui.c641bdc857f2ba84" : "socialUi.screenKindGame")}</p>
                        {/if}
                        <button type="button" aria-pressed={instanceSettingsSection === section.id} class={button({ variant: instanceSettingsSection === section.id ? 'tinted' : 'ghost', class: 'lux-settings-nav-btn h-auto min-h-10 justify-start rounded-xl px-3.5 py-2 text-left text-[13px]' })} onclick={() => selectInstanceSettingsSection(section.id)}>
                            <section.icon class="h-[18px] w-[18px] shrink-0" /><span class="min-w-0 leading-tight">{uiText(section.labelKey)}</span>
                        </button>
                    {/each}
                </nav>

				<div class="instance-settings-content min-w-0 space-y-3 text-left">
                    <p class="text-[13px] leading-relaxed text-fg-muted">{uiText(`instanceSettingsNav.${instanceSettingsSection}Help`)}</p>
					<section id="instance-settings-geral" hidden={instanceSettingsSection !== 'general'} class="instance-settings-group">
						<div class="space-y-4">
						<div class="flex flex-wrap items-start gap-6">
							<div class="min-w-[240px] flex-1 space-y-5">
								<div class="space-y-2.5">
									<label for="instance-settings-name" class="block text-sm font-semibold text-fg">{uiText("instances.name")}</label>
									<input id="instance-settings-name" type="text" aria-label={uiText("instances.namePlaceholder")} bind:value={instanceNameInput} class="h-11 w-full rounded-xl border border-border bg-bg-subtle px-4 text-sm font-medium text-fg outline-none transition-[border-color,box-shadow] duration-200 focus:border-brand-500 focus:ring-2 focus:ring-brand-500/25" />
								</div>

							<details class="rounded-xl border border-border p-4">
                                <summary class="cursor-pointer text-sm text-fg">{uiText("ui.94318b08bcae561f")}</summary>
                                <label class="mt-3 block space-y-2 text-xs text-fg-muted">
                                    <span>{uiText("instanceSettingsNav.bannerHelp")}</span>
                                    <input type="url" aria-label={uiText("ui.94318b08bcae561f")} bind:value={instanceBanner} placeholder="https://…/banner.webp" class="w-full rounded-xl border border-border bg-bg-elevated px-4 py-3 text-fg focus:border-brand-500" />
                                </label>
                            </details>
							</div>
							<div class="flex shrink-0 items-start gap-3">
								<div class="flex h-28 w-28 items-center justify-center overflow-hidden rounded-2xl border border-border bg-bg-subtle p-2 shadow-elevated">
									<img loading="lazy" decoding="async" src={settingsIcon} alt={uiText("ui.e76907efa549eca8")} class="h-full w-full rounded-xl object-contain" onerror={(e) => { (e.currentTarget as HTMLImageElement).src = '/grass_block.png'; }} />
								</div>
								<div class="flex flex-col gap-2">
									<button type="button" class={button({ variant: 'secondary', size: 'lg', class: 'justify-start rounded-xl px-5' })} disabled={savingInstanceIcon} onclick={handleUploadInstanceIcon}><Upload class="h-4 w-4" />{uiText("ui.e1d12d1a29a77b00")}</button>
									<button type="button" class={button({ variant: 'secondary', size: 'lg', class: 'justify-start rounded-xl px-5' })} disabled={savingInstanceIcon} onclick={handleRandomizeInstanceIcon}><Shuffle class="h-4 w-4" />{uiText("ui.b095078f355b4721")}</button>
									<button type="button" class={button({ variant: 'secondary', size: 'lg', class: 'justify-start rounded-xl px-5' })} disabled={savingInstanceIcon} onclick={() => showIconEditor = true}><Sparkles class="h-4 w-4" />{uiText("ui.af283098bccceacd")}</button>
								</div>
							</div>
						</div>

                            <div class="space-y-2.5 py-2">
                                <div class="text-sm font-semibold text-fg">{uiText("ui.ac95c6bd19634d35")}</div>
                                <button type="button" class={button({ variant: 'secondary', size: 'lg', class: 'rounded-xl px-5' })} disabled={duplicatingInstance} aria-busy={duplicatingInstance} onclick={duplicateCurrentInstance}>
                                    {#if duplicatingInstance}<Loader2 class="h-4 w-4 animate-spin" />{:else}<Copy class="h-4 w-4" />{/if}{uiText("instances.duplicate")}
                                </button>
                                <p class="max-w-xl text-[13px] leading-relaxed text-fg-muted">{uiText("instanceSettingsNav.duplicateDesc")}</p>
                            </div>

                            <div class="space-y-2.5 py-2">
                                <div class="text-sm font-semibold text-fg">{uiText("ui.79ef883cba2c401e")}</div>
                                <button type="button" class={button({ variant: 'danger', size: 'lg', class: 'rounded-xl px-5' })} disabled={deletingInstance || appState.isGameRunning} onclick={deleteCurrentInstance}><Trash2 class="h-4 w-4" />{uiText("ui.79ef883cba2c401e")}</button>
                                <p class="max-w-xl text-[13px] leading-relaxed text-fg-muted">{uiText("ui.58df83b9244fd69a")}</p>
                            </div>

						</div>

					</section><section id="instance-settings-instalacao" hidden={instanceSettingsSection !== 'runtime'} class="instance-settings-group">
						<div class="space-y-4">

							<div class="space-y-3">
								<span class="text-xs font-bold text-fg/70 block">{uiText("ui.afd4e4e867ce4d76")}</span>
								<div class="grid grid-cols-2 gap-2 min-[560px]:grid-cols-3">
									{#each ["fabric", "forge", "neoforge", "quilt", "legacyfabric", "babric", "vanilla"] as loader}
										<button
											type="button"
											aria-pressed={instanceLoaderType === loader}
                                            class={button({ variant: instanceLoaderType === loader ? "primary" : "secondary", class: "justify-between" })}
											onclick={() => { if (instanceLoaderType !== loader) instanceLoaderVersion = ''; instanceLoaderType = loader; }}
										>
											<span class="capitalize">{loader === 'legacyfabric' ? 'Legacy Fabric' : loader === 'neoforge' ? 'NeoForge' : loader}</span>
											{#if instanceLoaderType === loader}<Check class="w-4 h-4" />{/if}
										</button>
									{/each}
								</div>
							</div>

							<div class="space-y-2">
								<span class="text-xs font-bold text-fg/70 block">{uiText("ui.b927179f42538736")}</span>
                                {#if instanceLoaderChecking}<p role="status" class="text-xs text-fg-muted">{uiText('ui.39928af4a13cacba')}</p>{/if}
                                {#if instanceLoaderHint}<p role="status" class="rounded-xl border border-border bg-bg-subtle p-4 text-xs leading-relaxed text-fg-muted">{instanceLoaderHint}</p>{/if}
                                {#if instanceLoaderError}<p role="alert" class="text-xs text-danger">{instanceLoaderError}</p>{/if}
                                {#if instanceLoaderChoices.length}<select aria-label={uiText('instances.loaderVersion')} bind:value={instanceLoaderVersion} class="w-full min-w-0 rounded-xl border border-border bg-bg-elevated px-4 py-3 text-sm text-fg"><option value="">{uiText('loaderCompatibility.automatic')}</option>{#each instanceLoaderChoices as version}<option value={version.id}>{version.id}</option>{/each}</select>{:else}
								<input type="text" bind:value={instanceLoaderVersion} class="w-full bg-bg-elevated border border-fg/10 rounded-2xl px-4 py-2.5 text-xs text-fg font-mono outline-none focus:border-brand-500" />
                                {/if}
							</div>
						</div>

					</section><section id="instance-settings-otimizacao" hidden={instanceSettingsSection !== 'performance'} class="instance-settings-group">
						<div class="space-y-3">
							<div>
								<div class="flex items-center gap-2">
									<Zap class="w-4 h-4 text-brand-400" />
									<h3 class="text-xs font-bold text-fg uppercase tracking-wider">{uiText("ui.a38614a12123f0eb")}</h3>
								</div>
							</div>

							<div class="rounded-2xl border border-border bg-bg-subtle p-4 space-y-3">
                            <h3 class="text-sm font-semibold text-fg">{uiText("ui.d6558f3825d66efd")}</h3>
                            <label for="instance-ram-min" class="flex justify-between text-[13px] text-fg-muted"><span>{uiText("ui.40b336d098b84bde")}</span><span class="font-mono font-semibold text-fg">{(instanceMinRamMb / 1024).toFixed(1)} GB</span></label>
                            <input id="instance-ram-min" type="range" min="512" max={instanceRamMb} step="256" bind:value={instanceMinRamMb} class="w-full accent-brand-500" />
                            <label for="instance-ram-max" class="flex justify-between text-[13px] text-fg-muted"><span>{uiText("ui.6c14c547e5a5577b")}</span><span class="font-mono font-semibold text-fg">{(instanceRamMb / 1024).toFixed(1)} GB</span></label>
                            <input id="instance-ram-max" type="range" min="1024" max={Math.max(1024, Math.floor(systemRamMb / 256) * 256)} step="256" bind:value={instanceRamMb} class="w-full accent-brand-500" />
                            <p class="text-xs text-fg-muted">{uiText("ui.26d3b594b40df6af")}</p>
                        </div>

                            <div class="bg-bg-elevated border border-fg/5 rounded-2xl p-4 space-y-3">
								<div class="flex items-center justify-between">
									<span class="text-[13px] font-bold text-fg/90 flex items-center gap-2">
										<Cpu class="w-3.5 h-3.5 text-brand-500" /> {uiText("ui.4c49e2c6fdf378cf")}
									</span>
									<span class="text-[10px] font-mono text-brand-400 bg-brand-500/10 px-2 py-0.5 rounded-md border border-brand-500/25">
										{uiText("ui.1fc12aa36d25d2fa")}
									</span>
								</div>
								<div class="grid grid-cols-1 gap-2 text-xs min-[520px]:grid-cols-2">
									<div class="min-w-0 bg-bg-overlay/30 p-2.5 rounded-xl border border-fg/5">
										<span class="text-[10px] text-fg/40 block">{uiText("ui.d4b6159f5b365816")}</span>
										<span class="text-[13px] font-bold text-fg truncate block mt-0.5" title={gpuInfo?.renderer || 'Buscando...'}>
											{gpuInfo?.renderer || uiText("ui.eff6696501ec9ecd")}
										</span>
										<span class="text-[10px] text-brand-500 font-mono block mt-0.5">
											{uiText("ui.8bc4a5ebed894826")} {gpuInfo?.driver || uiText("ui.eff6696501ec9ecd")}
										</span>
									</div>
									<div class="bg-bg-overlay/30 p-2.5 rounded-xl border border-fg/5">
										<span class="text-[10px] text-fg/40 block">{uiText("ui.2bd57c28deb45064")}</span>
										<span class="text-[13px] font-bold text-fg block mt-0.5">
											{Math.round(systemRamMb / 1024)} {uiText("ui.1fdb78b55e9d4eb5")}
										</span>
										<span class="text-[10px] text-fg/40 font-mono block mt-0.5">
											{uiText("ui.80c56ce36ecb212b")} {(instanceRamMb / 1024).toFixed(1)} GB
										</span>
									</div>
								</div>
							</div>

							<div class="bg-bg-elevated border border-fg/5 rounded-2xl p-4 space-y-3">
								<div class="flex items-center justify-between gap-4">
									<div class="min-w-0">
										<div class="flex flex-wrap items-center gap-2">
											<span class="text-[13px] font-bold text-fg">{uiText("ui.8ff821a4aea0985d")}</span>
											<span class="text-[9px] bg-brand-500/20 text-brand-500 px-1.5 py-0.5 rounded font-bold">{uiText("ui.2aa20679b65d4368")}</span>
										</div>
										<span class="text-[11px] leading-relaxed text-fg/40 block mt-0.5">
											{uiText("ui.465353a6e568f0af")} {instanceRamMb} {uiText("ui.cd328bf785bc5db7")}
										</span>
									</div>
									<button
										type="button"
										role="switch" aria-checked={instanceAutoOptimize} aria-label={uiText("ui.2223c19072c10de7")}
										class="w-10 h-5 rounded-full transition-[color,background-color,border-color,box-shadow,transform,opacity] duration-200 relative flex items-center px-0.5 cursor-pointer {instanceAutoOptimize ? 'bg-brand-500 shadow-glow' : 'bg-bg-subtle'}"
										onclick={() => instanceAutoOptimize = !instanceAutoOptimize}
									>
										<span class="w-4 h-4 rounded-full bg-fg transition-transform duration-200 shadow-md {instanceAutoOptimize ? 'translate-x-5' : 'translate-x-0'}"></span>
									</button>
								</div>

								<details class="lux-flags-details">
									<summary class="flex items-center justify-between gap-3 text-[11px] text-fg/50 transition-colors hover:text-fg">
										<span class="flex items-center gap-1"><ChevronRight class="lux-flags-chevron h-3.5 w-3.5 shrink-0 transition-transform duration-200" />{uiText("ui.602df047702d4df1")}</span>
										<span class="shrink-0 font-mono text-fg/30">{generatedAikarFlags.length} {uiText("ui.4069611a089d3052")}</span>
									</summary>
									<div class="mt-2 bg-bg-overlay/50 p-2.5 rounded-xl border border-fg/5 max-h-28 overflow-y-auto custom-scrollbar font-mono text-[10px] text-brand-400 leading-relaxed break-all">
										{generatedAikarFlags.join(" ")}
									</div>
								</details>
							</div>

							<div class="bg-bg-elevated border border-fg/5 rounded-2xl p-4 flex items-center justify-between gap-4">
								<div class="min-w-0">
									<div class="flex flex-wrap items-center gap-2">
										<span class="text-[13px] font-bold text-fg">{uiText("ui.7cde29d5642062fa")}</span>
										<span class="text-[9px] bg-cyan-500/20 text-cyan-400 px-1.5 py-0.5 rounded font-bold">{uiText("ui.b74b99727ed37f3a")}</span>
									</div>
									<span class="text-[11px] leading-relaxed text-fg/40 block mt-0.5">
										{uiText("ui.fa9cc525f5941eec")}
									</span>
								</div>
								<button
									type="button"
									role="switch" aria-checked={instanceEnableVulkanOpt} aria-label={uiText("ui.13bfca46695c5ffe")}
									class="w-10 h-5 rounded-full transition-[color,background-color,border-color,box-shadow,transform,opacity] duration-200 relative flex items-center px-0.5 cursor-pointer {instanceEnableVulkanOpt ? 'bg-brand-500 shadow-glow' : 'bg-bg-subtle'}"
									onclick={() => instanceEnableVulkanOpt = !instanceEnableVulkanOpt}
								>
									<span class="w-4 h-4 rounded-full bg-fg transition-transform duration-200 shadow-md {instanceEnableVulkanOpt ? 'translate-x-5' : 'translate-x-0'}"></span>
								</button>
							</div>
						</div>

							<div class="bg-bg-elevated border border-fg/5 rounded-2xl p-4 space-y-3">
								<div><span class="text-[13px] font-bold text-fg">{uiText("ui.cf5346ca62930ed6")}</span><span class="mt-0.5 block text-[11px] text-fg/40">{uiText("ui.110aacf7b0065c8b")}</span></div>
								<div class="grid gap-2 sm:grid-cols-2">
{#if runtimePlatform.isLinux}
									<button type="button" class={launcherButton({ variant: "secondary", size: "sm", class: "flex h-auto min-h-11 items-center justify-between py-2 text-left" })} aria-pressed={instanceUseGameMode} onclick={() => instanceUseGameMode = !instanceUseGameMode}><span><span class="block font-bold text-fg">{uiText("ui.d0fba50ac6075a55")}</span><span class="block text-[10px] text-fg/40">{uiText("ui.3dbb98af2279bcb7")}</span></span><span class="h-2.5 w-2.5 rounded-full {instanceUseGameMode ? 'bg-brand-400' : 'bg-fg/20'}"></span></button>
									<button type="button" class={launcherButton({ variant: "secondary", size: "sm", class: "flex h-auto min-h-11 items-center justify-between py-2 text-left" })} aria-pressed={instanceUseMangoHud} onclick={() => instanceUseMangoHud = !instanceUseMangoHud}><span><span class="block font-bold text-fg">{uiText("ui.b424331359cf27e5")}</span><span class="block text-[10px] text-fg/40">{uiText("ui.8cac59e97e95d402")}</span></span><span class="h-2.5 w-2.5 rounded-full {instanceUseMangoHud ? 'bg-brand-400' : 'bg-fg/20'}"></span></button>
									<button type="button" class={launcherButton({ variant: "secondary", size: "sm", class: "flex h-auto min-h-11 items-center justify-between py-2 text-left" })} aria-pressed={instanceForceDedicatedGpu} onclick={() => instanceForceDedicatedGpu = !instanceForceDedicatedGpu}><span><span class="block font-bold text-fg">{uiText("ui.ed43d0e547b9621c")}</span><span class="block text-[10px] text-fg/40">{uiText("ui.e1f6fe8e2a2809b6")}</span></span><span class="h-2.5 w-2.5 rounded-full {instanceForceDedicatedGpu ? 'bg-brand-400' : 'bg-fg/20'}"></span></button>
									{/if}
<button type="button" class={launcherButton({ variant: "secondary", size: "sm", class: "flex h-auto min-h-11 items-center justify-between py-2 text-left" })} aria-pressed={instanceForceFullVerification} onclick={() => instanceForceFullVerification = !instanceForceFullVerification}><span><span class="block font-bold text-fg">{uiText("ui.760daec3c6095582")}</span><span class="block text-[10px] text-fg/40">{uiText("ui.e5d1aaf3521787c0")}</span></span><span class="h-2.5 w-2.5 rounded-full {instanceForceFullVerification ? 'bg-brand-400' : 'bg-fg/20'}"></span></button>
								</div>
								{#if runtimePlatform.isLinux}
<div class="flex items-center justify-between rounded-xl border border-fg/10 bg-bg-overlay/30 p-3"><div><span class="block text-xs font-bold text-fg">{uiText("ui.bbc209cb23b5013e")}</span><span class="block text-[10px] text-fg/40">{uiText("ui.f6bd97809dcbafe8")}</span></div><button type="button" role="switch" aria-checked={instanceUseGamescope} aria-label={uiText("ui.590148ebf7358843")} class="w-10 h-5 rounded-full px-0.5 {instanceUseGamescope ? 'bg-brand-500' : 'bg-bg-subtle'}" onclick={() => instanceUseGamescope = !instanceUseGamescope}><span class="block h-4 w-4 rounded-full bg-fg transition-transform {instanceUseGamescope ? 'translate-x-5' : ''}"></span></button></div>
								{#if instanceUseGamescope}<div class="grid grid-cols-2 gap-2"><input type="number" bind:value={instanceGamescopeWidth} placeholder={uiText("ui.09b171027051a68c")} class="rounded-xl border border-fg/10 bg-bg-overlay/30 px-3 py-2 text-xs text-fg outline-none" /><input type="number" bind:value={instanceGamescopeHeight} placeholder={uiText("ui.3031040a64870128")} class="rounded-xl border border-fg/10 bg-bg-overlay/30 px-3 py-2 text-xs text-fg outline-none" /></div><label class="flex items-center gap-2 text-xs text-fg/70"><input type="checkbox" bind:checked={instanceGamescopeFsr} class="accent-brand-500" /> {uiText("ui.c5ca752901a0f010")}</label>{/if}
							{/if}
</div>
					</section><section id="instance-settings-janela" hidden={instanceSettingsSection !== 'window'} class="instance-settings-group">
						<div class="space-y-4">

							<div class="grid grid-cols-2 gap-4">
								<div class="space-y-1.5">
									<span class="text-xs font-bold text-fg/70 block">{uiText("ui.b11e7ca5545ba841")}</span>
									<input type="number" bind:value={instanceWindowWidth} class="w-full bg-bg-elevated border border-fg/10 rounded-2xl px-4 py-2 text-xs text-fg font-mono outline-none" />
								</div>
								<div class="space-y-1.5">
									<span class="text-xs font-bold text-fg/70 block">{uiText("ui.de73d011d72d3759")}</span>
									<input type="number" bind:value={instanceWindowHeight} class="w-full bg-bg-elevated border border-fg/10 rounded-2xl px-4 py-2 text-xs text-fg font-mono outline-none" />
								</div>
							</div>

							<div class="flex items-center justify-between gap-4 bg-bg-elevated border border-fg/5 rounded-2xl p-4">
								<div class="min-w-0">
									<span class="text-[13px] font-bold text-fg block">{uiText("ui.7c88f13b0bafe58a")}</span>
									<span class="text-[10px] text-fg/40 block mt-0.5">{uiText("ui.ed605bc2ba679639")}</span>
								</div>
								<button
									type="button"
									role="switch" aria-checked={instanceStartFullscreen} aria-label={uiText("ui.3eb3041b45e2c37e")}
									class="w-10 h-5 rounded-full transition-[color,background-color,border-color,box-shadow,transform,opacity] duration-200 relative flex items-center px-0.5 cursor-pointer {instanceStartFullscreen ? 'bg-brand-500 shadow-glow' : 'bg-bg-subtle'}"
									onclick={() => instanceStartFullscreen = !instanceStartFullscreen}
								>
									<span class="w-4 h-4 rounded-full bg-fg transition-transform duration-200 shadow-md {instanceStartFullscreen ? 'translate-x-5' : 'translate-x-0'}"></span>
								</button>
							</div>
						</div>

					</section><section id="instance-settings-java" hidden={instanceSettingsSection !== 'runtime'} class="instance-settings-group">
						<div class="space-y-3">

							<div class="bg-bg-elevated border border-brand-500/25 rounded-2xl p-4 space-y-2">
								<div class="flex items-center justify-between text-xs">
									<div class="flex items-center gap-2.5">
										<div class="w-8 h-8 rounded-xl bg-brand-500/10 border border-emerald-500/30 flex items-center justify-center text-brand-400">
											<Cpu class="w-4 h-4" />
										</div>
										<div>
											<span class="font-bold text-fg block">{uiText("ui.5dfcd498d1d1a355")}</span>
											<span class="text-[10px] text-fg/50 block">{uiText("ui.1a2bd1d28cb68c00")} {Math.round(systemRamMb / 1024)} {uiText("ui.87f3475ed0cc3d56")}</span>
										</div>
									</div>
									<span class="text-[10px] font-mono font-bold text-brand-400 bg-brand-500/10 px-2.5 py-1 rounded-full border border-brand-500/25 flex items-center gap-1">
										<Sparkles class="w-3 h-3" /> {instanceAutoOptimize ? uiText("ui.05a7d7f600ea7daa") : uiText("ui.eb2e7856f69c6e4d")}
									</span>
								</div>
								<p class="text-[11px] text-fg/50 leading-relaxed">
									{uiText("ui.1a6d4e6c6b0bab9c")}
								</p>
							</div>

							                        <div class="rounded-2xl border border-border bg-bg-subtle p-4 space-y-3">
                            <label for="instance-java" class="block text-sm font-semibold text-fg">{uiText("ui.6980b7f402766d81")}</label>
                            <select id="instance-java" bind:value={instanceJavaPath} class="w-full min-w-0 rounded-xl border border-border bg-bg-elevated px-3 py-3 text-xs text-fg"><option value="">{uiText("ui.1cd6b3e855b28ecc")}</option>{#each javaRuntimes as runtime}{#if runtime.path}<option value={runtime.path}>Java {runtime.major} · {runtime.versionString || runtime.path}</option>{/if}{/each}{#if instanceJavaPath && !javaRuntimes.some(runtime => runtime.path === instanceJavaPath)}<option value={instanceJavaPath}>{instanceJavaPath}</option>{/if}</select>
                            <button type="button" class={button({ variant: "secondary", size: "sm" })} onclick={detectJava} disabled={scanningJava}><RefreshCw class="h-4 w-4 {scanningJava ? 'animate-spin' : ''}" />{scanningJava ? 'Detectando…' : uiText("ui.e78537280b2f6241")}</button>
                            <div class="flex flex-wrap gap-2" aria-label={uiText("ui.2afd44d7e0ca9df4")}>{#each ['automatic', 'g1gc'] as preset}<button type="button" class={button({ variant: (preset === 'automatic' ? instanceAutoOptimize : instanceJvmArgs.includes('-XX:+UseG1GC')) ? "primary" : "secondary", size: "sm" })} onclick={() => applyJvmPreset(preset as 'automatic' | 'g1gc')}>{preset === 'automatic' ? uiText("settings.refinement.automaticJvm") : 'G1GC'}</button>{/each}</div>
                        </div>
                        <div class="space-y-2 bg-bg-elevated border border-fg/5 rounded-2xl p-4">
								<div class="flex items-center justify-between">
									<span class="text-xs font-bold text-fg/80">{uiText("ui.e033a695dae655ab")}</span>
									<span class="text-[10px] text-fg/40">{instanceJavaPath ? 'Customizado' : uiText("ui.bd6464b216ad9deb")}</span>
								</div>
								<div class="flex gap-2">
									<input
										type="text"
										bind:value={instanceJavaPath}
										placeholder={uiText("ui.2ef129a3d9f14f60")}
										class="min-w-0 flex-1 bg-bg-elevated border border-fg/10 rounded-xl px-4 py-2.5 text-xs text-fg font-mono outline-none focus:border-brand-500"
									/>
									<button
										type="button"
										class={launcherButton({ variant: "secondary", size: "sm", class: "flex items-center gap-1.5 shrink-0" })}
										onclick={async () => {
											const selected = await open({
												title: uiText("ui.7161f9f39f03b19c"),
												multiple: false,
												directory: false
											});
											if (typeof selected === "string") {
												instanceJavaPath = selected;
											}
										}}
									>
										<FolderOpen class="w-3.5 h-3.5" /> {uiText("ui.6e7780ca6921c098")}
									</button>
								</div>
							</div>

							<div class="space-y-2 bg-bg-elevated border border-fg/5 rounded-2xl p-4">
								<div class="flex items-center justify-between">
									<span class="text-xs font-bold text-fg/80">{uiText("ui.ee15867ed5aa0c3e")}</span>
									{#if jvmValidation}
										{#if jvmValidation.valid}
											<span class="text-[10px] font-bold text-brand-400 flex items-center gap-1">
												<Check class="w-3 h-3 text-brand-400" /> {uiText("ui.5ef52a0077620be1")} {runtimePlatform.label}
											</span>
										{:else}
											<span class="text-[10px] font-bold text-amber-400 flex items-center gap-1">
												<span class="w-2 h-2 rounded-full bg-amber-400 animate-pulse"></span> {jvmValidation.rejected.length} {uiText("ui.3955baf1163f00d5")}
											</span>
										{/if}
									{/if}
								</div>

								<input
									type="text"
									aria-label={uiText("ui.1a419508e060780b")} bind:value={instanceJvmArgs}
									placeholder={uiText("ui.5854817f5f7815b4")}
									class="w-full min-w-0 bg-bg-elevated border border-fg/10 rounded-xl px-4 py-2.5 text-xs text-fg font-mono outline-none focus:border-brand-500"
								/>

								{#if jvmValidation && !jvmValidation.valid}
									<div class="p-3 bg-amber-500/10 border border-amber-500/25 rounded-xl space-y-2 mt-2">
										<div class="text-[11px] font-bold text-amber-300">
											{uiText("ui.eb46f0dd3f439727")} {jvmValidation.rejected.join(", ")}
										</div>
										<ul class="text-[10px] text-fg/70 space-y-1 list-disc pl-4">
											{#each jvmValidation.suggestions as sug}
												<li>{sug}</li>
											{/each}
										</ul>
										<button
											type="button"
											class={launcherButton({ variant: "primary", size: "sm", class: "mt-1" })}
											onclick={() => {
												if (jvmValidation) {
													instanceJvmArgs = jvmValidation.normalized;
												}
											}}
										>
											{uiText("ui.2f6cbbb8bf61ec90")}
										</button>
									</div>
								{/if}
							</div>

							<div class="space-y-3 bg-bg-elevated border border-fg/5 rounded-2xl p-4">
								<div>
									<h4 class="text-xs font-bold text-fg/80">{uiText("ui.1e8ac000017d6279")}</h4>
									<p class="text-[10px] text-fg/40 mt-0.5">{uiText("ui.091d6d888c29fde3")}</p>
								</div>

								<div class="grid grid-cols-2 gap-2 pt-1 min-[560px]:grid-cols-3">
									<button
										type="button"
										class="p-3 rounded-xl bg-bg-subtle hover:bg-bg-subtle border border-fg/5 hover:border-fg/20 text-left transition-[color,background-color,border-color,box-shadow,transform,opacity] cursor-pointer flex flex-col justify-between group disabled:opacity-50"
										onclick={handleRepairInstance}
										disabled={isRepairing}
									>
										<div class="flex items-center justify-between w-full">
											<RefreshCw class="w-4 h-4 text-brand-400 {isRepairing ? 'animate-spin' : 'group-hover:rotate-180 transition-transform duration-500'}" />
											{#if isRepairing}
												<span class="text-[9px] text-brand-400 font-bold">{uiText("ui.0c3d47e9c33210d2")}</span>
											{/if}
										</div>
										<div class="mt-2">
											<p class="text-xs font-bold text-fg">{uiText("ui.598a4670601ddf97")}</p>
											<p class="text-[10px] text-fg/40">{uiText("ui.7db65939dfe2db30")}</p>
										</div>
									</button>

									<button
										type="button"
										class="p-3 rounded-xl bg-bg-subtle hover:bg-brand-500/10 border border-brand-500/25 hover:border-emerald-500/40 text-left transition-[color,background-color,border-color,box-shadow,transform,opacity] cursor-pointer flex flex-col justify-between group disabled:opacity-50"
										onclick={handleRepairAll}
										disabled={isRepairingAll}
									>
										<div class="flex items-center justify-between w-full">
											<ShieldCheck class="w-4 h-4 text-brand-400 {isRepairingAll ? 'animate-pulse' : 'group-hover:scale-110 transition-transform'}" />
											{#if isRepairingAll}
												<span class="text-[9px] text-brand-400 font-bold">{uiText("ui.dc0546b3e22c8f9e")}</span>
											{/if}
										</div>
										<div class="mt-2">
											<p class="text-xs font-bold text-fg">{uiText("ui.96653c8b1e652f01")}</p>
											<p class="text-[10px] text-fg/40">{uiText("ui.671f31669fabe344")}</p>
										</div>
									</button>

									<button
										type="button"
										class="p-3 rounded-xl bg-bg-subtle hover:bg-bg-subtle border border-fg/5 hover:border-fg/20 text-left transition-[color,background-color,border-color,box-shadow,transform,opacity] cursor-pointer flex flex-col justify-between group disabled:opacity-50"
										onclick={handleBackupSaves}
										disabled={isBackingUp}
									>
										<div class="flex items-center justify-between w-full">
											<Save class="w-4 h-4 text-brand-400 group-hover:scale-110 transition-transform" />
											{#if isBackingUp}
												<span class="text-[9px] text-brand-400 font-bold">{uiText("ui.f16f04e767446b97")}</span>
											{/if}
										</div>
										<div class="mt-2">
											<p class="text-xs font-bold text-fg">{uiText("ui.b19db652c4f0c998")}</p>
											<p class="text-[10px] text-fg/40">{uiText("ui.d2210529056f4ca9")}</p>
										</div>
									</button>

									<button
										type="button"
										class="p-3 rounded-xl bg-bg-subtle hover:bg-bg-subtle border border-fg/5 hover:border-fg/20 text-left transition-[color,background-color,border-color,box-shadow,transform,opacity] cursor-pointer flex flex-col justify-between group disabled:opacity-50"
										onclick={handleExportZip}
										disabled={isExporting}
									>
										<div class="flex items-center justify-between w-full">
											<Share2 class="w-4 h-4 text-purple-400 group-hover:scale-110 transition-transform" />
											{#if isExporting}
												<span class="text-[9px] text-purple-400 font-bold">{uiText("ui.e50a7ac800f3396c")}</span>
											{/if}
										</div>
										<div class="mt-2">
											<p class="text-xs font-bold text-fg">{uiText("ui.ff014bfdd1352508")}</p>
											<p class="text-[10px] text-fg/40">{uiText("ui.7525e73f46d28721")}</p>
										</div>
									</button>

									<button
										type="button"
										class="p-3 rounded-xl bg-bg-subtle hover:bg-bg-subtle border border-fg/5 hover:border-brand-500/40 text-left transition-[color,background-color,border-color,box-shadow,transform,opacity] cursor-pointer flex flex-col justify-between group disabled:opacity-50"
										onclick={handleExportShareCode}
										disabled={isGeneratingShareCode}
									>
										<div class="flex items-center justify-between w-full">
											<Sparkles class="w-4 h-4 text-brand-500 group-hover:scale-110 transition-transform" />
											{#if isGeneratingShareCode}
												<span class="text-[9px] text-brand-500 font-bold">{uiText("ui.f16f04e767446b97")}</span>
											{/if}
										</div>
										<div class="mt-2">
											<p class="text-xs font-bold text-fg">{uiText("ui.e401c3353dbf4918")}</p>
											<p class="text-[10px] text-fg/40">{uiText("ui.e223b0257858f237")}</p>
										</div>
									</button>
								</div>
							</div>
						</div>

					</section><section id="instance-settings-hooks" hidden={instanceSettingsSection !== 'advanced'} class="instance-settings-group">
						<div class="space-y-4">

							<div class="space-y-2">
								<span class="text-xs font-bold text-fg/70 block">{uiText("ui.a5d2b4869274d3b7")}</span>
								<input type="text" bind:value={instancePreLaunchHook} placeholder={uiText("ui.020ca0f4c7f03f88")} class="w-full min-w-0 bg-bg-elevated border border-fg/10 rounded-2xl px-4 py-2.5 text-xs text-fg font-mono outline-none" />
							</div>

							<div class="space-y-2">
								<span class="text-xs font-bold text-fg/70 block">{uiText("ui.c353a1ff17495f64")}</span>
								<input type="text" bind:value={instancePostExitHook} placeholder={uiText("ui.020ca0f4c7f03f88")} class="w-full min-w-0 bg-bg-elevated border border-fg/10 rounded-2xl px-4 py-2.5 text-xs text-fg font-mono outline-none" />
							</div>
						</div>
                    </section>

                    <section id="instance-settings-maintenance" hidden={instanceSettingsSection !== 'maintenance'} class="instance-settings-group">
                            <div class="space-y-3">
								<div>
									<span class="text-xs font-bold text-fg/80 block">{uiText("ui.064fc30a68b2488a")}</span>
									<p class="text-[11px] text-fg/40 mt-0.5">{uiText("ui.a22fca1bf720bf8b")}</p>
								</div>

								<button
									type="button"
									class={button({ variant: "secondary", class: "w-full h-auto justify-start gap-4 whitespace-normal p-4 text-left" })}
									onclick={handleRepairModpack}
                                    disabled={isRepairingModpack}
								>
									<div class="h-10 w-10 rounded-md bg-brand-500/10 border border-brand-500/30 flex items-center justify-center shrink-0 text-brand-400">
										<Sparkles class="w-5 h-5" />
									</div>
									<div>
										<h4 class="text-xs font-bold text-fg">{uiText("ui.598a4670601ddf97")}</h4>
										<p class="text-[11px] text-fg/40 mt-0.5">{uiText("ui.fb2ba1a357ce9b2d")}</p>
									</div>
								</button>

								<button
									type="button"
									class={button({ variant: "danger", class: "w-full h-auto justify-start gap-4 whitespace-normal p-4 text-left group" })}
									onclick={deleteCurrentInstance} disabled={deletingInstance || appState.isGameRunning}
								>
									<div class="h-10 w-10 rounded-md bg-danger/10 border border-danger/30 flex items-center justify-center shrink-0 text-danger">
										<Trash2 class="w-5 h-5" />
									</div>
									<div>
										<h4 class="text-xs font-bold text-danger">{uiText("ui.79ef883cba2c401e")}</h4>
										<p class="text-[11px] text-fg/40 mt-0.5">{uiText("ui.58df83b9244fd69a")}</p>
									</div>
								</button>
							</div>
                    </section>

				</div>
			</div>

            </div>
			<footer class="instance-settings-save flex shrink-0 items-center justify-end gap-3 border-t border-border bg-bg-subtle px-5 py-3 sm:px-6">
				<button
					type="button"
					disabled={savingInstanceSettings}
					class={button({ variant: "secondary", size: "lg", class: "rounded-xl px-6" })}
					onclick={() => { settingsModalSyncedFor = null; settingsOpen = false; }}
				>
					{uiText("common.cancel")}
				</button>
				<button
					type="button"
					class={button({ variant: "primary", size: "lg", class: "rounded-xl px-6" })}
                    disabled={savingInstanceSettings}
                    aria-busy={savingInstanceSettings}
					onclick={saveInstanceSettings}
				>
					<Check class="w-4 h-4 stroke-[3]" /> {uiText("ui.fdc83a1f4dac7cb0")}
				</button>
			</footer>

            </section>
		</div>
        </Portal>
        {/if}

	</div>

	<RightSidebar />

</div>

{#if previewScreenshot}
	<!-- svelte-ignore a11y_click_events_have_key_events -->
	<!-- svelte-ignore a11y_no_static_element_interactions -->
	<div class="fixed inset-0 z-50 bg-bg-overlay/95 backdrop-blur-2xl flex flex-col items-center justify-center p-4 select-none" in:fade={{ easing: quintOut, duration: 220 }} onclick={() => previewScreenshot = null}>
		<!-- svelte-ignore a11y_click_events_have_key_events -->
		<!-- svelte-ignore a11y_no_static_element_interactions -->
		<div class="absolute top-6 left-6 right-6 flex items-center justify-between z-10" onclick={(e) => e.stopPropagation()}>
			<div class="flex items-center gap-2 min-w-0">
				<Image class="w-4 h-4 text-purple-400 shrink-0" />
				<span class="text-xs font-bold text-fg truncate max-w-sm drop-shadow">{previewScreenshot.name}</span>
			</div>
			<div class="flex items-center gap-2">
				<div class="flex items-center gap-1 bg-fg/10 backdrop-blur-md rounded-full px-2 py-1 border border-fg/10">
					<button type="button" class={launcherButton({ variant: "secondary", size: "icon", class: "" })} onclick={zoomOutScreenshot} title={uiText("ui.f433fd692956a9ac")}>
						<ZoomOut class="w-3.5 h-3.5" />
					</button>
					<button type="button" class={launcherButton({ variant: "ghost", size: "sm", class: "" })} onclick={resetScreenshotZoom} title={uiText("ui.b3c135b66a00b0ef")}>
						{Math.round(screenshotZoom * 100)}%
					</button>
					<button type="button" class={launcherButton({ variant: "secondary", size: "icon", class: "" })} onclick={zoomInScreenshot} title={uiText("ui.dbdc887294502696")}>
						<ZoomIn class="w-3.5 h-3.5" />
					</button>
				</div>
				<button
					type="button"
					class={launcherButton({ variant: "secondary", size: "icon", class: "" })}
					onclick={() => previewScreenshot = null}
				>
					<X class="w-4 h-4" />
				</button>
			</div>
		</div>

		<!-- svelte-ignore a11y_click_events_have_key_events -->
		<!-- svelte-ignore a11y_no_static_element_interactions -->
		<div class="flex-1 w-full flex items-center justify-center overflow-hidden p-6" onclick={(e) => e.stopPropagation()}>
			<!-- svelte-ignore a11y_click_events_have_key_events -->
			<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
			<img loading="lazy" decoding="async"
				src={previewScreenshot.dataUrl || convertFileSrc(previewScreenshot.path)}
				alt={previewScreenshot.name}
				class="max-w-full max-h-[75vh] object-contain rounded-2xl shadow-2xl transition-transform duration-150 ease-out"
				style="transform: scale({screenshotZoom});"
				onclick={(e) => e.stopPropagation()}
			/>
		</div>

		<!-- svelte-ignore a11y_click_events_have_key_events -->
		<!-- svelte-ignore a11y_no_static_element_interactions -->
		<div class="absolute bottom-6 flex flex-wrap items-center gap-3 z-10" onclick={(e) => e.stopPropagation()}>
			<button
				type="button"
				class={launcherButton({ variant: "primary", size: "sm", class: "flex items-center gap-2" })}
				onclick={() => void copyScreenshotImage()}
			>
				<Copy class="w-3.5 h-3.5" /> {uiText("ui.fcfa0a511cf841dd")}
			</button>
			<button
				type="button"
				class={launcherButton({ variant: "secondary", size: "sm", class: "flex items-center gap-1.5" })}
				onclick={() => {
					navigator.clipboard.writeText(previewScreenshot!.path);
				}}
			>
				<Copy class="w-3.5 h-3.5" /> {uiText("ui.1c031de96f1a554d")}
			</button>
			<button
				type="button"
				class={launcherButton({ variant: "danger", size: "sm", class: "flex items-center gap-1.5" })}
				onclick={async () => {
					await handleDeleteScreenshot(previewScreenshot!.path);
					previewScreenshot = null;
				}}
			>
				<Trash2 class="w-3.5 h-3.5" /> {uiText("screenshots.deleteBtn")}
			</button>
		</div>
	</div>
{/if}

{#if showShareCodeModal && generatedShareCode}
	<div class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-bg-overlay/80 backdrop-blur-md" in:fade={{ easing: quintOut, duration: 220 }}>
		<div class="w-full max-w-md bg-bg-elevated border border-brand-500/30 rounded-3xl p-6 shadow-2xl">
			<div class="flex items-center justify-between mb-4">
				<div class="flex items-center gap-2">
					<Sparkles class="w-5 h-5 text-brand-500" />
					<h3 class="text-sm font-black text-fg">{uiText("ui.4a39ff112f3ab0c4")}</h3>
				</div>
				<button type="button" class={launcherButton({ variant: "ghost", size: "icon", class: "" })} onclick={() => showShareCodeModal = false}>
					<X class="w-4 h-4" />
				</button>
			</div>

			<p class="text-xs text-fg/60 mb-4 leading-relaxed">
				{uiText("ui.6eec56b2ea50c77b")} <strong>{uiText("ui.715776ad6c3fa0be")}</strong> {uiText("ui.04b80ba98201a877")}
			</p>

			<div class="bg-bg-overlay/50 border border-brand-500/40 rounded-2xl p-4 flex items-center justify-between mb-5">
				<span class="font-mono text-xl font-black text-brand-500 tracking-wider select-all">{generatedShareCode}</span>
				<button
					type="button"
					class={launcherButton({ variant: "primary", size: "sm", class: "flex items-center gap-1.5" })}
					onclick={() => {
						navigator.clipboard.writeText(generatedShareCode!);
						playSound("chime");
					}}
				>
					<Copy class="w-3.5 h-3.5" /> {uiText("common.copy")}
				</button>
			</div>

			<button
				type="button"
				class={launcherButton({ variant: "secondary", size: "sm", class: "w-full" })}
				onclick={() => showShareCodeModal = false}
			>
				{uiText("statusBanner.dismiss")}
			</button>
		</div>
	</div>
{/if}

{#if activeEditorFile}
	<div class="fixed inset-0 z-50 bg-bg-overlay/55 flex items-center justify-center p-4 sm:p-6" in:fade={{ easing: quintOut, duration: 220 }}>
		<div class="max-w-4xl w-full h-[80vh] bg-bg-elevated border border-fg/10 rounded-3xl overflow-hidden shadow-2xl flex flex-col">
			<div class="p-4 border-b border-fg/10 flex items-center justify-between">
				<div class="flex items-center gap-2 min-w-0">
					<FileText class="w-4 h-4 text-brand-400 shrink-0" />
					<span class="text-xs font-bold text-fg truncate">{activeEditorFile.name}</span>
					<span class="text-[10px] font-mono text-fg/40 truncate">({activeEditorFile.path})</span>
				</div>
				<div class="flex items-center gap-2 shrink-0">
					<button
						type="button"
						class={launcherButton({ variant: "secondary", size: "sm", class: "flex items-center gap-1.5" })}
						style="background-color: rgb(var(--brand-500));"
						disabled={isSavingEditor}
						onclick={handleSaveEditorFile}
					>
						<Save class="w-3.5 h-3.5 stroke-[2.5]" /> {isSavingEditor ? 'Salvando...' : uiText("ui.67a528de00957b92")}
					</button>
					<button
						type="button"
						class={launcherButton({ variant: "secondary", size: "icon", class: "ml-2" })}
						onclick={() => activeEditorFile = null}
					>
						<X class="w-4 h-4" />
					</button>
				</div>
			</div>
			<div class="flex-1 p-4 bg-bg-elevated overflow-hidden">
				<textarea
					bind:value={activeEditorFile.content}
					class="w-full h-full bg-transparent border-0 outline-none font-mono text-xs text-fg/90 leading-relaxed resize-none custom-scrollbar p-2"
					spellcheck="false"
				></textarea>
			</div>
			<div class="p-2.5 bg-bg-elevated border-t border-fg/5 text-[10px] text-fg/40 font-mono px-4 flex justify-between">
				<span>{uiText("ui.999e8aab92fc9678")} {Math.round(activeEditorFile.content.length / 1024)} KB</span>
				<span>{uiText("ui.d19967ef17fbcb07")}</span>
			</div>
		</div>
	</div>
{/if}

{#if showHostModal && hostLinkInfo}
	<div class="fixed inset-0 z-50 bg-bg-overlay/80 backdrop-blur-md flex items-center justify-center p-6" in:fade={{ easing: quintOut, duration: 220 }}>
		<div class="max-w-md w-full bg-bg-elevated border border-brand-500/30 rounded-3xl p-6 shadow-2xl space-y-5 relative overflow-hidden select-none">
			<div class="absolute -top-10 -right-10 w-36 h-36 bg-[radial-gradient(circle_at_center,rgb(var(--brand-500)/0.15),transparent_70%)] rounded-full pointer-events-none"></div>

			<div class="flex items-center justify-between">
				<div class="flex items-center gap-3">
					<div class="w-10 h-10 rounded-2xl bg-brand-500/15 border border-brand-500/30 flex items-center justify-center">
						<Share2 class="w-5 h-5 text-brand-500" />
					</div>
					<div>
						<h3 class="font-extrabold text-fg text-base">{uiText("ui.c8bf774680dc473c")}</h3>
						<p class="text-xs text-fg/50">{uiText("ui.839eed5aebf9543e")}</p>
					</div>
				</div>
				<button
					type="button"
					class={launcherButton({ variant: "secondary", size: "icon", class: "" })}
					onclick={() => showHostModal = false}
				>
					<X class="w-4 h-4" />
				</button>
			</div>

			<!-- UPnP Status Badge -->
			<div class="flex items-center justify-between px-3.5 py-2 rounded-2xl border {upnpResult?.success ? 'bg-brand-500/10 border-emerald-500/30 text-brand-300' : isOpeningUpnp ? 'bg-blue-500/10 border-blue-500/30 text-blue-300' : 'bg-amber-500/10 border-amber-500/30 text-amber-300'}">
				<div class="flex items-center gap-2">
					{#if isOpeningUpnp}
						<RefreshCw class="w-4 h-4 animate-spin text-blue-400" />
						<span class="text-xs font-bold">{uiText("ui.8990bc947c33eed4")}</span>
					{:else if upnpResult?.success}
						<Globe2 class="w-4 h-4 text-brand-400" />
						<span class="text-xs font-extrabold">{uiText("ui.0ebfbaca769305a7")}</span>
					{:else}
						<Radio class="w-4 h-4 text-amber-400" />
						<span class="text-xs font-bold">{uiText("ui.cce4fa137bd9cfc9")}</span>
					{/if}
				</div>
				<button
					type="button"
					class={launcherButton({ variant: "secondary", size: "sm", class: "disabled:opacity-50" })}
					disabled={isOpeningUpnp}
					onclick={attemptUpnpOpen}
				>
					{isOpeningUpnp ? 'Aguarde...' : 'Reabrir UPnP'}
				</button>
			</div>

			<div class="bg-bg-elevated border border-fg/10 rounded-2xl p-4 space-y-3 shadow-inner">
				<div>
					<span class="text-[10px] font-extrabold text-brand-500 uppercase tracking-wider block mb-1">{uiText("ui.d7cb6fd6ba75193c")}</span>
					<div class="flex items-center gap-2">
						<input
							type="text"
							readonly
							value={hostLinkInfo.shareLink}
							class="flex-1 bg-bg-overlay/50 border border-fg/10 rounded-xl px-3.5 py-2 text-xs font-mono text-fg/90 outline-none select-all"
						/>
						<button
							type="button"
							class={launcherButton({ variant: "primary", size: "sm", class: "flex items-center gap-1.5" })}
							onclick={copyHostLink}
						>
							{#if isCopiedHostLink}
								<Check class="w-3.5 h-3.5 stroke-[3]" /> {uiText("ui.a8fe0fc805d5fd50")}
							{:else}
								<Copy class="w-3.5 h-3.5 stroke-[3]" /> {uiText("ui.b9cfc7837360c373")}
							{/if}
						</button>
					</div>
				</div>

				{#if upnpResult?.success && upnpResult.externalIp}
					<div class="pt-2 border-t border-fg/5">
						<span class="text-[10px] font-extrabold text-brand-400 uppercase tracking-wider block mb-1">{uiText("ui.976577f5da8962bc")}</span>
						<div class="flex items-center gap-2">
							<input
								type="text"
								readonly
								value={`${upnpResult.externalIp}:${customHostPort}`}
								class="flex-1 bg-bg-overlay/50 border border-brand-500/25 rounded-xl px-3.5 py-2 text-xs font-mono text-brand-300 outline-none select-all"
							/>
							<button
								type="button"
								class={launcherButton({ variant: "secondary", size: "sm", class: "flex items-center gap-1.5" })}
								onclick={copyDirectAddress}
							>
								{#if isCopiedDirectAddress}
									<Check class="w-3.5 h-3.5" /> {uiText("ui.a8fe0fc805d5fd50")}
								{:else}
									<Copy class="w-3.5 h-3.5" /> {uiText("ui.50dbccc70acc7869")}
								{/if}
							</button>
						</div>
					</div>
				{/if}

				<div class="grid grid-cols-2 gap-2 pt-2 border-t border-fg/5">
					<div>
						<span class="text-[10px] text-fg/40 block font-bold">{uiText("ui.a661481fb87eb8cf")}</span>
						<span class="text-xs font-mono text-brand-400 font-bold">{hostLinkInfo.directAddress}</span>
					</div>
					<div>
						<span class="text-[10px] text-fg/40 block font-bold">{uiText("ui.77b322e21110fd34")}</span>
						<div class="flex items-center gap-1 mt-0.5">
							<input
								type="number"
								bind:value={customHostPort}
								class="w-20 bg-bg-overlay/50 border border-fg/10 rounded-lg px-2 py-0.5 text-xs font-mono text-fg"
								onchange={refreshHostLink}
							/>
						</div>
					</div>
				</div>
			</div>

			<div class="text-[11px] text-fg/50 leading-relaxed space-y-1 bg-amber-500/10 border border-amber-500/20 p-3 rounded-2xl">
				<div class="font-bold text-amber-300">{uiText("ui.0cca698beb04034a")}</div>
				<div>{uiText("ui.2c687c3fb44a7abd")} <b>{uiText("ui.0bf00d4fe11a2575")}</b> {uiText("ui.c39f5640596dfdd2")} <b>{customHostPort}</b>.</div>
				<div>{uiText("ui.b914be67fab72283")} <b>{uiText("ui.50fcf243a3406348")}</b> {uiText("ui.fc74181ece96ac0d")} <b>{uiText("ui.2834161ad11b509f")}</b> {uiText("ui.74332bae5db24084")}</div>
			</div>
		</div>
	</div>
{/if}




<IconEditorModal isOpen={showIconEditor} onClose={() => showIconEditor = false} onSave={(icon) => { showIconEditor = false; void saveInstanceIcon(icon); }} />

{#if selectedSnapshotWorld}
	<WorldSnapshotsModal
		open={!!selectedSnapshotWorld}
		profileId={instanceId}
		worldName={selectedSnapshotWorld.name}
		folderName={selectedSnapshotWorld.folder}
		onClose={() => selectedSnapshotWorld = null}
		onRestored={() => refreshAllData()}
	/>
{/if}

{#if showConfigEditor}
<InstanceConfigEditorModal
	open={showConfigEditor}
	profileId={instanceId}
	onClose={() => showConfigEditor = false}
/>
{/if}

{#if showModConflictModal}
<ModConflictModal
	isOpen={showModConflictModal}
	profileId={instanceId}
	conflictsResult={pendingLaunchConflicts}
	onResolved={() => {
		showModConflictModal = false;
		refreshAllData();
		handlePlay(true);
	}}
	onProceedAnyway={() => {
		showModConflictModal = false;
		handlePlay(true);
	}}
	onClose={() => showModConflictModal = false}
/>
{/if}

{#if showModpackExportModal}
<ModpackExportModal
	isOpen={showModpackExportModal}
	profileId={instanceId}
	instanceName={activeProfile?.name || "Modpack"}
	onClose={() => showModpackExportModal = false}
/>
{/if}

{#if showWorldBackupModal}
<WorldBackupModal
	isOpen={showWorldBackupModal}
	profileId={instanceId}
	worldsList={worldsList}
	onClose={() => showWorldBackupModal = false}
/>
{/if}

{#if showKeybindEditorModal}
<KeybindEditorModal
	isOpen={showKeybindEditorModal}
	profileId={instanceId}
	onClose={() => showKeybindEditorModal = false}
/>
{/if}

{#if showDeathDetectorModal}
<DeathDetectorModal
	open={showDeathDetectorModal}
	profileId={instanceId}
	onClose={() => showDeathDetectorModal = false}
	onOpenSnapshots={() => {
		showDeathDetectorModal = false;
		if (worldsList && worldsList.length > 0) {
			const w = worldsList[0];
			selectedSnapshotWorld = { name: w.name, folder: w.folderName };
		}
	}}
/>
{/if}

{#if showJukeboxModal}
<JukeboxModal
	open={showJukeboxModal}
	onClose={() => showJukeboxModal = false}
/>
{/if}

<svelte:window
	onkeydown={(e) => {
		if (e.key === "Escape") {
			if (showShareCodeModal) showShareCodeModal = false;
			else if (showHostModal) showHostModal = false;
			else if (activeEditorFile && !isSavingEditor) activeEditorFile = null;
			else if (settingsOpen) settingsOpen = false;
		}
	}}
/>

<Modal
	isOpen={pendingDeleteConfirm !== null}
	onClose={() => { if (!confirmingDeleteBusy) pendingDeleteConfirm = null; }}
	title="Confirmar exclusão"
>
	{#if pendingDeleteConfirm}
		<div class="space-y-4">
			<p class="text-sm leading-relaxed text-fg-muted">{pendingDeleteConfirm.label}</p>
			<div class="flex justify-end gap-2 border-t border-fg/10 pt-3">
				<button
					type="button"
					class={launcherButton({ variant: "secondary", size: "sm" })}
					disabled={confirmingDeleteBusy}
					onclick={() => (pendingDeleteConfirm = null)}
				>
					Cancelar
				</button>
				<button
					type="button"
					class={launcherButton({ variant: "danger", size: "sm" })}
					disabled={confirmingDeleteBusy}
					onclick={() => void executePendingDelete()}
				>
					{confirmingDeleteBusy ? "Excluindo..." : "Excluir"}
				</button>
			</div>
		</div>
	{/if}
</Modal>

<style>
	.lux-inst-page :global(.launcher-button:not([role="switch"])) { min-height: 2.5rem; }
	.lux-inst-tab { transition: background-color 200ms ease, color 200ms ease, transform 200ms cubic-bezier(.16,1,.3,1), box-shadow 200ms ease; }
	.lux-inst-tab:hover { transform: translateY(-1px); }
	.lux-inst-tab:active { transform: scale(.97); }
	.lux-inst-tab-active { box-shadow: inset 0 0 0 1px rgb(var(--brand-400) / .35); animation: lux-tab-in 220ms cubic-bezier(.16,1,.3,1) both; }
	@keyframes lux-tab-in { from { opacity: .55; transform: scale(.96); } to { opacity: 1; transform: scale(1); } }
	.lux-inst-empty { animation: lux-rise 320ms cubic-bezier(.16,1,.3,1) both; }
	@keyframes lux-rise { from { opacity: 0; transform: translateY(10px) scale(.99); } to { opacity: 1; transform: none; } }
	.lux-inst-page :global(.instance-pack-row) { animation: lux-rise 300ms cubic-bezier(.16,1,.3,1) both; transition: background-color 180ms ease, transform 180ms ease, border-color 180ms ease; }
	.lux-inst-page :global(.instance-pack-row:hover) { transform: translateY(-1px); }
	.lux-inst-page :global(.instance-pack-row:nth-child(2)) { animation-delay: 35ms; }
	.lux-inst-page :global(.instance-pack-row:nth-child(3)) { animation-delay: 70ms; }
	.lux-inst-page :global(.instance-pack-row:nth-child(4)) { animation-delay: 105ms; }
	.lux-inst-page :global(.instance-pack-row:nth-child(n+5)) { animation-delay: 140ms; }
	.lux-settings-panel { gap: 0; }
	.lux-settings-panel > header, .lux-settings-panel > footer { flex: 0 0 auto; }
	.lux-settings-panel > .instance-settings-scroll { flex: 1 1 auto; min-height: 0; overflow-y: auto; scrollbar-gutter: stable; }
	.lux-settings-panel :global(.instance-settings-layout) { gap: 1.5rem; }
	.lux-settings-panel :global(.instance-settings-group) { padding: .25rem 0 0; }
	.lux-settings-panel :global(.instance-settings-group > div > div:first-child) { margin-bottom: 0; }
	.lux-settings-panel :global(input[type="range"]) { height: 1.5rem; cursor: pointer; }
	.lux-settings-panel :global(.lux-flags-details > summary) { cursor: pointer; list-style: none; }
	.lux-settings-panel :global(.lux-flags-details > summary::-webkit-details-marker) { display: none; }
	.lux-settings-panel :global(.lux-flags-details[open] .lux-flags-chevron) { transform: rotate(90deg); }
	@media (min-width: 760px) {
		.lux-settings-panel :global(.instance-settings-layout) { grid-template-columns: 216px minmax(0, 1fr); }
		.lux-settings-panel :global(.instance-settings-navigation) { flex-direction: column; flex-wrap: nowrap; position: sticky; top: 0; }
		.lux-settings-panel :global(.instance-settings-navigation button) { width: 100%; }
	}
	.lux-settings-panel :global(.instance-settings-navigation) { gap: .375rem; }
	.lux-settings-panel :global(.lux-settings-nav-btn) { transition: background-color 200ms ease, color 200ms ease, transform 200ms cubic-bezier(.16,1,.3,1); }
	.lux-settings-panel :global(.lux-settings-nav-btn:hover) { transform: translateX(2px); }
	.lux-settings-panel :global(.lux-settings-nav-btn:active) { transform: scale(.98); }
	.lux-settings-panel :global(.lux-settings-nav-btn[aria-pressed="true"]) { background: rgb(var(--brand-500) / .18); color: rgb(var(--brand-300)); border-color: transparent; font-weight: 650; animation: lux-tab-in 220ms cubic-bezier(.16,1,.3,1) both; }
	.lux-settings-panel :global(.instance-settings-content > section:not([hidden])) { animation: lux-rise 260ms cubic-bezier(.16,1,.3,1) both; }
	.lux-settings-panel :global(input), .lux-settings-panel :global(select), .lux-settings-panel :global(textarea) { transition: border-color 180ms ease, box-shadow 180ms ease, background-color 180ms ease; }
	@media (prefers-reduced-motion: reduce) {
		.lux-inst-tab, .lux-inst-empty, .lux-inst-tab-active,
		.lux-inst-page :global(.instance-pack-row),
		.lux-settings-panel :global(.lux-settings-nav-btn),
		.lux-settings-panel :global(.instance-settings-content > section:not([hidden])) { animation: none !important; transition: none !important; transform: none !important; }
	}
</style>
