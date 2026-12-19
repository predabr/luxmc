<script lang="ts">
import { membershipState } from '$lib/stores/membership.svelte';
import { isAnimatedImage, isGifFile } from '$lib/utils/animatedImage';
import { planPrompt } from '$lib/stores/planPrompt.svelte';
import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
    import { button as launcherButton } from "$lib/components/ui/button";
	import { backOut, quintOut } from "svelte/easing";
    import { Cpu, ImagePlus, X, LoaderCircle } from "lucide-svelte";
    import { loadFolderImages, saveFolderImage, prepareFolderImage } from "$lib/utils/folderImages";
    import LuxAccountForm from "$lib/components/profile/LuxAccountForm.svelte";
    import { appState } from "$lib/stores/app.svelte";
    import { settings } from "$lib/stores/settings.svelte";
	import { fade, slide, fly } from "svelte/transition";
	import { flip } from "svelte/animate";
	import { onMount } from "svelte";
	import { listenDownloadProgress } from "$lib/api/events";
	import { getSystemSpecs } from "$lib/api";
	import { goto } from "$app/navigation";
	import { preloadRoute } from "$lib/utils/preloadRoute";
	import {
		Play,
		Plus,
		Users,
		ArrowRight,
		Loader2,
		Lock,
		ExternalLink,
		CheckCircle2,
		FolderOpen,
		Search,
		Trash2,
		User,
		MoreVertical,
		Settings,
		Sparkles,
		Layers,
		ArrowLeft,
		ChevronRight,
		ChevronDown,
		FolderPlus,
		SlidersHorizontal,
		Filter,
		ArrowUpDown,
		Home,
		Square,
		Star,
		Server,
		Package,
		Terminal
	} from "lucide-svelte";
	import { getIconSrc } from "$lib/utils/icons";
	import GlassSelect from "$lib/components/ui/GlassSelect.svelte";
	import MicrosoftLogo from "$lib/components/ui/MicrosoftLogo.svelte";
	import RightSidebar from "$lib/components/layout/RightSidebar.svelte";
	import CreateInstanceModal from "$lib/components/instances/CreateInstanceModal.svelte";
    import Modal from '$lib/components/ui/Modal.svelte';
    let deletingFolder = $state('');
    let deletingFolderBusy = $state(false);
    let deletingFolderError = $state('');
    let deletingInstance = $state<Profile | null>(null);
    let deletingInstanceBusy = $state(false);
    let deletingInstanceError = $state('');
	import { account, saveCurrentAccount, loadCurrentAccount } from "$lib/stores/account.svelte";
	import { profiles, type Profile } from "$lib/stores/profiles.svelte";
	import { activeSkinStore } from "$lib/stores/skin.svelte";
	import { gamingStats } from "$lib/stores/gamingStats.svelte";
	import { getFullCapeDataUrl } from "$lib/utils/capeTextures";
	import { createSkinAvatar } from "$lib/utils/textureImage";
	import { toast } from "$lib/stores/toasts.svelte";
	import { playClick, playSuccess } from "$lib/utils/sounds";
	import {
		authDevLogin,
		authLogin,
		authGetClientId,
		authSetClientId,
		launchGame,
		stopGame,
		discordSetActivity,
		instancesOpenFolder,
        profilesUpdate,
        profilesDelete,
		versionsListWithRetry,
		api,
		optimizerInstallPerfPack
	} from "$lib/api";
	import { handlePostLaunchActions } from "$lib/utils/launcherLifecycle";
	import { lastSeenLabel } from "$lib/utils/lastSeen";
	import { useTranslation } from "$lib/i18n/useTranslation.svelte";
	import { openUrl } from "@tauri-apps/plugin-opener";

	const { t } = useTranslation();

	let loginTab = $state<"microsoft" | "luxmc">("microsoft");
	let isLoggingIn = $state(false);
	let isLoggingInMicrosoft = $state(false);
	let showMsClientIdModal = $state(false);
	let msClientIdInput = $state("");
	let isSavingClientId = $state(false);
	let appVersion = $state("");

	let searchQuery = $state("");
	let homeSearchInput = $state<HTMLInputElement | null>(null);

	function handleHomeKeydown(event: KeyboardEvent) {
		if (!account.value) return;
		if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "f") {
			if (!homeSearchInput) return;
			event.preventDefault();
			homeSearchInput.focus();
		} else if (event.key === "Escape" && homeSearchInput && document.activeElement === homeSearchInput) {
			searchQuery = "";
			homeSearchInput.blur();
		}
	}

	async function toggleHomeFavorite(inst: Profile) {
		const nextFav = !inst.favorite;
		profiles.update(inst.id, { favorite: nextFav });
		void api.invoke("profiles_update", { input: { id: inst.id, favorite: nextFav } }).catch(() => {});
	}
	let selectedGroup = $state<string | null>(null);
	let favoritesOnly = $state(false);
	let jumpCollapsed = $state(typeof localStorage !== "undefined" && localStorage.getItem("luxmc_home_jump_collapsed") === "1");
	function toggleJumpCollapsed() {
		jumpCollapsed = !jumpCollapsed;
		try { localStorage.setItem("luxmc_home_jump_collapsed", jumpCollapsed ? "1" : "0"); } catch {}
	}
	let sortBy = $state<"lastPlayed" | "name" | "version">("lastPlayed");
	let isLaunching = $derived(appState.isLaunching);
	let launchingProfileId = $derived(appState.launchingProfileId);
	let launchStatusText = $derived(appState.launchStatusText);
	let activeContextMenuId = $state<string | null>(null);

	let showCreateModal = $state(false);
	let availableVersions = $state<Array<{ id: string; versionType: string; releaseTime: string }>>([]);
	let versionsLoading = $state(false);
	let versionsError = $state("");
	let systemRamMb = $state(8192);

	onMount(() => {
		void getSystemSpecs()
			.then((specs) => {
				if (specs?.totalRamMb && specs.totalRamMb > 0) systemRamMb = specs.totalRamMb;
			})
			.catch(() => {});
	});

	let customGroups = $state<string[]>([]);
    let folderImages = $state<Record<string, string>>({});
    let folderImageInput = $state<HTMLInputElement | null>(null);
    let folderImageTarget = $state<string | null>(null);
    let folderImageBusy = $state(false);
    function folderImage(name: string): string { const image = Object.hasOwn(folderImages, name) ? folderImages[name] : ''; return !membershipState.paid && isAnimatedImage(image) ? '' : image; }
    function chooseFolderImage(name: string) {
        if (folderImageBusy) return;
        folderImageTarget = name;
        folderImageInput?.click();
    }
    async function uploadFolderImage(event: Event) {
        const input = event.currentTarget as HTMLInputElement;
        const file = input.files?.[0];
        const folder = folderImageTarget;
        input.value = '';
        if (!file || folder === null || folderImageBusy) return;
        folderImageBusy = true;
        try {
            if (await isGifFile(file) && !membershipState.paid) {
                if (!membershipState.ready || membershipState.error) { toast(uiText('planPrompt.checkPlan'), 'warning'); void membershipState.refresh(); return; }
                planPrompt.open(uiText('planPrompt.folderGif')); return;
            }
            const image = await prepareFolderImage(file);
            try { folderImages = saveFolderImage(folderImages, folder, image); }
            catch { toast(uiText('library.imageStorageError'), 'error'); return; }
        } catch (error) { toast(uiText(error instanceof Error && error.message === 'limit' ? 'library.imageLimit' : 'library.imageInvalid'), 'error'); }
        finally { folderImageBusy = false; }
    }
    function removeFolderImage(name: string) {
        try { folderImages = saveFolderImage(folderImages, name, null);  }
        catch { toast(uiText('library.imageStorageError'), 'error'); }
    }
	let showNewGroupPrompt = $state(false);
	let newGroupName = $state("");
    let groupHover = $state<string | null>(null);
    let movingProfile = $state<string | null>(null);
    const libraryGroups = $derived(customGroups);
    const visibleFolders = $derived(selectedGroup === null ? libraryGroups.filter(name => !searchQuery || name.toLowerCase().includes(searchQuery.toLowerCase())) : []);
    function groupMembers(group: string) {
        return profiles.list.filter(profile => profile.group === group);
    }
    async function moveToGroup(profileId: string, group: string) {
        if (movingProfile || !profiles.list.some(profile => profile.id === profileId) || (group !== '' && !libraryGroups.includes(group))) return;
        movingProfile = profileId;
        try { await profilesUpdate({id: profileId, instanceGroup: group}); profiles.update(profileId, {group}); }
        catch (cause) { toast(String(cause), 'error'); }
        finally { movingProfile = null; groupHover = null; }
    }
    function dropIntoGroup(event: DragEvent, group: string) {
        event.preventDefault();
        const id = event.dataTransfer?.getData('application/x-luxmc-instance');
        if (id) void moveToGroup(id, group);
    }

	const tilePalette = $derived([
		{ bg: "bg-bg-subtle border border-fg/[0.08]", text: uiText("ui.6beab8bced7f50bb") },
		{ bg: "bg-bg-subtle border border-fg/[0.07]", text: uiText("ui.6beab8bced7f50bb") },
		{ bg: "bg-bg-subtle border border-fg/[0.08]", text: uiText("ui.6beab8bced7f50bb") },
		{ bg: "bg-bg-subtle border border-fg/[0.06]", text: uiText("ui.6beab8bced7f50bb") },
		{ bg: "bg-bg-subtle border border-fg/[0.07]", text: uiText("ui.6beab8bced7f50bb") },
		{ bg: "bg-bg-subtle border border-fg/[0.08]", text: uiText("ui.6beab8bced7f50bb") },
		{ bg: "bg-bg-subtle border border-fg/[0.07]", text: uiText("ui.6beab8bced7f50bb") },
		{ bg: "bg-bg-subtle border border-fg/[0.06]", text: uiText("ui.6beab8bced7f50bb") }
	]);

	function getInstanceTileColor(id: string): { bg: string; text: string } {
		let hash = 0;
		for (let i = 0; i < id.length; i++) hash = id.charCodeAt(i) + ((hash << 5) - hash);
		return tilePalette[Math.abs(hash) % tilePalette.length];
	}

    $effect(() => {
        if (!isLaunching) return;
        let disposed = false;
        let unsubscribe: (() => void) | undefined;
        void listenDownloadProgress(progress => {
            if (disposed) return;
            const labels: Record<string, string> = { assets: uiText("download.phaseAssets"), libraries: uiText("ui.6de2d03fd96e5b9b"), client: uiText("ui.595883002f54bbf0"), java: uiText("ui.6839bd679d968a68"), done: uiText("ui.62ccae77aeae6db8") };
            const label = labels[progress.phase] || uiText("ui.29e59575e38eaf03");
            const percent = progress.total > 0 ? Math.min(100, Math.round(progress.completed / progress.total * 100)) : 0;
            appState.launchStatusText = `${label} · ${percent}%`;
        }).then(unlisten => { if (disposed) unlisten(); else unsubscribe = unlisten; }).catch(() => {});
        return () => { disposed = true; unsubscribe?.(); };
    });

	onMount(() => {
        try {
            const folders = localStorage.getItem('luxmc_library_folders_v2');
            const saved = JSON.parse(folders ?? localStorage.getItem('luxmc_library_groups') ?? '[]');
            if (Array.isArray(saved)) customGroups = [...new Set(saved.filter((value): value is string => typeof value === 'string' && value.trim().length > 0 && value.length <= 64 && (folders !== null || !['Vanilla', 'Modded'].includes(value))))];
            localStorage.setItem('luxmc_library_folders_v2', JSON.stringify(customGroups));
            folderImages = loadFolderImages(customGroups);
        } catch {}

		if (!account.value) {
			void loadCurrentAccount();
		}

		if (!appVersion) {
			import("@tauri-apps/api/app").then(({ getVersion }) => getVersion()).then(v => { appVersion = v; }).catch(() => {});
		}

		loadVersions();

		const handleClickOutside = () => {
			activeContextMenuId = null;
		};
		window.addEventListener("click", handleClickOutside);
		const refreshVersions = () => { if (!document.hidden) void loadVersions(); };
        const timer = setInterval(refreshVersions, 60000);
        window.addEventListener("focus", refreshVersions);
        return () => { window.removeEventListener("click", handleClickOutside); window.removeEventListener("focus", refreshVersions); clearInterval(timer); };
	});

	async function loadVersions() {
		try {
			const cached = localStorage.getItem("luxmc_cached_versions");
			if (cached) {
				const parsed = JSON.parse(cached);
				if (parsed?.versions?.length > 0) availableVersions = parsed.versions;
			}
		} catch {}
		versionsLoading = availableVersions.length === 0;
		versionsError = "";
		try {
			const response = await versionsListWithRetry();
			availableVersions = response.versions;
			const payload = JSON.stringify(response);
			setTimeout(() => {
				try { localStorage.setItem("luxmc_cached_versions", payload); } catch {}
			}, 0);
		} catch (error) {
			versionsError = String(error);
		} finally {
			versionsLoading = false;
		}
	}

	function retryVersions() {
		void loadVersions();
	}

	async function handleMicrosoftLogin() {
		if (isLoggingIn || isLoggingInMicrosoft) return;
		isLoggingInMicrosoft = true;
		try {
			const existingId = await authGetClientId().catch(() => "");
			if (!existingId || existingId === "00000000-0000-0000-0000-000000000000") {
				await authSetClientId("9750ebbe-21e9-4a4d-b808-f451a3e0af7f").catch(() => null);
			}
			await startMsLogin();
		} catch (e) {
			toast(String(e), "error");
		} finally {
			isLoggingInMicrosoft = false;
		}
	}

	async function startMsLogin() {
		isLoggingInMicrosoft = true;
		try {
			const acc = await authLogin();
			const skinModel = acc.skinVariant?.toLowerCase() === "slim" ? "alex" : "steve";
			const skinUrl = acc.skinUrl || `https://minotar.net/skin/${acc.username}`;
			const initialAvatar = `https://mc-heads.net/avatar/${acc.username}/100`;

			const newAcc = {
				id: acc.id,
				username: acc.username,
				uuid: acc.uuid,
				minecraftToken: acc.accessToken || "",
				expiresAt: acc.expiresAt ? (acc.expiresAt < 1e11 ? acc.expiresAt * 1000 : acc.expiresAt) : 0,
				skinUrl: acc.skinUrl || null,
				skinVariant: acc.skinVariant || "classic",
				capeUrl: acc.capeUrl || null,
				avatarUrl: initialAvatar
			};

			void saveCurrentAccount(newAcc);
			activeSkinStore.setSkin({
				id: newAcc.uuid,
				name: newAcc.username,
				url: `https://mc-heads.net/body/${newAcc.username}/300`,
				skinUrl,
				avatarUrl: initialAvatar,
				type: skinModel,
				hasCape: Boolean(newAcc.capeUrl),
				capeType: newAcc.capeUrl ? "custom" : "none",
				customCapeUrl: newAcc.capeUrl || ""
			});

			if (skinUrl) {
				void createSkinAvatar(skinUrl, new AbortController().signal, skinModel)
					.then((avatar) => {
						if (avatar) {
							activeSkinStore.setSkin({ avatarUrl: avatar });
							if (account.value && account.value.id === newAcc.id) {
								const updated = { ...account.value, avatarUrl: avatar };
								account.value = updated;
								void saveCurrentAccount(updated);
							}
						}
					})
					.catch(() => {});
			}

			playSuccess();
			account.value = newAcc;
		} catch (e) {
			toast(uiText("ui.03393fa87c1c9fd7") + String(e), "error");
		} finally {
			isLoggingInMicrosoft = false;
		}
	}

	async function saveAndLoginWithClientId() {
		const val = msClientIdInput.trim();
		if (!val) {
			toast(uiText("ui.45642234f6e7ced3"), "error");
			return;
		}
		isSavingClientId = true;
		try {
			await authSetClientId(val);
			showMsClientIdModal = false;
			await startMsLogin();
		} catch (e) {
			toast(uiText("ui.7fa73e80e61671ca") + String(e), "error");
		} finally {
			isSavingClientId = false;
		}
	}

	async function handleDevLogin() {
		if (isLoggingIn || isLoggingInMicrosoft) return;
		isLoggingIn = true;
		try {
			const devAcc = await authDevLogin();
			const newAcc = {
				id: devAcc.id,
				username: devAcc.username,
				uuid: devAcc.uuid,
				minecraftToken: devAcc.accessToken,
				expiresAt: devAcc.expiresAt ? (devAcc.expiresAt < 1e11 ? devAcc.expiresAt * 1000 : devAcc.expiresAt) : 0
			};
			void saveCurrentAccount(newAcc);
			playSuccess();
			account.value = newAcc;
		} catch (e) {
			toast(uiText("ui.d4d9fa06ecf42be8") + String(e), "error");
		} finally {
			isLoggingIn = false;
		}
	}

	async function handleLaunch(targetProfile: Profile, serverIp?: string, serverPort?: number) {
		if (appState.isLaunching) return;
		appState.isLaunching = true;
		appState.launchingProfileId = targetProfile.id;
		appState.launchStatusText = serverIp ? uiText("ui.31b4e9ae9f49ca91", {arg0: (serverIp)}) : "Iniciando...";

		try {
			let userUuid = account.value?.uuid;
			if (!userUuid) {
				const devAcc = await authDevLogin();
				userUuid = devAcc.uuid;
			}

			const verId = targetProfile.mcVersion || "1.20.4";
			appState.launchStatusText = uiText("ui.778d3006d213fe60");



			appState.launchStatusText = serverIp ? uiText("ui.31b4e9ae9f49ca91", {arg0: (serverIp)}) : "Iniciando Minecraft...";
			const globalVulkan = typeof window !== "undefined" && localStorage.getItem("luxmc_enable_vulkan") === "true";
			const isVulkan = globalVulkan || targetProfile.useVulkan === true;
			const skinToPass = activeSkinStore.current.skinUrl || account.value?.skinUrl || null;
			const effectiveCape = activeSkinStore.current.hasCape
				? (activeSkinStore.current.customCapeUrl || (activeSkinStore.current.capeType && activeSkinStore.current.capeType !== "none" ? getFullCapeDataUrl(activeSkinStore.current.capeType) : null))
				: (account.value?.capeUrl || null);

			const result = await launchGame({
				versionId: verId,
				accountId: userUuid || "",
				profileId: targetProfile.id,
				enableVulkan: isVulkan,
				skinUrl: skinToPass,
				skinVariant: activeSkinStore.current.type === "alex" ? "slim" : "classic",
				capeUrl: effectiveCape,
				serverIp: serverIp || null,
				serverPort: serverPort || null
			});

			gamingStats.onGameStart(targetProfile.id);
            appState.isGameRunning = true;
            appState.activeGameDetails = { profileId: targetProfile.id, name: targetProfile.name, version: verId, loader: targetProfile.loader };
			const nextCount = (targetProfile.launchCount || 0) + 1;
			profiles.setLastPlayed(targetProfile.id);
			profiles.update(targetProfile.id, { launchCount: nextCount });
			void api.invoke("profiles_update", {
				input: {
					id: targetProfile.id,
					lastPlayed: new Date().toISOString(),
					launchCount: nextCount
				}
			}).catch(() => {});

			if (settings.value.discordRpc !== false) {
				const privateMode = Boolean(settings.value.hideDiscordDetails || settings.value.streamerMode);
				discordSetActivity({
					inGame: true,
					details: privateMode ? "Jogando Minecraft" : targetProfile.name,
					state: privateMode ? "Luxmc Launcher" : `Minecraft ${verId} · ${targetProfile.loader.toUpperCase()}`,
					largeText: privateMode ? "Minecraft via Luxmc" : targetProfile.name,
					largeImage: privateMode ? "https://luxmc-official-3.sldz.shop/assets/logo.png?v=4.1.8" : (targetProfile.icon || "https://luxmc-official-3.sldz.shop/assets/logo.png?v=4.1.8"),
					smallImage: "grass",
					smallText: `Luxmc · ${targetProfile.loader.toUpperCase()}`,
					startTime: Math.floor(Date.now() / 1000),
					clientId: settings.value.discordClientId || undefined,
					buttons: [
						{ label: uiText("ui.4c8757fab2a21345"), url: "https://luxmc-official-3.sldz.shop" },
						{ label: "Discord Oficial", url: "https://discord.gg/MYd7HspVYv" }
					]
				}).catch(() => {});
			}

            void handlePostLaunchActions(result.pid);
		} catch (e) {
			toast(uiText("ui.5a696268f07e8812") + String(e), "error");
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

	async function handleCreateInstance(input: {
		name: string; version: string; loader: string; loaderVersion?: string; icon: string;
		ramGb: number; autoOptimize: boolean; useVulkan: boolean; installPerfPack: boolean;
		resolutionW?: number; resolutionH?: number; fullscreen?: boolean;
		javaPath?: string; jvmArgs?: string; gameDir?: string;
	}) {
		try {
			const p = await api.invoke<{
				id: string; name: string; icon: string; mcVersion: string;
				loader: string; loaderVersion: string | null; gameDir: string;
				resolutionW: number | null; resolutionH: number | null; fullscreen: boolean;
				javaPath: string | null; jvmArgs: string | null;
				createdAt: string; updatedAt: string;
			}>("profiles_create", {
				input: {
					name: input.name, mcVersion: input.version, loader: input.loader,
					loaderVersion: input.loaderVersion ?? null,
					icon: input.icon, ramMb: input.ramGb * 1024,
					autoOptimize: input.autoOptimize, useVulkan: input.useVulkan,
					resolutionW: input.resolutionW ?? null,
					resolutionH: input.resolutionH ?? null,
					fullscreen: input.fullscreen ?? false,
					javaPath: input.javaPath ?? null,
					jvmArgs: input.jvmArgs ?? null,
					gameDir: input.gameDir ?? null,
				},
			});

			if (input.installPerfPack && input.loader !== "vanilla") {
				try { await optimizerInstallPerfPack(p.id); } catch {}
			}

			profiles.add({
				id: p.id, name: p.name, icon: p.icon || input.icon,
				mcVersion: p.mcVersion,
				loader: p.loader as "vanilla" | "fabric" | "forge" | "neoforge" | "quilt",
				loaderVersion: p.loaderVersion ?? undefined,
				gameDir: p.gameDir,
				createdAt: new Date(p.createdAt).getTime(),
				updatedAt: new Date(p.updatedAt).getTime(),
				group: undefined,
				ramMb: input.ramGb * 1024,
				autoOptimize: input.autoOptimize,
				useVulkan: input.useVulkan,
				resolution: p.resolutionW && p.resolutionH ? { width: p.resolutionW, height: p.resolutionH, fullscreen: p.fullscreen } : undefined,
				resolutionW: p.resolutionW ?? undefined,
				resolutionH: p.resolutionH ?? undefined,
				fullscreen: p.fullscreen,
				javaPath: p.javaPath ?? undefined,
				jvmArgs: p.jvmArgs ?? undefined,
			});

			showCreateModal = false;
		} catch (e) {
			toast(uiText("ui.e9e569706d7fbe7a") + String(e), "error");
		}
	}

	function handleAddGroup() {
		const name = newGroupName.trim().slice(0,64);
		if (!name) return;
		if (!customGroups.includes(name)) {
			customGroups = [...customGroups, name];
            localStorage.setItem("luxmc_library_folders_v2", JSON.stringify(customGroups));
		}
		newGroupName = "";
        selectedGroup = null;
		showNewGroupPrompt = false;
	}

    async function deleteLibraryFolder() {
        if (!deletingFolder || deletingFolderBusy) return;
        const folder = deletingFolder;
        deletingFolderBusy = true; deletingFolderError = '';
        try {
            for (const profile of groupMembers(folder)) {
                await profilesUpdate({ id: profile.id, instanceGroup: '' });
                profiles.update(profile.id, { group: undefined });
            }
            customGroups = customGroups.filter(name => name !== folder);
            localStorage.setItem('luxmc_library_folders_v2', JSON.stringify(customGroups));
            folderImages = saveFolderImage(folderImages, folder, null);
            if (selectedGroup === folder) selectedGroup = null;
            deletingFolder = '';
        } catch (error) { deletingFolderError = String(error); }
        finally { deletingFolderBusy = false; }
    }

    async function deleteInstance() {
        const instance = deletingInstance;
        if (!instance || deletingInstanceBusy) return;
        deletingInstanceBusy = true; deletingInstanceError = '';
        try { await profilesDelete(instance.id); profiles.remove(instance.id); deletingInstance = null;  }
        catch (error) { deletingInstanceError = String(error); }
        finally { deletingInstanceBusy = false; }
    }

	const filteredProfiles = $derived(
		profiles.list
			.filter(p => {
				const matchesSearch = !searchQuery || p.name.toLowerCase().includes(searchQuery.toLowerCase()) || p.mcVersion.includes(searchQuery);
				const matchesGroup = selectedGroup === null ? (!!searchQuery || !p.group || !libraryGroups.includes(p.group)) : p.group === selectedGroup;
				const matchesFavorite = !favoritesOnly || !!p.favorite;
				return matchesSearch && matchesGroup && matchesFavorite;
			})
			.sort((a, b) => {
				if (sortBy === "lastPlayed") {
					return (b.lastPlayed || 0) - (a.lastPlayed || 0);
				}
				if (sortBy === "name") {
					return a.name.localeCompare(b.name);
				}
				return b.mcVersion.localeCompare(a.mcVersion);
			})
	);
	const jumpInProfiles = $derived(
		[...profiles.list]
			.sort((a, b) => (b.lastPlayed || 0) - (a.lastPlayed || 0) || (b.createdAt || 0) - (a.createdAt || 0))
			.slice(0, 2)
	);
</script>

<svelte:window onkeydown={handleHomeKeydown} />

{#if !account.value}

	<div class="login-stage relative min-h-[calc(100dvh-2rem)] w-full flex items-center justify-center p-6 select-none overflow-hidden">
		<div class="login-nebula pointer-events-none" aria-hidden="true"></div>
		<div class="login-stars pointer-events-none" aria-hidden="true"></div>

		<div
			class="auth-surface relative z-10 w-full max-w-[420px] rounded-xl px-8 py-10 flex flex-col items-center text-center gap-6"
			in:fly={{ easing: backOut, y: 16, duration: 240 }}
		>
			<img src="/logo.png" alt="Luxmc" class="h-16 w-16 object-contain" />
			<div class="space-y-1.5">
				<h1 class="text-xl font-extrabold tracking-tight text-fg">{uiText('ui.2f3682327047d300')}</h1>
				<p class="text-sm text-fg-muted">{uiText('ui.54f9715d07d21af5')}</p>
			</div>

			{#if isLoggingInMicrosoft}
				<div role="status" aria-live="polite" class="login-status w-full">
					<div class="flex w-full items-center justify-between">
						<MicrosoftLogo size={22} />
						<Loader2 class="h-4 w-4 animate-spin text-brand-400 motion-reduce:animate-none" />
					</div>
					<p class="font-semibold text-fg">{uiText('ui.7b258b8a8dbb4fc2')}</p>
				</div>
			{:else if loginTab === 'luxmc'}
				<div class="w-full text-left" in:fade={{ easing: quintOut, duration: 200 }}>
					<LuxAccountForm bind:busy={isLoggingIn} />
					<button
						type="button"
						class="login-back"
						onclick={() => { playClick(); loginTab = 'microsoft'; }}
						disabled={isLoggingIn}
					>
						<ArrowLeft class="h-3.5 w-3.5" />
						{uiText('common.back')}
					</button>
				</div>
			{:else}
				<div class="login-choices grid w-full grid-cols-2 gap-3">
					<button
						type="button"
						class="login-choice login-choice-ms"
						aria-label="Microsoft"
						onclick={() => { playClick(); handleMicrosoftLogin(); }}
						disabled={isLoggingIn}
					>
						<MicrosoftLogo size={18} />
						<span class="font-semibold">Microsoft</span>
					</button>
					<button
						type="button"
						class="login-choice login-choice-lux"
						aria-label="Luxmc"
						onclick={() => { playClick(); loginTab = 'luxmc'; }}
						disabled={isLoggingIn}
					>
						<img src="/logo.png" alt="" class="h-5 w-5 object-contain" />
						<span class="font-semibold">Luxmc</span>
					</button>
				</div>
			{/if}

			<p class="text-[11px] leading-relaxed text-fg-subtle">{uiText('ui.d11a68d4702c8eab')}</p>

			<div class="login-footer">
				<button type="button" class="login-icon-btn" onclick={() => (showMsClientIdModal = true)} title={uiText('ui.563dfb14d03e1d7f')}>
					<User class="h-4 w-4" />
					<span>Conta</span>
				</button>
			</div>
		</div>

		<span class="absolute bottom-3 right-4 z-10 text-[11px] font-medium text-fg-subtle">{appVersion ? `v${appVersion}` : ''}</span>

	{#if showMsClientIdModal}
		<div class="fixed inset-0 z-50 flex items-center justify-center bg-bg-overlay/80 p-4" in:fade={{ easing: quintOut, duration: 220 }}>
			<div class="w-full max-w-md space-y-4 rounded-lg border border-border bg-bg-elevated p-6 shadow-elevated" in:fly={{ easing: backOut, y: 20, duration: 260 }}>
				<div class="flex items-center justify-between">
					<div class="flex items-center gap-2">
						<Lock class="w-4 h-4 text-fg-muted" />
						<h3 class="text-[13px] font-semibold text-fg">{uiText("ui.8321c188043638f2")}</h3>
					</div>
					<button
						type="button"
						class={launcherButton({ variant: "ghost", size: "sm", class: "" })}
						onclick={() => showMsClientIdModal = false}
					>
						✕
					</button>
				</div>

				<p class="text-xs leading-relaxed text-fg-muted">
					{uiText("ui.99f83892f7beaf79")} <span class="font-semibold text-fg">{uiText("ui.8726db013948f070")}</span> {uiText("ui.5100f327ab279e1d")} <code class="font-mono text-[11px] text-fg">http://localhost:8453/callback</code>).
				</p>

				<input
					type="text"
					placeholder={uiText("ui.8fc44ad7924e6bda")}
					bind:value={msClientIdInput}
					class="w-full rounded-md border border-border bg-bg-subtle px-3 py-2 font-mono text-xs text-fg placeholder:text-fg-subtle outline-none transition-colors focus:border-brand-500"
				/>

				<div class="flex items-center gap-2 pt-1">
					<button
						type="button"
						class={launcherButton({ variant: "secondary", size: "sm", class: "flex-1" })}
						onclick={() => showMsClientIdModal = false}
					>
						{uiText("common.cancel")}
					</button>
					<button
						type="button"
						class={launcherButton({ variant: "primary", size: "sm", class: "flex-1" })}
						onclick={saveAndLoginWithClientId}
						disabled={isSavingClientId}
					>
						{uiText("ui.c967d69697ef24b8")}
					</button>
				</div>
			</div>
		</div>
	{/if}

	</div>
{:else}

	<div class="flex min-h-full w-full select-none" in:fade={{ easing: quintOut, duration: 220 }}>

		<div class="flex-1 flex flex-col min-w-0 space-y-8 px-6 py-6 lg:px-8">

			<header class="home-toolbar flex flex-wrap items-start justify-between gap-3">
				<div class="flex min-w-0 items-start gap-3">
					<div class="min-w-0">
						<h1 class="text-[22px] font-bold tracking-tight text-fg">{t("nav.home")}</h1>
						<p class="mt-0.5 flex flex-wrap items-center gap-x-1.5 text-sm text-fg-muted">
							<span>{uiText("library.totalInLuxmc")} <span class="font-semibold text-fg">{gamingStats.formattedTotalTime}</span></span>
							<span class="text-fg-subtle" aria-hidden="true">·</span>
							<span><span class="font-semibold text-fg">{profiles.list.length}</span> {profiles.list.length === 1 ? uiText("library.instanceSingular") : uiText("library.instancePlural")}</span>
						</p>
					</div>
				</div>

				<div class="flex flex-wrap items-center justify-end gap-2">
					{#if isLaunching || appState.isGameRunning}
						{@const playingLabel = t("home.playingNow") !== "home.playingNow" ? t("home.playingNow") : uiText("ui.476e526adee711e8")}
						<div
							role="status"
							class="inline-flex items-center gap-2 rounded-xl border border-border bg-bg-elevated px-3.5 py-2 text-[13px]"
						>
							{#if isLaunching}
								<span class="h-1.5 w-1.5 shrink-0 rounded-full bg-warning" aria-hidden="true"></span>
								<span class="max-w-[220px] truncate font-medium text-fg-muted">
									{launchStatusText || uiText("instanceSettingsNav.startingGame")}
								</span>
							{:else}
								<span class="h-1.5 w-1.5 shrink-0 rounded-full bg-success" aria-hidden="true"></span>
								<span class="inline-flex min-w-0 items-center gap-1.5">
									<span class="font-medium text-fg-muted">{playingLabel}</span>
									<span class="max-w-[180px] truncate font-semibold text-fg">
										{appState.activeGameDetails?.name || "Minecraft"}
									</span>
								</span>
								<span class="h-3.5 w-px bg-border" aria-hidden="true"></span>
								<a
									href="/logs"
									onpointerenter={() => preloadRoute("/logs")}
									class="inline-flex h-7 items-center gap-1 rounded-lg px-2 text-xs font-medium text-fg-muted transition-[background-color,color,transform] duration-150 hover:bg-fg/[0.06] hover:text-fg active:scale-95"
									title={uiText("ui.87ec6e29dbf3075c")}
								>
									<Terminal class="h-3 w-3" />
									<span>{uiText("nav.logs")}</span>
								</a>
								<button
									type="button"
									disabled={appState.isStopping}
									onclick={handleStopGame}
									class="inline-flex h-7 cursor-pointer items-center gap-1 rounded-lg border border-danger/30 px-2 text-xs font-semibold text-danger transition-[background-color,transform] duration-150 hover:bg-danger/10 active:scale-95 disabled:opacity-50"
									title={uiText("ui.6e69939266949462")}
								>
									{#if appState.isStopping}
										<Loader2 class="h-3 w-3 animate-spin" />
										<span>{uiText("ui.ea90df15a5385905")}</span>
									{:else}
										<Square class="h-2.5 w-2.5 fill-current" />
										<span>{uiText("ui.d36c5e504eb7c04c")}</span>
									{/if}
								</button>
							{/if}
						</div>
					{/if}
				</div>
			</header>


			{#snippet instanceMenu(inst: Profile, menuId: string, triggerClass: string)}
				<div class="relative shrink-0">
					<button type="button" class={launcherButton({ variant: "ghost", size: "icon", class: triggerClass })} aria-label={uiText("socialUi.moreOptionsFor", {name: inst.name})} aria-haspopup="menu" aria-expanded={activeContextMenuId === menuId} onclick={event => { event.stopPropagation(); activeContextMenuId = activeContextMenuId === menuId ? null : menuId; }}><MoreVertical class="h-[18px] w-[18px]" /></button>
					{#if activeContextMenuId === menuId}
						<div role="menu" class="home-menu-in lux-floating-menu absolute bottom-full right-0 z-40 mb-2 w-56 rounded-xl border border-border bg-bg-elevated p-1.5 shadow-elevated">
							<button type="button" role="menuitem" class="flex w-full items-center gap-2.5 rounded-lg px-3 py-2.5 text-left text-[13px] font-medium text-fg-muted transition-colors duration-150 hover:bg-bg-subtle hover:text-fg" onclick={() => { activeContextMenuId = null; void goto(`/instances/${inst.id}`); }}><Package class="h-4 w-4 shrink-0" />{uiText("instances.openInstance")}</button>
							<button type="button" role="menuitem" class="flex w-full items-center gap-2.5 rounded-lg px-3 py-2.5 text-left text-[13px] font-medium text-fg-muted transition-colors duration-150 hover:bg-bg-subtle hover:text-fg" onclick={() => { activeContextMenuId = null; void instancesOpenFolder(inst.id).catch(error => toast(String(error), "error")); }}><FolderOpen class="h-4 w-4 shrink-0" />{uiText("screenshots.openFolderBtn")}</button>
							<button type="button" role="menuitem" class="flex w-full items-center gap-2.5 rounded-lg px-3 py-2.5 text-left text-[13px] font-medium text-fg-muted transition-colors duration-150 hover:bg-bg-subtle hover:text-fg" onclick={() => { activeContextMenuId = null; void toggleHomeFavorite(inst); }}><Star class="h-4 w-4 shrink-0 {inst.favorite ? 'fill-warning text-warning' : ''}" />{inst.favorite ? uiText("library.removeFavorite") : uiText("library.addFavorite")}</button>
							<div class="mx-2 my-1.5 h-px bg-border" aria-hidden="true"></div>
							<button type="button" role="menuitem" class="flex w-full items-center gap-2.5 rounded-lg px-3 py-2.5 text-left text-[13px] font-medium text-danger transition-colors duration-150 hover:bg-danger/10" onclick={() => { activeContextMenuId = null; deletingInstance = inst; deletingInstanceError = ''; }}><Trash2 class="h-4 w-4 shrink-0" />{uiText("library.deleteInstanceTitle")}</button>
						</div>
					{/if}
				</div>
			{/snippet}

			{#if jumpInProfiles.length > 0 && selectedGroup === null && !searchQuery}
				<section class="space-y-3.5" aria-labelledby="home-jump-in-title">
					<button type="button" class="group flex cursor-pointer items-center gap-1.5 rounded-lg text-left transition-transform duration-150 active:scale-[0.99]" aria-expanded={!jumpCollapsed} aria-controls="home-jump-in-cards" onclick={toggleJumpCollapsed}>
						<h2 id="home-jump-in-title" class="text-xl font-semibold tracking-tight text-fg">{uiText("library.jumpIn")}</h2>
						<ChevronDown class="h-5 w-5 text-fg-muted transition-transform duration-200 ease-out group-hover:text-fg {!jumpCollapsed ? 'rotate-180' : ''}" />
					</button>
					{#if !jumpCollapsed}
						<div id="home-jump-in-cards" class="grid gap-4 xl:grid-cols-2" transition:slide={{ easing: quintOut, duration: 220 }}>
							{#each jumpInProfiles as jumpProfile, jumpIndex (jumpProfile.id)}
								{@const jumpIcon = getIconSrc(jumpProfile.icon)}
								{@const jumpMeta = `${jumpProfile.loader} · ${jumpProfile.mcVersion} · ${jumpProfile.lastPlayed ? lastSeenLabel(new Date(jumpProfile.lastPlayed).toISOString()) : uiText("library.neverPlayed")}`}
								<div class="home-card-in flex min-w-0 items-center gap-4 rounded-2xl border border-border bg-bg-elevated px-5 py-4 transition-[border-color,box-shadow,transform] duration-200 ease-out hover:-translate-y-0.5 hover:border-border-strong hover:shadow-soft active:scale-[0.995] motion-reduce:transform-none" style="animation-delay: {jumpIndex * 45}ms">
									<button type="button" class="flex min-w-0 flex-1 cursor-pointer items-center gap-4 rounded-xl text-left focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70" onclick={() => void goto(`/instances/${jumpProfile.id}`)} aria-label={uiText("library.openInstance", {name: jumpProfile.name})}>
										<span class="grid h-[52px] w-[52px] shrink-0 place-items-center overflow-hidden rounded-xl border border-border bg-bg-subtle">
											<img src={jumpIcon} alt="" loading="eager" decoding="async" class="h-full w-full object-cover" onerror={event => { (event.currentTarget as HTMLImageElement).src = "/grass_block.png"; }} />
										</span>
										<span class="min-w-0">
											<span class="flex min-w-0 items-center gap-2"><span class="truncate text-base font-semibold text-fg" title={jumpProfile.name}>{jumpProfile.name}</span>{#if !jumpProfile.lastPlayed}<span class="inline-flex shrink-0 items-center gap-1 rounded-full border border-brand-500/35 bg-brand-500/10 px-2 py-0.5 text-[11px] font-medium text-brand-400"><Sparkles class="h-3 w-3" />{t("library.newInstanceBadge")}</span>{/if}</span>
											<span class="mt-1 block truncate text-[13px] capitalize text-fg-muted" title={jumpMeta}>{jumpMeta}</span>
										</span>
									</button>
									<div class="flex shrink-0 items-center gap-1.5">
										{#if appState.isGameRunning && appState.activeGameDetails?.profileId === jumpProfile.id}
											<button type="button" class={launcherButton({ variant: "danger", size: "xl", class: "min-w-[94px] px-6" })} disabled={appState.isStopping} onclick={() => void handleStopGame()} aria-label={uiText("library.stopInstance", {name: jumpProfile.name})}><Square class="h-4 w-4 fill-current" /><span>{uiText("ui.d36c5e504eb7c04c")}</span></button>
										{:else}
											<button type="button" class={launcherButton({ variant: "play", size: "xl", class: "min-w-[94px] px-6" })} disabled={isLaunching || appState.isLaunching} onclick={() => void handleLaunch(jumpProfile)} aria-label={`${uiText("instances.play")} ${jumpProfile.name}`}>{#if (isLaunching || appState.isLaunching) && (launchingProfileId === jumpProfile.id || appState.launchingProfileId === jumpProfile.id)}<Loader2 class="h-[18px] w-[18px] animate-spin" />{:else}<Play class="h-[18px] w-[18px] fill-current" />{/if}<span>{uiText("instances.play")}</span></button>
										{/if}
										{@render instanceMenu(jumpProfile, `jump-${jumpProfile.id}`, "h-11 w-11")}
									</div>
								</div>
							{/each}
						</div>
					{/if}
				</section>
			{/if}


			<section class="space-y-4 pb-8" aria-labelledby="home-library-title">

				<div class="space-y-3">
					<div class="flex flex-wrap items-center justify-between gap-3">
						<h2 id="home-library-title" class="text-xl font-semibold tracking-tight text-fg">{t("library.title")}</h2>
						<div class="flex flex-wrap items-center gap-2">
							<button type="button" onclick={() => showNewGroupPrompt = true} class={launcherButton({ variant: "secondary", size: "xl", class: "px-5" })}>
								<FolderPlus class="h-[18px] w-[18px]" />
								{t("library.newGroup")}
							</button>
							<button type="button" onclick={() => showCreateModal = true} class={launcherButton({ variant: "primary", size: "xl", class: "px-5" })}>
								<Plus class="h-[18px] w-[18px]" />
								{t("library.newInstance")}
							</button>
						</div>
					</div>

					<div class="flex flex-wrap items-center gap-2">
						<div class="relative min-w-[180px] flex-1">
							<Search class="pointer-events-none absolute left-4 top-1/2 h-[18px] w-[18px] -translate-y-1/2 text-fg-subtle" />
							<input
								bind:this={homeSearchInput}
								type="text"
								placeholder={uiText("library.searchCount", {count: profiles.list.length})}
								bind:value={searchQuery}
								class="h-11 w-full rounded-xl border border-border bg-bg-subtle pl-11 pr-10 text-sm text-fg placeholder:text-fg-subtle outline-none transition-[border-color,box-shadow] duration-200 ease-out focus:border-brand-500 focus:ring-2 focus:ring-brand-500/25"
							/>
							{#if searchQuery}
								<button
									type="button"
									aria-label={uiText("library.clearSearch")}
									onclick={() => (searchQuery = "")}
									class="absolute right-2 top-1/2 grid h-7 w-7 -translate-y-1/2 cursor-pointer place-items-center rounded-lg text-fg-subtle transition-[background-color,color,transform] duration-150 hover:bg-fg/[0.08] hover:text-fg active:scale-95"
								>
									<X class="h-3.5 w-3.5" />
								</button>
							{/if}
						</div>

						<div class="[&_.glass-select-trigger]:h-11 [&_.glass-select-trigger]:rounded-xl [&_.glass-select-trigger]:px-4 [&_.glass-select-trigger]:text-sm">
							<GlassSelect icon={ArrowUpDown} size="md" bind:value={sortBy} label={uiText("ui.bffb787c611dc6a7")} options={[{value:"lastPlayed",label:uiText("ui.3068eba03d591c16")},{value:"name",label:uiText("instances.sortName")},{value:"version",label:uiText("instances.sortVersion")}]} />
						</div>
						{#if customGroups.length > 0}
							<div class="[&_.glass-select-trigger]:h-11 [&_.glass-select-trigger]:rounded-xl [&_.glass-select-trigger]:px-4 [&_.glass-select-trigger]:text-sm">
								<GlassSelect icon={Layers} size="md" value={selectedGroup ?? ""} onchange={(value) => { selectedGroup = value || null; }} label={uiText("library.groups")} options={[{value:"",label:uiText("library.allFolders")}, ...customGroups.map(group => ({value: group, label: group}))]} />
							</div>
						{/if}

					</div>
				</div>


				{#if profiles.list.some(profile => profile.favorite) || favoritesOnly}
					<div in:fade={{ easing: quintOut, duration: 180 }}>
						<button type="button" aria-pressed={favoritesOnly} onclick={() => { playClick(); favoritesOnly = !favoritesOnly; }} class="inline-flex h-9 cursor-pointer items-center gap-2 rounded-full border px-3.5 text-[13px] font-medium transition-[background-color,border-color,color,transform] duration-200 ease-out active:scale-[0.97] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 {favoritesOnly ? 'border-brand-500/50 bg-brand-500/10 text-brand-400' : 'border-border bg-bg-subtle text-fg-muted hover:border-border-strong hover:text-fg'}">
							<Filter class="h-3.5 w-3.5" />
							<Star class="h-3.5 w-3.5 {favoritesOnly ? 'fill-warning text-warning' : ''}" />
							{uiText("library.favoritesOnly")}
						</button>
					</div>
				{/if}

                <input bind:this={folderImageInput} data-folder-image-input type="file" accept="image/png,image/jpeg,image/webp,image/gif" class="hidden" tabindex="-1" onchange={uploadFolderImage} />
                {#if selectedGroup !== null}
                    <div class="flex flex-wrap items-center gap-2" aria-label={uiText('library.folderPath')}>
                        <button type="button" data-library-back class={launcherButton({variant:'secondary',size:'lg'})}
                            ondragover={event => { if (event.dataTransfer?.types.includes('application/x-luxmc-instance')) { event.preventDefault(); event.dataTransfer.dropEffect='move'; } }}
                            ondrop={event => dropIntoGroup(event,'')} onclick={() => selectedGroup=null}><ArrowLeft class="h-4 w-4" />{uiText('library.title')}</button>
                        <ChevronRight class="h-4 w-4 text-fg-subtle" /><span class="truncate text-sm font-semibold text-fg">{selectedGroup}</span>
                        <button type="button" class={launcherButton({variant:'ghostDanger',size:'icon',class:'ml-auto h-10 w-10'})} aria-label={uiText('library.deleteFolder', {name: selectedGroup})} onclick={() => { deletingFolder = selectedGroup || ''; deletingFolderError = ''; }}><Trash2 class="h-4 w-4" /></button>
                    </div>
                {/if}

				{#if showNewGroupPrompt}
					<div class="flex flex-wrap items-center gap-2.5 rounded-2xl border border-border bg-bg-elevated p-3.5" in:slide={{ easing: quintOut, duration: 220 }} out:slide={{ easing: quintOut, duration: 180 }}>
						<input
							type="text"
							placeholder={uiText("ui.bf96010119f10b2f")}
							bind:value={newGroupName}
							class="h-11 min-w-[160px] flex-1 rounded-xl border border-border bg-bg-subtle px-4 text-sm text-fg placeholder:text-fg-subtle outline-none transition-[border-color,box-shadow] duration-200 ease-out focus:border-brand-500 focus:ring-2 focus:ring-brand-500/25"
							onkeydown={(e) => { if (e.key === "Enter") handleAddGroup(); }}
						/>
						<button
							type="button"
							onclick={handleAddGroup}
							class={launcherButton({ variant: "primary", size: "xl", class: "px-5" })}
						>
							{uiText("ui.967bcf34a9138e10")}
						</button>
						<button
							type="button"
							onclick={() => showNewGroupPrompt = false}
							class={launcherButton({ variant: "secondary", size: "xl", class: "px-5" })}
						>
							{uiText("common.cancel")}
						</button>
					</div>
				{/if}

				{#if filteredProfiles.length === 0 && !visibleFolders.length}
					<div class="flex flex-col items-center gap-3 rounded-2xl border border-dashed border-border bg-bg-elevated px-6 py-16 text-center" in:fade={{ easing: quintOut, duration: 200 }}>
						<Layers class="h-10 w-10 text-fg-subtle" />
						{#if profiles.list.length === 0}
							<p class="text-sm font-semibold text-fg">{t("home.emptyInstancesTitle")}</p>
							<p class="-mt-1 max-w-sm text-xs text-fg-muted">{t("home.emptyInstancesSub")}</p>
							<button type="button" onclick={() => showCreateModal = true} class={launcherButton({ variant: "primary", size: "xl", class: "px-5" })}>
								<Plus class="h-[18px] w-[18px]" />
								{t("library.newInstance")}
							</button>
						{:else}
							<p class="text-sm font-semibold text-fg">{uiText("ui.7c552b2c03b6eb16")}</p>
							<button
								type="button"
								onclick={() => { searchQuery = ""; selectedGroup = null; favoritesOnly = false; }}
								class={launcherButton({ variant: "secondary", size: "lg" })}
							>
								{uiText("ui.fade927f9c6169bd")}
							</button>
						{/if}
					</div>
				{:else}
					<div class="grid grid-cols-[repeat(auto-fill,minmax(min(100%,164px),176px))] gap-4">
                        {#if selectedGroup === null}
                            {#each visibleFolders as folder, folderIndex (folder)}
                                <div animate:flip={{ duration: 220, easing: quintOut }} out:fade={{ duration: 160 }} style="animation-delay: {Math.min(folderIndex, 11) * 35}ms" class="home-card-in group relative flex flex-col rounded-[18px] border border-border bg-bg-elevated p-3 transition-[border-color,box-shadow,transform] duration-200 ease-out hover:-translate-y-0.5 hover:border-border-strong hover:shadow-soft active:scale-[0.99] motion-reduce:transform-none {groupHover === folder ? 'border-brand-400/70 ring-1 ring-brand-400/40' : ''}">
                                <button type="button" data-library-folder={folder} aria-label={uiText('library.openFolder', {name:folder})}
                                    class="block w-full flex-1 cursor-pointer text-left disabled:cursor-default"
                                    disabled={!!movingProfile} ondragover={event => { if (event.dataTransfer?.types.includes('application/x-luxmc-instance')) { event.preventDefault(); groupHover=folder; event.dataTransfer.dropEffect='move'; } }}
                                    ondragleave={() => groupHover=null} ondrop={event => dropIntoGroup(event,folder)} onclick={() => selectedGroup=folder}>
                                    <span class="relative grid aspect-square w-full place-items-center overflow-hidden rounded-[14px] border border-border bg-bg-subtle">
                                        <FolderOpen class="h-12 w-12 text-fg-subtle" strokeWidth={1.4} />
                                        {#if folderImage(folder)}<img data-folder-image src={folderImage(folder)} alt="" loading="eager" decoding="async" class="absolute inset-0 h-full w-full bg-bg-elevated object-cover" onload={event => { (event.currentTarget as HTMLImageElement).style.visibility='visible'; }} onerror={event => { (event.currentTarget as HTMLImageElement).style.visibility='hidden'; }} />{/if}
                                    </span>
                                    <span class="block min-w-0 px-0.5 pb-0.5 pt-3">
                                        <span class="block truncate text-[15px] font-semibold leading-snug text-fg" title={folder}>{folder}</span>
                                        <span class="mt-1 block truncate text-[13px] text-fg-muted" title={`${groupMembers(folder).length} · ${uiText('library.folderItems')}`}>{groupMembers(folder).length} · {uiText('library.folderItems')}</span>
                                    </span>
                                </button>
                                <div class="pointer-events-none absolute right-5 top-5 flex items-center gap-1 opacity-0 transition-[opacity,transform] duration-200 ease-out translate-y-0.5 group-hover:translate-y-0 group-focus-within:translate-y-0 focus-within:pointer-events-auto focus-within:opacity-100 group-hover:pointer-events-auto group-hover:opacity-100">
                                    <button type="button" class={launcherButton({variant:'ghost',size:'iconSm',class:'border-border bg-bg-elevated/95 hover:bg-bg-subtle'})} disabled={folderImageBusy} aria-label={uiText('library.chooseFolderImage', {name:folder})} title={uiText('library.chooseFolderImage', {name:folder})} onclick={() => chooseFolderImage(folder)}>{#if folderImageBusy && folderImageTarget === folder}<LoaderCircle class="h-4 w-4 animate-spin" />{:else}<ImagePlus class="h-4 w-4" />{/if}</button>
                                    {#if folderImage(folder)}<button type="button" class={launcherButton({variant:'ghostDanger',size:'iconSm',class:'border-border bg-bg-elevated/95 hover:bg-bg-subtle'})} disabled={folderImageBusy} aria-label={uiText('library.removeFolderImage', {name:folder})} title={uiText('library.removeFolderImage', {name:folder})} onclick={() => removeFolderImage(folder)}><X class="h-4 w-4" /></button>{/if}
                                    <button type="button" class={launcherButton({variant:'ghostDanger',size:'iconSm',class:'border-border bg-bg-elevated/95 hover:bg-bg-subtle'})} aria-label={uiText('library.deleteFolder', {name:folder})} title={uiText('library.deleteFolder', {name:folder})} onclick={() => { deletingFolder = folder; deletingFolderError = ''; }}><Trash2 class="h-4 w-4" /></button>
                                </div>
                                {#if folderImageBusy && folderImageTarget === folder}<p role="status" class="pointer-events-none absolute inset-x-3 bottom-1 rounded-md bg-bg/95 px-2 py-0.5 text-center text-[10px] text-fg-muted">{uiText('publicProfile.processingImage')}</p>{/if}
                                </div>
                            {/each}
                        {/if}
						{#each filteredProfiles as inst, instIndex (inst.id)}
							{@const tileCol = getInstanceTileColor(inst.id || inst.name)}
							{@const cardIconSrc = getIconSrc(inst.icon)}
							{@const isThisLaunching = (isLaunching || appState.isLaunching) && (launchingProfileId === inst.id || appState.launchingProfileId === inst.id)}
							<div
								role="button"
								tabindex="0"
								aria-label={uiText("library.openInstance", {name: inst.name})}
								draggable={!movingProfile}
                                ondragstart={event => { if (event.dataTransfer) { event.dataTransfer.setData('application/x-luxmc-instance',inst.id); event.dataTransfer.effectAllowed='move'; } }}
                                ondragend={() => groupHover=null}
                                animate:flip={{ duration: 220, easing: quintOut }} out:fade={{ duration: 160 }} style="animation-delay: {Math.min(instIndex, 11) * 35}ms" class="home-card-in group relative flex cursor-pointer flex-col rounded-[18px] border border-border bg-bg-elevated p-3 text-left transition-[border-color,box-shadow,transform] duration-200 ease-out hover:-translate-y-0.5 hover:border-border-strong hover:shadow-soft focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 focus-within:z-30 active:scale-[0.99] motion-reduce:transform-none"
								onpointerenter={() => preloadRoute(`/instances/${inst.id}`)}
								onpointerdown={event => { if (!(event.target instanceof Element && event.target.closest('button,a,input,select,textarea'))) preloadRoute(`/instances/${inst.id}`, true); }}
								onclick={event => { if (event.target instanceof Element && event.target.closest("button,select,label,input,a")) return; void goto(`/instances/${inst.id}`); }}
								onkeydown={(e) => { if (e.target === e.currentTarget && (e.key === "Enter" || e.key === " ")) { e.preventDefault(); void goto(`/instances/${inst.id}`); } }}
							>
								<div class="relative aspect-square w-full shrink-0 overflow-hidden rounded-[14px] border border-border {cardIconSrc !== '/grass_block.png' ? 'bg-bg-subtle' : tileCol.bg}">
									{#if cardIconSrc !== '/grass_block.png'}
										{@const tileIsPixel = cardIconSrc.includes("/branding/loaders/fabric") || cardIconSrc.includes("/branding/loaders/neoforge")}
										<img loading="lazy" decoding="async"
											src={cardIconSrc}
											alt=""
											class={tileIsPixel ? "h-full w-full object-contain p-7 [image-rendering:pixelated]" : "h-full w-full object-cover"}
											onerror={(e) => { (e.currentTarget as HTMLImageElement).src = '/grass_block.png'; (e.currentTarget as HTMLImageElement).className = 'h-full w-full p-7 object-contain [image-rendering:pixelated]'; }}
										/>
									{:else}
										<img loading="lazy" decoding="async"
											src="/grass_block.png"
											alt=""
											class="h-full w-full p-7 object-contain [image-rendering:pixelated]"
										/>
									{/if}
									<button
										type="button"
										aria-label={inst.favorite ? uiText("library.removeFavorite") : uiText("library.addFavorite")}
										aria-pressed={inst.favorite}
										title={inst.favorite ? uiText("library.removeFavorite") : uiText("library.addFavorite")}
										onclick={(e) => {
											e.stopPropagation();
											void toggleHomeFavorite(inst);
										}}
										class="absolute right-2 top-2 grid h-8 w-8 cursor-pointer place-items-center rounded-lg border border-border bg-bg-elevated/95 transition-[opacity,background-color,transform] duration-200 ease-out hover:bg-bg-subtle active:scale-95 focus-visible:opacity-100 group-focus-within:opacity-100 group-hover:opacity-100 {inst.favorite ? 'text-warning opacity-100' : 'pointer-events-none text-fg-subtle opacity-0 hover:text-fg focus-visible:pointer-events-auto group-focus-within:pointer-events-auto group-hover:pointer-events-auto'}"
									>
										<Star class="h-4 w-4 {inst.favorite ? 'fill-warning text-warning' : ''}" />
									</button>

									{#if !inst.lastPlayed}
										<span class="absolute left-2 top-2 inline-flex items-center gap-1 rounded-full border border-brand-500/30 bg-bg-elevated/95 px-2 py-0.5 text-[11px] font-medium text-brand-400">
											<Sparkles class="h-2.5 w-2.5" /> {t("library.newInstanceBadge")}
										</span>
									{/if}
									{#if appState.isGameRunning && appState.activeGameDetails?.profileId === inst.id}
										<button
											type="button"
											disabled={appState.isStopping}
											onclick={(e) => { e.stopPropagation(); void handleStopGame(); }}
											class={launcherButton({ variant: "danger", size: "md", class: "absolute bottom-2 right-2 h-10 px-4 text-sm bg-bg-elevated/95 opacity-100 shadow-soft disabled:opacity-100" })}
											aria-label={uiText("library.stopInstance", {name: inst.name})}
											title={uiText("ui.d36c5e504eb7c04c")}
										>
											{#if appState.isStopping}<Loader2 class="h-3.5 w-3.5 animate-spin" />{:else}<Square class="h-3 w-3 fill-current" />{/if}
											<span>{uiText("ui.d36c5e504eb7c04c")}</span>
										</button>
									{:else}
										<button
											type="button"
											onclick={(e) => { e.stopPropagation(); handleLaunch(inst); }}
											disabled={isLaunching || appState.isLaunching}
											class={launcherButton({ variant: "play", size: "md", class: `absolute bottom-2 right-2 h-10 px-4 text-sm shadow-soft transition-[opacity,transform,background-color] duration-200 ease-out focus-visible:pointer-events-auto focus-visible:opacity-100 group-focus-within:pointer-events-auto group-focus-within:opacity-100 group-hover:pointer-events-auto group-hover:translate-y-0 group-hover:opacity-100 ${isThisLaunching ? "translate-y-0 opacity-100 disabled:opacity-100" : "pointer-events-none translate-y-1 opacity-0 disabled:opacity-0"}` })}
											aria-label={`${uiText("instances.play")} ${inst.name}`}
											title={isThisLaunching ? (appState.launchStatusText || uiText("ui.dc0546b3e22c8f9e")) : uiText("instances.play")}
										>
											{#if isThisLaunching}<Loader2 class="h-3.5 w-3.5 animate-spin" />{:else}<Play class="h-3.5 w-3.5 fill-current" />{/if}
											<span>{uiText("instances.play")}</span>
										</button>
									{/if}
								</div>

								<div class="min-w-0 px-0.5 pb-0.5 pt-3">
									<div class="flex items-start gap-1">
										<h3 title={inst.name} class="min-w-0 flex-1 truncate text-[15px] font-semibold leading-snug text-fg">{inst.name}</h3>
										{@render instanceMenu(inst, `card-${inst.id}`, "-mr-1.5 -mt-1.5 h-8 w-8 transition-[opacity,background-color,color,transform] duration-200 ease-out " + (activeContextMenuId === `card-${inst.id}` ? "opacity-100" : "opacity-0 group-hover:opacity-100 group-focus-within:opacity-100"))}
									</div>
									<p class="mt-1 truncate text-[13px] capitalize text-fg-muted" title={`${inst.loader} · ${inst.mcVersion}`}>{inst.loader} · {inst.mcVersion}</p>
								</div>
							</div>
						{/each}
					</div>
				{/if}
			</section>

		</div>

		<RightSidebar />

	</div>

	<CreateInstanceModal
		bind:isOpen={showCreateModal}
		onClose={() => showCreateModal = false}
		versions={availableVersions}
		{versionsLoading}
		{versionsError}
		onRetryVersions={retryVersions}
		{systemRamMb}
		onCreate={handleCreateInstance}
	/>

    <Modal isOpen={!!deletingFolder} title={uiText("library.deleteFolderTitle")} showClose={!deletingFolderBusy} onClose={() => { if (!deletingFolderBusy) deletingFolder = ''; }}>
        <div class="space-y-5"><p class="text-sm text-fg">{uiText("library.deleteFolderQuestion", {name: deletingFolder})}</p><p class="text-sm leading-relaxed text-fg-muted">{uiText("library.deleteFolderDesc", {count: groupMembers(deletingFolder).length})}</p>{#if deletingFolderError}<p role="alert" class="text-sm text-danger">{deletingFolderError}</p>{/if}<div class="flex justify-end gap-3"><button class={launcherButton({variant:'secondary'})} disabled={deletingFolderBusy} onclick={() => deletingFolder = ''}>{uiText("common.cancel")}</button><button class={launcherButton({variant:'danger'})} disabled={deletingFolderBusy} aria-busy={deletingFolderBusy} onclick={deleteLibraryFolder}>{#if deletingFolderBusy}<LoaderCircle class="h-4 w-4 animate-spin" />{/if}{uiText("library.deleteFolderConfirm")}</button></div></div>
    </Modal>
    <Modal isOpen={!!deletingInstance} title={uiText("library.deleteInstanceTitle")} showClose={!deletingInstanceBusy} onClose={() => { if (!deletingInstanceBusy) deletingInstance = null; }}>
        <div class="space-y-5"><p class="text-sm text-fg">{uiText("library.deleteInstanceQuestion", {name: deletingInstance?.name ?? ""})}</p><p class="text-sm leading-relaxed text-danger">{uiText("library.deleteInstanceDesc")}</p>{#if deletingInstanceError}<p role="alert" class="text-sm text-danger">{deletingInstanceError}</p>{/if}<div class="flex justify-end gap-3"><button class={launcherButton({variant:'secondary'})} disabled={deletingInstanceBusy} onclick={() => deletingInstance = null}>{uiText("common.cancel")}</button><button class={launcherButton({variant:'danger'})} disabled={deletingInstanceBusy} aria-busy={deletingInstanceBusy} onclick={deleteInstance}>{#if deletingInstanceBusy}<LoaderCircle class="h-4 w-4 animate-spin" />{/if}{uiText("library.deleteInstanceConfirm")}</button></div></div>
    </Modal>
{/if}



<style>
	.home-card-in { animation: home-card-in 240ms cubic-bezier(0.2, 0, 0, 1) both; }
	.home-menu-in { animation: home-menu-in 160ms cubic-bezier(0.2, 0, 0, 1) both; transform-origin: bottom right; }
	@keyframes home-card-in { from { opacity: 0; transform: translateY(8px); } to { opacity: 1; transform: translateY(0); } }
	@keyframes home-menu-in { from { opacity: 0; transform: translateY(4px) scale(0.98); } to { opacity: 1; transform: translateY(0) scale(1); } }
	:global(.no-ui-motion) .home-card-in, :global(.no-ui-motion) .home-menu-in,
	:global(.no-anim) .home-card-in, :global(.no-anim) .home-menu-in { animation: none; }
	@media (prefers-reduced-motion: reduce) {
		:global(html:not(.force-ui-motion)) .home-card-in,
		:global(html:not(.force-ui-motion)) .home-menu-in { animation: none; }
	}
</style>
