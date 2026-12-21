<script lang="ts">
	import { safeFavouriteIcon } from "$lib/utils/profileFavourites";
	import { prefetchInstanceContent } from '$lib/utils/contentPrefetch';

	$effect(() => {
		const id = profiles.activeId;
		const ready = !appState.isLaunching && !appState.isGameRunning && settings.value.preloadContentIcons !== false;
		if (id && ready) { const timer = setTimeout(() => void prefetchInstanceContent(id), 1200); return () => clearTimeout(timer); }
	});
	import { interfaceOpacityRatio } from '$lib/utils/interfaceOpacity';
	import LaunchSessionStatus from "$lib/components/instances/LaunchSessionStatus.svelte";
	import InstanceDropImport from "$lib/components/instances/InstanceDropImport.svelte";
	import { launchTiming, LAUNCH_STAGE_LABEL_KEYS } from "$lib/utils/launchTiming";
import PlanRequiredModal from '$lib/components/profile/PlanRequiredModal.svelte';
import { createLaunchLogBuffer } from "$lib/utils/launchLogBuffer";
	import { isCleanGameExit } from "$lib/utils/gameExit";
	import { decideOnboarding, markOnboardingCompleted, readOnboardingCompleted } from "$lib/utils/onboardingGate";
import { nextPostLoginPrompt, type PostLoginPrompt } from "$lib/utils/postLoginPromptQueue";
import { membershipState, appearanceSnapshot } from "$lib/stores/membership.svelte";
import { APP_VERSION } from "$lib/version";
import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { runtimePlatform } from "$lib/stores/platform.svelte";
	import { scrollActivity } from "$lib/utils/scrollActivity";
	import { pageMotion } from "$lib/actions/pageMotion";
	import { resolveWallpaperImageUrl } from "$lib/utils/wallpaperSource";
	import VideoWallpaper from "$lib/components/visuals/VideoWallpaper.svelte";
	import SeasonalAmbience from "$lib/components/visuals/SeasonalAmbience.svelte";
	import { resolveSeasonalTheme } from "$lib/utils/seasonalTheme";
    import ShaderScenery from "$lib/components/visuals/ShaderScenery.svelte";
	import "../app.css";
	import { listenDeepLinks } from "$lib/api/deepLinks";
	import { handleDeepLink } from "$lib/utils/handleDeepLink";
	import { onMount, untrack } from "svelte";
	import { fade } from "svelte/transition";
	import { quintOut } from "svelte/easing";
	import { page } from "$app/state";
	import { afterNavigate, goto } from "$app/navigation";
	import Sidebar from "$lib/components/layout/Sidebar.svelte";
	import ProfileModal from "$lib/components/profile/ProfileModal.svelte";
	import SettingsModal from "$lib/components/settings/SettingsModal.svelte";
	import GithubStarModal from "$lib/components/ui/GithubStarModal.svelte";
	import DiscordInviteModal from "$lib/components/ui/DiscordInviteModal.svelte";
    import { publicProfile } from '$lib/stores/publicProfile.svelte';
    let publicProfileLoaded=$state(false);
    function loadPublicProfile() {return import('$lib/components/friends/PublicProfileModal.svelte').then(module=>{publicProfileLoaded=true;return module;});}
    import ModpackUpdateStatus from "$lib/components/mods/ModpackUpdateStatus.svelte";
    import RoomPreparationStatus from "$lib/components/friends/RoomPreparationStatus.svelte";
	import UpdateModal from "$lib/components/ui/UpdateModal.svelte";
	import ErrorBoundary from "$lib/components/ui/ErrorBoundary.svelte";
	import Cutscene from "$lib/components/visuals/Cutscene.svelte";
	import CrashDoctorModal from "$lib/components/ui/CrashDoctorModal.svelte";
	import JavaManagerModal from "$lib/components/ui/JavaManagerModal.svelte";
	import EnvironmentDiagnostics from "$lib/components/ui/EnvironmentDiagnostics.svelte";
	import WhatsNewModal from "$lib/components/whats-new/WhatsNewModal.svelte";
	import { ShieldAlert } from "lucide-svelte";
	import MiniPlayer from "$lib/components/ui/MiniPlayer.svelte";
	import LiveWallpaper from "$lib/components/visuals/LiveWallpaper.svelte";
	import ClientOverlayModal from "$lib/components/ui/ClientOverlayModal.svelte";
	import { listenOverlayToggle } from "$lib/api/events";
	import { startSoundscape, stopSoundscape, destroyAudio } from "$lib/utils/sound";
	import { bootstrapSettings, startAutoPersist } from "$lib/stores/persistence.svelte";
	import { settings } from "$lib/stores/settings.svelte";
	import { account, saveCurrentAccount, loadCurrentAccount } from "$lib/stores/account.svelte";
	import { cloudAccount } from "$lib/stores/cloudAccount.svelte";
    import { friendsState } from "$lib/stores/friends.svelte";
    import { voiceChat } from "$lib/stores/voiceChat.svelte";
    import VoiceCallBanner from "$lib/components/friends/VoiceCallBanner.svelte";
	const socialAccountId = $derived(account.value?.id);
	const cloudAccountId = $derived(account.value && (account.value.id.startsWith('luxmc:') || account.value.minecraftToken.length > 64) ? account.value.id : null);
	$effect(() => {
        const id = socialAccountId;
        const cloudId = cloudAccountId;
        untrack(() => {
            friendsState.disconnect(); cloudAccount.disconnect(); membershipState.disconnect(); voiceChat.stopListener();
            if (cloudId) cloudAccount.connect(cloudId);
            if (id) { void friendsState.connect(); membershipState.connect(id); voiceChat.startListener(); }
        });
        return () => { cloudAccount.disconnect(); friendsState.disconnect(); membershipState.disconnect(); voiceChat.stopListener(); };
    });
    $effect(() => {
        const ready = cloudAccount.ready;
        const { theme, accentTheme, language, animations } = settings.value;
        if (ready) untrack(() => cloudAccount.schedule({ theme, accentTheme, language, animations }));
    });
	$effect(() => {
        const ready = membershipState.ready;
        const preferences = appearanceSnapshot();
        if (ready) untrack(() => membershipState.schedule(preferences));
    });
    import { profiles } from "$lib/stores/profiles.svelte";
	import { appState, gameLogs } from "$lib/stores/app.svelte";
    $effect(() => {
        appState.isGameRunning;
        appState.activeGameDetails?.name;
        appState.activeGameDetails?.version;
        appState.activeGameDetails?.loader;
        settings.value.publishGameActivity;
        settings.value.shareCustomAvatar;
        untrack(() => { if (friendsState.me) void friendsState.refresh(); });
    });
	import { gamingStats } from "$lib/stores/gamingStats.svelte";
	import { activeSkinStore, type CapeType } from "$lib/stores/skin.svelte";
	import { primeAvatar } from "$lib/utils/avatarCache";
	import { primeCutsceneAssets } from "$lib/utils/cutsceneCache";
	import { getFullCapeDataUrl } from "$lib/utils/capeTextures";
	import { createSkinAvatar } from "$lib/utils/textureImage";
	import { crashDoctor } from "$lib/stores/crashDoctor.svelte";
	import { achievements } from "$lib/stores/achievements.svelte";
	import { clientMods } from "$lib/stores/clientMods.svelte";
	import { applyAdaptivePalette } from "$lib/utils/adaptivePalette";
	import { preloadRoute } from "$lib/utils/preloadRoute";
	import TitleBar from "$lib/components/layout/TitleBar.svelte";
	import { platform } from "$lib/mcserver/state.svelte";
	import { appInit, discordSetActivity, discordClearActivity, listenGameExit, listenGameStateChange, listenLaunchStage, listenShieldWarning, listenLauncherLog, listenGameLog, launchLogOpen, launchLogAppendBatch, launchLogClose, crashDoctorDiagnose, clientOverlayClose, authSetAccountCape } from "$lib/api";
	import { optimizerTrimMemory } from "$lib/api/instances";
	import { useTranslation, setActiveLocale } from "$lib/i18n/useTranslation.svelte";
	import { themeStore } from "$lib/stores/theme.svelte";
	import { newsState } from "$lib/stores/news.svelte";
	import { modpackUpdates } from "$lib/stores/modpackUpdates.svelte";
	function hasVisibleModalDialog(): boolean {
		const dialogs = document.querySelectorAll<HTMLElement>('[role="dialog"], [role="alertdialog"], [data-dialog-content]');
		for (const el of dialogs) {
			if (!el.isConnected) continue;
			const style = getComputedStyle(el);
			if (style.display !== "none" && style.visibility !== "hidden" && el.getClientRects().length > 0) {
				return true;
			}
		}
		return false;
	}

	function unlockStalePointerLock() {
		if (typeof document === "undefined" || hasVisibleModalDialog()) return;
		if (document.body?.style.pointerEvents === "none") {
			document.body.style.pointerEvents = "";
		}
		if (document.documentElement?.style.pointerEvents === "none") {
			document.documentElement.style.pointerEvents = "";
		}
		if (document.body?.hasAttribute("data-scroll-locked")) {
			document.body.removeAttribute("data-scroll-locked");
			if (document.body.style.overflow === "hidden") {
				document.body.style.overflow = "";
			}
		}
	}

	onMount(() => {
		primeCutsceneAssets(account.value?.avatarUrl);
		const root = document.documentElement;
		let settleTimer: ReturnType<typeof setTimeout> | undefined;
		let frame = 0;
		let lastWidth = window.innerWidth;
		let lastHeight = window.innerHeight;
		const release = () => {
			root.classList.remove("is-resizing");
			root.style.removeProperty("--lux-repaint-push");
			root.style.removeProperty("--lux-repaint-lift");
		};
		const settle = () => {
			frame = requestAnimationFrame(() => {
				frame = requestAnimationFrame(() => {
					settleTimer = setTimeout(release, 48);
				});
			});
		};
		const onResize = () => {
			const width = window.innerWidth;
			const height = window.innerHeight;
			if (width === lastWidth && height === lastHeight) return;
			lastWidth = width;
			lastHeight = height;
			root.classList.add("is-resizing");
			if (frame) cancelAnimationFrame(frame);
			if (settleTimer) clearTimeout(settleTimer);
			settle();
		};
		window.addEventListener("resize", onResize, { passive: true });
		window.addEventListener("luxmc:force-repaint", onResize);

		let unlockTimer: ReturnType<typeof setTimeout> | undefined;
		const scheduleUnlock = () => {
			if (unlockTimer) clearTimeout(unlockTimer);
			unlockTimer = setTimeout(unlockStalePointerLock, 150);
		};
		const bodyObserver = new MutationObserver(scheduleUnlock);
		if (document.body) {
			bodyObserver.observe(document.body, { attributes: true, attributeFilter: ["style", "data-scroll-locked"] });
		}
		const onEscapeUnlock = (e: KeyboardEvent) => {
			if (e.key === "Escape") scheduleUnlock();
		};
		window.addEventListener("keydown", onEscapeUnlock, true);

		let unlistenResized: (() => void) | undefined;
		let disposedResize = false;
		void import("@tauri-apps/api/window").then(async ({ getCurrentWindow }) => {
			const current = getCurrentWindow();
			let mode = "windowed";
			try { mode = (await current.isMaximized()) ? "maximized" : "windowed"; } catch { return; }
			const unlisten = await current.onResized(async () => {
				let next = mode;
				try { next = (await current.isMaximized()) ? "maximized" : "windowed"; } catch { return; }
				if (next === mode) return;
				mode = next;
				onResize();
			});
			if (disposedResize) unlisten(); else unlistenResized = unlisten;
		}).catch(() => {});
		return () => {
			disposedResize = true;
			unlistenResized?.();
			bodyObserver.disconnect();
			if (unlockTimer) clearTimeout(unlockTimer);
			window.removeEventListener("keydown", onEscapeUnlock, true);
			window.removeEventListener("resize", onResize);
			window.removeEventListener("luxmc:force-repaint", onResize);
			if (frame) cancelAnimationFrame(frame);
			if (settleTimer) clearTimeout(settleTimer);
			release();
		};
	});

	onMount(() => newsState.startAutoRefresh());
	onMount(() => {
		const optOutKey = "luxmc.perfAutoOptOut";
		let storing = false;
		// On Linux WebKitGTK, idle rAF pacing naturally drops below 45fps; never auto-force performanceMode there.
		const onLinux = runtimePlatform.isLinux || (typeof navigator !== "undefined" && /linux/i.test(navigator.userAgent || ""));
		if (onLinux) return;
		try { if ((typeof navigator !== "undefined" && navigator.webdriver) || localStorage.getItem(optOutKey) === "1") return; } catch { return; }
		let frames = 0;
		let windowStart = performance.now();
		let slowWindows = 0;
		let totalWindows = 0;
		let raf = 0;
		const stop = () => {
			if (raf) {
				cancelAnimationFrame(raf);
				raf = 0;
			}
		};
		const sample = (now: number) => {
			if (document.hidden || appState.isGameRunning || settings.value.performanceMode || totalWindows >= 3) {
				raf = 0;
				return;
			}
			raf = requestAnimationFrame(sample);
			frames += 1;
			const elapsed = now - windowStart;
			if (elapsed < 4000) return;
			const fps = (frames * 1000) / elapsed;
			frames = 0;
			windowStart = now;
			if (appState.isLaunching) { slowWindows = 0; return; }
			totalWindows += 1;
			if (fps >= 24) { slowWindows = 0; return; }
			slowWindows += 1;
			if (slowWindows < 2 || storing) return;
			storing = true;
			appState.performanceMode = true;
			settings.patch({ performanceMode: true });
			stop();
		};
		const start = () => {
			if (!raf && !document.hidden && !appState.isGameRunning && !settings.value.performanceMode && totalWindows < 3) {
				frames = 0;
				windowStart = performance.now();
				raf = requestAnimationFrame(sample);
			}
		};
		start();
		const onVisibility = () => {
			if (document.hidden) stop();
			else start();
		};
		document.addEventListener("visibilitychange", onVisibility);
		return () => {
			stop();
			document.removeEventListener("visibilitychange", onVisibility);
			if (settings.value.performanceMode === false) { try { localStorage.setItem(optOutKey, "1"); } catch {} }
		};
	});
	const { t } = useTranslation();
	$effect(() => {
		const lang = settings.value.language;
		if (lang) {
			setActiveLocale(lang);
		}
	});
	let { children }: { children: import("svelte").Snippet } = $props();

	afterNavigate(() => {
		const root = document.querySelector<HTMLElement>("[data-scroll-root]");
		if (root && root.scrollTop > 0) root.scrollTop = 0;
		unlockStalePointerLock();
	});

	let initialized = $state(false);
	let showSplash = $state(true);
	let activePostLoginPrompt = $state<PostLoginPrompt | null>(null);
	let onboardingForced = $state(false);
	let forcedOnboardingQueued = $state(false);
	let onboardingImport: Promise<typeof import("$lib/components/ui/OnboardingModal.svelte")> | null = null;

	function loadOnboarding() {
		onboardingImport ??= import("$lib/components/ui/OnboardingModal.svelte");
		return onboardingImport;
	}

	let javaManagerOpen = $state(false);
	let diagnosticsOpen = $state(false);

	$effect(() => {
		function openOnboarding() {
			if (activePostLoginPrompt && activePostLoginPrompt !== "onboarding") {
				forcedOnboardingQueued = true;
				return;
			}
			onboardingForced = true;
			activePostLoginPrompt = "onboarding";
		}
		function openJavaManager() { javaManagerOpen = true; }
		function openDiagnostics() { diagnosticsOpen = true; }
		window.addEventListener("luxmc:open-onboarding", openOnboarding);
		window.addEventListener("luxmc-open-java-manager", openJavaManager);
		window.addEventListener("luxmc-open-diagnostics", openDiagnostics);
		return () => {
			window.removeEventListener("luxmc:open-onboarding", openOnboarding);
			window.removeEventListener("luxmc-open-java-manager", openJavaManager);
			window.removeEventListener("luxmc-open-diagnostics", openDiagnostics);
		};
	});

	function readLegacyPromptSeen(key: string): boolean {
		try {
			return localStorage.getItem(key) === "1";
		} catch {
			return false;
		}
	}

	function persistPromptSeen(prompt: Exclude<PostLoginPrompt, "onboarding">) {
		try {
			localStorage.setItem(
				prompt === "github-star" ? "luxmc_github_star_prompt_seen_v2" : "luxmc_discord_invite_prompt_seen_v1",
				"1"
			);
		} catch {}
		if (prompt === "github-star" && settings.value.githubStarPromptSeen !== true) {
			settings.patch({ githubStarPromptSeen: true });
		}
		if (prompt === "discord-invite" && settings.value.discordInvitePromptSeen !== true) {
			settings.patch({ discordInvitePromptSeen: true });
		}
	}

	function advancePostLoginPromptQueue(onboardingPending = false) {
		if (activePostLoginPrompt) return;
		if (forcedOnboardingQueued) {
			forcedOnboardingQueued = false;
			onboardingForced = true;
			activePostLoginPrompt = "onboarding";
			return;
		}
		const githubStarSeen =
			settings.value.githubStarPromptSeen === true ||
			readLegacyPromptSeen("luxmc_github_star_prompt_seen_v2");
		const discordInviteSeen =
			settings.value.discordInvitePromptSeen === true ||
			readLegacyPromptSeen("luxmc_discord_invite_prompt_seen_v1");
		if (githubStarSeen && settings.value.githubStarPromptSeen !== true) {
			settings.patch({ githubStarPromptSeen: true });
		}
		if (discordInviteSeen && settings.value.discordInvitePromptSeen !== true) {
			settings.patch({ discordInvitePromptSeen: true });
		}
		activePostLoginPrompt = nextPostLoginPrompt({
			onboardingPending,
			githubStarSeen,
			discordInviteSeen
		});
	}

	function persistOnboardingCompleted() {
		markOnboardingCompleted();
		if (settings.value.onboardingCompleted !== true) settings.patch({ onboardingCompleted: true });
	}

	function finishOnboarding() {
		const wasForced = onboardingForced;
		activePostLoginPrompt = null;
		onboardingForced = false;
		persistOnboardingCompleted();
		if (!wasForced) advancePostLoginPromptQueue();
		else if (forcedOnboardingQueued) advancePostLoginPromptQueue();
	}

	function handleCutsceneComplete() {
		showSplash = false;
		appState.showCutscene = false;
		try {
			const isAutomatedTest =
				import.meta.env.MODE === "browser-test" ||
				(typeof navigator !== "undefined" && Boolean(navigator.webdriver));
			if (isAutomatedTest) return;
			void (async () => {
				if (!document.documentElement.classList.contains("settings-ready")) {
					await Promise.race([
						new Promise((resolve) => document.addEventListener("luxmc-settings-ready", resolve, { once: true })),
						new Promise((resolve) => setTimeout(resolve, 4000))
					]);
				}
				await Promise.allSettled([profiles.refresh(), loadCurrentAccount()]);
				const decision = decideOnboarding({
					completedInStorage: readOnboardingCompleted(),
					completedInSettings: settings.value.onboardingCompleted === true,
					hasAccount: Boolean(account.value?.username || settings.value.activeAccountId),
					hasInstance: profiles.list.length > 0
				});
				if (decision.action === "show") advancePostLoginPromptQueue(true);
				else {
					if (decision.markCompleted) persistOnboardingCompleted();
					advancePostLoginPromptQueue();
				}
			})();
		} catch {}
	}

	function handleGithubStarClose() {
		persistPromptSeen("github-star");
		activePostLoginPrompt = null;
		advancePostLoginPromptQueue();
	}

	function handleDiscordInviteClose() {
		persistPromptSeen("discord-invite");
		activePostLoginPrompt = null;
		advancePostLoginPromptQueue();
	}
	let shieldInfection = $state<{ threats: import("$lib/api/types").ShieldThreat[]; instanceName: string | null } | null>(null);
	function dismissInfectionToCatalog() {
		shieldInfection = null;
		import("$app/navigation").then(({ goto }) => goto("/mods")).catch(() => {});
	}
	let initError = $state("");
    const LUXMC_PRESENCE_IMAGE = "https://luxmc-official-3.sldz.shop/assets/logo.png?v=4.1.8";

    let latestDiscordActivity: Exclude<Parameters<typeof discordSetActivity>[0], string | undefined> | null = null;
    function updateDiscordActivity(activity: Exclude<Parameters<typeof discordSetActivity>[0], string | undefined>) {
        latestDiscordActivity = activity;
        const privateMode = settings.value.hideDiscordDetails || settings.value.streamerMode;
        return discordSetActivity({ ...activity, ...(privateMode ? { details: activity.inGame ? "Jogando Minecraft" : "No Luxmc", state: "Luxmc Launcher", largeText: `Luxmc Launcher v${APP_VERSION}`, largeImage: LUXMC_PRESENCE_IMAGE } : {}), clientId: settings.value.discordClientId || undefined });
    }
	const launcherStartTime = Math.floor(Date.now() / 1000);
	const LAUNCH_STAGE_LABELS: Record<string, string> = $derived(Object.fromEntries(Object.entries(LAUNCH_STAGE_LABEL_KEYS).map(([stage, key]) => [stage, uiText(key)])));

	let logSessionOpen: Promise<number | null> | null = null;
	let logSessionId = $state<number | null>(null);
	let logAppendQueue: Promise<unknown> = Promise.resolve();
    const logBuffer = createLaunchLogBuffer(entries => {
        const target = openLogSession();
        logAppendQueue = logAppendQueue.then(() => target).then(id => {
            if (id !== null) return launchLogAppendBatch(id, entries);
        }).catch(() => {});
    });

	function openLogSession(): Promise<number | null> {
		if (!logSessionOpen) {
			const profileId = appState.launchingProfileId || profiles.activeId || null;
			const profile = profileId ? profiles.list.find((p) => p.id === profileId) : null;
			logSessionOpen = launchLogOpen(profileId, profile?.mcVersion || "unknown")
				.then((id) => {
					logSessionId = id;
					return id;
				})
				.catch(() => null);
		}
		return logSessionOpen;
	}

	function appendLogSession(stream: string, level: string, message: string) {
        void openLogSession();
        logBuffer.append(stream, level, message);
	}

	function closeLogSession(exitCode: number | null, summary: string | null, classification: string | null) {
        logBuffer.flush();
		const pending = logSessionOpen;
		logSessionOpen = null;
		logAppendQueue = logAppendQueue
			.then(() => pending)
			.then((id) => {
				const target = id ?? logSessionId;
				logSessionId = null;
				if (target === null) return;
				return launchLogClose(target, exitCode, summary, classification).catch(() => {});
			})
			.catch(() => {});
	}
	let gameStartTime = $state<number | null>(null);


	onMount(() => {
        const syncHidden=()=>document.documentElement.classList.toggle("launcher-hidden",document.hidden);
        syncHidden();document.addEventListener("visibilitychange",syncHidden);

		const rejectNativeFileNavigation = (e: Event) => {
			const types = (e as DragEvent).dataTransfer?.types;
			if (!types || !Array.from(types).includes("Files")) return;
			e.preventDefault();
		};
		document.addEventListener("dragover", rejectNativeFileNavigation, { passive: false });
		document.addEventListener("drop", rejectNativeFileNavigation, { passive: false });
		return () => {
			document.removeEventListener("visibilitychange",syncHidden);
			document.documentElement.classList.remove("launcher-hidden");
			document.removeEventListener("dragover", rejectNativeFileNavigation);
			document.removeEventListener("drop", rejectNativeFileNavigation);
		};
	});

	onMount(() => {
		themeStore.init();
		void runtimePlatform.refresh();
		void bootstrapSettings().finally(() => {
			document.documentElement.classList.add("settings-ready");
			document.dispatchEvent(new Event("luxmc-settings-ready"));
		});
		void platform.refreshServers();

		const warmRoutes = ["/instances", "/friends", "/mods", "/settings", "/skins", "/hosting/server", "/news", "/screenshots", "/"];
		let warmIndex = 0;
		const warmTimer = setInterval(() => {
			if (!initialized || document.hidden || appState.isLaunching || appState.isGameRunning || appState.isScrolling) return;
			if (warmIndex >= warmRoutes.length) {
				clearInterval(warmTimer);
				return;
			}
			preloadRoute(warmRoutes[warmIndex++], true);
		}, 450);

		const initTimer = setTimeout(() => {
			initialized = true;
		}, 1200);
		const ready = appInit().then((init) => {
			clearTimeout(initTimer);
			initialized = true;
			appState.devMode = init.devMode;
			if (init.tokenWarning) console.warn(init.tokenWarning);
			if (init.account) {
				let savedSkinData: { hasCape?: boolean; capeType?: CapeType; customCapeUrl?: string } | null = null;
				if (typeof window !== "undefined") {
					try {
						const raw = localStorage.getItem("luxmc_active_skin_data");
						if (raw) savedSkinData = JSON.parse(raw);
					} catch {}
				}

				const currentSkin = activeSkinStore.current;
				const savedCapeType = savedSkinData?.capeType ?? currentSkin.capeType;
				const savedHasCape = savedSkinData?.hasCape ?? currentSkin.hasCape;
				const savedCustomCapeUrl = savedSkinData?.customCapeUrl ?? currentSkin.customCapeUrl;

				let capeExplicitlyRemovedFlag = false;
				try {
					capeExplicitlyRemovedFlag = localStorage.getItem(`luxmc_cape_removed:${init.account.id}`) === "1";
				} catch {}
				const explicitlyRemovedCape = capeExplicitlyRemovedFlag || Boolean(savedSkinData && savedSkinData.hasCape === false && savedSkinData.capeType === "none");
				const hasUserChosenCape = Boolean(savedHasCape && savedCapeType && savedCapeType !== "none");
				let capeType: CapeType = "none";
				let hasCape = false;
				let customCapeUrl = "";
				let effectiveCapeUrl: string | null = null;

				if (explicitlyRemovedCape) {
					hasCape = false;
					capeType = "none";
					customCapeUrl = "";
					effectiveCapeUrl = null;
				} else if (hasUserChosenCape && savedCapeType) {
					hasCape = true;
					capeType = savedCapeType;
					customCapeUrl = savedCustomCapeUrl || "";
					effectiveCapeUrl = savedCapeType === "custom"
						? (customCapeUrl || init.account.capeUrl || null)
						: (getFullCapeDataUrl(savedCapeType) || null);
				} else if (init.account.capeUrl) {
					hasCape = true;
					capeType = "custom";
					customCapeUrl = init.account.capeUrl;
					effectiveCapeUrl = init.account.capeUrl;
				}

				const skinModel = init.account.skinVariant?.toLowerCase() === "slim" ? "alex" : "steve";
				const skinUrl = init.account.skinUrl || `https://minotar.net/skin/${init.account.username}`;
				const fallbackAvatarUrl = `https://mc-heads.net/avatar/${init.account.username}/100`;

				const newAcc = {
					id: init.account.id,
					username: init.account.username,
					uuid: init.account.uuid,
					minecraftToken: init.account.accessToken ?? "",
					expiresAt: init.account.expiresAt ? new Date(init.account.expiresAt).getTime() : 0,
					skinUrl: init.account.skinUrl ?? null,
					skinVariant: init.account.skinVariant ?? null,
					capeUrl: effectiveCapeUrl,
					avatarUrl: fallbackAvatarUrl,
				};
				account.value = newAcc;
				void saveCurrentAccount(newAcc);

				activeSkinStore.setSkin({
					id: init.account.uuid,
					name: init.account.username,
					url: `https://mc-heads.net/body/${init.account.username}/300`,
					skinUrl,
					avatarUrl: fallbackAvatarUrl,
					type: skinModel,
					hasCape,
					capeType,
					customCapeUrl
				});

				if (skinUrl) {
					void createSkinAvatar(skinUrl, new AbortController().signal, skinModel)
						.then((avatar) => {
							if (avatar) {
								activeSkinStore.setSkin({ avatarUrl: avatar });
								if (account.value && account.value.id === init.account?.id) {
									const withAvatar = { ...account.value, avatarUrl: avatar };
									account.value = withAvatar;
									void saveCurrentAccount(withAvatar);
								}
							}
						})
						.catch(() => {});
				}
				if (hasUserChosenCape && effectiveCapeUrl && effectiveCapeUrl !== init.account.capeUrl) {
					void authSetAccountCape(init.account.id, effectiveCapeUrl).catch(() => {});
				}
			} else {
				void loadCurrentAccount();
			}
			profiles.list = init.profiles.map((p) => ({
				id: p.id,
				name: p.name,
				icon: p.icon,
				mcVersion: p.mcVersion,
				loader: p.loader as "vanilla" | "fabric" | "forge" | "neoforge" | "quilt",
				loaderVersion: p.loaderVersion ?? undefined,
				javaPath: p.javaPath ?? undefined,
				jvmArgs: p.jvmArgs ?? undefined,
				resolution: p.resolutionW && p.resolutionH ? { width: p.resolutionW, height: p.resolutionH, fullscreen: p.fullscreen } : undefined,
				gameDir: p.gameDir,
				createdAt: new Date(p.createdAt).getTime(),
				updatedAt: new Date(p.updatedAt).getTime(),
				favorite: p.favorite,
				notes: p.notes ?? undefined,
				lastPlayed: p.lastPlayed ? new Date(p.lastPlayed).getTime() : undefined,
				modCount: p.modCount,
				diskUsage: p.diskUsage,
				ramMb: p.ramMb ?? undefined,
				autoOptimize: p.autoOptimize, useVulkan: p.useVulkan, launchCount: p.launchCount,
				useGamemode: p.useGamemode, useMangohud: p.useMangohud,
				forceDedicatedGpu: p.forceDedicatedGpu, useGamescope: p.useGamescope,
				gamescopeWidth: p.gamescopeWidth, gamescopeHeight: p.gamescopeHeight,
				gamescopeFsr: p.gamescopeFsr, forceFullVerification: p.forceFullVerification,
				group: p.instanceGroup ?? undefined,
			}));
			if (init.activeProfileId) {
				profiles.activeId = init.activeProfileId;
			}
			initialized = true;
			if (settings.value.discordRpc !== false) {
				updateDiscordActivity({
					details: "No Menu Principal",
					state: `Luxmc v${APP_VERSION}`,
					largeText: "Luxmc Launcher",
					largeImage: LUXMC_PRESENCE_IMAGE,
					smallImage: "grass",
					smallText: `Luxmc v${APP_VERSION}`,
					startTime: launcherStartTime,
					inGame: false
				}).catch(() => {});
			}
			if (typeof window !== "undefined" && (init.stressTest || window.location.search.includes("test_leak=1"))) {
				showSplash = false;
				appState.showCutscene = false;
				import("$app/navigation").then(({ goto }) => goto("/mods?test_leak=1"));
			}
		}).catch((e) => {
			clearTimeout(initTimer);
			initError = t("app.initFailed", { error: String(e) });
			console.error(initError);
			initialized = true;
		});


		let unlistenGameExit: (() => void) | undefined;
		let unlistenLaunchStage: (() => void) | undefined;
		let unlistenShieldWarning: (() => void) | undefined;
		let disposed = false;
        let unlistenDeepLinks: (() => void) | undefined;
        let linkQueue = Promise.resolve();
        void ready.then(async () => {
            if (disposed) return;
            const stop = await listenDeepLinks(urls => {
                for (const url of urls) {
                    linkQueue = linkQueue.then(async () => {
                        if (disposed) return;
                        showSplash = false;
                        appState.showCutscene = false;
                        await handleDeepLink(url);
                    }).catch(error => { console.error(uiText("ui.24db1db3ac8ca4f5", {arg0: (String(error))})); });
                }
            });
            if (disposed) stop(); else unlistenDeepLinks = stop;
        }).catch(error => { if (!disposed) console.error(uiText("ui.8c50f378892f8d83", {arg0: (String(error))})); });


		const exitPromise = listenGameExit((event) => {
			if (disposed) return;
            if (event.sessionId && appState.activeLaunchSessionId && event.sessionId !== appState.activeLaunchSessionId) return;
            const cleanShutdown = event.success || isCleanGameExit(event.errorMessage);
            if (!cleanShutdown && !appState.wasManuallyTerminated) appState.lastLaunchError = event.errorMessage || `Minecraft encerrou com código ${event.code}. Consulte os logs.`;
            appState.recordGameExit();
			closeLogSession(
				event.code,
				event.errorMessage || uiText("ui.f5b08a1d2113f1f0", {arg0: (event.code)}),
				cleanShutdown ? null : "crash"
			);
			gamingStats.onGameExit();
			const lastProfileId = appState.activeGameDetails?.profileId || profiles.activeId || "";
			appState.isGameRunning = false;
			appState.activeGameDetails = null;

            if (settings.value.launcherActionOnLaunch !== "keep_open" || !cleanShutdown) {
				import("@tauri-apps/api/window").then(({ getCurrentWindow }) => {
					const win = getCurrentWindow();
					win.show().then(() => win.setFocus()).catch(() => {});
				}).catch(() => {});
			}

			const wasManual = cleanShutdown || appState.wasManuallyTerminated || event.code === 143 || event.code === 137 || event.code === 130;
			appState.wasManuallyTerminated = false;

			if (!wasManual && (!event.success || (event.code !== 0 && event.code !== null))) {
				if (lastProfileId) {
					crashDoctor.autoHealCrash(lastProfileId, event.errorMessage).then((healed) => {
						if (!healed) {
							const detail = event.errorMessage ? `\nMotivo: ${event.errorMessage}` : uiText("ui.06066dbe8f939774");
							console.error(uiText("ui.bea5464ab84bc224", {arg0: (event.code), arg1: (detail)}));

							if (settings.value.openLogsOnCrash !== false && settings.value.showLogsOnLaunch !== "never") {
								import("$app/navigation").then(({ goto }) => goto("/logs")).catch(() => {});
							}
						}
					}).catch(() => {
						const detail = event.errorMessage ? `\nMotivo: ${event.errorMessage}` : uiText("ui.06066dbe8f939774");
						console.error(uiText("ui.bea5464ab84bc224", {arg0: (event.code), arg1: (detail)}));

						if (settings.value.openLogsOnCrash !== false && settings.value.showLogsOnLaunch !== "never") {
							import("$app/navigation").then(({ goto }) => goto("/logs")).catch(() => {});
						}
					});
				} else {
					const detail = event.errorMessage ? `\nMotivo: ${event.errorMessage}` : uiText("ui.06066dbe8f939774");
					console.error(uiText("ui.bea5464ab84bc224", {arg0: (event.code), arg1: (detail)}));

					if (settings.value.openLogsOnCrash !== false && settings.value.showLogsOnLaunch !== "never") {
						import("$app/navigation").then(({ goto }) => goto("/logs")).catch(() => {});
					}
				}
			} else {
				achievements.unlock("primeira_noite");
			}
			if (settings.value.discordRpc !== false) {
				updateDiscordActivity({
					details: "No Menu Principal",
					state: `Luxmc v${APP_VERSION}`,
					largeText: "Luxmc Launcher",
					largeImage: LUXMC_PRESENCE_IMAGE,
					smallImage: "grass",
					smallText: `Luxmc v${APP_VERSION}`,
					startTime: launcherStartTime,
					inGame: false
				}).catch(() => {});
			}

			if (settings.value.soundscapesEnabled === true && !appState.performanceMode) {
				startSoundscape("overworld");
			}
		});
		exitPromise.then((unlisten) => {
			if (disposed) { unlisten(); return; }
			unlistenGameExit = unlisten;
		}).catch(() => {});


		let unlistenGameState: (() => void) | undefined;
		const statePromise = listenGameStateChange((event) => {
			if (disposed) return;
			if (settings.value.discordRpc === false) return;
			if (!appState.isGameRunning) return;

			if (!gameStartTime) {
				gameStartTime = Math.floor(Date.now() / 1000);
			}

			const activeDetails = appState.activeGameDetails;
			const pName = activeDetails?.name || "Minecraft";
			const verId = activeDetails?.version || "1.20.1";
			const loader = activeDetails?.loader ? activeDetails.loader.toUpperCase() : "Vanilla";
			const profile = activeDetails?.profileId ? profiles.list.find(p => p.id === activeDetails.profileId) : null;
			const modInfo = profile?.modCount ? ` · ${profile.modCount} mods` : "";

			let details = pName;
			let state = `Minecraft ${verId} · ${loader}${modInfo}`;

			if (event.status === "singleplayer") {
				if (settings.value.hideDiscordDetails) {
					details = "No Modo Singleplayer";
				} else if (event.detail) {
					details = uiText("ui.5a43ed8fe43ef37d", {arg0: (event.detail)});
				} else {
					details = "No Modo Singleplayer";
				}
			} else if (event.status === "multiplayer") {
				if (settings.value.hideDiscordDetails) {
					details = uiText("ui.b198ae036811b7a7");
				} else if (event.detail) {
					details = uiText("ui.ac105870d387335e", {arg0: (event.detail)});
				} else {
					details = uiText("ui.b198ae036811b7a7");
				}
			} else if (event.status === "menu") {
				details = uiText("ui.1f871d9c221034f4");
			}
            if (event.status !== 'menu' && typeof event.playerCount === 'number' && event.playerCount > 0) {
                state += ` · ${uiText(event.playerCount === 1 ? 'presenceDesign.player' : 'presenceDesign.players', { count: event.playerCount })}`;
            }

			const cover = profile?.icon && safeFavouriteIcon(profile.icon) ? profile.icon : null;
			updateDiscordActivity({
				inGame: true,
				details,
				state,
				largeText: `${pName} · ${verId}`,
				largeImage: LUXMC_PRESENCE_IMAGE,
				smallImage: cover ?? "grass",
				smallText: cover ? `${pName} · ${loader}` : `Luxmc · ${loader}`,
				startTime: gameStartTime || launcherStartTime,
				buttons: [
					{ label: uiText("ui.4c8757fab2a21345"), url: "https://luxmc-official-3.sldz.shop" },
					{ label: uiText("discordInvite.officialButton"), url: "https://discord.gg/8EJyMWg59e" }
				]
			}).catch(() => {});
		});
		statePromise.then((unlisten) => {
			if (disposed) { unlisten(); return; }
			unlistenGameState = unlisten;
		}).catch(() => {});

		const stagePromise = listenLaunchStage((stage) => {
			if (disposed || (!appState.isLaunching && !appState.isGameRunning)) return;
			appState.launchStage = stage;
			launchTiming.markStage(stage);
			const label = LAUNCH_STAGE_LABELS[stage];
			if (label) appState.launchStatusText = label;
		});
		stagePromise.then((unlisten) => {
			if (disposed) { unlisten(); return; }
			unlistenLaunchStage = unlisten;
		}).catch(() => {});

		let unlistenOverlayToggle: (() => void) | undefined;
		const overlayPromise = listenOverlayToggle(() => {
			if (disposed) return;
			clientMods.toggleMenu();
		});
		overlayPromise.then((unlisten) => {
			if (disposed) { unlisten(); return; }
			unlistenOverlayToggle = unlisten;
		}).catch(() => {});

		const shieldPromise = listenShieldWarning((result) => {
			if (disposed) return;
			const threats = result.threats ?? [];
			if (threats.length === 0) return;
			if (result.purged) {
				shieldInfection = { threats: threats.slice(0, 6), instanceName: result.instanceName ?? null };
				import("$lib/stores/profiles.svelte").then((module) => module.profiles.refresh()).catch(() => {});
				return;
			}
			const critical = threats.filter((threat) => threat.severity === "critical").length;
			const names = threats.slice(0, 3).map((threat) => threat.fileName).join(", ");
			const extra = threats.length > 3 ? ` +${threats.length - 3}` : "";
			if (critical > 0) {
				console.error(uiText("ui.adac79731be368b6", {arg0: (critical), arg1: (names), arg2: (extra)}));
			} else {
				console.warn(uiText("ui.c2aef1d1f433ee72", {arg0: (threats.length), arg1: (names), arg2: (extra)}));
			}
		});
		shieldPromise.then((unlisten) => {
			if (disposed) { unlisten(); return; }
			unlistenShieldWarning = unlisten;
		}).catch(() => {});


		let unlistenLauncherLog: (() => void) | undefined;
		let unlistenGameLog: (() => void) | undefined;

		const launcherLogPromise = listenLauncherLog((message) => {
			if (disposed) return;
			gameLogs.add("system", message);
			appendLogSession("launcher", "INFO", message);
		});
		launcherLogPromise.then((unlisten) => {
			if (disposed) { unlisten(); return; }
			unlistenLauncherLog = unlisten;
		}).catch(() => {});

		const gameLogPromise = listenGameLog((entry) => {
			if (disposed) return;
			gameLogs.add((entry.stream === "stderr" ? "stderr" : entry.stream === "stdout" ? "stdout" : "game"), entry.message);
			appendLogSession(entry.stream, entry.stream === "stderr" ? "WARN" : "INFO", entry.message);
		});
		gameLogPromise.then((unlisten) => {
			if (disposed) { unlisten(); return; }
			unlistenGameLog = unlisten;
		}).catch(() => {});

		let soundscapeTimer: ReturnType<typeof setTimeout> | undefined;
		if (settings.value.soundscapesEnabled === true && !appState.performanceMode) {
			soundscapeTimer = setTimeout(() => {
				if (!disposed) startSoundscape("overworld");
			}, 1200);
		}

		const rpcHeartbeat = setInterval(() => {
			if (disposed || settings.value.discordRpc === false || (document.hidden && !appState.isGameRunning)) return;
            if (appState.isGameRunning) { if (latestDiscordActivity?.inGame) updateDiscordActivity(latestDiscordActivity).catch(() => {}); return; }
			if (!appState.isGameRunning) {
				const currentPath = page.url.pathname;
				let details = "No Menu Principal";
				let state = `Luxmc v${APP_VERSION}`;
				if (currentPath === "/") {
					details = profiles.active ? `Pronto · ${profiles.active.name}` : "No Menu Principal";
					state = `Luxmc Launcher v${APP_VERSION}`;
				} else if (currentPath === "/instances") {
					details = "Biblioteca de Instâncias";
					state = `${profiles.list.length} instâncias prontas`;
				} else if (currentPath.startsWith("/instances/")) {
					details = profiles.active ? `Configurando ${profiles.active.name}` : "Configurando Instância";
					state = profiles.active ? `${profiles.active.mcVersion} · ${profiles.active.loader.toUpperCase()}` : `Luxmc v${APP_VERSION}`;
				} else if (currentPath === "/mods") {
					details = "Explorando Mods & Modpacks";
					state = "Modrinth & CurseForge";
				} else if (currentPath === "/skins") {
					details = "Estúdio de Skins 3D";
					state = account.value?.username ? `Visual de ${account.value.username}` : "Personalizando visual";
				} else if (currentPath === "/friends") {
					details = voiceChat.active ? `Em call no Luxmc (${voiceChat.participants.length + 1})` : "Amigos & Comunidade";
					state = voiceChat.active ? "Voz & Transmissão" : "Rede Social Luxmc";
				} else if (currentPath.startsWith("/hosting")) {
					details = "Gerenciador de Servidor";
					state = "Hospedagem Luxmc";
				} else if (currentPath === "/settings") {
					details = "Configurações";
					state = `Luxmc v${APP_VERSION}`;
				}
				updateDiscordActivity({
					details,
					state,
					largeText: `Luxmc Launcher v${APP_VERSION}`,
					largeImage: LUXMC_PRESENCE_IMAGE,
					startTime: launcherStartTime,
					inGame: false,
					buttons: [
						{ label: uiText("ui.4c8757fab2a21345"), url: "https://luxmc-official-3.sldz.shop" },
						{ label: uiText("discordInvite.officialButton"), url: "https://discord.gg/8EJyMWg59e" }
					]
				}).catch(() => {});
			}
		}, 25000);

		const stop = startAutoPersist();

		const handleExternalLink = (e: MouseEvent) => {
			const a = (e.target as HTMLElement | null)?.closest("a");
			if (!a) return;
			const href = a.getAttribute("href") || a.href;
			if (href && (href.startsWith("http://") || href.startsWith("https://") || href.startsWith("mailto:"))) {
				e.preventDefault();
				e.stopPropagation();
				import("@tauri-apps/plugin-opener").then(({ openUrl }) => openUrl(href)).catch(() => {});
			}
		};
		window.addEventListener("click", handleExternalLink, { capture: true });
		
		return () => {
			disposed = true;
			clearTimeout(initTimer);
			window.removeEventListener("click", handleExternalLink, { capture: true });
			stop();
			clearInterval(rpcHeartbeat);
			clearInterval(warmTimer);
			if (unlistenGameExit) unlistenGameExit();
			if (unlistenGameState) unlistenGameState();
            unlistenDeepLinks?.();
			if (unlistenLaunchStage) unlistenLaunchStage();
			if (unlistenLauncherLog) unlistenLauncherLog();
			if (unlistenGameLog) unlistenGameLog();
			if (unlistenShieldWarning) unlistenShieldWarning();
			if (unlistenOverlayToggle) unlistenOverlayToggle();
			if (soundscapeTimer) clearTimeout(soundscapeTimer);
			stopSoundscape();
			destroyAudio();
			gamingStats.destroy();
		};
	});

	$effect(() => {
		if (settings.value.discordRpc === false) {
			discordClearActivity().catch(() => {});
		}
	});

	let paletteDebounce: ReturnType<typeof setTimeout> | null = null;
	$effect(() => {
		const bannerOrIcon = profiles.active?.banner || profiles.active?.icon;
		if (paletteDebounce) clearTimeout(paletteDebounce);
		paletteDebounce = setTimeout(() => {
			applyAdaptivePalette(bannerOrIcon ?? null);
		}, 300);
		return () => {
			if (paletteDebounce) clearTimeout(paletteDebounce);
		};
	});

	$effect(() => {
		if (appState.isGameRunning) {
			if (!gameStartTime) {
				gameStartTime = Math.floor(Date.now() / 1000);
			}
			stopSoundscape();
			if (rpcTimeout) {
				clearTimeout(rpcTimeout);
				rpcTimeout = null;
			}
		} else {
			gameStartTime = null;
		}
	});

	let rpcTimeout: ReturnType<typeof setTimeout> | null = null;
	$effect(() => {
		const currentPath = page.url.pathname;
		if (settings.value.discordRpc === false) return;
		if (appState.isGameRunning) return;

		if (rpcTimeout) clearTimeout(rpcTimeout);
		rpcTimeout = setTimeout(() => {
			if (appState.isGameRunning) return;
			let details = "No Menu Principal";
			let state = `Luxmc v${APP_VERSION}`;

			if (currentPath === "/") {
				details = profiles.active ? `Pronto · ${profiles.active.name}` : "No Menu Principal";
				state = `Luxmc Launcher v${APP_VERSION}`;
			} else if (currentPath === "/instances") {
				details = "Biblioteca de Instâncias";
				state = `${profiles.list.length} instâncias prontas`;
			} else if (currentPath.startsWith("/instances/")) {
				details = profiles.active ? `Configurando ${profiles.active.name}` : "Configurando Instância";
				state = profiles.active ? `${profiles.active.mcVersion} · ${profiles.active.loader.toUpperCase()}` : `Luxmc v${APP_VERSION}`;
			} else if (currentPath === "/mods") {
				details = "Explorando Mods & Modpacks";
				state = "Modrinth & CurseForge";
			} else if (currentPath === "/skins") {
				details = "Estúdio de Skins 3D";
				state = account.value?.username ? `Visual de ${account.value.username}` : "Personalizando visual";
			} else if (currentPath === "/screenshots") {
				details = "Galeria de Capturas";
				state = "Visualizando Screenshots";
			} else if (currentPath === "/logs" || currentPath === "/logs-history") {
				details = "Analisando Logs";
				state = `Luxmc v${APP_VERSION}`;
			} else if (currentPath === "/friends") {
				details = voiceChat.active ? `Em call no Luxmc (${voiceChat.participants.length + 1})` : "Amigos & Comunidade";
				state = voiceChat.active ? "Voz & Transmissão" : "Rede Social Luxmc";
			} else if (currentPath.startsWith("/hosting")) {
				details = "Gerenciador de Servidor";
				state = "Hospedagem Luxmc";
			} else if (currentPath === "/settings") {
				details = "Configurações";
				state = `Luxmc v${APP_VERSION}`;
			}

			updateDiscordActivity({
				details,
				state,
				largeText: `Luxmc Launcher v${APP_VERSION}`,
				largeImage: LUXMC_PRESENCE_IMAGE,
				startTime: launcherStartTime,
				inGame: false,
				buttons: [
					{ label: uiText("ui.4c8757fab2a21345"), url: "https://luxmc-official-3.sldz.shop" },
					{ label: uiText("discordInvite.officialButton"), url: "https://discord.gg/8EJyMWg59e" }
				]
			}).catch(() => {});
		}, 300);

		return () => {
			if (rpcTimeout) {
				clearTimeout(rpcTimeout);
				rpcTimeout = null;
			}
		};
	});

    $effect(() => {
        if (settings.value.closeToTray !== false || !appState.isGameRunning || settings.value.closeWarningOnGameRunning === false) return;
        let disposed = false;
        let pending = false;
        let unlisten: (() => void) | undefined;
        void import("@tauri-apps/api/window").then(async ({ getCurrentWindow }) => {
            if (disposed) return;
            const win = getCurrentWindow();
            const stop = await win.onCloseRequested(async (event) => {
                if (disposed) return;
                event.preventDefault();
                if (pending) return;
                pending = true;
                try {
                    const { confirm } = await import("@tauri-apps/plugin-dialog");
                    const approved = await confirm(uiText("ui.4e6287c3236d699f"), { title: uiText("ui.70a97095ffaef2d3"), kind: "warning", okLabel: uiText("statusBanner.dismiss"), cancelLabel: uiText("common.cancel") });
                    if (approved && !disposed) await win.destroy();
                } catch {
                    console.error(uiText("ui.f4c1d1717580b3b5"));
                } finally { pending = false; }
            });
            if (disposed) stop(); else unlisten = stop;
        }).catch(() => {});
        return () => { disposed = true; unlisten?.(); };
    });


	let seasonalNow = $state(Date.now());
	$effect(() => {
		if (settings.value.seasonalThemeMode !== "auto") return;
		seasonalNow = Date.now();
		const timer = setInterval(() => { seasonalNow = Date.now(); }, 15 * 60 * 1000);
		return () => clearInterval(timer);
	});
	const activeSeason = $derived(resolveSeasonalTheme(settings.value.seasonalThemeMode ?? "off", new Date(seasonalNow)));

	const isLinuxPlatform = $derived(
		runtimePlatform.isLinux || (typeof navigator !== "undefined" && /linux/i.test(navigator.userAgent || ""))
	);
	$effect(() => {
        const root = document.documentElement;
        root.style.setProperty("--interface-opacity", String(interfaceOpacityRatio(settings.value.interfaceOpacity)));
        root.style.setProperty("--wallpaper-dim", String(Math.max(0, Math.min(0.85, (settings.value.wallpaperDim ?? 35) / 100))));
        root.classList.toggle("density-compact", settings.value.density === "compact");
        root.classList.toggle("density-spacious", settings.value.density === "spacious");
        root.classList.toggle("platform-linux", isLinuxPlatform);
        const disableBlur = settings.value.blur === false || appState.performanceMode || appState.isLaunching || appState.isGameRunning;
        root.classList.toggle("resource-busy", appState.isLaunching || appState.isGameRunning);
        const disableAnim = settings.value.animations === false || appState.performanceMode || appState.isGameRunning;
        document.documentElement.classList.toggle("no-blur", disableBlur);
        document.documentElement.classList.toggle("no-anim", disableAnim);
        root.classList.toggle("no-ui-motion", settings.value.animations === false);
        root.classList.toggle("force-ui-motion", settings.value.respectReducedMotion === false);
        document.documentElement.classList.toggle("efficient-wallpaper", themeStore.background === "custom" && themeStore.customWallpaperType === "video" && settings.value.animatedWallpaperBlur !== true);
        return () => {
            document.documentElement.classList.remove("no-blur");
            document.documentElement.classList.remove("no-anim");
            root.classList.remove("no-ui-motion", "force-ui-motion", "resource-busy", "platform-linux");
            document.documentElement.classList.remove("efficient-wallpaper");
        };
    });

	$effect(() => {
		const launching = appState.isLaunching;
		const running = appState.isGameRunning;
		const sessionId = logSessionId;
		if (launching || running || sessionId === null) return;
		const timer = setTimeout(() => {
			if (appState.isLaunching || appState.isGameRunning) return;
			closeLogSession(null, uiText("ui.1b474beb54bc0e45"), null);
		}, 2000);
		return () => clearTimeout(timer);
	});


	$effect(() => {
		if (!account.value?.username) return;
		primeCutsceneAssets(activeSkinStore.current.avatarUrl || account.value?.avatarUrl);
		void primeAvatar(activeSkinStore.current.avatarUrl || account.value?.avatarUrl);
	});
