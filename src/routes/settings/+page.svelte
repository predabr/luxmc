<script lang="ts">
import { APP_VERSION } from "$lib/version";
import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
    import { button as launcherButton } from "$lib/components/ui/button";
	import { getSystemSpecs, appDataDirectory, appOpenDataDirectory, type SystemSpecs } from "$lib/api/system";
	import { recommendMemory } from "$lib/utils/platform";
	import { runtimePlatform } from "$lib/stores/platform.svelte";
	import { onMount, untrack } from "svelte";
	import { pageMotion } from "$lib/actions/pageMotion";
	import {
		Home,
		Users,
		Globe,
		Palette,
		Coffee,
		Terminal,
		ShieldCheck,
		FolderOpen,
		Check,
		ExternalLink,
		RefreshCw,
		Trash2,
		AlertCircle,
		Download,
		Sparkles,
		HardDrive,
		Layers,
		FileText,
		Database,
		SlidersHorizontal,
		ArrowLeft,
		Search,
		X,
		Copy,
		Activity,
		Zap,
		Radio,
		Keyboard
	} from "lucide-svelte";
	import { storageFullReport, storageClearLogs, storageClearCache, storageOptimize, storageOpenPath, storageDeleteInstance } from "$lib/api/system";
    import { storageActivity } from "$lib/stores/storageActivity.svelte";
	import { bedrock } from "$lib/stores/bedrock.svelte";
	import { settingsSetConcurrentDownloads } from "$lib/api/settings";
	import type { InstanceStorageInfo } from "$lib/api/types";
	import { profiles } from "$lib/stores/profiles.svelte";
	import { settings, type AppSettings } from "$lib/stores/settings.svelte";
	import { appState } from "$lib/stores/app.svelte";
	import { updaterStore } from "$lib/stores/updater.svelte";
	import { themeStore, THEMES, ACCENTS } from "$lib/stores/theme.svelte";
	import { setLocale, schedulePersist } from "$lib/stores/persistence.svelte";
	import { account } from "$lib/stores/account.svelte";
	import { friendsState } from "$lib/stores/friends.svelte";
	import { voiceChat } from "$lib/stores/voiceChat.svelte";
	import { activeSkinStore } from "$lib/stores/skin.svelte";
	import MicrosoftLogo from "$lib/components/ui/MicrosoftLogo.svelte";
	import { toast } from "$lib/stores/toasts.svelte";
	import { goto } from "$app/navigation";
	import { open } from "@tauri-apps/plugin-dialog";
	import { openUrl } from "@tauri-apps/plugin-opener";
	import { useTranslation, setActiveLocale } from "$lib/i18n/useTranslation.svelte";
	import RenderingSection from "$lib/components/settings/RenderingSection.svelte";
    import CatalogSection from "$lib/components/settings/CatalogSection.svelte";
    import ExperienceSection from "$lib/components/settings/ExperienceSection.svelte";
	import { getIconSrc } from "$lib/utils/icons";
	import SettingsExtras from "$lib/components/settings/SettingsExtras.svelte";
    import { profilesUpdate } from "$lib/api/instances";
	import ThemeSection from "$lib/components/settings/ThemeSection.svelte";

	let { modal = false, onClose }: { modal?: boolean; onClose?: () => void } = $props();

	const { t } = useTranslation();

	type SettingsTab =
		| "general"
		| "performance"
		| "network"
		| "shortcuts"
		| "accounts"
		| "language"
		| "appearance"
		| "java"
		| "commands"
		| "privacy"
		| "runtime"
        | "interface"
        | "catalog"
        | "wallpaper";

	let activeTab = $state<SettingsTab>(untrack(() => (modal ? "appearance" : "general")));
	$effect(() => {
		if (modal && appState.settingsModalTab && appState.settingsModalTab !== "plugins") {
			activeTab = appState.settingsModalTab as SettingsTab;
		}
	});
	let settingsSearch = $state("");
	let languageSearch = $state("");

	const languageOptions = [
		{ code: "pt-BR" as const, flag: "🇧🇷", native: "Português (Brasil)", english: "Portuguese (Brazil)", coverage: "100%" },
		{ code: "en" as const, flag: "🇺🇸", native: "English (United States)", english: "Inglês (Estados Unidos)", coverage: "100%" },
		{ code: "es" as const, flag: "🇪🇸", native: "Español (Latinoamérica)", english: "Spanish (Latin America)", coverage: "100%" }
	];

	const filteredLanguages = $derived.by(() => {
		const q = languageSearch.trim().toLowerCase();
		if (!q) return languageOptions;
		return languageOptions.filter(
			(l) => l.native.toLowerCase().includes(q) || l.english.toLowerCase().includes(q) || l.code.toLowerCase().includes(q)
		);
	});

	const settingsSearchIndex: Array<{ tab: SettingsTab; keywords: string }> = [
		{ tab: "general", keywords: "geral general updates atualizador versao resolucao resolution fullscreen discord rpc bandeja tray backup desempenho performance som audio ui sounds efeitos sonoros downloads diagnostico diagnostic suporte support bug gamemode linux prioridade priority crash logs console" },
		{ tab: "performance", keywords: "desempenho performance fps ram memoria gamemode linux wayland otimizacao cache downloads paralelos" },
		{ tab: "network", keywords: "rede network voz voice discord rpc call amigos social streamer canal beta estavel atualizacoes" },
		{ tab: "shortcuts", keywords: "atalhos shortcuts teclado keyboard ctrl k paleta comandos fechar iniciar diagnostico" },
		{ tab: "language", keywords: "idioma language portugues english espanol traducao locale" },
		{ tab: "appearance", keywords: "aparencia appearance tema theme escuro claro dark light cor accent densidade opacidade capa skin 3d fps wallpaper animado" },
		{ tab: "interface", keywords: "interface animacoes animations motion gif preload fluidez efeitos sonoros ui sounds wallpaper animado" },
		{ tab: "wallpaper", keywords: "wallpaper papel de parede fundo video imagem shader renderizacao blur animado nativo" },
		{ tab: "catalog", keywords: "catalogo catalog modrinth curseforge mods modpacks downloads" },
		{ tab: "accounts", keywords: "conta contas accounts microsoft offline login portal skin" },
		{ tab: "privacy", keywords: "privacidade privacy streamer discord telemetria telemetry cache" },
		{ tab: "java", keywords: "java ram memoria memory gb jvm flags g1gc wayland caminho path" },
		{ tab: "commands", keywords: "comandos commands pre-launch post-exit hook gamemode wrapper" }
	];

	const matchingSearchTabs = $derived.by(() => {
		const q = settingsSearch.trim().toLowerCase();
		if (!q) return null;
		const matched = new Set<SettingsTab>();
		for (const item of settingsSearchIndex) {
			if (item.keywords.includes(q)) matched.add(item.tab);
		}
		for (const tab of settingsTabs) {
			if (tab.label.toLowerCase().includes(q)) matched.add(tab.id as SettingsTab);
		}
		return matched;
	});

	$effect(() => {
		if (!matchingSearchTabs || matchingSearchTabs.size === 0) return;
		if (!matchingSearchTabs.has(activeTab)) {
			const first = Array.from(matchingSearchTabs)[0];
			if (first) activeTab = first;
		}
	});

	let releaseChannel = $state<AppSettings["releaseChannel"]>(settings.value.releaseChannel === "beta" ? "beta" : "stable");
	let concurrentDownloads = $state(settings.value.concurrentDownloads ?? 24);
    function resolveDefaultResolution(value: AppSettings) {
        if (value.startFullscreen) return "fullscreen";
        const dimensions = `${value.defaultResWidth ?? 1920}x${value.defaultResHeight ?? 1080}`;
        return dimensions === "854x480" ? "default" : ["1920x1080", "1280x720"].includes(dimensions) ? dimensions : "custom";
    }
    let gameResolution = $state(resolveDefaultResolution(settings.value));
    let customResWidth = $state(settings.value.defaultResWidth ?? 1920);
    let customResHeight = $state(settings.value.defaultResHeight ?? 1080);
	let discordIntegration = $state(settings.value.discordRpc !== false);
	let launcherAction = $state<"keep_open" | "hide_reopen" | "close">(
		settings.value.launcherActionOnLaunch ?? "hide_reopen"
	);
	let showCloseWarning = $state(settings.value.closeWarningOnGameRunning !== false);
	let performanceMode = $state(settings.value.performanceMode ?? false);

	const currentUsername = $derived(account.value?.username || uiText("ui.33a5fcdce7adb8a8"));
	const isMicrosoft = $derived(
		Boolean(
			account.value?.minecraftToken &&
			!account.value?.id.startsWith("offline_") &&
			!account.value?.id.startsWith("offline-")
		)
	);

	let currentLang = $derived<"pt-BR" | "en" | "es">(settings.value.language === "pt-BR" ? "pt-BR" : settings.value.language === "es" ? "es" : "en");

	let selectedTheme = $state(settings.value.theme || "default-dark");
	let selectedAccent = $state(settings.value.accentTheme || themeStore.accent || "blue");
	let density = $state(settings.value.density || "comfortable");

	let maxRamGb = $state((settings.value.maxRamMb || 4096) / 1024);
	let javaPathInput = $state(settings.value.javaPath || "");
	let jvmArgsInput = $state(settings.value.jvmArgs || "");
	let waylandNative = $state(settings.value.waylandNative ?? false);

	let recommendingRam = $state(false);
    const ramPresets = [2, 4, 6, 8, 10, 12, 16];
    async function applyRecommendedRam() {
        recommendingRam = true;
        try {
            const specs = await getSystemSpecs();
            const memory = recommendMemory(specs.totalRamMb);
            maxRamGb = memory.maxRamMb / 1024;
            settings.patch(memory);
            schedulePersist();
        } catch (error) { toast(String(error), "error"); }
        finally { recommendingRam = false; }
    }

	function setRamPreset(gb: number) {
		maxRamGb = gb;
		saveJava();
	}

    function setJvmPreset(preset: "automatic" | "g1gc") {
        jvmArgsInput = preset === "g1gc" ? "-XX:+UseG1GC -XX:MaxGCPauseMillis=200" : "";
        saveJava();
    }

	let preLaunchCmd = $state("");
    let savingCommands = $state(false);
    $effect(() => { preLaunchCmd = profiles.active?.preLaunchHook || ""; postExitCmd = profiles.active?.postExitHook || ""; gameWrapper = profiles.active?.useGamemode ? "gamemoderun" : ""; });
    async function saveCommands() {
        const profile = profiles.active;
        if (!profile || savingCommands || appState.isGameRunning) return;
        savingCommands = true;
        try { await profilesUpdate({ id: profile.id, preLaunchHook: preLaunchCmd.trim() || null, postExitHook: postExitCmd.trim() || null, useGamemode: runtimePlatform.isLinux && gameWrapper === "gamemoderun" }); profiles.update(profile.id, { preLaunchHook: preLaunchCmd.trim() || null, postExitHook: postExitCmd.trim() || null, useGamemode: runtimePlatform.isLinux && gameWrapper === "gamemoderun" });  } catch(error) { toast(String(error), "error"); } finally { savingCommands = false; }
    }
	let postExitCmd = $state("");
	let gameWrapper = $state(settings.value.gamemode ? "gamemoderun" : "");

	let streamerMode = $state(settings.value.streamerMode ?? false);
	let hideDiscordDetails = $state(settings.value.hideDiscordDetails ?? false);
	let anonymousTelemetry = $state(settings.value.anonymousTelemetry ?? true);

	let runtimePath = $state("");

	let syncedSettings = {
		theme: settings.value.theme,
		accentTheme: settings.value.accentTheme,
		density: settings.value.density,
		animations: settings.value.animations,
		startFullscreen: settings.value.startFullscreen,
        defaultResWidth: settings.value.defaultResWidth,
        defaultResHeight: settings.value.defaultResHeight,
		discordRpc: settings.value.discordRpc,
		launcherActionOnLaunch: settings.value.launcherActionOnLaunch,
		releaseChannel: settings.value.releaseChannel,
		concurrentDownloads: settings.value.concurrentDownloads,
		closeWarningOnGameRunning: settings.value.closeWarningOnGameRunning,
		performanceMode: settings.value.performanceMode,
		maxRamMb: settings.value.maxRamMb,
		javaPath: settings.value.javaPath,
		jvmArgs: settings.value.jvmArgs,
		waylandNative: settings.value.waylandNative,
		gamemode: settings.value.gamemode,
		streamerMode: settings.value.streamerMode,
		hideDiscordDetails: settings.value.hideDiscordDetails,
		anonymousTelemetry: settings.value.anonymousTelemetry
	};

	$effect(() => {
		const current = settings.value;
		if (current.theme !== syncedSettings.theme) {
			syncedSettings.theme = current.theme;
			selectedTheme = current.theme;
		}
		if (current.accentTheme !== syncedSettings.accentTheme) {
			syncedSettings.accentTheme = current.accentTheme;
			selectedAccent = current.accentTheme;
		}
		if (current.density !== syncedSettings.density) {
			syncedSettings.density = current.density;
			density = current.density;
		}
		if (current.animations !== syncedSettings.animations) {
			syncedSettings.animations = current.animations;
		}
		if (current.releaseChannel !== syncedSettings.releaseChannel) {
			syncedSettings.releaseChannel = current.releaseChannel;
			releaseChannel = current.releaseChannel === "beta" ? "beta" : "stable";
		}
		if (current.concurrentDownloads !== syncedSettings.concurrentDownloads) {
			syncedSettings.concurrentDownloads = current.concurrentDownloads;
			concurrentDownloads = current.concurrentDownloads ?? 24;
		}
		if (current.closeWarningOnGameRunning !== syncedSettings.closeWarningOnGameRunning) {
			syncedSettings.closeWarningOnGameRunning = current.closeWarningOnGameRunning;
			showCloseWarning = current.closeWarningOnGameRunning !== false;
		}
		if (current.startFullscreen !== syncedSettings.startFullscreen || current.defaultResWidth !== syncedSettings.defaultResWidth || current.defaultResHeight !== syncedSettings.defaultResHeight) {
            syncedSettings.startFullscreen = current.startFullscreen;
            syncedSettings.defaultResWidth = current.defaultResWidth;
            syncedSettings.defaultResHeight = current.defaultResHeight;
            if (gameResolution !== "custom" || current.startFullscreen) gameResolution = resolveDefaultResolution(current);
            customResWidth = current.defaultResWidth ?? 1920;
            customResHeight = current.defaultResHeight ?? 1080;
        }
		if (current.discordRpc !== syncedSettings.discordRpc) {
			syncedSettings.discordRpc = current.discordRpc;
			discordIntegration = current.discordRpc !== false;
		}
		if (current.launcherActionOnLaunch !== syncedSettings.launcherActionOnLaunch) {
			syncedSettings.launcherActionOnLaunch = current.launcherActionOnLaunch;
			launcherAction = current.launcherActionOnLaunch ?? "hide_reopen";
		}
		if (current.performanceMode !== syncedSettings.performanceMode) {
			syncedSettings.performanceMode = current.performanceMode;
			performanceMode = current.performanceMode ?? false;
		}
		if (current.maxRamMb !== syncedSettings.maxRamMb) {
			syncedSettings.maxRamMb = current.maxRamMb;
			maxRamGb = (current.maxRamMb || 4096) / 1024;
		}
		if (current.javaPath !== syncedSettings.javaPath) {
			syncedSettings.javaPath = current.javaPath;
			javaPathInput = current.javaPath || "";
		}
		if (current.jvmArgs !== syncedSettings.jvmArgs) {
			syncedSettings.jvmArgs = current.jvmArgs;
			jvmArgsInput = current.jvmArgs || "";
		}
		if (current.waylandNative !== syncedSettings.waylandNative) {
			syncedSettings.waylandNative = current.waylandNative;
			waylandNative = current.waylandNative ?? false;
		}
		if (current.gamemode !== syncedSettings.gamemode) {
			syncedSettings.gamemode = current.gamemode;
			gameWrapper = current.gamemode ? "gamemoderun" : "";
		}
		if (current.streamerMode !== syncedSettings.streamerMode) {
			syncedSettings.streamerMode = current.streamerMode;
			streamerMode = current.streamerMode ?? false;
		}
		if (current.hideDiscordDetails !== syncedSettings.hideDiscordDetails) {
			syncedSettings.hideDiscordDetails = current.hideDiscordDetails;
			hideDiscordDetails = current.hideDiscordDetails ?? false;
		}
		if (current.anonymousTelemetry !== syncedSettings.anonymousTelemetry) {
			syncedSettings.anonymousTelemetry = current.anonymousTelemetry;
			anonymousTelemetry = current.anonymousTelemetry ?? true;
		}
	});

	onMount(async () => {
		try {
			const dataDir = await appDataDirectory();
			if (dataDir) runtimePath = dataDir;
		} catch {}
	});

    const settingsTabGroups = $derived([
        {
            label: "Display",
            tabs: [
                { id: "appearance", label: t("settings.tabs.appearance"), icon: Palette },
                { id: "interface", label: t("extendedSettings.interface"), icon: Sparkles },
                { id: "wallpaper", label: t("extendedSettings.wallpaper"), icon: Layers },
                { id: "language", label: t("settings.tabs.language"), icon: Globe }
            ]
        },
        {
            label: t("settings.tabs.accounts"),
            tabs: [
                { id: "accounts", label: t("settings.tabs.accounts"), icon: Users },
                { id: "privacy", label: t("settings.tabs.privacy"), icon: ShieldCheck }
            ]
        },
        {
            label: t("nav.instances"),
            tabs: [
                { id: "java", label: t("settings.tabs.java"), icon: Coffee },
                { id: "commands", label: t("settings.tabs.commands"), icon: Terminal },
                { id: "catalog", label: t("extendedSettings.catalog"), icon: Download }
            ]
        },
        {
            label: t("settingsNew.groupSystem"),
            tabs: [
                { id: "general", label: t("settings.tabs.general"), icon: Home },
                { id: "performance", label: t("settingsNew.tabPerformance"), icon: Zap },
                { id: "network", label: t("settingsNew.tabNetwork"), icon: Radio },
                { id: "shortcuts", label: t("settingsNew.tabShortcuts"), icon: Keyboard }
            ]
        }
    ]);
    const settingsTabs = $derived(settingsTabGroups.flatMap((group) => group.tabs));
    function handleSettingsTabKeys(event: KeyboardEvent) {
        if (!["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "Home", "End"].includes(event.key)) return;
        const tabs = Array.from((event.currentTarget as HTMLElement).querySelectorAll<HTMLButtonElement>("[role='tab']"));
        const index = tabs.indexOf(event.target as HTMLButtonElement);
        if (index < 0) return;
        event.preventDefault();
        const next = event.key === "Home" ? 0 : event.key === "End" ? tabs.length - 1 : (index + (event.key === "ArrowRight" || event.key === "ArrowDown" ? 1 : -1) + tabs.length) % tabs.length;
        tabs[next].focus();
        tabs[next].click();
    }
    function updateDefaultResolution() {
        customResWidth = Math.max(640, Math.min(7680, Math.round(Number(customResWidth) || 1920)));
        customResHeight = Math.max(360, Math.min(4320, Math.round(Number(customResHeight) || 1080)));
        settings.patch({ defaultResWidth: customResWidth, defaultResHeight: customResHeight, startFullscreen: false });
        gameResolution = "custom";
        schedulePersist();
    }
	function saveGeneral() {
        const dimensions = /^([0-9]+)x([0-9]+)$/.exec(gameResolution);
        if (dimensions) { customResWidth = Number(dimensions[1]); customResHeight = Number(dimensions[2]); }
        if (gameResolution === "default") { customResWidth = 854; customResHeight = 480; }
		settings.patch({
			discordRpc: discordIntegration,
			launcherActionOnLaunch: launcherAction,
			startFullscreen: gameResolution === "fullscreen",
            defaultResWidth: customResWidth,
            defaultResHeight: customResHeight,
			performanceMode: performanceMode,
			releaseChannel,
			concurrentDownloads,
			closeWarningOnGameRunning: showCloseWarning,
		});
		schedulePersist();
		settingsSetConcurrentDownloads(concurrentDownloads).catch((error) => {
			console.error(uiText("ui.04c442acd84772fd"), error);
		});
	}

	function savePrivacy() {
		settings.patch({
			streamerMode,
			hideDiscordDetails,
			anonymousTelemetry,
		});
		schedulePersist();
	}

	function handleLangChange(lang: "pt-BR" | "en" | "es") {
		setActiveLocale(lang);
		setLocale(lang);
		settings.patch({ language: lang });
		schedulePersist();
	}

	function handleThemeChange(tName: AppSettings["theme"]) {
		selectedTheme = tName;
		themeStore.setTheme(tName);
		settings.patch({ theme: tName });
		schedulePersist();
	}

	function handleAccentChange(acc: AppSettings["accentTheme"]) {
		selectedAccent = acc;
		themeStore.setAccent(acc);
		settings.patch({ accentTheme: acc });
		schedulePersist();
	}

	function handleDensityChange(d: AppSettings["density"]) {
		density = d;
		settings.patch({ density: d });
		schedulePersist();
	}

	function saveJava() {
		settings.patch({
			maxRamMb: maxRamGb * 1024,
			javaPath: javaPathInput ? javaPathInput.trim() : undefined,
			jvmArgs: jvmArgsInput ? jvmArgsInput.trim() : undefined,
			waylandNative: waylandNative
		});
		schedulePersist();
	}

	async function browseJavaPath() {
		try {
			const sel = await open({
				multiple: false,
				title: uiText("ui.7161f9f39f03b19c")
			});
			if (sel && typeof sel === "string") {
				javaPathInput = sel;
				saveJava();
			}
		} catch (e) {
			toast(uiText("ui.74073fe81c568fb3") + String(e), "error");
		}
	}

	let copyingDiagnostic = $state(false);
	let diagnosticCopied = $state(false);
	let diagnosticSpecs = $state<SystemSpecs | null>(null);
	let diagnosticResetTimer: ReturnType<typeof setTimeout> | null = null;

	async function copyDiagnosticSummary() {
		if (copyingDiagnostic) return;
		copyingDiagnostic = true;
		try {
			let specs = diagnosticSpecs;
			if (!specs) {
				try {
					specs = await getSystemSpecs();
					diagnosticSpecs = specs;
				} catch {
					specs = null;
				}
			}

			const osLabel = runtimePlatform.isLinux
				? "Linux"
				: runtimePlatform.isWindows
					? "Windows"
					: "Desktop";
			const navPlatform = typeof navigator !== "undefined" ? (navigator.platform || "N/A") : "N/A";
			const threads = typeof navigator !== "undefined" && navigator.hardwareConcurrency
				? `${navigator.hardwareConcurrency} threads`
				: "N/A";
			const screenInfo = typeof window !== "undefined"
				? `${window.screen?.width ?? 0}x${window.screen?.height ?? 0} @ ${(window.devicePixelRatio || 1).toFixed(2)}x (viewport ${window.innerWidth}x${window.innerHeight})`
				: "N/A";
			const totalRamLabel = specs?.totalRamMb ? `${(specs.totalRamMb / 1024).toFixed(1)} GB` : "N/A";
			const gpuLabel = specs?.gpuRenderer
				? `${specs.gpuVendor ? `${specs.gpuVendor} · ` : ""}${specs.gpuRenderer}`
				: specs?.gpuVendor || "N/A";
			const osDetail = specs?.osDistro
				? `${osLabel} (${specs.osDistro}${specs.arch ? `, ${specs.arch}` : ""}${specs.kernelVersion ? `, kernel ${specs.kernelVersion}` : ""})`
				: `${osLabel} (${navPlatform})`;
			const activeProfile = profiles.active;
			const activeLoaderVersion = activeProfile
				? `${activeProfile.loader} · MC ${activeProfile.mcVersion}`
				: "Nenhuma";
			const javaMode = javaPathInput.trim() ? "Personalizado (caminho omitido)" : "Automático";
			const jvmMode = jvmArgsInput.trim() ? "Personalizado" : "Automático";
			const netOnline = typeof navigator !== "undefined" ? (navigator.onLine ? "online" : "offline") : "unknown";
			const socialNet = friendsState.connected ? "conectado" : friendsState.error ? "reconectando/erro" : "desconectado";
			const voiceStatus = voiceChat.active
				? `ativo (${voiceChat.participants.length} peer(s))`
				: "inativo";
			const signalingStatus = voiceChat.signalingNotice ? "degradado" : "ok";

			const lines = [
				"=== Luxmc Diagnóstico do Sistema (Anônimo) ===",
				`Versão Luxmc: ${updaterStore.currentVersion || APP_VERSION} (canal: ${releaseChannel})`,
				`Plataforma / OS: ${osDetail}`,
				`Tela / DPR: ${screenInfo}`,
				`CPU Threads: ${threads}`,
				`Memória RAM: Total ${totalRamLabel} · Alocada ${maxRamGb} GB`,
				`GPU: ${gpuLabel}${runtimePlatform.isLinux && specs ? ` · Zink: ${specs.gpuSupportsZink ? "sim" : "não"}` : ""}`,
				`Java / JVM: ${javaMode} · Flags: ${jvmMode}`,
				`Instâncias: ${profiles.list.length} total · Ativa: ${activeLoaderVersion}`,
				`Gráficos / UI: PerformanceMode=${Boolean(settings.value.performanceMode)} · Blur=${Boolean(settings.value.blur)} · Animations=${settings.value.animations !== false} · Tema=${settings.value.theme} · Densidade=${settings.value.density}${runtimePlatform.isLinux ? ` · WaylandNative=${Boolean(settings.value.waylandNative)}` : ""}`,
				`Rede / Voz: Rede=${netOnline} · Social=${socialNet} · Voz=${voiceStatus} · Sinalização=${signalingStatus}`,
				`Idioma: ${currentLang}`
			];

			await navigator.clipboard.writeText(lines.join("\n"));
			diagnosticCopied = true;
			if (diagnosticResetTimer) clearTimeout(diagnosticResetTimer);
			diagnosticResetTimer = setTimeout(() => {
				diagnosticCopied = false;
			}, 2500);
			toast("Diagnóstico copiado! Cole no suporte ou Discord.", "success");
		} catch (e) {
			toast("Não foi possível copiar o diagnóstico: " + String(e), "error");
		} finally {
			copyingDiagnostic = false;
		}
	}

	async function handleClearCache(notify = true) {
		try {
			const keys = ["luxmc_cache_mods", "luxmc_cache_search", "luxmc_temp_skins"];
			for (const k of keys) localStorage.removeItem(k);
			if (notify) {
				await storageClearCache();
				toast("Cache limpo com sucesso!", "success");
			}
		} catch (e) {
			if (notify) toast(String(e), "error");
		}
	}

	const storageReport = $derived(storageActivity.report);
    const applicationBytes = $derived(storageReport?.categories.filter(category => category.category === 'application').reduce((sum,category) => sum + category.bytes,0) ?? 0);
    const gameContentBytes = $derived(storageReport?.categories.filter(category => ['instances','external_instances','mods','assets','libraries','versions','java','local-servers'].includes(category.category)).reduce((sum,category) => sum + category.bytes,0) ?? 0);
	const storageLoading = $derived(storageActivity.loading);
    const storageCleanup = $derived(storageActivity.cleanup);
    const storageError = $derived(storageActivity.error);
    const storageLabels: Record<string, string> = $derived({ 'local-servers': uiText('localServer.storage'), libraries: uiText("settings.catLibraries"), assets: uiText("ui.beb65d096de336b3"), versions: uiText("settings.catVersions"), instances: uiText("instances.title"), mods: "Mods", logs: "Logs", cache: uiText("ui.ca803301db3bf0aa"), downloads: "Downloads", java: "Java do launcher", launcher_data: uiText("ui.2b5c717f30be9c31"), configuration: uiText("ui.76b0fb6ad18939ac"), launcher_cache: "Cache do launcher", webview_cache: "Cache do WebView2", application: uiText("ui.4fe101016fd71f92"), external_instances: uiText("ui.b59623f79c0f2cf9") });
	const storageDescriptions: Record<string, string> = {
		instances: "Mundos, mods instalados e configurações das instâncias",
		external_instances: "Instâncias fora da pasta padrão do Luxmc",
		mods: "Repositório de mods compartilhados (deduplicáveis)",
		assets: "Texturas, sons e idiomas compartilhados do Minecraft",
		libraries: "Bibliotecas Java/LWJGL compartilhadas entre versões",
		versions: "Arquivos JAR oficiais de cada versão do Minecraft",
		java: "Runtimes Java gerenciados automaticamente pelo launcher",
		"local-servers": "Mundos e arquivos de servidores locais dedicados",
		cache: "Arquivos temporários e cache de modpacks (pode limpar)",
		downloads: "Pacotes temporários de downloads (pode limpar)",
		launcher_cache: "Cache de miniaturas e atualizações (pode limpar)",
		webview_cache: "Cache HTTP, GPU e shaders do WebView2 (pode limpar)",
		logs: "Registros de execução e relatórios de crash (pode limpar)",
		launcher_data: "Banco SQLite, wallpapers, backups e worker de servidor",
		configuration: "Preferências e configurações salvas do launcher",
		application: "Executável principal instalado do Luxmc"
	};
	const storageBarColor = (category: string): string => {
		if (category === "instances" || category === "external_instances" || category === "mods") return "bg-brand-500";
		if (category === "assets" || category === "libraries" || category === "versions") return "bg-emerald-500";
		if (category === "java" || category === "local-servers") return "bg-amber-500";
		if (category === "cache" || category === "downloads" || category === "launcher_cache" || category === "webview_cache" || category === "logs") return "bg-danger";
		if (category === "launcher_data" || category === "configuration") return "bg-purple-500";
		return "bg-fg-subtle";
	};
	const isCleanableCategory = (category: string): boolean =>
		category === "cache" || category === "downloads" || category === "launcher_cache" || category === "webview_cache" || category === "logs";
	const sortedCategories = $derived(
		(storageReport?.categories || []).toSorted((a, b) => b.bytes - a.bytes)
	);
	const maxInstanceBytes = $derived(
		Math.max(1, ...(storageReport?.instances || []).map((i) => i.bytes))
	);
	const reclaimableBytes = $derived(storageReport?.reclaimableBytes ?? ((storageReport?.cacheBytes || 0) + (storageReport?.logsBytes || 0)));
	let deletingInstanceId = $state<string | null>(null);
	let confirmingDeleteInstance = $state<InstanceStorageInfo | null>(null);
	let lastOptimizeSummary = $state("");

	function formatBytes(bytes: number): string {
		if (!bytes || bytes <= 0) return "0 B";
		const k = 1024;
		const sizes = ["B", "KB", "MB", "GB", "TB"];
		const i = Math.floor(Math.log(bytes) / Math.log(k));
		return parseFloat((bytes / Math.pow(k, i)).toFixed(2)) + " " + sizes[i];
	}

	async function loadStorageReport(refresh = false) {
        if (storageLoading || storageCleanup && !refresh) return;
        const signature = profiles.list.map(profile => `${profile.id}:${profile.updatedAt}:${profile.modCount || 0}`).join('|');
        if (!refresh && storageReport && signature === storageActivity.signature && Date.now() - storageActivity.measuredAt < 120000) return;
		storageActivity.loading = true;
        storageActivity.error = "";
		try {
			storageActivity.report = await storageFullReport(refresh || signature !== storageActivity.signature);
            storageActivity.signature = signature;
            storageActivity.measuredAt = Date.now();
		} catch (e) {
            storageActivity.error = String(e);
			toast(uiText("ui.ed80732875192710") + String(e), "error");
		} finally {
			storageActivity.loading = false;
		}
	}

	$effect(() => {
		if (activeTab === "runtime") {
			untrack(() => { void loadStorageReport(); });
		}
	});

	async function handleClearLogs() {
        if (storageCleanup || storageLoading) return;
        storageActivity.cleanup='logs';
		try {
			const freed = await storageClearLogs();
			await loadStorageReport(true);
			if (storageReport?.logsBytes) toast(uiText('refinement.cleanupPartial'),'warning');
		} catch (e) {
			toast(uiText("ui.74755bfde4f77642") + String(e), "error");
		} finally { storageActivity.cleanup=null; }
	}

	async function handleClearCacheAction() {
        if (storageCleanup || storageLoading) return;
        storageActivity.cleanup='cache';
		try {
			const freed = await storageClearCache();
			await handleClearCache(false);
			await loadStorageReport(true);
			if (freed > 0) toast(`Cache limpo: ${formatBytes(freed)} liberados.`, "success");
			if (storageReport?.cacheBytes) toast(uiText('refinement.cleanupPartial'),'warning');
		} catch (e) {
			toast(uiText("ui.7e5495197cd64b80") + String(e), "error");
		} finally { storageActivity.cleanup=null; }
	}

	async function handleOptimizeStorage() {
		if (storageCleanup || storageLoading) return;
		storageActivity.cleanup = "optimize";
		lastOptimizeSummary = "";
		try {
			const res = await storageOptimize();
			await handleClearCache(false);
			await loadStorageReport(true);
			const parts: string[] = [];
			if (res.freedBytes > 0) parts.push(`${formatBytes(res.freedBytes)} liberados`);
			if (res.deduplicatedFiles > 0) parts.push(`${res.deduplicatedFiles} mods deduplicados`);
			if (res.removedOrphans > 0) parts.push(`${res.removedOrphans} pastas órfãs removidas`);
			if (res.clearedWorkerBytes > 0) parts.push(`worker antigo limpo (${formatBytes(res.clearedWorkerBytes)})`);
			if (res.trimmedBackups > 0) parts.push(`${res.trimmedBackups} backups antigos removidos`);
			if (res.databaseCompacted) parts.push("banco compactado");
			const summary = parts.length > 0 ? `Otimização concluída: ${parts.join(" · ")}.` : "Armazenamento já está otimizado!";
			lastOptimizeSummary = summary;
			toast(summary, "success");
		} catch (e) {
			toast(String(e), "error");
		} finally {
			storageActivity.cleanup = null;
		}
	}

	async function handleOpenStorageFolder(path: string) {
		try {
			await storageOpenPath(path);
		} catch (e) {
			toast(String(e), "error");
		}
	}

	async function handleDeleteInstance(inst: InstanceStorageInfo) {
		deletingInstanceId = inst.id;
		try {
			await storageDeleteInstance(inst.id);
			profiles.remove(inst.id);
			if (inst.loader === "bedrock") await bedrock.refresh();
			confirmingDeleteInstance = null;
			await loadStorageReport(true);
		} catch (e) {
			toast(uiText("ui.66317b8a4bb467bc") + String(e), "error");
		} finally {
			deletingInstanceId = null;
		}
	}
</script>

<div class="settings-page mx-auto flex w-full flex-col {modal ? 'settings-page-modal h-full' : 'gap-4 pb-8'}">
	<div class="settings-shell overflow-hidden {modal ? 'flex h-full flex-col rounded-2xl border-0 shadow-none' : ''}">
		<header class="flex shrink-0 flex-wrap items-center justify-between gap-3 border-b border-fg/[0.08] bg-[rgb(var(--bg-frame)/0.85)] px-5 py-3.5">
			<div class="flex items-center gap-2.5">
				<span class="grid h-7 w-7 shrink-0 place-items-center rounded-[8px] border border-brand-400/25 bg-brand-500/14 text-brand-300">
					<SlidersHorizontal class="h-3.5 w-3.5" strokeWidth={2.2} />
				</span>
				<h1 class="text-[16px] font-bold tracking-[-0.015em] text-fg">{t("nav.settings") || "Configurações"}</h1>
			</div>

			<div class="flex flex-1 flex-wrap items-center justify-end gap-2">
				<div class="relative w-full max-w-[240px]">
					<Search class="pointer-events-none absolute left-3 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-fg-subtle" />
					<input
						type="text"
						bind:value={settingsSearch}
						placeholder={uiText("settingsUi.searchPlaceholder")}
						aria-label={uiText("settingsUi.searchPlaceholder")}
						class="h-8 w-full rounded-[10px] border border-fg/[0.1] bg-bg-elevated/90 pl-8 pr-7 text-xs text-fg outline-none placeholder:text-fg-subtle transition-colors focus:border-brand-400/65"
					/>
					{#if settingsSearch}
						<button
							type="button"
							onclick={() => (settingsSearch = "")}
							aria-label="Limpar busca"
							class="absolute right-1.5 top-1/2 grid h-5 w-5 -translate-y-1/2 cursor-pointer place-items-center rounded-md text-fg-subtle hover:text-fg"
						>
							<X class="h-3.5 w-3.5" />
						</button>
					{/if}
				</div>

				{#if modal}
					<button
						type="button"
						onclick={() => onClose?.()}
						aria-label="Fechar configurações"
						title="Fechar (Esc)"
						class="grid h-8 w-8 cursor-pointer place-items-center rounded-[9px] border border-fg/[0.09] bg-fg/[0.04] text-fg-muted transition-colors hover:border-fg/[0.2] hover:bg-fg/[0.1] hover:text-fg"
					>
						<X class="h-4 w-4" />
					</button>
				{:else}
					<button
						type="button"
						onclick={() => goto("/")}
						class="inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-[9px] border border-fg/[0.1] bg-fg/[0.04] px-3 text-xs font-semibold text-fg transition-colors hover:border-fg/[0.2] hover:bg-fg/[0.09]"
					>
						<ArrowLeft class="h-3.5 w-3.5" />
						{uiText("settingsUi.back")}
					</button>
				{/if}
			</div>
		</header>

		<div class="settings-workspace">
			<div class="settings-navigation flex flex-col" role="tablist" aria-label={uiText("settings.refinement.settingsTitle")} tabindex="-1" onkeydown={handleSettingsTabKeys}>
				<div class="flex-1">
					{#each settingsTabGroups as group}
						{@const visibleTabs = matchingSearchTabs ? group.tabs.filter((tab) => matchingSearchTabs.has(tab.id as SettingsTab)) : group.tabs}
						{#if visibleTabs.length > 0}
							<span class="settings-nav-group">{group.label}</span>
							{#each visibleTabs as tab}
								<button
									type="button"
									role="tab"
									id={`settings-tab-${tab.id}`}
									aria-controls="settings-panel"
									aria-selected={activeTab === tab.id}
									tabindex={activeTab === tab.id ? 0 : -1}
									onclick={() => activeTab = tab.id as SettingsTab}
								>
									<tab.icon class="h-4 w-4" />
									<span>{tab.label}</span>
								</button>
							{/each}
						{/if}
					{/each}
					{#if matchingSearchTabs && matchingSearchTabs.size === 0}
						<p class="px-3 py-4 text-xs text-fg-muted">{uiText("settingsUi.noResults")}</p>
					{/if}
				</div>

				<div class="mt-4 hidden items-center gap-2.5 rounded-[11px] border border-fg/[0.07] bg-fg/[0.03] px-2.5 py-2 lg:flex">
					<img src="/logo.png" alt="Luxmc" class="h-6 w-6 shrink-0 rounded-[7px] object-contain opacity-95" />
					<div class="min-w-0 leading-tight">
						<p class="truncate text-[11.5px] font-semibold text-fg">Luxmc {APP_VERSION}</p>
						<p class="truncate text-[10px] text-fg-subtle">{runtimePlatform.isLinux ? "Linux" : runtimePlatform.isWindows ? "Windows" : "Desktop"}</p>
					</div>
				</div>
			</div>

			<div use:pageMotion={activeTab} id="settings-panel" role="tabpanel" aria-labelledby={`settings-tab-${activeTab}`} class="min-w-0 space-y-5">

	{#if activeTab === "general"}
		<div class="space-y-5">
			<div class="flex items-center justify-between">
				<h2 class="text-lg font-bold tracking-tight text-fg">{t("settings.general")}</h2>
				<span class="rounded-xs border border-fg/12 bg-bg/55 px-2.5 py-1 font-mono text-[11px] font-semibold text-fg-muted">
					{t("settings.version", { version: APP_VERSION })}
				</span>
			</div>

			<div class="flex flex-col justify-between gap-4 rounded-xl border border-fg/[0.09] bg-bg-subtle/50 px-5 py-4 md:flex-row md:items-center">
				<div class="space-y-1">
					<div class="flex flex-wrap items-center gap-2">
						<span class="flex items-center gap-1.5 text-[11px] font-bold uppercase tracking-wider text-brand-300">
							<Sparkles class="h-3.5 w-3.5" /> {t("settings.autoUpdaterTitle")}
						</span>
						{#if updaterStore.updateAvailable}
							<span class="rounded-xs border border-success/35 bg-success/15 px-2 py-0.5 text-[10px] font-bold text-success">
								{t("settings.newVersionAvailable")}
							</span>
						{:else if updaterStore.verificationStatus === "current"}
							<span class="rounded-xs border border-fg/12 bg-bg/60 px-2 py-0.5 text-[10px] font-semibold text-fg-muted">
								{t("settings.systemUpToDate")}
							</span>
						{:else}
							<span class="rounded-xs border border-fg/12 bg-bg/60 px-2 py-0.5 text-[10px] font-semibold text-fg-muted">
								{updaterStore.verificationStatus === "failed" ? t("settings.updateCheckUnavailable") : updaterStore.isChecking ? t("settings.checking") : t("settings.installedVersionBadge")}
							</span>
						{/if}
					</div>
					<h3 class="text-[15px] font-bold text-fg">
						{#if updaterStore.updateAvailable}
							{t("settings.versionReady", { version: updaterStore.newVersion || APP_VERSION })}
						{:else if updaterStore.verificationStatus === "current"}
							{t("settings.versionLatest", { version: updaterStore.currentVersion || APP_VERSION })}
						{:else}
							{t("settings.versionInstalled", { version: updaterStore.currentVersion || APP_VERSION })}
						{/if}
					</h3>
					<p class="text-xs text-fg-muted">
						{#if updaterStore.lastChecked}
							{t("settings.lastCheck", { time: new Date(updaterStore.lastChecked).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }) })}
						{:else}
							{t("settings.autoCheckDesc")}
						{/if}
					</p>
				</div>

				<div class="flex shrink-0 items-center gap-3">
					{#if updaterStore.updateAvailable}
						<button
							type="button"
							onclick={() => updaterStore.showModal = true}
							disabled={updaterStore.isDownloading}
							class={launcherButton({ variant: "primary", size: "sm", class: "flex items-center gap-2 rounded-sm" })}
						>
							{#if updaterStore.isDownloading}
								<RefreshCw class="h-4 w-4 animate-spin" /> {t("settings.downloadingProgress", { percent: updaterStore.downloadProgress })}
							{:else}
								<Download class="h-4 w-4" /> {t("settings.updateNow")}
							{/if}
						</button>
					{:else}
						<button
							type="button"
							onclick={() => updaterStore.check(true)}
							disabled={updaterStore.isChecking}
							class={launcherButton({ variant: "secondary", size: "sm", class: "flex items-center gap-2 rounded-sm" })}
						>
							<RefreshCw class="h-4 w-4 {updaterStore.isChecking ? 'animate-spin text-brand-400' : 'text-fg-muted'}" />
							{updaterStore.isChecking ? t("settings.checking") : t("settings.checkUpdates")}
						</button>
					{/if}
				</div>
			</div>

			<div class="flex flex-col justify-between gap-3 rounded-xl border border-fg/[0.08] bg-bg-subtle/50 px-5 py-3.5 sm:flex-row sm:items-center">
				<div class="min-w-0 space-y-0.5">
					<div class="flex items-center gap-2">
						<Activity class="h-4 w-4 shrink-0 text-brand-400" />
						<h3 class="text-[13.5px] font-semibold text-fg">Diagnóstico do Sistema</h3>
						<span class="rounded-lg border border-fg/[0.08] bg-bg-elevated/95 px-2 py-0.5 text-[10px] font-semibold text-fg-muted">
							Anônimo
						</span>
					</div>
					<p class="text-xs leading-relaxed text-fg-muted">
						Copia versão, hardware, instâncias e status de rede sem tokens, e-mails, IPs ou caminhos pessoais.
					</p>
				</div>
				<button
					type="button"
					onclick={() => void copyDiagnosticSummary()}
					disabled={copyingDiagnostic}
					class={launcherButton({ variant: diagnosticCopied ? "primary" : "secondary", size: "sm", class: "flex shrink-0 items-center gap-2 rounded-xl" })}
				>
					{#if diagnosticCopied}
						<Check class="h-3.5 w-3.5" />
						<span>Copiado!</span>
					{:else if copyingDiagnostic}
						<RefreshCw class="h-3.5 w-3.5 animate-spin text-brand-400" />
						<span>Coletando...</span>
					{:else}
						<Copy class="h-3.5 w-3.5 text-fg-muted" />
						<span>Copiar Diagnóstico</span>
					{/if}
				</button>
			</div>

			<div class="settings-row-list">
				<div class="settings-row">
					<div class="min-w-0 flex-1 space-y-0.5">
						<h3 class="text-[13.5px] font-semibold text-fg">{t("settings.releaseChannel")}</h3>
						<p class="text-xs leading-relaxed text-fg-muted">{t("settings.releaseChannelDesc")}</p>
					</div>
					<select
						bind:value={releaseChannel}
						aria-label={t("settings.releaseChannel")}
						onchange={saveGeneral}
						class="min-w-[180px] cursor-pointer text-xs font-semibold text-fg outline-none focus:border-brand-400"
					>
						<option value="stable">{uiText("ui.90ee305714d71033")}</option>
						<option value="beta">{uiText("ui.703390318bd55aef")}</option>
					</select>
				</div>

				<div class="settings-row">
					<div class="min-w-0 flex-1 space-y-0.5">
						<h3 class="text-[13.5px] font-semibold text-fg">{t("settings.concurrentDownloads")}</h3>
						<p class="text-xs leading-relaxed text-fg-muted">{t("settings.concurrentDownloadsDesc")}</p>
					</div>
					<select
						bind:value={concurrentDownloads}
						aria-label={t("settings.concurrentDownloads")}
						onchange={saveGeneral}
						class="min-w-[180px] cursor-pointer text-xs font-semibold text-fg outline-none focus:border-brand-400"
					>
						<option value={2}>2</option>
						<option value={4}>4</option>
						<option value={8}>8</option>
						<option value={16}>16</option>
						<option value={24}>24</option>
					</select>
				</div>

				<div class="settings-row">
					<div class="min-w-0 flex-1 space-y-0.5">
						<h3 class="text-[13.5px] font-semibold text-fg">{t("settings.gameResolution")}</h3>
						<p class="text-xs leading-relaxed text-fg-muted">{t("settings.gameResolutionDesc")}</p>
					</div>
					<select
						bind:value={gameResolution}
						aria-label={t("settings.gameResolution")}
						onchange={saveGeneral}
						class="min-w-[180px] cursor-pointer text-xs font-semibold text-fg outline-none focus:border-brand-400"
					>
						<option value="default">{t("settings.resolutionDefault")}</option>
						<option value="1920x1080">{uiText("ui.b885a510fc820652")}</option>
						<option value="1280x720">{uiText("ui.1c3b80a3b75d7074")}</option>
						<option value="fullscreen">{t("settings.resolutionFullscreen")}</option>
						<option value="custom">{uiText("settings.refinement.customResolution")}</option>
					</select>
				</div>

				{#if gameResolution === "custom"}
					<div class="settings-row">
						<div class="grid w-full grid-cols-1 gap-4 sm:grid-cols-2">
							<label class="space-y-1.5 text-xs font-medium text-fg"><span>{uiText("settings.refinement.resolutionWidth")}</span><input type="number" min="640" max="7680" step="1" bind:value={customResWidth} onchange={updateDefaultResolution} class="h-9 w-full rounded-lg border border-fg/14 bg-bg/65 px-3 text-fg outline-none focus:border-brand-400" /></label>
							<label class="space-y-1.5 text-xs font-medium text-fg"><span>{uiText("settings.refinement.resolutionHeight")}</span><input type="number" min="360" max="4320" step="1" bind:value={customResHeight} onchange={updateDefaultResolution} class="h-9 w-full rounded-lg border border-fg/14 bg-bg/65 px-3 text-fg outline-none focus:border-brand-400" /></label>
						</div>
					</div>
				{/if}

				<div class="settings-row">
					<div class="min-w-0 flex-1 space-y-0.5">
						<div class="flex items-center gap-2">
							<h3 class="text-[13.5px] font-semibold text-fg">{t("settings.discordRpcTitle")}</h3>
							<span class="rounded-xs border border-brand-400/25 bg-brand-500/15 px-1.5 py-0.5 font-mono text-[10px] font-semibold text-brand-300">{uiText("app.version")}</span>
						</div>
						<p class="text-xs leading-relaxed text-fg-muted">{t("settings.discordRpcDesc")}</p>
					</div>
					<button
						type="button"
						role="switch"
						aria-checked={discordIntegration}
						aria-label={uiText("ui.d2c28d6a2e6a0a47")}
						onclick={() => { discordIntegration = !discordIntegration; saveGeneral(); }}
						class="relative h-6 w-12 shrink-0 cursor-pointer rounded-full border transition-colors duration-200 {discordIntegration ? 'border-brand-400 bg-brand-500' : 'border-fg/15 bg-fg/15 hover:bg-fg/25'}"
					>
						<span class="absolute left-0.5 top-0.5 h-5 w-5 rounded-full bg-white shadow-sm transition-transform duration-200 {discordIntegration ? 'translate-x-6' : ''}"></span>
					</button>
				</div>

				<div class="settings-row">
					<div class="min-w-0 flex-1 space-y-0.5">
						<h3 class="text-[13.5px] font-semibold text-fg">{t("settings.launcherActionTitle")}</h3>
						<p class="text-xs leading-relaxed text-fg-muted">{t("settings.launcherActionDesc")}</p>
					</div>
					<select
						bind:value={launcherAction}
						aria-label={t("settings.launcherActionTitle")}
						onchange={saveGeneral}
						class="min-w-[180px] cursor-pointer text-xs font-semibold text-fg outline-none focus:border-brand-400"
					>
						<option value="keep_open">{t("settings.launcherActionNone")}</option>
						<option value="hide_reopen">{t("settings.launcherActionHide")}</option>
						<option value="close">{t("settings.launcherActionClose")}</option>
					</select>
				</div>

				<div class="settings-row">
					<div class="min-w-0 flex-1 space-y-0.5"><h3 class="text-[13.5px] font-semibold text-fg">{uiText("settings.closeToTrayTitle")}</h3><p class="text-xs leading-relaxed text-fg-muted">{uiText("settings.closeToTrayDesc")}</p></div>
					<button type="button" role="switch" aria-checked={settings.value.closeToTray !== false} aria-label={uiText("settings.closeToTrayTitle")} onclick={() => { settings.patch({ closeToTray: settings.value.closeToTray === false }); schedulePersist(); }} class="relative h-6 w-12 shrink-0 cursor-pointer rounded-full border transition-colors duration-200 {settings.value.closeToTray !== false ? 'border-brand-400 bg-brand-500' : 'border-fg/15 bg-fg/15 hover:bg-fg/25'}"><span class="absolute left-0.5 top-0.5 h-5 w-5 rounded-full bg-white shadow-sm transition-transform duration-200 {settings.value.closeToTray !== false ? 'translate-x-6' : ''}"></span></button>
				</div>

				<div class="settings-row">
					<div class="min-w-0 flex-1 space-y-0.5">
						<h3 class="text-[13.5px] font-semibold text-fg">{t("settings.closeWarningTitle")}</h3>
						<p class="text-xs leading-relaxed text-fg-muted">{t("settings.closeWarningDesc")}</p>
					</div>
					<button
						type="button"
						role="switch"
						aria-checked={showCloseWarning}
						aria-label={uiText("ui.879656dc191a6a26")}
						onclick={() => { showCloseWarning = !showCloseWarning; saveGeneral(); }}
						class="relative h-6 w-12 shrink-0 cursor-pointer rounded-full border transition-colors duration-200 {showCloseWarning ? 'border-brand-400 bg-brand-500' : 'border-fg/15 bg-fg/15 hover:bg-fg/25'}"
					>
						<span class="absolute left-0.5 top-0.5 h-5 w-5 rounded-full bg-white shadow-sm transition-transform duration-200 {showCloseWarning ? 'translate-x-6' : ''}"></span>
					</button>
				</div>

				<div class="settings-row">
					<div class="min-w-0 flex-1 space-y-0.5">
						<div class="flex items-center gap-2">
							<h3 class="text-[13.5px] font-semibold text-fg">Backup automático de mundos</h3>
							<span class="rounded-xs border border-success/30 bg-success/12 px-1.5 py-0.5 text-[10px] font-bold text-success">Proteção</span>
						</div>
						<p class="text-xs leading-relaxed text-fg-muted">Cria automaticamente um backup diário dos seus mundos antes de abrir o Minecraft (mantendo até 5 por mundo).</p>
					</div>
					<button
						type="button"
						role="switch"
						aria-checked={Boolean(settings.value.autoBackup)}
						aria-label="Backup automático de mundos"
						onclick={() => { settings.patch({ autoBackup: !settings.value.autoBackup }); schedulePersist(); }}
						class="relative h-6 w-12 shrink-0 cursor-pointer rounded-full border transition-colors duration-200 {settings.value.autoBackup ? 'border-brand-400 bg-brand-500' : 'border-fg/15 bg-fg/15 hover:bg-fg/25'}"
					>
						<span class="absolute left-0.5 top-0.5 h-5 w-5 rounded-full bg-white shadow-sm transition-transform duration-200 {settings.value.autoBackup ? 'translate-x-6' : ''}"></span>
					</button>
				</div>

				<div class="settings-row">
					<div class="min-w-0 flex-1 space-y-0.5">
						<h3 class="text-[13.5px] font-semibold text-fg">Pré-carregar ícones de mods e pacotes</h3>
						<p class="text-xs leading-relaxed text-fg-muted">Carrega em segundo plano as capas dos mods da instância ativa para abrir a aba instantaneamente.</p>
					</div>
					<button
						type="button"
						role="switch"
						aria-checked={settings.value.preloadContentIcons !== false}
						aria-label="Pré-carregar ícones de mods e pacotes"
						onclick={() => { settings.patch({ preloadContentIcons: settings.value.preloadContentIcons === false }); schedulePersist(); }}
						class="relative h-6 w-12 shrink-0 cursor-pointer rounded-full border transition-colors duration-200 {settings.value.preloadContentIcons !== false ? 'border-brand-400 bg-brand-500' : 'border-fg/15 bg-fg/15 hover:bg-fg/25'}"
					>
						<span class="absolute left-0.5 top-0.5 h-5 w-5 rounded-full bg-white shadow-sm transition-transform duration-200 {settings.value.preloadContentIcons !== false ? 'translate-x-6' : ''}"></span>
					</button>
				</div>

				<div class="settings-row">
					<div class="min-w-0 flex-1 space-y-0.5">
						<div class="flex items-center gap-2">
							<h3 class="text-[13.5px] font-semibold text-fg">Prioridade alta para o processo do Minecraft</h3>
							<span class="rounded-xs border border-brand-400/25 bg-brand-500/12 px-1.5 py-0.5 text-[10px] font-bold text-brand-300">Desempenho</span>
						</div>
						<p class="text-xs leading-relaxed text-fg-muted">Prioriza o processo do jogo no sistema operacional para reduzir engasgos e quedas de FPS.</p>
					</div>
					<button
						type="button"
						role="switch"
						aria-checked={settings.value.highProcessPriority !== false}
						aria-label="Prioridade alta para o processo do Minecraft"
						onclick={() => { settings.patch({ highProcessPriority: settings.value.highProcessPriority === false }); schedulePersist(); }}
						class="relative h-6 w-12 shrink-0 cursor-pointer rounded-full border transition-colors duration-200 {settings.value.highProcessPriority !== false ? 'border-brand-400 bg-brand-500' : 'border-fg/15 bg-fg/15 hover:bg-fg/25'}"
					>
						<span class="absolute left-0.5 top-0.5 h-5 w-5 rounded-full bg-white shadow-sm transition-transform duration-200 {settings.value.highProcessPriority !== false ? 'translate-x-6' : ''}"></span>
					</button>
				</div>

				<div class="settings-row">
					<div class="min-w-0 flex-1 space-y-0.5">
						<div class="flex items-center gap-2">
							<h3 class="text-[13.5px] font-semibold text-fg">Ativar GameMode automaticamente no Linux</h3>
							<span class="rounded-xs border border-fg/12 bg-bg/60 px-1.5 py-0.5 font-mono text-[10px] font-semibold text-fg-muted">Linux</span>
						</div>
						<p class="text-xs leading-relaxed text-fg-muted">Usa Feral GameMode automaticamente ao iniciar instâncias no Linux para otimizar CPU e energia.</p>
					</div>
					<button
						type="button"
						role="switch"
						aria-checked={settings.value.autoGamemode !== false}
						aria-label="Ativar GameMode automaticamente no Linux"
						onclick={() => { settings.patch({ autoGamemode: settings.value.autoGamemode === false }); schedulePersist(); }}
						class="relative h-6 w-12 shrink-0 cursor-pointer rounded-full border transition-colors duration-200 {settings.value.autoGamemode !== false ? 'border-brand-400 bg-brand-500' : 'border-fg/15 bg-fg/15 hover:bg-fg/25'}"
					>
						<span class="absolute left-0.5 top-0.5 h-5 w-5 rounded-full bg-white shadow-sm transition-transform duration-200 {settings.value.autoGamemode !== false ? 'translate-x-6' : ''}"></span>
					</button>
				</div>

				<div class="settings-row">
					<div class="min-w-0 flex-1 space-y-0.5">
						<h3 class="text-[13.5px] font-semibold text-fg">Abrir console de logs automaticamente em caso de crash</h3>
						<p class="text-xs leading-relaxed text-fg-muted">Redireciona para o console de logs assim que o Minecraft encerrar inesperadamente.</p>
					</div>
					<button
						type="button"
						role="switch"
						aria-checked={settings.value.openLogsOnCrash !== false}
						aria-label="Abrir console de logs automaticamente em caso de crash"
						onclick={() => {
							const next = settings.value.openLogsOnCrash === false;
							settings.patch({ openLogsOnCrash: next, showLogsOnLaunch: next ? "on_crash" : "never" });
							schedulePersist();
						}}
						class="relative h-6 w-12 shrink-0 cursor-pointer rounded-full border transition-colors duration-200 {settings.value.openLogsOnCrash !== false ? 'border-brand-400 bg-brand-500' : 'border-fg/15 bg-fg/15 hover:bg-fg/25'}"
					>
						<span class="absolute left-0.5 top-0.5 h-5 w-5 rounded-full bg-white shadow-sm transition-transform duration-200 {settings.value.openLogsOnCrash !== false ? 'translate-x-6' : ''}"></span>
					</button>
				</div>

				<div class="settings-row">
					<div class="min-w-0 flex-1 space-y-0.5">
						<h3 class="text-[13.5px] font-semibold text-fg">Efeitos sonoros sutis nos botões e notificações</h3>
						<p class="text-xs leading-relaxed text-fg-muted">Reproduz feedback sonoro discreto ao interagir com botões e receber avisos do launcher.</p>
					</div>
					<button
						type="button"
						role="switch"
						aria-checked={Boolean(settings.value.uiSoundsEnabled)}
						aria-label="Efeitos sonoros sutis nos botões e notificações"
						onclick={() => { settings.patch({ uiSoundsEnabled: !settings.value.uiSoundsEnabled }); schedulePersist(); }}
						class="relative h-6 w-12 shrink-0 cursor-pointer rounded-full border transition-colors duration-200 {settings.value.uiSoundsEnabled ? 'border-brand-400 bg-brand-500' : 'border-fg/15 bg-fg/15 hover:bg-fg/25'}"
					>
						<span class="absolute left-0.5 top-0.5 h-5 w-5 rounded-full bg-white shadow-sm transition-transform duration-200 {settings.value.uiSoundsEnabled ? 'translate-x-6' : ''}"></span>
					</button>
				</div>

				<div class="settings-row">
					<div class="min-w-0 flex-1 space-y-0.5">
						<div class="flex items-center gap-2">
							<h3 class="text-[13.5px] font-semibold text-fg">{t("settings.perfModeTitle")}</h3>
							<span class="rounded-xs border border-success/30 bg-success/12 px-1.5 py-0.5 font-mono text-[10px] font-bold text-success">FPS+</span>
						</div>
						<p class="text-xs leading-relaxed text-fg-muted">{t("settings.perfModeDesc")}</p>
					</div>
					<button
						type="button"
						role="switch"
						aria-checked={performanceMode}
						aria-label={uiText("ui.64b61bb4b7584561")}
						onclick={() => { performanceMode = !performanceMode; appState.performanceMode = performanceMode; saveGeneral(); }}
						class="relative h-6 w-12 shrink-0 cursor-pointer rounded-full border transition-colors duration-200 {performanceMode ? 'border-emerald-400 bg-emerald-500' : 'border-fg/15 bg-fg/15 hover:bg-fg/25'}"
					>
						<span class="absolute left-0.5 top-0.5 h-5 w-5 rounded-full bg-white shadow-sm transition-transform duration-200 {performanceMode ? 'translate-x-6' : ''}"></span>
					</button>
				</div>
			</div>
		</div>

	{:else if activeTab === "performance"}
		<div class="space-y-5">
			<div class="space-y-1">
				<h2 class="text-[19px] font-bold tracking-[-0.02em] text-fg">{t("settingsNew.perfTitle")}</h2>
				<p class="text-xs text-fg-muted">{t("settingsNew.perfDesc")}</p>
			</div>

			<div class="overflow-hidden rounded-[14px] border border-fg/[0.08] bg-bg-subtle/40 divide-y divide-fg/[0.06]">
				<div class="flex items-center justify-between gap-4 px-4 py-3.5">
					<div class="min-w-0 flex-1">
						<div class="flex items-center gap-2">
							<span class="text-[13px] font-semibold text-fg">{t("settings.perfModeTitle")}</span>
							<span class="rounded-[5px] border border-success/30 bg-success/12 px-1.5 py-0.5 font-mono text-[9.5px] font-bold text-success">FPS+</span>
						</div>
						<p class="mt-0.5 text-[11.5px] text-fg-muted">{t("settings.perfModeDesc")}</p>
					</div>
					<button
						type="button"
						role="switch"
						aria-checked={performanceMode}
						aria-label={t("settings.perfModeTitle")}
						onclick={() => { performanceMode = !performanceMode; appState.performanceMode = performanceMode; saveGeneral(); }}
						class="relative h-6 w-11 shrink-0 cursor-pointer rounded-full"
					>
						<span></span>
					</button>
				</div>

				{#if runtimePlatform.isLinux}
					<div class="flex items-center justify-between gap-4 px-4 py-3.5">
						<div class="min-w-0 flex-1">
							<div class="flex items-center gap-2">
								<span class="text-[13px] font-semibold text-fg">{t("settingsNew.gamemodeTitle")}</span>
								<span class="rounded-[5px] border border-brand-400/30 bg-brand-500/12 px-1.5 py-0.5 font-mono text-[9.5px] font-semibold text-brand-300">gamemoderun</span>
							</div>
							<p class="mt-0.5 text-[11.5px] text-fg-muted">{t("settingsNew.gamemodeDesc")}</p>
						</div>
						<button
							type="button"
							role="switch"
							aria-checked={settings.value.gamemode !== false}
							aria-label={t("settingsNew.gamemodeTitle")}
							onclick={() => {
								const next = settings.value.gamemode === false;
								gameWrapper = next ? "gamemoderun" : "";
								settings.patch({ gamemode: next });
								schedulePersist();
							}}
							class="relative h-6 w-11 shrink-0 cursor-pointer rounded-full"
						>
							<span></span>
						</button>
					</div>

					<div class="flex items-center justify-between gap-4 px-4 py-3.5">
						<div class="min-w-0 flex-1">
							<span class="text-[13px] font-semibold text-fg">{t("settingsNew.waylandTitle")}</span>
							<p class="mt-0.5 text-[11.5px] text-fg-muted">{t("settingsNew.waylandDesc")}</p>
						</div>
						<button
							type="button"
							role="switch"
							aria-checked={waylandNative}
							aria-label={t("settingsNew.waylandTitle")}
							onclick={() => { waylandNative = !waylandNative; saveJava(); }}
							class="relative h-6 w-11 shrink-0 cursor-pointer rounded-full"
						>
							<span></span>
						</button>
					</div>
				{/if}

				<div class="space-y-3 px-4 py-3.5">
					<div class="flex items-center justify-between gap-3">
						<div>
							<span class="text-[13px] font-semibold text-fg">{t("settingsNew.ramTitle")}</span>
							<p class="mt-0.5 text-[11.5px] text-fg-muted">{t("settingsNew.ramDesc")}</p>
						</div>
						<span class="rounded-[7px] border border-brand-400/30 bg-brand-500/14 px-2.5 py-1 font-mono text-xs font-bold text-brand-300 tabular-nums">
							{maxRamGb.toFixed(maxRamGb % 1 === 0 ? 0 : 1)} GB
						</span>
					</div>
					<div class="flex flex-wrap items-center gap-1.5">
						{#each [4, 6, 8, 12, 16] as gb}
							<button
								type="button"
								onclick={() => setRamPreset(gb)}
								class="h-8 cursor-pointer rounded-[8px] border px-3 font-mono text-xs font-semibold transition-colors {Math.round(maxRamGb) === gb ? 'border-brand-400/55 bg-brand-500/18 text-brand-200' : 'border-fg/[0.1] bg-fg/[0.04] text-fg-muted hover:border-fg/[0.2] hover:text-fg'}"
							>
								{gb} GB
							</button>
						{/each}
						<button
							type="button"
							disabled={recommendingRam}
							onclick={() => void applyRecommendedRam()}
							class="ml-auto h-8 cursor-pointer rounded-[8px] border border-brand-400/30 bg-brand-500/10 px-3 text-[11.5px] font-semibold text-brand-300 transition-colors hover:bg-brand-500/18 disabled:opacity-50"
						>
							{recommendingRam ? t("settingsNew.ramCalculating") : t("settingsNew.ramRecommended")}
						</button>
					</div>
				</div>

				<div class="space-y-2.5 px-4 py-3.5">
					<div class="flex items-center justify-between gap-3">
						<div>
							<span class="text-[13px] font-semibold text-fg">{t("settingsNew.concurrentTitle")}</span>
							<p class="mt-0.5 text-[11.5px] text-fg-muted">{t("settingsNew.concurrentDesc")}</p>
						</div>
						<span class="rounded-[7px] border border-fg/[0.12] bg-bg/70 px-2.5 py-1 font-mono text-xs font-bold text-fg tabular-nums">
							{concurrentDownloads}x
						</span>
					</div>
					<input
						type="range"
						min="4"
						max="48"
						step="4"
						bind:value={concurrentDownloads}
						onchange={saveGeneral}
						aria-label={t("settingsNew.concurrentTitle")}
						class="w-full cursor-pointer accent-brand-500"
					/>
				</div>

				<div class="flex flex-wrap items-center justify-between gap-3 px-4 py-3.5">
					<div>
						<span class="text-[13px] font-semibold text-fg">{t("settingsNew.clearCacheTitle")}</span>
						<p class="mt-0.5 text-[11.5px] text-fg-muted">{t("settingsNew.clearCacheDesc")}</p>
					</div>
					<button
						type="button"
						onclick={() => void handleClearCache(true)}
						class="inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-[9px] border border-fg/[0.12] bg-fg/[0.05] px-3.5 text-xs font-semibold text-fg transition-colors hover:border-brand-400/40 hover:bg-fg/[0.1]"
					>
						<Trash2 class="h-3.5 w-3.5 text-fg-muted" />
						<span>{t("settingsNew.clearCacheBtn")}</span>
					</button>
				</div>
			</div>
		</div>

	{:else if activeTab === "network"}
		<div class="space-y-5">
			<div class="space-y-1">
				<h2 class="text-[19px] font-bold tracking-[-0.02em] text-fg">{t("settingsNew.netTitle")}</h2>
				<p class="text-xs text-fg-muted">{t("settingsNew.netDesc")}</p>
			</div>

			<div class="flex flex-wrap items-center justify-between gap-4 rounded-[14px] border border-fg/[0.09] bg-bg-subtle/50 px-4 py-3.5">
				<div class="flex items-center gap-3">
					<span class="grid h-9 w-9 shrink-0 place-items-center rounded-[10px] border {friendsState.connected ? 'border-success/35 bg-success/12 text-success' : 'border-fg/[0.1] bg-fg/[0.05] text-fg-muted'}">
						<Radio class="h-4 w-4" />
					</span>
					<div>
						<div class="flex items-center gap-2">
							<span class="text-[13px] font-semibold text-fg">{t("settingsNew.socialRelayTitle")}</span>
							<span class="rounded-[5px] px-1.5 py-0.5 text-[10px] font-semibold {friendsState.connected ? 'bg-success/15 text-success' : 'bg-fg/[0.08] text-fg-muted'}">
								{friendsState.connected ? t("settingsNew.statusConnected") : friendsState.busy ? t("settingsNew.statusConnecting") : t("settingsNew.statusOffline")}
							</span>
						</div>
						<p class="mt-0.5 text-[11.5px] text-fg-muted">
							{voiceChat.active ? t("settingsNew.inCallCount", { count: voiceChat.participants.length + 1 }) : t("settingsNew.relayReadyDesc")}
						</p>
					</div>
				</div>
				<button
					type="button"
					disabled={friendsState.busy || !account.value}
					onclick={() => (friendsState.connected ? void friendsState.refresh() : void friendsState.connect())}
					class="inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-[9px] border border-fg/[0.12] bg-fg/[0.05] px-3 text-xs font-semibold text-fg transition-colors hover:border-brand-400/40 hover:bg-fg/[0.1] disabled:opacity-45"
				>
					<RefreshCw class="h-3.5 w-3.5 {friendsState.busy ? 'animate-spin' : ''}" />
					<span>{friendsState.connected ? t("settingsNew.syncBtn") : t("settingsNew.reconnectBtn")}</span>
				</button>
			</div>

			<div class="overflow-hidden rounded-[14px] border border-fg/[0.08] bg-bg-subtle/40 divide-y divide-fg/[0.06]">
				<div class="flex items-center justify-between gap-4 px-4 py-3.5">
					<div class="min-w-0 flex-1">
						<span class="text-[13px] font-semibold text-fg">{t("settingsNew.discordRpcTitle")}</span>
						<p class="mt-0.5 text-[11.5px] text-fg-muted">{t("settingsNew.discordRpcDesc")}</p>
					</div>
					<button
						type="button"
						role="switch"
						aria-checked={discordIntegration}
						aria-label={t("settingsNew.discordRpcTitle")}
						onclick={() => { discordIntegration = !discordIntegration; saveGeneral(); }}
						class="relative h-6 w-11 shrink-0 cursor-pointer rounded-full"
					>
						<span></span>
					</button>
				</div>

				<div class="flex items-center justify-between gap-4 px-4 py-3.5">
					<div class="min-w-0 flex-1">
						<span class="text-[13px] font-semibold text-fg">{t("settingsNew.hideDiscordTitle")}</span>
						<p class="mt-0.5 text-[11.5px] text-fg-muted">{t("settingsNew.hideDiscordDesc")}</p>
					</div>
					<button
						type="button"
						role="switch"
						aria-checked={hideDiscordDetails}
						aria-label={t("settingsNew.hideDiscordTitle")}
						onclick={() => { hideDiscordDetails = !hideDiscordDetails; savePrivacy(); }}
						class="relative h-6 w-11 shrink-0 cursor-pointer rounded-full"
					>
						<span></span>
					</button>
				</div>

				<div class="flex items-center justify-between gap-4 px-4 py-3.5">
					<div class="min-w-0 flex-1">
						<span class="text-[13px] font-semibold text-fg">{t("settingsNew.streamerTitle")}</span>
						<p class="mt-0.5 text-[11.5px] text-fg-muted">{t("settingsNew.streamerDesc")}</p>
					</div>
					<button
						type="button"
						role="switch"
						aria-checked={streamerMode}
						aria-label={t("settingsNew.streamerTitle")}
						onclick={() => { streamerMode = !streamerMode; savePrivacy(); }}
						class="relative h-6 w-11 shrink-0 cursor-pointer rounded-full"
					>
						<span></span>
					</button>
				</div>

				<div class="flex items-center justify-between gap-4 px-4 py-3.5">
					<div class="min-w-0 flex-1">
						<span class="text-[13px] font-semibold text-fg">{t("settingsNew.publishActivityTitle")}</span>
						<p class="mt-0.5 text-[11.5px] text-fg-muted">{t("settingsNew.publishActivityDesc")}</p>
					</div>
					<button
						type="button"
						role="switch"
						aria-checked={settings.value.publishGameActivity !== false}
						aria-label={t("settingsNew.publishActivityTitle")}
						onclick={() => { settings.patch({ publishGameActivity: settings.value.publishGameActivity === false }); schedulePersist(); }}
						class="relative h-6 w-11 shrink-0 cursor-pointer rounded-full"
					>
						<span></span>
					</button>
				</div>

				<div class="flex flex-wrap items-center justify-between gap-4 px-4 py-3.5">
					<div class="min-w-0 flex-1">
						<span class="text-[13px] font-semibold text-fg">{t("settingsNew.releaseChannelTitle")}</span>
						<p class="mt-0.5 text-[11.5px] text-fg-muted">{t("settingsNew.releaseChannelDesc")}</p>
					</div>
					<select
						aria-label={t("settingsNew.releaseChannelTitle")}
						bind:value={releaseChannel}
						onchange={saveGeneral}
						class="min-w-[140px]"
					>
						<option value="stable">{t("settingsNew.channelStable")}</option>
						<option value="beta">{t("settingsNew.channelBeta")}</option>
					</select>
				</div>
			</div>
		</div>

	{:else if activeTab === "shortcuts"}
		<div class="space-y-5">
			<div class="space-y-1">
				<h2 class="text-[19px] font-bold tracking-[-0.02em] text-fg">{t("settingsNew.shortcutsTitle")}</h2>
				<p class="text-xs text-fg-muted">{t("settingsNew.shortcutsDesc")}</p>
			</div>

			<div class="overflow-hidden rounded-[14px] border border-fg/[0.08] bg-bg-subtle/40 divide-y divide-fg/[0.06]">
				{#each [
					{ keys: ["Ctrl", "K"], title: t("settingsNew.scPaletteTitle"), desc: t("settingsNew.scPaletteDesc"), action: () => { onClose?.(); window.dispatchEvent(new CustomEvent("luxmc-toggle-palette")); }, actionLabel: t("settingsNew.scOpenNow") },
					{ keys: ["Ctrl", ","], title: t("settingsNew.scSettingsTitle"), desc: t("settingsNew.scSettingsDesc"), action: null, actionLabel: "" },
					{ keys: ["Esc"], title: t("settingsNew.scEscTitle"), desc: t("settingsNew.scEscDesc"), action: null, actionLabel: "" },
					{ keys: ["Alt", "← / →"], title: t("settingsNew.scHistoryTitle"), desc: t("settingsNew.scHistoryDesc"), action: null, actionLabel: "" }
				] as shortcut}
					<div class="flex flex-wrap items-center justify-between gap-3 px-4 py-3">
						<div class="min-w-0 flex-1">
							<div class="text-[13px] font-semibold text-fg">{shortcut.title}</div>
							<div class="mt-0.5 text-[11.5px] text-fg-muted">{shortcut.desc}</div>
						</div>
						<div class="flex shrink-0 items-center gap-2">
							{#if shortcut.action}
								<button
									type="button"
									onclick={shortcut.action}
									class="h-7 cursor-pointer rounded-[7px] border border-brand-400/30 bg-brand-500/12 px-2.5 text-[11px] font-semibold text-brand-300 transition-colors hover:bg-brand-500/20"
								>
									{shortcut.actionLabel}
								</button>
							{/if}
							<div class="flex items-center gap-1">
								{#each shortcut.keys as key}
									<kbd class="rounded-[6px] border border-fg/[0.14] bg-bg/85 px-2 py-0.5 font-mono text-[11px] font-semibold text-fg">{key}</kbd>
								{/each}
							</div>
						</div>
					</div>
				{/each}
			</div>

			<div class="overflow-hidden rounded-[14px] border border-fg/[0.08] bg-bg-subtle/40 divide-y divide-fg/[0.06]">
				<div class="flex flex-wrap items-center justify-between gap-4 px-4 py-3.5">
					<div class="min-w-0 flex-1">
						<span class="text-[13px] font-semibold text-fg">{t("settingsNew.onLaunchTitle")}</span>
						<p class="mt-0.5 text-[11.5px] text-fg-muted">{t("settingsNew.onLaunchDesc")}</p>
					</div>
					<select
						aria-label={t("settingsNew.onLaunchTitle")}
						bind:value={launcherAction}
						onchange={saveGeneral}
						class="min-w-[190px]"
					>
						<option value="hide_reopen">{t("settingsNew.onLaunchHide")}</option>
						<option value="keep_open">{t("settingsNew.onLaunchKeep")}</option>
						<option value="close">{t("settingsNew.onLaunchClose")}</option>
					</select>
				</div>

				<div class="flex items-center justify-between gap-4 px-4 py-3.5">
					<div class="min-w-0 flex-1">
						<span class="text-[13px] font-semibold text-fg">{t("settingsNew.closeWarnTitle")}</span>
						<p class="mt-0.5 text-[11.5px] text-fg-muted">{t("settingsNew.closeWarnDesc")}</p>
					</div>
					<button
						type="button"
						role="switch"
						aria-checked={showCloseWarning}
						aria-label={t("settingsNew.closeWarnTitle")}
						onclick={() => { showCloseWarning = !showCloseWarning; saveGeneral(); }}
						class="relative h-6 w-11 shrink-0 cursor-pointer rounded-full"
					>
						<span></span>
					</button>
				</div>

				<div class="flex flex-wrap items-center justify-between gap-3 px-4 py-3.5">
					<div class="min-w-0 flex-1">
						<span class="text-[13px] font-semibold text-fg">{t("settingsNew.diagTitle")}</span>
						<p class="mt-0.5 text-[11.5px] text-fg-muted">{t("settingsNew.diagDesc")}</p>
					</div>
					<button
						type="button"
						disabled={copyingDiagnostic}
						onclick={() => void copyDiagnosticSummary()}
						class="inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-[9px] border border-fg/[0.12] bg-fg/[0.05] px-3.5 text-xs font-semibold text-fg transition-colors hover:border-brand-400/40 hover:bg-fg/[0.1] disabled:opacity-50"
					>
						{#if diagnosticCopied}
							<Check class="h-3.5 w-3.5 text-success" />
							<span>{t("settingsNew.diagCopied")}</span>
						{:else}
							<Copy class="h-3.5 w-3.5 text-fg-muted" />
							<span>{t("settingsNew.diagCopy")}</span>
						{/if}
					</button>
				</div>
			</div>
		</div>

	{:else if activeTab === "accounts"}
		<div class="space-y-5">
			<h2 class="text-lg font-bold tracking-tight text-fg">{t("settings.accountsTitle")}</h2>

			<div class="space-y-4 rounded-md border border-fg/10 bg-bg/40 p-5">
				<div class="flex items-center justify-between gap-4 rounded-sm border border-fg/10 bg-bg-subtle/40 p-4">
					<div class="flex items-center gap-4">
						<div class="flex h-12 w-12 items-center justify-center overflow-hidden rounded-sm border border-fg/12 bg-bg-overlay/40">
							<img loading="lazy" decoding="async"
								src={activeSkinStore.current.avatarUrl || account.value?.avatarUrl || (account.value?.uuid ? "https://mc-heads.net/avatar/" + account.value.uuid + "/100" : "/logo.png")}
								alt={uiText("ui.ca8e826d9c2ec401")}
								class="h-full w-full object-cover"
								onerror={(e) => {
									const img = e.currentTarget as HTMLImageElement;
									const fallback = account.value?.username ? `https://mc-heads.net/avatar/${account.value.username}/100` : "/logo.png";
									if (img.src !== fallback) img.src = fallback;
									else img.src = "/logo.png";
								}}
							/>
						</div>
						<div>
							<div class="flex items-center gap-2">
								<h3 class="text-sm font-bold text-fg">{currentUsername}</h3>
								{#if isMicrosoft}
									<span class="inline-flex items-center gap-1.5 rounded-xs border border-success/30 bg-success/10 px-2 py-0.5 text-[10px] font-bold text-success">
										<MicrosoftLogo size={11} />
										Microsoft
									</span>
								{/if}
							</div>
							<p class="mt-0.5 flex items-center gap-1.5 text-xs text-fg-muted">
								{#if isMicrosoft}
									<MicrosoftLogo size={12} />
									<span>{t("settings.msAccountOnline")}</span>
								{:else}
									<span>{t("settings.offlineAccount")}</span>
								{/if}
							</p>
						</div>
					</div>

					<button
						type="button"
						onclick={() => {
							appState.showProfileModal = true;
						}}
						class={launcherButton({ variant: "secondary", size: "sm", class: "rounded-sm" })}
					>
						{t("settings.switchAccount")}
					</button>
				</div>

				<div class="flex flex-col justify-between gap-4 rounded-sm border border-brand-400/25 bg-brand-500/10 p-4 text-xs leading-relaxed text-brand-300 sm:flex-row sm:items-center">
					<div class="space-y-1">
						<p class="font-bold">{t("settings.webPortalManagement")}</p>
						<p class="text-fg-muted">{t("settings.webPortalManagementDesc")}</p>
					</div>
					<button
						type="button"
						onclick={() => openUrl("https://luxmc-official-3.sldz.shop")}
						class={launcherButton({ variant: "primary", size: "sm", class: "flex shrink-0 items-center gap-2 rounded-sm" })}
					>
						<span>{t("settings.openWebPortal")}</span>
						<ExternalLink class="h-3.5 w-3.5" />
					</button>
				</div>
			</div>
		</div>

	{:else if activeTab === "language"}
		<div class="space-y-4">
			<div>
				<h2 class="text-lg font-bold tracking-tight text-fg">{t("settings.languageTitle")}</h2>
			</div>

			<div class="flex items-start gap-3 rounded-xl border border-amber-500/35 bg-amber-500/[0.07] px-4 py-3 text-xs leading-relaxed text-amber-200/90">
				<AlertCircle class="mt-0.5 h-4 w-4 shrink-0 text-amber-400" />
				<p>{t("settings.languageDesc")}</p>
			</div>

			<div class="relative">
				<Search class="pointer-events-none absolute left-3.5 top-1/2 h-4 w-4 -translate-y-1/2 text-fg-subtle" />
				<input
					type="search"
					bind:value={languageSearch}
					placeholder="Buscar idioma..."
					class="h-10 w-full rounded-xl border border-fg/[0.1] bg-bg-subtle/70 pl-10 pr-4 text-sm text-fg placeholder:text-fg-subtle outline-none transition-colors focus:border-brand-500/60"
				/>
			</div>

			<div class="space-y-1.5">
				<p class="px-1 text-xs font-semibold text-fg-muted">Idiomas disponíveis</p>
				<div class="space-y-1">
					{#each filteredLanguages as lang (lang.code)}
						{@const isSelected = currentLang === lang.code}
						<button
							type="button"
							onclick={() => handleLangChange(lang.code)}
							class="flex w-full cursor-pointer items-center justify-between gap-4 rounded-xl border px-3.5 py-2.5 text-left transition-colors duration-150 {isSelected ? 'border-brand-500/60 bg-brand-500/[0.14]' : 'border-transparent bg-transparent hover:bg-fg/[0.05]'}"
						>
							<div class="flex items-center gap-3 min-w-0">
								<span class="text-lg leading-none shrink-0">{lang.flag}</span>
								<div class="flex flex-wrap items-baseline gap-2 min-w-0">
									<span class="text-[13.5px] font-semibold text-fg">{lang.native}</span>
									<span class="text-xs text-fg-muted">{lang.english}</span>
								</div>
							</div>
							<div class="flex items-center gap-3 shrink-0">
								<span class="font-mono text-xs {isSelected ? 'font-semibold text-brand-300' : 'text-fg-subtle'}">{lang.coverage}</span>
								{#if isSelected}
									<span class="grid h-5 w-5 place-items-center rounded-full bg-brand-500 text-brand-foreground">
										<Check class="h-3 w-3 stroke-[3]" />
									</span>
								{:else}
									<span class="h-5 w-5 rounded-full border border-fg/20"></span>
								{/if}
							</div>
						</button>
					{:else}
						<p class="px-2 py-4 text-center text-xs text-fg-muted">Nenhum idioma encontrado.</p>
					{/each}
				</div>
			</div>
		</div>

	{:else if activeTab === "appearance"}
		<div class="space-y-5">
			<div class="space-y-1">
				<h2 class="text-[19px] font-bold tracking-[-0.02em] text-fg">{t("settings.tabs.appearance")}</h2>
				<p class="text-xs text-fg-muted">{t("settings.accentColorHint")}</p>
			</div>

			<ThemeSection section="appearance" onSave={() => schedulePersist()} />
		</div>

	{:else if activeTab === "interface"}
		<ExperienceSection />
		<div class="settings-row-list">
			<div class="settings-row">
				<div class="min-w-0 flex-1 space-y-0.5">
					<h3 class="text-[13.5px] font-semibold text-fg">Animar wallpapers nativos do launcher</h3>
					<p class="text-xs leading-relaxed text-fg-muted">Mantém o movimento suave acelerado por GPU nos fundos nativos do Luxmc.</p>
				</div>
				<button
					type="button"
					role="switch"
					aria-checked={settings.value.animatedNativeWallpaper !== false}
					aria-label="Animar wallpapers nativos do launcher"
					onclick={() => { settings.patch({ animatedNativeWallpaper: settings.value.animatedNativeWallpaper === false }); schedulePersist(); }}
					class="relative h-6 w-12 shrink-0 cursor-pointer rounded-full border transition-colors duration-200 {settings.value.animatedNativeWallpaper !== false ? 'border-brand-400 bg-brand-500' : 'border-fg/15 bg-fg/15 hover:bg-fg/25'}"
				>
					<span class="absolute left-0.5 top-0.5 h-5 w-5 rounded-full bg-white shadow-sm transition-transform duration-200 {settings.value.animatedNativeWallpaper !== false ? 'translate-x-6' : ''}"></span>
				</button>
			</div>

			<div class="settings-row">
				<div class="min-w-0 flex-1 space-y-0.5">
					<h3 class="text-[13.5px] font-semibold text-fg">Efeitos sonoros sutis nos botões e notificações</h3>
					<p class="text-xs leading-relaxed text-fg-muted">Reproduz feedback sonoro discreto ao interagir com botões e receber avisos do launcher.</p>
				</div>
				<button
					type="button"
					role="switch"
					aria-checked={Boolean(settings.value.uiSoundsEnabled)}
					aria-label="Efeitos sonoros sutis nos botões e notificações"
					onclick={() => { settings.patch({ uiSoundsEnabled: !settings.value.uiSoundsEnabled }); schedulePersist(); }}
					class="relative h-6 w-12 shrink-0 cursor-pointer rounded-full border transition-colors duration-200 {settings.value.uiSoundsEnabled ? 'border-brand-400 bg-brand-500' : 'border-fg/15 bg-fg/15 hover:bg-fg/25'}"
				>
					<span class="absolute left-0.5 top-0.5 h-5 w-5 rounded-full bg-white shadow-sm transition-transform duration-200 {settings.value.uiSoundsEnabled ? 'translate-x-6' : ''}"></span>
				</button>
			</div>
		</div>
	{:else if activeTab === "wallpaper"}
		<h2 class="text-lg font-bold tracking-tight text-fg">{t('extendedSettings.wallpaper')}</h2>
		<p class="text-xs text-fg-muted">{t('extendedSettings.wallpaperHelp')}</p>
		<ThemeSection section="wallpaper" onSave={() => schedulePersist()} />
		<RenderingSection />
	{:else if activeTab === "catalog"}
		<CatalogSection />
	{:else if activeTab === "java"}
		<div class="space-y-5">
			<h2 class="text-lg font-bold tracking-tight text-fg">{t("settings.tabs.java")}</h2>

			<div class="settings-row-list">
				<div class="settings-row">
					<div class="min-w-0 flex-1 space-y-0.5">
						<h3 class="text-[13.5px] font-semibold text-fg">{t("settings.javaPath")}</h3>
						<p class="text-xs leading-relaxed text-fg-muted">{t("settings.javaPathHint")}</p>
					</div>
					<div class="flex w-full items-center gap-2 sm:w-auto sm:min-w-[380px]">
						<input
							type="text"
							placeholder={t("settings.javaPathAuto")}
							bind:value={javaPathInput}
							onchange={saveJava}
							class="h-9 min-w-0 flex-1 rounded-lg border border-fg/14 bg-bg/70 px-3 font-mono text-xs text-fg outline-none placeholder:text-fg-subtle focus:border-brand-400"
						/>
						<button
							type="button"
							onclick={browseJavaPath}
							class={launcherButton({ variant: "secondary", size: "sm", class: "shrink-0 rounded-lg" })}
						>
							{t("settings.browse")}
						</button>
					</div>
				</div>

				<div class="settings-row !flex-col !items-stretch">
					<div class="flex flex-wrap items-center justify-between gap-4">
						<div class="min-w-0 flex-1 space-y-0.5">
							<h3 class="text-[13.5px] font-semibold text-fg">{t("settings.ramAllocation")}</h3>
							<p class="text-xs leading-relaxed text-fg-muted">{t("settings.ramAllocationDesc", { current: maxRamGb })}</p>
						</div>
						<div class="flex items-center gap-3">
							<input
								type="range"
								min={1}
								max={16}
								step={0.5}
								bind:value={maxRamGb}
								onchange={saveJava}
								class="w-44 cursor-pointer accent-[rgb(var(--brand-500))]"
							/>
							<span class="min-w-[72px] rounded-lg border border-fg/12 bg-bg/70 px-3 py-1.5 text-center font-mono text-xs font-bold text-fg">
								{maxRamGb} GB
							</span>
						</div>
					</div>
					<div class="flex flex-wrap items-center gap-2 pt-1">
						<span class="mr-1 text-[11px] font-semibold text-fg-muted">{t("settings.ramPresets")}:</span>
						{#each ramPresets as preset}
							<button
								type="button"
								onclick={() => setRamPreset(preset)}
								class={launcherButton({ variant: maxRamGb === preset ? "primary" : "secondary", size: "sm", class: "rounded-lg" })}
							>
								{preset}G
							</button>
						{/each}
						<button
							type="button"
							onclick={applyRecommendedRam}
							disabled={recommendingRam}
							class={launcherButton({ variant: "secondary", size: "sm", class: "rounded-lg" })}
						>
							{uiText(recommendingRam ? "settings.checking" : "settings.refinement.recommendRam")}
						</button>
					</div>
				</div>

				<div class="settings-row !flex-col !items-stretch">
					<div class="flex flex-wrap items-center justify-between gap-4">
						<div class="min-w-0 flex-1 space-y-0.5">
							<h3 class="text-[13.5px] font-semibold text-fg">{t("settings.jvmFlags")}</h3>
							<p class="text-xs leading-relaxed text-fg-muted">{t("settings.jvmFlagsDesc")}</p>
						</div>
						<input
							type="text"
							bind:value={jvmArgsInput}
							aria-label={t("settings.jvmFlags")}
							onchange={saveJava}
							class="h-9 w-full rounded-lg border border-fg/14 bg-bg/70 px-3 font-mono text-xs text-fg outline-none placeholder:text-fg-subtle focus:border-brand-400 sm:w-96"
						/>
					</div>
					<div class="flex flex-wrap items-center gap-2 pt-1">
						<span class="mr-1 text-[11px] font-semibold text-fg-muted">{uiText("ui.1d096828d28c5cc3")}</span>
						<button type="button" onclick={() => setJvmPreset('automatic')} class={launcherButton({ variant: jvmArgsInput ? "secondary" : "primary", size: "sm", class: "rounded-lg" })}>{uiText("settings.refinement.automaticJvm")}</button>
						<button type="button" onclick={() => setJvmPreset('g1gc')} class={launcherButton({ variant: jvmArgsInput === '-XX:+UseG1GC -XX:MaxGCPauseMillis=200' ? "primary" : "secondary", size: "sm", class: "rounded-lg" })}>G1GC</button>
						<p class="w-full pt-1 text-xs leading-relaxed text-fg-muted">{uiText("settings.refinement.jvmPresetsDesc")}</p>
					</div>
				</div>

				{#if runtimePlatform.isLinux}
					<div class="settings-row">
						<div class="min-w-0 flex-1 space-y-0.5">
							<h3 class="text-[13.5px] font-semibold text-fg">{t("settings.waylandTitle")}</h3>
							<p class="text-xs leading-relaxed text-fg-muted">{t("settings.waylandDesc")}</p>
						</div>
						<button
							type="button"
							role="switch"
							aria-checked={waylandNative}
							aria-label={uiText("ui.e3793b5f9778ce4c")}
							onclick={() => { waylandNative = !waylandNative; saveJava(); }}
							class="relative h-6 w-12 shrink-0 cursor-pointer rounded-full border transition-colors duration-200 {waylandNative ? 'border-brand-400 bg-brand-500' : 'border-fg/15 bg-fg/15 hover:bg-fg/25'}"
						>
							<span class="absolute left-0.5 top-0.5 h-5 w-5 rounded-full bg-white shadow-sm transition-transform duration-200 {waylandNative ? 'translate-x-6' : ''}"></span>
						</button>
					</div>
				{/if}
			</div>
		</div>

	{:else if activeTab === "commands"}
		<div class="space-y-5">
			<div class="flex flex-wrap items-center justify-between gap-3">
				<div>
					<h2 class="text-lg font-bold tracking-tight text-fg">{t("settings.tabs.commands")}</h2>
					<p class="mt-0.5 text-xs text-fg-muted">{uiText("ui.cb504267d059e7fa")} {profiles.active?.name || uiText("ui.64a557b3767a7f20")}{uiText("ui.a913800b3da80d80")}</p>
				</div>
				<button class={launcherButton({ variant: "primary", size: "sm", class: "rounded-lg" })} disabled={!profiles.active || savingCommands || appState.isGameRunning} onclick={saveCommands}>{uiText("ui.69c0d3db22b1c35b")}</button>
			</div>

			<div class="settings-row-list">
				<div class="settings-row">
					<div class="min-w-0 flex-1 space-y-0.5">
						<h3 class="text-[13.5px] font-semibold text-fg">{t("settings.preLaunchTitle")}</h3>
						<p class="text-xs leading-relaxed text-fg-muted">{t("settings.preLaunchDesc")}</p>
					</div>
					<input
						type="text"
						placeholder={runtimePlatform.isWindows ? "ex: echo Iniciando Minecraft" : "ex: notify-send 'Iniciando Minecraft'"}
						bind:value={preLaunchCmd}
						class="h-9 w-full rounded-lg border border-fg/14 bg-bg/70 px-3 font-mono text-xs text-fg outline-none placeholder:text-fg-subtle focus:border-brand-400 sm:w-80"
					/>
				</div>

				<div class="settings-row">
					<div class="min-w-0 flex-1 space-y-0.5">
						<h3 class="text-[13.5px] font-semibold text-fg">{t("settings.gameWrapperTitle")}</h3>
						<p class="text-xs leading-relaxed text-fg-muted">{t("settings.gameWrapperDesc")}</p>
					</div>
					<select bind:value={gameWrapper} disabled={!runtimePlatform.isLinux} class="min-w-[180px] text-xs font-semibold text-fg outline-none"><option value="">{uiText("ui.12780577b0b8c5c7")}</option>{#if runtimePlatform.isLinux}<option value="gamemoderun">{uiText("ui.d0fba50ac6075a55")}</option>{/if}</select>
				</div>

				<div class="settings-row">
					<div class="min-w-0 flex-1 space-y-0.5">
						<h3 class="text-[13.5px] font-semibold text-fg">{t("settings.postExitTitle")}</h3>
						<p class="text-xs leading-relaxed text-fg-muted">{t("settings.postExitDesc")}</p>
					</div>
					<input
						type="text"
						placeholder={runtimePlatform.isWindows ? "ex: echo Minecraft encerrado" : "ex: sync"}
						bind:value={postExitCmd}
						class="h-9 w-full rounded-lg border border-fg/14 bg-bg/70 px-3 font-mono text-xs text-fg outline-none placeholder:text-fg-subtle focus:border-brand-400 sm:w-80"
					/>
				</div>
			</div>
		</div>

	{:else if activeTab === "privacy"}
		<div class="space-y-5">
			<div>
				<h2 class="text-lg font-bold tracking-tight text-fg">{t("settings.tabs.privacy")}</h2>
				<p class="mt-0.5 text-xs text-fg-muted">{t("settings.privacyDesc")}</p>
			</div>

			<div class="settings-row-list">
				<div class="settings-row">
					<div class="min-w-0 flex-1 space-y-0.5">
						<div class="flex items-center gap-2">
							<ShieldCheck class="h-4 w-4 text-brand-400" />
							<h3 class="text-[13.5px] font-semibold text-fg">{t("settings.streamerModeTitle")}</h3>
						</div>
						<p class="text-xs leading-relaxed text-fg-muted">{t("settings.streamerModeDesc")}</p>
					</div>
					<button
						type="button"
						role="switch"
						aria-checked={streamerMode}
						aria-label={uiText("ui.a0dfc9fa1730ed71")}
						onclick={() => { streamerMode = !streamerMode; savePrivacy(); }}
						class="relative h-6 w-12 shrink-0 cursor-pointer rounded-full border transition-colors duration-200 {streamerMode ? 'border-brand-400 bg-brand-500' : 'border-fg/15 bg-fg/15 hover:bg-fg/25'}"
					>
						<span class="absolute left-0.5 top-0.5 h-5 w-5 rounded-full bg-white shadow-sm transition-transform duration-200 {streamerMode ? 'translate-x-6' : ''}"></span>
					</button>
				</div>

				<div class="settings-row">
					<div class="min-w-0 flex-1 space-y-0.5">
						<h3 class="text-[13.5px] font-semibold text-fg">{t("settings.discordPrivacyTitle")}</h3>
						<p class="text-xs leading-relaxed text-fg-muted">{t("settings.discordPrivacyDesc")}</p>
					</div>
					<button
						type="button"
						role="switch"
						aria-checked={hideDiscordDetails}
						aria-label={uiText("ui.d86d8509da3b38ca")}
						onclick={() => { hideDiscordDetails = !hideDiscordDetails; savePrivacy(); }}
						class="relative h-6 w-12 shrink-0 cursor-pointer rounded-full border transition-colors duration-200 {hideDiscordDetails ? 'border-brand-400 bg-brand-500' : 'border-fg/15 bg-fg/15 hover:bg-fg/25'}"
					>
						<span class="absolute left-0.5 top-0.5 h-5 w-5 rounded-full bg-white shadow-sm transition-transform duration-200 {hideDiscordDetails ? 'translate-x-6' : ''}"></span>
					</button>
				</div>

				<div class="settings-row">
					<div class="min-w-0 flex-1 space-y-0.5">
						<h3 class="text-[13.5px] font-semibold text-fg">{t("settings.telemetryTitle")}</h3>
						<p class="text-xs leading-relaxed text-fg-muted">{t("settings.telemetryDesc")}</p>
					</div>
					<button
						type="button"
						role="switch"
						aria-checked={anonymousTelemetry}
						aria-label={uiText("ui.6e81faba288eafe9")}
						onclick={() => { anonymousTelemetry = !anonymousTelemetry; savePrivacy(); }}
						class="relative h-6 w-12 shrink-0 cursor-pointer rounded-full border transition-colors duration-200 {anonymousTelemetry ? 'border-brand-400 bg-brand-500' : 'border-fg/15 bg-fg/15 hover:bg-fg/25'}"
					>
						<span class="absolute left-0.5 top-0.5 h-5 w-5 rounded-full bg-white shadow-sm transition-transform duration-200 {anonymousTelemetry ? 'translate-x-6' : ''}"></span>
					</button>
				</div>

				<div class="settings-row">
					<div class="min-w-0 flex-1 space-y-0.5">
						<h3 class="text-[13.5px] font-semibold text-fg">{t("settings.clearCache")}</h3>
						<p class="text-xs leading-relaxed text-fg-muted">{t("settings.clearCacheDesc")}</p>
					</div>
					<button
						type="button"
						onclick={() => handleClearCache()}
						class={launcherButton({ variant: "danger", size: "sm", class: "flex shrink-0 items-center gap-2 rounded-lg" })}
					>
						<Trash2 class="h-3.5 w-3.5" />
						<span>{t("settings.clearCache")}</span>
					</button>
				</div>
			</div>
		</div>

	{:else if activeTab === "runtime"}
		<div class="space-y-5">
			{#if storageError}<p role="alert" class="rounded-sm border border-danger/30 bg-danger/10 p-4 text-sm text-danger">{uiText("ui.5211323645b21734")} {storageError}</p>{/if}
			{#if storageReport?.warnings?.length}<p role="status" class="rounded-sm border border-warning/30 bg-warning/10 p-4 text-sm text-warning">{uiText("ui.3a8133c8b1e3bd1f")} {storageReport.warnings.length} {uiText("ui.c86d9d021e1cfe8c")}</p>{/if}
			<div class="flex items-center justify-between">
				<div>
					<h2 class="text-lg font-bold tracking-tight text-fg">{t("settings.tabs.runtime")}</h2>
					<p class="mt-0.5 text-xs text-fg-muted">{t("settings.storageDesc")}</p>
				</div>
				<button
					type="button"
					onclick={() => void loadStorageReport(true)}
					disabled={storageLoading || storageCleanup !== null}
					class={launcherButton({ variant: "secondary", size: "sm", class: "flex items-center gap-2 rounded-sm disabled:opacity-50" })}
				>
					<RefreshCw class="h-3.5 w-3.5 {storageLoading ? 'animate-spin' : ''}" />
					<span>{t("settings.refresh")}</span>
				</button>
			</div>

			<div class="space-y-4 rounded-md border border-fg/10 bg-bg/45 p-5">
				<div class="flex flex-col justify-between gap-5 md:flex-row md:items-center">
					<div class="space-y-1.5">
						<div class="flex flex-wrap items-center gap-2">
							<span class="text-[11px] font-bold uppercase tracking-wider text-fg-muted">{t("settings.totalDiskUsage")}</span>
							{#if reclaimableBytes > 1024 * 1024}
								<span class="rounded-xs border border-success/35 bg-success/12 px-2 py-0.5 font-mono text-[10px] font-bold text-success">
									{formatBytes(reclaimableBytes)} recuperáveis
								</span>
							{/if}
						</div>
						<div class="flex flex-wrap items-baseline gap-3">
							<span class="font-mono text-3xl font-black tracking-tight text-fg">
								{storageReport ? formatBytes(storageReport.totalBytes) : storageLoading ? "Calculando…" : uiText("ui.60cf6b61c55f4a3f")}
							</span>
							<span class="text-xs text-fg-muted">{t("settings.usedByLuxmc")}</span>
							{#if storageReport?.diskFreeBytes && storageReport?.diskTotalBytes}
								<span class="text-[11px] text-fg-subtle">
									· <strong class="font-mono text-fg-muted">{formatBytes(storageReport.diskFreeBytes)}</strong> livres de {formatBytes(storageReport.diskTotalBytes)} no disco
								</span>
							{/if}
						</div>
						{#if storageReport && storageReport.totalBytes > 0}
							{@const total = Math.max(1, storageReport.totalBytes)}
							{@const gamePct = Math.min(100, Math.round((gameContentBytes / total) * 100))}
							{@const appPct = Math.min(100 - gamePct, Math.round((applicationBytes / total) * 100))}
							{@const recPct = Math.min(100 - gamePct - appPct, Math.round((reclaimableBytes / total) * 100))}
							<div class="mt-2.5 space-y-1.5 max-w-md">
								<div class="flex h-2 w-full overflow-hidden rounded-full bg-fg/[0.08]">
									<div class="h-full bg-brand-400 transition-all duration-300" style="width: {gamePct}%"></div>
									<div class="h-full bg-amethyst-400 transition-all duration-300" style="width: {appPct}%"></div>
									<div class="h-full bg-success transition-all duration-300" style="width: {recPct}%"></div>
								</div>
								<div class="flex flex-wrap items-center gap-3 text-[10.5px] text-fg-muted">
									<span class="inline-flex items-center gap-1.5"><span class="h-2 w-2 rounded-full bg-brand-400"></span>Jogo & Mods ({formatBytes(gameContentBytes)})</span>
									<span class="inline-flex items-center gap-1.5"><span class="h-2 w-2 rounded-full bg-amethyst-400"></span>App ({formatBytes(applicationBytes)})</span>
									{#if reclaimableBytes > 0}
										<span class="inline-flex items-center gap-1.5"><span class="h-2 w-2 rounded-full bg-success"></span>Limpeza ({formatBytes(reclaimableBytes)})</span>
									{/if}
								</div>
							</div>
						{/if}
					</div>

					<div class="flex flex-wrap items-center gap-2">
						<button
							type="button"
							onclick={handleOptimizeStorage}
							disabled={storageLoading || storageCleanup !== null || appState.isLaunching || appState.isGameRunning}
							class={launcherButton({ variant: "primary", size: "sm", class: "flex items-center gap-2 rounded-sm disabled:opacity-50" })}
							title="Remove cache antigo, logs, cópias duplicadas de mods, worker antigo e compacta o banco sem apagar mundos"
						>
							{#if storageCleanup === "optimize"}<RefreshCw class="h-3.5 w-3.5 animate-spin" />{:else}<Sparkles class="h-3.5 w-3.5" />{/if}
							<span>Otimizar Tudo</span>
						</button>

						<button
							type="button"
							onclick={handleClearLogs}
							disabled={storageLoading || storageCleanup !== null || !storageReport?.logsBytes}
							class={launcherButton({ variant: "secondary", size: "sm", class: "flex items-center gap-2 rounded-sm" })}
						>
							{#if storageCleanup==='logs'}<RefreshCw class="h-3.5 w-3.5 animate-spin" />{:else}<Trash2 class="h-3.5 w-3.5 text-fg-muted" />{/if}
							<span>{t("settings.clearLogs", { size: formatBytes(storageReport?.logsBytes || 0) })}</span>
						</button>

						<button
							type="button"
							onclick={handleClearCacheAction}
							disabled={storageLoading || storageCleanup !== null || !storageReport?.cacheBytes || appState.isLaunching || appState.isGameRunning}
							class={launcherButton({ variant: "danger", size: "sm", class: "flex items-center gap-2 rounded-sm" })}
						>
							{#if storageCleanup==='cache'}<RefreshCw class="h-3.5 w-3.5 animate-spin" />{:else}<Trash2 class="h-3.5 w-3.5 text-danger" />{/if}
							<span>{t("settings.clearCacheSize", { size: formatBytes(storageReport?.cacheBytes || 0) })}</span>
						</button>
					</div>
				</div>

				{#if storageReport && storageReport.totalBytes > 0}
					<div class="space-y-2.5 pt-1">
						<div class="flex h-3 w-full overflow-hidden rounded-full bg-fg/[0.08] p-0.5">
							{#each sortedCategories as cat (cat.category)}
								{@const pct = (cat.bytes / storageReport.totalBytes) * 100}
								{#if pct >= 0.6}
									<div
										class="h-full first:rounded-l-full last:rounded-r-full transition-all duration-300 {storageBarColor(cat.category)}"
										style:width={`${pct}%`}
										title={`${storageLabels[cat.category] || cat.category}: ${formatBytes(cat.bytes)} (${pct.toFixed(1)}%)`}
									></div>
								{/if}
							{/each}
						</div>
						<div class="flex flex-wrap items-center gap-x-4 gap-y-1.5 text-[11px] text-fg-muted">
							<span class="inline-flex items-center gap-1.5"><span class="h-2 w-2 rounded-full bg-brand-500"></span>Instâncias & Mods</span>
							<span class="inline-flex items-center gap-1.5"><span class="h-2 w-2 rounded-full bg-emerald-500"></span>Recursos & Bibliotecas</span>
							<span class="inline-flex items-center gap-1.5"><span class="h-2 w-2 rounded-full bg-amber-500"></span>Java & Servidores</span>
							<span class="inline-flex items-center gap-1.5"><span class="h-2 w-2 rounded-full bg-danger"></span>Cache & Logs (Limpável)</span>
							<span class="inline-flex items-center gap-1.5"><span class="h-2 w-2 rounded-full bg-purple-500"></span>Dados do Launcher</span>
							<span class="inline-flex items-center gap-1.5"><span class="h-2 w-2 rounded-full bg-fg-subtle"></span>Aplicativo</span>
						</div>
					</div>
				{/if}

				{#if lastOptimizeSummary}
					<p role="status" class="rounded-xs border border-success/30 bg-success/10 px-3 py-2 text-xs font-medium text-success">
						{lastOptimizeSummary}
					</p>
				{/if}
			</div>

			{#if storageCleanup || storageLoading}<p role="status" class="flex items-center gap-2 text-xs text-fg-muted"><RefreshCw class="h-4 w-4 animate-spin" />{uiText(storageCleanup ? 'refinement.storageWorking' : 'refinement.storageScanning')}</p>{/if}
			<div class="grid gap-3 sm:grid-cols-3">
				{#each [{label:uiText('storageClarity.application'),bytes:applicationBytes,accent:'text-fg'},{label:uiText('storageClarity.games'),bytes:gameContentBytes,accent:'text-brand-400'},{label:uiText('storageClarity.cache'),bytes:storageReport?.cacheBytes || 0,accent:'text-danger'}] as summary}
					<div class="rounded-sm border border-fg/10 bg-bg/40 p-4">
						<p class="text-xs text-fg-muted">{summary.label}</p>
						<p class="mt-1.5 font-mono text-2xl font-bold tabular-nums {summary.accent}">{storageReport ? formatBytes(summary.bytes) : '—'}</p>
					</div>
				{/each}
			</div>

			<div class="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
				{#each sortedCategories as cat (cat.category)}
					{@const pct = storageReport && storageReport.totalBytes > 0 ? (cat.bytes / storageReport.totalBytes) * 100 : 0}
					<div class="group flex flex-col justify-between gap-2.5 rounded-sm border border-fg/10 bg-bg/40 p-4 transition-colors hover:border-fg/20">
						<div class="space-y-1.5">
							<div class="flex items-center justify-between gap-2">
								<div class="flex min-w-0 items-center gap-2">
									<span class="h-2.5 w-2.5 shrink-0 rounded-full {storageBarColor(cat.category)}"></span>
									<span class="truncate text-xs font-bold text-fg">
										{storageLabels[cat.category] || cat.category}
									</span>
								</div>
								<span class="shrink-0 font-mono text-[10px] font-semibold text-fg-subtle">{pct.toFixed(1)}%</span>
							</div>
							<div class="h-1 w-full overflow-hidden rounded-full bg-fg/[0.08]">
								<div class="h-full rounded-full {storageBarColor(cat.category)}" style:width={`${Math.max(2, pct)}%`}></div>
							</div>
							{#if storageDescriptions[cat.category]}
								<p class="text-[11px] leading-snug text-fg-muted">{storageDescriptions[cat.category]}</p>
							{/if}
						</div>

						<div class="flex items-center justify-between gap-2 pt-1">
							<span class="font-mono text-base font-extrabold text-fg">{formatBytes(cat.bytes)}</span>
							<div class="flex items-center gap-1.5">
								{#if isCleanableCategory(cat.category)}
									<button
										type="button"
										disabled={storageLoading || storageCleanup !== null || appState.isLaunching || appState.isGameRunning}
										onclick={() => (cat.category === "logs" ? handleClearLogs() : handleClearCacheAction())}
										class="inline-flex h-7 cursor-pointer items-center gap-1 rounded-xs border border-danger/30 bg-danger/10 px-2 text-[10px] font-bold text-danger transition-colors hover:bg-danger/20 disabled:opacity-45"
										title="Limpar esta categoria"
									>
										<Trash2 class="h-3 w-3" />
										Limpar
									</button>
								{/if}
								{#if cat.path}
									<button
										type="button"
										onclick={() => void handleOpenStorageFolder(cat.path)}
										class="grid h-7 w-7 cursor-pointer place-items-center rounded-xs border border-fg/12 bg-bg-subtle/60 text-fg-muted transition-colors hover:border-brand-400/45 hover:text-fg"
										title="Abrir pasta no Explorador"
										aria-label={`Abrir pasta de ${storageLabels[cat.category] || cat.category}`}
									>
										<FolderOpen class="h-3.5 w-3.5" />
									</button>
								{/if}
							</div>
						</div>
					</div>
				{/each}
			</div>

			<div class="space-y-4 rounded-md border border-fg/10 bg-bg/40 p-5">
				<div class="flex items-center justify-between">
					<div class="space-y-0.5">
						<h3 class="text-sm font-bold text-fg">{uiText("ui.4329f6fb2641e622")}</h3>
						<p class="text-xs text-fg-muted">{uiText("ui.e15ab977c040680c")}</p>
					</div>
					<span class="font-mono text-xs font-bold text-fg-muted">
						{storageReport?.instances.length || 0} {uiText("ui.0f3119365532fb7c")}
					</span>
				</div>

				{#if !storageReport?.instances || storageReport.instances.length === 0}
					<div class="py-8 text-center text-xs text-fg-subtle">
						{uiText("ui.0adaa187d69a7cca")}
					</div>
				{:else}
					<div class="divide-y divide-fg/[0.08]">
						{#each storageReport.instances as inst (inst.id)}
							{@const iconSrc = getIconSrc(inst.icon)}
							{@const instRatio = Math.max(4, Math.min(100, (inst.bytes / maxInstanceBytes) * 100))}
							<div class="flex flex-wrap items-center justify-between gap-4 py-3.5">
								<div class="flex min-w-0 flex-1 items-center gap-3.5">
									<div class="flex h-10 w-10 shrink-0 items-center justify-center overflow-hidden rounded-sm border border-fg/12 bg-bg-subtle/60">
										{#if iconSrc !== "/grass_block.png"}
											<img loading="lazy" decoding="async" src={iconSrc} alt={inst.name} class="h-full w-full object-cover" onerror={(e) => { (e.currentTarget as HTMLImageElement).src = '/grass_block.png'; }} />
										{:else}
											<img loading="lazy" decoding="async" src="/grass_block.png" alt={inst.name} class="h-6 w-6 object-contain [image-rendering:pixelated]" />
										{/if}
									</div>
									<div class="min-w-0 flex-1 space-y-1">
										<div class="flex items-center gap-2">
											<a href={`/instances/${inst.id}`} class="truncate text-sm font-bold text-fg transition-colors hover:text-brand-400">{inst.name}</a>
											<span class="shrink-0 rounded-xs border border-fg/10 bg-bg-subtle/60 px-1.5 py-0.5 font-mono text-[10px] text-fg-muted">{inst.mcVersion}</span>
											<span class="shrink-0 text-[10px] font-bold uppercase text-brand-400">{inst.loader}</span>
										</div>
										<div class="h-1.5 w-full max-w-xs overflow-hidden rounded-full bg-fg/[0.08]">
											<div class="h-full rounded-full bg-brand-500/80" style:width={`${instRatio}%`}></div>
										</div>
									</div>
								</div>

								<div class="flex shrink-0 items-center gap-2">
									<span class="rounded-xs border border-fg/12 bg-bg/65 px-2.5 py-1.5 font-mono text-xs font-bold text-fg">
										{formatBytes(inst.bytes)}
									</span>
									{#if inst.path}
										<button
											type="button"
											title="Abrir pasta da instância"
											aria-label={`Abrir pasta de ${inst.name}`}
											onclick={() => void handleOpenStorageFolder(inst.path)}
											class={launcherButton({ variant: "secondary", size: "icon", class: "rounded-sm" })}
										>
											<FolderOpen class="h-4 w-4" />
										</button>
									{/if}
									<button
										type="button"
										title={uiText("ui.1f67d13e9ea1c02c")}
										onclick={() => confirmingDeleteInstance = inst}
										class={launcherButton({ variant: "danger", size: "icon", class: "rounded-sm" })}
									>
										<Trash2 class="h-4 w-4" />
									</button>
								</div>
							</div>
						{/each}
					</div>
				{/if}
			</div>

			<div class="space-y-4 rounded-md border border-fg/10 bg-bg/40 p-5">
				<div class="max-w-xl space-y-1">
					<h3 class="text-sm font-bold text-fg">{t("settings.runtimeTitle")}</h3>
					<p class="text-xs leading-relaxed text-fg-muted">{uiText("ui.2b7fcd195a237a22")}</p>
				</div>

				<div class="flex items-center gap-3">
					<input
						type="text"
						readonly
						value={runtimePath}
						class="h-10 flex-1 rounded-sm border border-fg/14 bg-bg/65 px-4 font-mono text-xs text-fg outline-none"
					/>
					<button
						type="button"
						disabled={!runtimePath}
						onclick={() => appOpenDataDirectory().catch(error => toast(String(error), "error"))}
						class={launcherButton({ variant: "secondary", size: "sm", class: "shrink-0 rounded-sm" })}
					>
						{uiText("screenshots.openFolder")}
					</button>
				</div>
			</div>
		</div>
	{/if}

	{#if confirmingDeleteInstance}
		<div class="fixed inset-0 z-50 flex items-center justify-center bg-bg-overlay/75 p-4 backdrop-blur-md">
			<div class="w-full max-w-md space-y-5 rounded-md border border-fg/15 bg-bg-elevated p-6 shadow-elevated animate-in fade-in zoom-in-95 duration-200">
				<div class="flex items-center gap-3 text-danger">
					<div class="flex h-10 w-10 shrink-0 items-center justify-center rounded-sm border border-danger/30 bg-danger/15">
						<AlertCircle class="h-5 w-5" />
					</div>
					<div>
						<h3 class="text-base font-bold text-fg">{confirmingDeleteInstance.loader === "bedrock" ? "Remover vínculo Bedrock" : uiText("ui.91d84bee8890761b")}</h3>
						<p class="text-xs text-fg-muted">{confirmingDeleteInstance.loader === "bedrock" ? "Os mundos e arquivos permanecem no provedor. Esta ação não libera espaço no disco." : uiText("ui.c7842b815f11bb3e")}</p>
					</div>
				</div>

				<div class="space-y-2 rounded-sm border border-fg/10 bg-bg/50 p-4 text-xs">
					<div class="flex justify-between text-fg">
						<span class="text-fg-muted">{uiText("ui.cb504267d059e7fa")}</span>
						<span class="font-bold">{confirmingDeleteInstance.name}</span>
					</div>
					<div class="flex justify-between text-fg">
						<span class="text-fg-muted">{uiText("ui.c4a9358e97dbf5b0")}</span>
						<span class="font-mono">{confirmingDeleteInstance.mcVersion} ({confirmingDeleteInstance.loader})</span>
					</div>
					<div class="flex justify-between text-fg">
						<span class="text-fg-muted">{uiText("ui.1f681dc01135f8fe")}</span>
						<span class="font-mono font-bold text-success">{formatBytes(confirmingDeleteInstance.bytes)}</span>
					</div>
				</div>

				<div class="flex items-center justify-end gap-3 pt-2">
					<button
						type="button"
						onclick={() => confirmingDeleteInstance = null}
						class={launcherButton({ variant: "secondary", size: "sm", class: "rounded-sm" })}
					>
						{uiText("common.cancel")}
					</button>
					<button
						type="button"
						disabled={deletingInstanceId !== null}
						onclick={() => handleDeleteInstance(confirmingDeleteInstance!)}
						class={launcherButton({ variant: "danger", size: "sm", class: "flex items-center gap-2 rounded-sm disabled:opacity-50" })}
					>
						{#if deletingInstanceId}
							<RefreshCw class="h-3.5 w-3.5 animate-spin" />
							<span>{uiText("ui.abba6d98c1f6fc8f")}</span>
						{:else}
							<Trash2 class="h-3.5 w-3.5" />
							<span>{confirmingDeleteInstance.loader === "bedrock" ? "Remover vínculo" : uiText("ui.6930e70bb14980df")}</span>
						{/if}
					</button>
				</div>
			</div>
		</div>
	{/if}

	{#if !["interface","wallpaper","catalog","performance","network","shortcuts"].includes(activeTab)}<SettingsExtras section={activeTab} />{/if}
			</div>
		</div>
	</div>
</div>