</script>

<TitleBar />

<ErrorBoundary>
{#if showSplash || appState.showCutscene}
	<Cutscene
		ready={initialized}
		greeting={account.value?.username ?? ""}
		avatarUrl={account.value?.username ? (activeSkinStore.current.avatarUrl || account.value?.avatarUrl || (account.value?.uuid ? `https://mc-heads.net/avatar/${account.value.uuid}/112` : "")) : ""}
		onComplete={handleCutsceneComplete}
	/>
{:else if !initialized}
	<div class="lux-window-frame flex w-full items-center justify-center bg-bg-overlay/70" in:fade={{ easing: quintOut, duration: 220 }}>
		<div class="flex flex-col items-center gap-4">
			<div class="h-10 w-10 border-4 border-t-brand-400 border-fg/10 rounded-full animate-spin"></div>
			<p class="text-sm font-medium text-fg shadow-black drop-shadow-md">{t("app.loading")}</p>
		</div>
	</div>
{:else if !account.value}
	<div use:pageMotion={page.url.pathname} class="lux-window-frame relative isolate flex w-full items-center justify-center bg-bg/90" in:fade={{ easing: quintOut, duration: 220 }}>
        <ShaderScenery background scene="forest" enabled={settings.value.animations !== false && !appState.performanceMode && !appState.isLaunching && !appState.isGameRunning} />
		{@render children?.()}
	</div>
{:else}
	<div class="lux-window-frame flex min-h-0 w-full overflow-hidden bg-[rgb(var(--bg-frame))]">
		<Sidebar notificationCount={0} />
		<div class="lux-recessed-viewport relative z-10 flex h-full min-h-0 min-w-0 flex-1 flex-col overflow-hidden rounded-tl-2xl border-t border-l border-fg/[0.08] bg-[rgb(var(--bg-canvas))]">
			<div class="pointer-events-none absolute inset-0 z-0 overflow-hidden transition-colors duration-300" style={themeStore.currentBackgroundStyle}>
				{#if themeStore.background === "custom" && themeStore.customWallpaperUrl}
					{#if themeStore.customWallpaperType === "video"}
						<VideoWallpaper src={themeStore.customWallpaperUrl} />
					{:else}
						<img loading="lazy" decoding="async"
							src={resolveWallpaperImageUrl(themeStore.customWallpaperUrl)}
							alt={uiText("ui.1eed2949652b3b0e")}
							class="pointer-events-none absolute inset-0 h-full w-full object-cover"
						/>
					{/if}
					<div class="pointer-events-none absolute inset-0" style={themeStore.theme === "light" ? "background: rgb(var(--bg) / max(.5, var(--wallpaper-dim, .35)));" : "background: rgb(var(--shadow-color) / var(--wallpaper-dim, .35));"}></div>
				{/if}
				{#if themeStore.theme !== "light" && settings.value.animations !== false && settings.value.animatedNativeWallpaper !== false && !appState.performanceMode && !appState.isLaunching && !appState.isGameRunning && (themeStore.background !== "custom" || !themeStore.customWallpaperUrl)}
					<div class="lux-wallpaper-motion lux-wp-{themeStore.background}" aria-hidden="true">
						<span class="lux-wp-orb lux-wp-orb-a"></span>
						<span class="lux-wp-orb lux-wp-orb-b"></span>
						<span class="lux-wp-orb lux-wp-orb-c"></span>
					</div>
					{#if settings.value.liveWallpaper === true}
						<LiveWallpaper />
					{/if}
				{/if}
				{#if activeSeason && !appState.performanceMode && !appState.isLaunching && !appState.isGameRunning}
					<SeasonalAmbience season={activeSeason} veilOnly={themeStore.background === "custom" && Boolean(themeStore.customWallpaperUrl) && themeStore.customWallpaperType === "video"} />
				{/if}
			</div>
			{#if initError}<p role="alert" class="relative z-20 mx-6 mt-4 rounded-xl border border-danger/35 bg-danger/10 px-4 py-3 text-sm text-danger">{initError}</p>{/if}
			{#if initError}<p role="alert" class="relative z-20 mx-6 mt-4 rounded-xl border border-danger/35 bg-danger/10 px-4 py-3 text-sm text-danger">{initError}</p>{/if}
			<main use:scrollActivity data-scroll-root data-refined-ui={page.url.pathname !== '/skins'} class="lux-content-surface relative z-10 min-h-0 flex-1 overflow-x-hidden overflow-y-auto {page.url.pathname === "/" || page.url.pathname.startsWith("/instances/") ? "p-0" : "px-6 py-6"} custom-scrollbar custom-scrollbar-root">
				{#key page.url.pathname}
					<div use:pageMotion={page.url.pathname} data-page-route={page.url.pathname} class="[contain:layout_style] mx-auto {page.url.pathname === "/" || page.url.pathname.startsWith("/instances/") ? "" : "max-w-[1600px]"} min-h-full flex flex-col w-full">
						{@render children?.()}
					</div>
				{/key}
			</main>
		</div>
	</div>
{/if}
<UpdateModal />
<WhatsNewModal />
<LaunchSessionStatus />
<PlanRequiredModal />
{#if shieldInfection}
	<div class="fixed inset-0 z-[160] flex items-center justify-center bg-black/85 p-6 backdrop-blur-md" role="alertdialog" aria-modal="true" aria-label={uiText("ui.7ce1252e5213d251")}>
		<div class="w-full max-w-lg rounded-lg border border-red-500/40 bg-bg-elevated p-8 text-center shadow-2xl">
			<div class="mx-auto flex h-16 w-16 items-center justify-center rounded-md border border-red-500/40 bg-red-500/20">
				<ShieldAlert class="h-8 w-8 text-red-400" />
			</div>
			<h2 class="mt-4 text-xl font-black text-red-100">{uiText("ui.7ce1252e5213d251")}</h2>
			<p class="mt-2 text-sm leading-relaxed text-red-200/90">{uiText("ui.af287dc454f68b57", {arg0: shieldInfection.instanceName ?? uiText("ui.dca9c88d7ff49ac9")})}</p>
			<ul class="mt-4 max-h-40 space-y-1.5 overflow-y-auto text-left">
				{#each shieldInfection.threats as threat}
					<li class="rounded-sm border border-red-500/20 bg-red-500/10 px-3 py-2 text-[11px] text-red-200/90"><span class="font-bold break-all">{threat.fileName}</span> — {threat.threatType}</li>
				{/each}
			</ul>
			<p class="mt-3 text-[11px] leading-relaxed text-red-300/80">{uiText("ui.f0500719756fc632")}</p>
			<div class="mt-6 flex flex-wrap items-center justify-center gap-3">
				<button type="button" class="lux-press min-h-[42px] cursor-pointer rounded-[11px] border border-danger/50 bg-danger/25 px-5 text-sm font-bold text-fg transition-colors duration-[120ms] hover:bg-danger/35" onclick={dismissInfectionToCatalog}>{uiText("ui.88e27f9304a23fbf")}</button>
				<button type="button" class="cursor-pointer rounded-sm border border-border px-5 py-2.5 text-sm font-semibold text-fg-muted transition hover:text-fg" onclick={() => shieldInfection = null}>{uiText("ui.5ad3dbd1242a4cea")}</button>
			</div>
		</div>
	</div>
{/if}
<CrashDoctorModal />
{#if javaManagerOpen}<JavaManagerModal open={javaManagerOpen} onClose={() => (javaManagerOpen = false)} />{/if}
<EnvironmentDiagnostics open={diagnosticsOpen} onClose={() => (diagnosticsOpen = false)} />
<MiniPlayer />
<ClientOverlayModal />
{#if appState.showProfileModal}
    <ProfileModal onClose={() => (appState.showProfileModal = false)} />
{/if}
<SettingsModal />
{#if activePostLoginPrompt === "onboarding"}
	{#await loadOnboarding()}
		<div class="fixed inset-0 z-40 grid place-items-center bg-bg-overlay/70 text-sm text-fg-muted" role="status">Preparando configuração inicial…</div>
	{:then onboarding}
		<onboarding.default onComplete={finishOnboarding} force={onboardingForced} />
	{:catch}
		<div class="fixed inset-0 z-40 grid place-items-center bg-bg-overlay/80 p-6" role="alert">
			<div class="rounded-2xl border border-fg/10 bg-bg-elevated p-6 text-sm text-fg">Não foi possível abrir a configuração inicial. <button type="button" class="ml-2 font-bold text-brand-300" onclick={finishOnboarding}>Continuar</button></div>
		</div>
	{/await}
{/if}
<DiscordInviteModal open={activePostLoginPrompt === "discord-invite"} onClose={handleDiscordInviteClose} />
<GithubStarModal open={activePostLoginPrompt === "github-star"} onClose={handleGithubStarClose} />

{#if publicProfile.open || publicProfileLoaded}
    {#await loadPublicProfile()}
        {#if publicProfile.open}<div role="status" class="fixed right-5 top-12 z-[100] flex items-center gap-4 rounded-sm border border-border bg-bg-elevated p-4 text-sm text-fg">{uiText('performance.profileLoading')}<button type="button" onclick={()=>publicProfile.close()}>{uiText('performance.close')}</button></div>{/if}
    {:then module}
        <module.default />
    {:catch}
        {#if publicProfile.open}<div role="alert" class="fixed right-5 top-12 z-[100] flex items-center gap-4 rounded-sm border border-border bg-bg-elevated p-4 text-sm text-fg">{uiText('performance.profileFailed')}<button type="button" onclick={()=>publicProfile.close()}>{uiText('performance.close')}</button></div>{/if}
    {/await}
{/if}
<VoiceCallBanner />
<InstanceDropImport />

</ErrorBoundary>

<ModpackUpdateStatus />
<RoomPreparationStatus />

