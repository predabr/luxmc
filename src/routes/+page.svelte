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
	import { onMount } from "svelte";
	import { listenDownloadProgress } from "$lib/api/events";
	import { getSystemSpecs } from "$lib/api";
	import { goto } from "$app/navigation";
	import { preloadRoute } from "$lib/utils/preloadRoute";
	import {
		Play,
		Plus,
		Clock,
		Users,
		ArrowRight,
		Gamepad2,
		Loader2,
		Lock,
		ExternalLink,
		CheckCircle2,
		FolderOpen,
		ChevronDown,
		ChevronUp,
		Search,
		Trash2,
		User,
		MoreVertical,
		Settings,
		Sparkles,
		Layers,
		ArrowLeft,
		ChevronRight,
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
	import { resolveProfileBanner } from "$lib/utils/curatedBanners";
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
	let sortBy = $state<"lastPlayed" | "name" | "version">("lastPlayed");
	let jumpInExpanded = $state(true);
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
				return matchesSearch && matchesGroup;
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

	const jumpInInstances = $derived(
		[...profiles.list]
			.sort((a, b) => (b.lastPlayed || 0) - (a.lastPlayed || 0))
			.slice(0, 3)
	);
</script>

<svelte:window onkeydown={handleHomeKeydown} />

{#if !account.value}

	<div class="login-stage relative min-h-[calc(100dvh-2rem)] w-full flex items-center justify-center p-6 select-none overflow-hidden">
		<div class="login-nebula pointer-events-none" aria-hidden="true"></div>
		<div class="login-stars pointer-events-none" aria-hidden="true"></div>

		<div
			class="auth-surface relative z-10 w-full max-w-[420px] rounded-3xl px-8 py-10 flex flex-col items-center text-center gap-6"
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

			<p class="text-[11px] leading-relaxed text-fg/45">{uiText('ui.d11a68d4702c8eab')}</p>

			<div class="login-footer">
				<button type="button" class="login-icon-btn" onclick={() => (showMsClientIdModal = true)} title={uiText('ui.563dfb14d03e1d7f')}>
					<User class="h-4 w-4" />
					<span>Conta</span>
				</button>
			</div>
		</div>

		<span class="absolute bottom-3 right-4 z-10 text-[11px] font-medium text-fg/35">{appVersion ? `v${appVersion}` : ''}</span>

	{#if showMsClientIdModal}
		<div class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-bg-overlay/80 backdrop-blur-sm" in:fade={{ easing: quintOut, duration: 220 }}>
			<div class="w-full max-w-md rounded-3xl bg-bg-elevated/90 border border-amber-500/30 p-6 shadow-2xl space-y-4" in:fly={{ easing: backOut, y: 20, duration: 260 }}>
				<div class="flex items-center justify-between">
					<div class="flex items-center gap-2.5">
						<Lock class="w-4 h-4 text-amber-400" />
						<h3 class="text-sm font-bold text-fg">{uiText("ui.8321c188043638f2")}</h3>
					</div>
					<button
						type="button"
						class={launcherButton({ variant: "ghost", size: "sm", class: "" })}
						onclick={() => showMsClientIdModal = false}
					>
						✕
					</button>
				</div>

				<p class="text-xs text-fg/60 leading-relaxed">
					{uiText("ui.99f83892f7beaf79")} <span class="text-amber-400 font-bold">{uiText("ui.8726db013948f070")}</span> {uiText("ui.5100f327ab279e1d")} <code class="text-amber-300">http://localhost:8453/callback</code>).
				</p>

				<input
					type="text"
					placeholder={uiText("ui.8fc44ad7924e6bda")}
					bind:value={msClientIdInput}
					class="w-full bg-bg-overlay/40 border border-fg/10 rounded-xl px-4 py-2.5 text-xs text-fg font-mono outline-none focus:border-amber-500/50"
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
						class={launcherButton({ variant: "secondary", size: "sm", class: "flex-1" })}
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

		<div class="flex-1 flex flex-col min-w-0 space-y-6 p-6">

			<header class="home-toolbar flex flex-wrap items-center justify-between gap-4 py-1">
				<div class="flex items-center gap-3">
					<div class="home-nav" role="group" aria-label={uiText("common.back")}>
						<button type="button" class="home-nav-btn" title={uiText("common.back")} aria-label={uiText("common.back")} onclick={() => history.back()}>
							<ArrowLeft class="h-4 w-4" />
						</button>
						<span class="home-nav-sep" aria-hidden="true"></span>
						<button type="button" class="home-nav-btn" title={uiText("ui.859e48c3c9333657")} aria-label={uiText("ui.859e48c3c9333657")} onclick={() => history.forward()}>
							<ChevronRight class="h-4 w-4" />
						</button>
					</div>
					<div class="home-crumb">
						<span class="home-crumb-icon"><Home class="h-3.5 w-3.5" /></span>
						<span class="home-crumb-label">{t("nav.home")}</span>
					</div>
				</div>

				<div class="flex items-center gap-2">
					{#if isLaunching || appState.isGameRunning}
						{@const playingLabel = t("home.playingNow") !== "home.playingNow" ? t("home.playingNow") : uiText("ui.476e526adee711e8")}
						<div
							role="status"
							class="inline-flex items-center gap-2.5 rounded-xl border border-fg/[0.1] bg-bg-elevated/95 px-3 py-1.5 text-xs shadow-sm"
						>
							{#if isLaunching}
								<span class="h-2 w-2 shrink-0 rounded-full bg-warning animate-pulse" aria-hidden="true"></span>
								<span class="max-w-[220px] truncate font-medium text-fg-muted">
									{launchStatusText || uiText("instanceSettingsNav.startingGame")}
								</span>
							{:else}
								<span class="h-2 w-2 shrink-0 rounded-full bg-success animate-pulse" aria-hidden="true"></span>
								<span class="inline-flex min-w-0 items-center gap-1.5">
									<span class="font-medium text-fg-muted">{playingLabel}</span>
									<span class="max-w-[180px] truncate font-semibold text-fg">
										{appState.activeGameDetails?.name || "Minecraft"}
									</span>
								</span>
								<span class="h-3.5 w-px bg-fg/[0.1]" aria-hidden="true"></span>
								<a
									href="/logs"
									onpointerenter={() => preloadRoute("/logs")}
									class="inline-flex h-6 items-center gap-1 rounded-lg px-2 text-[11px] font-medium text-fg-muted transition-colors hover:bg-fg/[0.07] hover:text-fg"
									title={uiText("ui.87ec6e29dbf3075c")}
								>
									<Terminal class="h-3 w-3" />
									<span>{uiText("nav.logs")}</span>
								</a>
								<button
									type="button"
									disabled={appState.isStopping}
									onclick={handleStopGame}
									class="inline-flex h-6 cursor-pointer items-center gap-1 rounded-lg border border-danger/25 bg-danger/10 px-2 text-[11px] font-semibold text-danger transition-colors hover:bg-danger/18 disabled:opacity-50"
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

			{#if jumpInInstances.length > 0}
				{@const heroInst = jumpInInstances[0]}
				{@const heroBanner = resolveProfileBanner(heroInst)}
				{@const heroIconSrc = getIconSrc(heroInst.icon)}
				{@const heroIsPixel = heroIconSrc === "/grass_block.png" || heroIconSrc.includes("/branding/loaders/fabric") || heroIconSrc.includes("/branding/loaders/neoforge")}
				{@const heroRunning = appState.isGameRunning && appState.activeGameDetails?.profileId === heroInst.id}
				{@const heroLaunching = (isLaunching || appState.isLaunching) && (launchingProfileId === heroInst.id || appState.launchingProfileId === heroInst.id)}
				{@const heroMins = gamingStats.profileMinutes(heroInst.id)}
				<section class="relative overflow-hidden rounded-2xl border border-fg/[0.08] bg-bg-elevated/95 shadow-soft transition-[border-color] duration-150 hover:border-fg/[0.15]">
					<img
						src={heroBanner}
						alt=""
						aria-hidden="true"
						decoding="async"
						class="pointer-events-none absolute inset-0 h-full w-full object-cover opacity-40"
					/>
					<div class="pointer-events-none absolute inset-0 bg-gradient-to-r from-bg-elevated/96 via-bg-elevated/84 to-bg-elevated/60"></div>
					<div class="relative z-10 flex flex-col justify-between gap-4 p-5 sm:flex-row sm:items-center">
						<div class="flex min-w-0 items-center gap-4">
							<a
								href={`/instances/${heroInst.id}`}
								onpointerenter={() => preloadRoute(`/instances/${heroInst.id}`)}
								class="flex h-16 w-16 shrink-0 items-center justify-center overflow-hidden rounded-[14px] border border-fg/[0.1] bg-bg-subtle/80 shadow-soft transition-transform duration-150 hover:scale-[1.03]"
							>
								<img
									src={heroIconSrc}
									alt={heroInst.name}
									decoding="async"
									class={heroIsPixel ? "h-full w-full p-1.5 object-contain [image-rendering:pixelated]" : "h-full w-full object-cover"}
									onerror={(e) => { (e.currentTarget as HTMLImageElement).src = "/grass_block.png"; (e.currentTarget as HTMLImageElement).className = "h-full w-full p-1.5 object-contain [image-rendering:pixelated]"; }}
								/>
							</a>
							<div class="min-w-0 space-y-1">
								<div class="flex flex-wrap items-center gap-2">
									<span class="rounded-lg border border-brand-400/30 bg-brand-500/15 px-2.5 py-0.5 text-[10px] font-bold uppercase tracking-wider text-brand-300">
										Continuar jogando
									</span>
									{#if heroMins > 0}
										<span class="inline-flex items-center gap-1 text-[11px] font-medium text-fg-muted">
											<Clock class="h-3 w-3" />
											{heroMins >= 60 ? `${Math.floor(heroMins / 60)}h ${heroMins % 60}m` : `${heroMins}m`}
										</span>
									{/if}
								</div>
								<a
									href={`/instances/${heroInst.id}`}
									onpointerenter={() => preloadRoute(`/instances/${heroInst.id}`)}
									class="block truncate text-xl font-black tracking-tight text-fg transition-colors hover:text-brand-400"
								>
									{heroInst.name}
								</a>
								<div class="flex flex-wrap items-center gap-2 pt-0.5 text-[11px] text-fg-muted">
									<span>Total no Luxmc: <strong class="text-fg">{gamingStats.formattedTotalTime}</strong></span>
									<span>·</span>
									<span><strong class="text-fg">{profiles.list.length}</strong> {profiles.list.length === 1 ? "instância" : "instâncias"}</span>
									{#if heroInst.ramMb && heroInst.ramMb > 0}
										<span>·</span>
										<span>{(heroInst.ramMb / 1024).toFixed(1)} GB RAM</span>
									{/if}
								</div>
							</div>
						</div>

						<div class="flex flex-wrap items-center gap-2 shrink-0">
							{#if heroRunning}
								<button
									type="button"
									disabled={appState.isStopping}
									onclick={handleStopGame}
									class={launcherButton({ variant: "danger", size: "lg", class: "gap-2" })}
								>
									{#if appState.isStopping}
										<Loader2 class="h-4 w-4 animate-spin" />
										<span>{uiText("ui.ea90df15a5385905")}</span>
									{:else}
										<Square class="h-4 w-4 fill-current" />
										<span>{uiText("ui.d36c5e504eb7c04c")}</span>
									{/if}
								</button>
							{:else}
								<button
									type="button"
									disabled={isLaunching || appState.isLaunching}
									onclick={() => handleLaunch(heroInst)}
									class={launcherButton({ variant: "primary", size: "lg", class: "gap-2 px-6" })}
								>
									{#if heroLaunching}
										<Loader2 class="h-4 w-4 animate-spin" />
										<span>{appState.launchStatusText || "Iniciando..."}</span>
									{:else}
										<Play class="h-4 w-4 fill-current" />
										<span>{uiText("instances.play")}</span>
									{/if}
								</button>
							{/if}
							<a
								href="/mods"
								class={launcherButton({ variant: "secondary", size: "md", class: "gap-1.5" })}
							>
								<Package class="h-3.5 w-3.5 text-brand-400" />
								<span>Mods</span>
							</a>
							<a
								href="/friends"
								class={launcherButton({ variant: "secondary", size: "md", class: "gap-1.5" })}
							>
								<Users class="h-3.5 w-3.5 text-success" />
								<span>Amigos & LAN</span>
							</a>
							<a
								href={`/hosting/server?profile=${encodeURIComponent(heroInst.id)}`}
								class={launcherButton({ variant: "secondary", size: "md", class: "gap-1.5" })}
								title="Criar ou abrir servidor local para esta instância"
							>
								<Server class="h-3.5 w-3.5 text-amber-400" />
								<span>Servidor</span>
							</a>
						</div>
					</div>
				</section>
			{/if}

			<section class="space-y-3">
				<div class="flex items-center justify-between">
					<button
						type="button"
						onclick={() => jumpInExpanded = !jumpInExpanded}
						class={launcherButton({ variant: "ghost", size: "sm", class: "flex items-center gap-2 uppercase tracking-wider" })}
					>
						<span>{t("library.jumpIn")}</span>
						{#if jumpInExpanded}
							<ChevronUp class="w-4 h-4 text-fg/40" />
						{:else}
							<ChevronDown class="w-4 h-4 text-fg/40" />
						{/if}
					</button>
				</div>

				{#if jumpInExpanded}
					{#if jumpInInstances.length === 0}
						<div class="p-6 rounded-2xl bg-bg-elevated/95 border border-fg/[0.08] text-center space-y-2.5">
							<p class="text-xs text-fg-muted">{uiText("ui.88282960c9bdaa99")}</p>
							<button
								type="button"
								onclick={() => showCreateModal = true}
								class="inline-flex h-9 cursor-pointer items-center gap-1.5 rounded-[10px] border border-brand-400/40 bg-brand-500 px-3.5 text-xs font-bold text-brand-foreground shadow-sm transition-[background-color,border-color,transform] duration-150 hover:-translate-y-0.5 hover:border-brand-300/65 hover:bg-brand-400 active:scale-[0.98]"
							>
								<Plus class="h-4 w-4 stroke-[2.5]" />
								<span>{uiText("ui.8f652a01b5f78123")}</span>
							</button>
						</div>
					{:else}
						<div class="space-y-2.5" transition:slide={{ easing: quintOut, duration: 240 }}>
							{#each jumpInInstances as inst (inst.id)}
								{@const tileCol = getInstanceTileColor(inst.id || inst.name)}
								{@const instIconSrc = getIconSrc(inst.icon)}
								<div class="flex flex-wrap items-center justify-between gap-3 p-3 rounded-xl bg-bg-elevated/95 hover:bg-bg-elevated border border-fg/[0.08] hover:border-brand-400/35 transition-[background-color,border-color,transform] duration-150 hover:-translate-y-0.5 group shadow-sm">
									<a href={`/instances/${inst.id}`} onpointerenter={() => preloadRoute(`/instances/${inst.id}`)} class="flex flex-1 items-center gap-3.5 min-w-[220px] rounded-xl focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400">
										<div class="w-12 h-12 rounded-[12px] overflow-hidden shrink-0 flex items-center justify-center shadow-inner {instIconSrc !== '/grass_block.png' ? 'bg-bg-subtle border border-fg/[0.08]' : tileCol.bg}">
											{#if instIconSrc !== '/grass_block.png'}
											{@const listIsPixel = instIconSrc.includes("/branding/loaders/fabric") || instIconSrc.includes("/branding/loaders/neoforge")}
												<img loading="eager" decoding="async"
													src={instIconSrc}
													alt={inst.name}
													class={listIsPixel ? "h-full w-full object-contain p-1.5 [image-rendering:pixelated]" : "h-full w-full object-cover"}
													onerror={(e) => { (e.currentTarget as HTMLImageElement).src = '/grass_block.png'; (e.currentTarget as HTMLImageElement).className = 'h-full w-full p-1.5 object-contain [image-rendering:pixelated]'; }}
												/>
											{:else}
												<img loading="eager" decoding="async"
													src="/grass_block.png"
													alt={inst.name}
													class="h-full w-full p-1.5 object-contain [image-rendering:pixelated]"
												/>
											{/if}
										</div>

										<div class="min-w-0 space-y-0.5">
											<div class="flex flex-wrap items-center gap-2">
												<h3 class="text-sm font-bold text-fg truncate leading-tight group-hover:text-brand-500 transition-colors">
													{inst.name}
												</h3>
												{#if !inst.lastPlayed}
													<span class="inline-flex items-center gap-1 px-2.5 py-0.5 rounded-full text-[10px] font-extrabold bg-brand-500/15 text-brand-500 border border-brand-500/30">
														<Sparkles class="w-2.5 h-2.5" /> {t("library.newInstanceBadge")}
													</span>
												{/if}
											</div>

											<div class="flex flex-wrap items-center gap-2 text-[11px] text-fg/50">
												<span class="font-semibold text-fg/70">
													{inst.loader} {inst.mcVersion}
												</span>
												<span>•</span>
												{#if inst.lastPlayed}
													<span>{lastSeenLabel(new Date(inst.lastPlayed > 1e11 ? inst.lastPlayed : inst.lastPlayed * 1000).toISOString())}</span>
												{:else}
													<span>{t("library.neverPlayed")}</span>
												{/if}
											</div>
										</div>
									</a>

									<div class="ml-auto flex items-center gap-2 shrink-0">
										{#if isLaunching && launchingProfileId === inst.id}
											<button
												type="button"
												disabled
												class={launcherButton({ variant: "primary", size: "sm", class: "flex items-center gap-1.5 opacity-70" })}
											>
												<Loader2 class="w-3.5 h-3.5 animate-spin text-brand-foreground" />
												<span aria-live="polite">{launchStatusText || "Iniciando…"}</span>
											</button>
										{:else if appState.isGameRunning && appState.activeGameDetails?.profileId === inst.id}
											<button
												type="button"
												disabled={appState.isStopping}
												onclick={handleStopGame}
												class={launcherButton({ variant: "danger", size: "sm", class: "flex items-center gap-1.5 disabled:opacity-50" })}
												title={uiText("ui.e4027f055ce88dd0")}
											>
												{#if appState.isStopping}
													<Loader2 class="w-3.5 h-3.5 animate-spin" />
													<span>{uiText("ui.ea90df15a5385905")}</span>
												{:else}
													<Square class="w-3.5 h-3.5 fill-current" />
													<span>{uiText("ui.d36c5e504eb7c04c")}</span>
												{/if}
											</button>
										{:else}
											{@const isThisLaunching = (isLaunching || appState.isLaunching) && (launchingProfileId === inst.id || appState.launchingProfileId === inst.id)}
											<button
												type="button"
												onclick={() => handleLaunch(inst)}
												disabled={isLaunching || appState.isLaunching}
												class={launcherButton({ variant: "primary", size: "sm", class: "flex items-center gap-1.5 disabled:opacity-50" })}
												title={isThisLaunching ? (appState.launchStatusText || uiText("ui.dc0546b3e22c8f9e")) : uiText("instances.play")}
											>
												{#if isThisLaunching}
													<Loader2 class="w-3.5 h-3.5 animate-spin" />
													<span>{appState.launchStatusText || uiText("ui.dc0546b3e22c8f9e")}</span>
												{:else}
													<Play class="w-3.5 h-3.5 fill-current" />
													<span>{uiText("instances.play")}</span>
												{/if}
											</button>
										{/if}

										<div class="relative">
											<button
												type="button"
												onclick={(e) => {
													e.stopPropagation();
													activeContextMenuId = activeContextMenuId === inst.id ? null : inst.id;
												}}
												aria-label={uiText("ui.1bf82bb374333f9d", {arg0: (inst.name)})}
                                                aria-expanded={activeContextMenuId === inst.id}
                                                class={launcherButton({ variant: "secondary", size: "icon", class: "" })}
											>
												<MoreVertical class="w-4 h-4" />
											</button>

											{#if activeContextMenuId === inst.id}
												<div
													class="home-instance-menu absolute right-0 top-full z-50 mt-2 flex w-56 flex-col gap-1 rounded-2xl border border-border bg-bg-elevated p-2 shadow-elevated"
													transition:fly={{ easing: backOut, y: -6, duration: 180 }}
												>
													<button
														type="button"
														onpointerenter={() => preloadRoute(`/instances/${inst.id}`)}
														onpointerdown={() => preloadRoute(`/instances/${inst.id}`, true)}
														onclick={() => { activeContextMenuId = null; void goto(`/instances/${inst.id}`); }}
														class={launcherButton({ variant: "ghost", size: "sm", class: "w-full justify-start text-left gap-2 whitespace-nowrap" })}
													>
														<Settings class="w-3.5 h-3.5 text-fg/60" /> {uiText("ui.286eb0604961b4d1")}
													</button>
													<button
														type="button"
														onclick={() => void instancesOpenFolder(inst.id).catch((e) => toast(String(e), "error"))}
														class={launcherButton({ variant: "ghost", size: "sm", class: "w-full justify-start text-left gap-2 whitespace-nowrap" })}
													>
														<FolderOpen class="w-3.5 h-3.5 text-fg/60" /> {uiText("screenshots.openFolder")}
													</button>
													<button
														type="button"
														onclick={() => {
                                                        activeContextMenuId = null;
                                                        deletingInstanceError = '';
                                                        deletingInstance = inst;
														}}
														class={launcherButton({ variant: "ghostDanger", size: "sm", class: "w-full justify-start text-left gap-2 whitespace-nowrap" })}
													>
														<Trash2 class="w-3.5 h-3.5" /> {uiText("instances.deleteConfirmTitle")}
													</button>
												</div>
											{/if}
										</div>
									</div>
								</div>
							{/each}
						</div>
					{/if}
				{/if}
			</section>

			<section class="space-y-4 pb-8">

				<div class="space-y-3">
					<h2 class="text-lg font-black text-fg tracking-tight">
						{t("library.title")}
					</h2>

					<div class="flex flex-wrap items-center gap-2.5">
						<div class="relative min-w-[180px] flex-1">
							<Search class="w-3.5 h-3.5 absolute left-3.5 top-1/2 -translate-y-1/2 text-fg-subtle pointer-events-none" />
							<input
								bind:this={homeSearchInput}
								type="text"
								placeholder={`${t("common.search")} (Ctrl+F)`}
								bind:value={searchQuery}
								class="w-full bg-bg-elevated/95 border border-fg/[0.1] rounded-xl pl-9 pr-8 py-2.5 text-xs text-fg placeholder:text-fg-subtle outline-none focus:border-brand-500/70 focus:bg-bg-elevated transition-[background-color,border-color] duration-150"
							/>
							{#if searchQuery}
								<button
									type="button"
									aria-label="Limpar busca"
									onclick={() => (searchQuery = "")}
									class="absolute right-2 top-1/2 grid h-5 w-5 -translate-y-1/2 cursor-pointer place-items-center rounded-lg text-fg-subtle hover:bg-fg/[0.08] hover:text-fg transition-colors"
								>
									<X class="h-3 w-3" />
								</button>
							{/if}
						</div>

						<button
							type="button"
							onclick={() => showNewGroupPrompt = true}
							class={launcherButton({ variant: "secondary", size: "sm", class: "flex items-center gap-1.5 shrink-0" })}
						>
							<FolderPlus class="w-4 h-4 text-fg" />
							<span class="font-semibold text-fg">{t("library.newGroup")}</span>
						</button>

						<button
							type="button"
							onclick={() => showCreateModal = true}
							class="inline-flex h-9 shrink-0 cursor-pointer items-center gap-1.5 rounded-[10px] border border-brand-400/40 bg-brand-500 px-3.5 text-xs font-bold text-brand-foreground shadow-sm transition-[background-color,border-color,transform] duration-150 hover:-translate-y-0.5 hover:border-brand-300/65 hover:bg-brand-400 active:scale-[0.98]"
						>
							<Plus class="h-4 w-4 stroke-[2.5]" />
							<span>{t("library.newInstance")}</span>
						</button>
					</div>

					<div class="flex items-center gap-2 flex-wrap">
                        <GlassSelect icon={ArrowUpDown} bind:value={sortBy} label={uiText("ui.bffb787c611dc6a7")} options={[{value:"lastPlayed",label:uiText("ui.3068eba03d591c16")},{value:"name",label:uiText("instances.sortName")},{value:"version",label:uiText("instances.sortVersion")}]} />
					</div>
				</div>


                <input bind:this={folderImageInput} data-folder-image-input type="file" accept="image/png,image/jpeg,image/webp,image/gif" class="hidden" tabindex="-1" onchange={uploadFolderImage} />
                {#if selectedGroup !== null}
                    <div class="flex items-center gap-3" aria-label={uiText('library.folderPath')}>
                        <button type="button" data-library-back class={launcherButton({variant:'secondary',size:'sm'})}
                            ondragover={event => { if (event.dataTransfer?.types.includes('application/x-luxmc-instance')) { event.preventDefault(); event.dataTransfer.dropEffect='move'; } }}
                            ondrop={event => dropIntoGroup(event,'')} onclick={() => selectedGroup=null}><ArrowLeft class="h-4 w-4" />{uiText('library.title')}</button>
                        <ChevronRight class="h-4 w-4 text-fg-muted" /><span class="truncate text-sm font-semibold text-fg">{selectedGroup}</span>
                        <button type="button" class={launcherButton({variant:'ghostDanger',size:'icon',class:'ml-auto'})} aria-label={`Excluir pasta ${selectedGroup}`} onclick={() => { deletingFolder = selectedGroup || ''; deletingFolderError = ''; }}><Trash2 class="h-4 w-4" /></button>
                    </div>
                {/if}

				{#if showNewGroupPrompt}
					<div class="p-3.5 rounded-2xl bg-bg-elevated/90 border border-brand-500/30 flex items-center gap-2.5" in:slide={{ easing: quintOut, duration: 220 }}>
						<input
							type="text"
							placeholder={uiText("ui.bf96010119f10b2f")}
							bind:value={newGroupName}
							class="flex-1 bg-black/40 border border-fg/10 rounded-xl px-3 py-2 text-xs text-fg outline-none focus:border-brand-500"
							onkeydown={(e) => { if (e.key === "Enter") handleAddGroup(); }}
						/>
						<button
							type="button"
							onclick={handleAddGroup}
							class={launcherButton({ variant: "primary", size: "sm", class: "" })}
						>
							{uiText("ui.967bcf34a9138e10")}
						</button>
						<button
							type="button"
							onclick={() => showNewGroupPrompt = false}
							class={launcherButton({ variant: "secondary", size: "sm", class: "" })}
						>
							{uiText("common.cancel")}
						</button>
					</div>
				{/if}

				{#if filteredProfiles.length === 0 && !visibleFolders.length}
					<div class="p-12 rounded-2xl bg-bg-elevated/95 border border-fg/[0.08] text-center space-y-3">
						<Layers class="w-8 h-8 text-fg-subtle mx-auto" />
						<p class="text-sm text-fg-muted">{uiText("ui.7c552b2c03b6eb16")}</p>
						<button
							type="button"
							onclick={() => { searchQuery = ""; selectedGroup = null; }}
							class={launcherButton({ variant: "ghost", size: "sm", class: "hover:underline" })}
						>
							{uiText("ui.fade927f9c6169bd")}
						</button>
					</div>
				{:else}
					<div class="home-instance-grid grid grid-cols-[repeat(auto-fill,minmax(min(220px,100%),1fr))] gap-5">
                        {#if selectedGroup === null}
                            {#each visibleFolders as folder (folder)}
                                <div class="relative">
                                <button type="button" data-library-folder={folder} aria-label={uiText('library.openFolder', {name:folder})}
                                    class="library-folder-card h-full w-full min-h-[232px] rounded-2xl border p-5 text-center shadow-soft transition-[background-color,border-color,transform] duration-150 {groupHover === folder ? 'border-brand-500 bg-brand-500/10' : 'border-fg/[0.08] bg-bg-elevated/95 hover:border-brand-400/40 hover:bg-bg-elevated'}"
                                    disabled={!!movingProfile} ondragover={event => { if (event.dataTransfer?.types.includes('application/x-luxmc-instance')) { event.preventDefault(); groupHover=folder; event.dataTransfer.dropEffect='move'; } }}
                                    ondragleave={() => groupHover=null} ondrop={event => dropIntoGroup(event,folder)} onclick={() => selectedGroup=folder}>
                                    <div class="relative mx-auto flex h-28 w-28 items-center justify-center overflow-hidden rounded-[14px] bg-brand-500/10">
                                        <FolderOpen class="h-16 w-16 text-brand-400" />
                                        {#if folderImage(folder)}<img data-folder-image src={folderImage(folder)} alt="" loading="eager" decoding="async" class="absolute inset-0 h-full w-full bg-bg-elevated object-cover" onload={event => { (event.currentTarget as HTMLImageElement).style.visibility='visible'; }} onerror={event => { (event.currentTarget as HTMLImageElement).style.visibility='hidden'; }} />{/if}
                                    </div>
                                    <span class="mt-5 block line-clamp-2 text-base font-bold text-fg">{folder}</span>
                                    <span class="mt-2 block text-xs text-fg-muted">{groupMembers(folder).length} · {uiText('library.folderItems')}</span>
                                    <span class="mt-2 block text-[10px] text-fg-subtle">{uiText('library.dropHere')}</span>
                                </button>
                                <div class="absolute right-2 top-2 flex gap-1">
                                    <button type="button" class={launcherButton({variant:'ghostDanger',size:'icon',class:'h-9 w-9'})} aria-label={`Excluir pasta ${folder}`} title={`Excluir pasta ${folder}`} onclick={() => { deletingFolder = folder; deletingFolderError = ''; }}><Trash2 class="h-4 w-4" /></button>
                                    <button type="button" class={launcherButton({variant:'secondary',size:'icon',class:'h-9 w-9'})} disabled={folderImageBusy} aria-label={uiText('library.chooseFolderImage', {name:folder})} title={uiText('library.chooseFolderImage', {name:folder})} onclick={() => chooseFolderImage(folder)}>{#if folderImageBusy && folderImageTarget === folder}<LoaderCircle class="h-4 w-4 animate-spin" />{:else}<ImagePlus class="h-4 w-4" />{/if}</button>
                                    {#if folderImage(folder)}<button type="button" class={launcherButton({variant:'ghostDanger',size:'icon',class:'h-9 w-9'})} disabled={folderImageBusy} aria-label={uiText('library.removeFolderImage', {name:folder})} title={uiText('library.removeFolderImage', {name:folder})} onclick={() => removeFolderImage(folder)}><X class="h-4 w-4" /></button>{/if}
                                </div>
                                {#if folderImageBusy && folderImageTarget === folder}<p role="status" class="absolute inset-x-3 bottom-2 rounded-lg bg-bg-elevated px-2 py-1 text-center text-[10px] text-fg-muted">{uiText('publicProfile.processingImage')}</p>{/if}
                                </div>
                            {/each}
                        {/if}
						{#each filteredProfiles as inst (inst.id)}
							{@const tileCol = getInstanceTileColor(inst.id || inst.name)}
							{@const cardIconSrc = getIconSrc(inst.icon)}
							{@const isThisLaunching = (isLaunching || appState.isLaunching) && (launchingProfileId === inst.id || appState.launchingProfileId === inst.id)}
							<div
								role="button"
								tabindex="0"
								draggable={!movingProfile}
                                ondragstart={event => { if (event.dataTransfer) { event.dataTransfer.setData('application/x-luxmc-instance',inst.id); event.dataTransfer.effectAllowed='move'; } }}
                                ondragend={() => groupHover=null}
                                class="home-instance-card focus-within:z-30 rounded-2xl bg-bg-elevated/95 hover:bg-bg-elevated border border-fg/[0.08] hover:border-brand-400/40 transition-[background-color,border-color,transform] duration-150 p-5 flex flex-col justify-between group relative shadow-soft cursor-pointer min-h-[232px]"
								onpointerenter={() => preloadRoute(`/instances/${inst.id}`)}
								onpointerdown={event => { if (!(event.target instanceof Element && event.target.closest('button,a,input,select,textarea'))) preloadRoute(`/instances/${inst.id}`, true); }}
								onclick={event => { if (event.target instanceof Element && event.target.closest("button,select,label,input,a")) return; void goto(`/instances/${inst.id}`); }}
								onkeydown={(e) => { if (e.target === e.currentTarget && (e.key === "Enter" || e.key === " ")) { e.preventDefault(); void goto(`/instances/${inst.id}`); } }}
							>

								<button
									type="button"
									aria-label={inst.favorite ? "Remover dos favoritos" : "Favoritar instância"}
									title={inst.favorite ? "Remover dos favoritos" : "Favoritar instância"}
									onclick={(e) => {
										e.stopPropagation();
										void toggleHomeFavorite(inst);
									}}
									class="absolute right-3 top-3 z-10 grid h-7 w-7 cursor-pointer place-items-center rounded-full border border-fg/[0.1] bg-bg/65 text-fg-muted transition-colors hover:border-warning/45 hover:text-warning {inst.favorite ? 'text-warning' : 'opacity-0 group-hover:opacity-100'}"
								>
									<Star class="h-3.5 w-3.5 {inst.favorite ? 'fill-warning text-warning' : ''}" />
								</button>

								<div class="w-full flex-1 flex items-center justify-center relative my-2">
									<div class="home-instance-icon w-28 h-28 rounded-[14px] flex items-center justify-center overflow-hidden {cardIconSrc !== '/grass_block.png' ? 'bg-bg-subtle border border-fg/[0.08]' : tileCol.bg}">
										{#if cardIconSrc !== '/grass_block.png'}
									{@const tileIsPixel = cardIconSrc.includes("/branding/loaders/fabric") || cardIconSrc.includes("/branding/loaders/neoforge")}
											<img loading="eager" decoding="async"
												src={cardIconSrc}
												alt={inst.name}
												class={tileIsPixel ? "h-full w-full object-contain p-2.5 [image-rendering:pixelated]" : "h-full w-full object-cover"}
												onerror={(e) => { (e.currentTarget as HTMLImageElement).src = '/grass_block.png'; (e.currentTarget as HTMLImageElement).className = 'w-24 h-24 object-contain drop-shadow-md'; }}
											/>
										{:else}
											<img loading="eager" decoding="async"
												src="/grass_block.png"
												alt={inst.name}
												class="w-24 h-24 object-contain drop-shadow-md"
											/>
										{/if}
									</div>

									{#if appState.isGameRunning && appState.activeGameDetails?.profileId === inst.id}
										<button
											type="button"
											disabled={appState.isStopping}
											onclick={(e) => {
												e.stopPropagation();
												void handleStopGame();
											}}
											class={launcherButton({ variant: "danger", size: "icon", class: "absolute bottom-0 right-0 z-10 h-10 w-10 rounded-full shadow-md" })}
											aria-label={`Parar ${inst.name}`}
											title={uiText("ui.d36c5e504eb7c04c")}
										>
											{#if appState.isStopping}
												<Loader2 class="w-4 h-4 animate-spin" />
											{:else}
												<Square class="w-4 h-4 fill-current" />
											{/if}
										</button>
									{:else}
										<button
											type="button"
											onclick={(e) => {
												e.stopPropagation();
												handleLaunch(inst);
											}}
											disabled={isLaunching || appState.isLaunching}
											class={launcherButton({ variant: "play", size: "icon", class: "absolute bottom-0 right-0 z-10 h-10 w-10 rounded-full shadow-md" })}
											aria-label={`${uiText("instances.play")} ${inst.name}`}
											title={isThisLaunching ? (appState.launchStatusText || uiText("ui.dc0546b3e22c8f9e")) : uiText("instances.play")}
										>
											{#if isThisLaunching}
												<Loader2 class="w-4 h-4 animate-spin" />
											{:else}
												<Play class="w-4 h-4 fill-current ml-0.5" />
											{/if}
										</button>
									{/if}
								</div>

								<div class="w-full space-y-1 text-center mt-2 px-1">
									<h3 title={inst.name} class="text-base font-bold text-fg transition-colors line-clamp-2 leading-snug">
										{inst.name}
									</h3>
									<p class="text-xs text-fg-muted truncate font-medium">
										{inst.loader} • {inst.mcVersion}
									</p>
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

    <Modal isOpen={!!deletingFolder} title="Excluir pasta da biblioteca" showClose={!deletingFolderBusy} onClose={() => { if (!deletingFolderBusy) deletingFolder = ''; }}>
        <div class="space-y-5"><p class="text-sm text-fg">Excluir a pasta <strong>{deletingFolder}</strong>?</p><p class="text-sm leading-relaxed text-fg-muted">As {groupMembers(deletingFolder).length} instâncias desta pasta voltam para a biblioteca. Seus arquivos, mods e mundos são preservados.</p>{#if deletingFolderError}<p role="alert" class="text-sm text-danger">{deletingFolderError}</p>{/if}<div class="flex justify-end gap-3"><button class={launcherButton({variant:'secondary'})} disabled={deletingFolderBusy} onclick={() => deletingFolder = ''}>Cancelar</button><button class={launcherButton({variant:'danger'})} disabled={deletingFolderBusy} aria-busy={deletingFolderBusy} onclick={deleteLibraryFolder}>{#if deletingFolderBusy}<LoaderCircle class="h-4 w-4 animate-spin" />{/if}Excluir pasta</button></div></div>
    </Modal>
    <Modal isOpen={!!deletingInstance} title="Excluir instância" showClose={!deletingInstanceBusy} onClose={() => { if (!deletingInstanceBusy) deletingInstance = null; }}>
        <div class="space-y-5"><p class="text-sm text-fg">Excluir definitivamente <strong>{deletingInstance?.name}</strong>?</p><p class="text-sm leading-relaxed text-danger">Os mundos, mods e arquivos desta instância serão removidos do disco.</p>{#if deletingInstanceError}<p role="alert" class="text-sm text-danger">{deletingInstanceError}</p>{/if}<div class="flex justify-end gap-3"><button class={launcherButton({variant:'secondary'})} disabled={deletingInstanceBusy} onclick={() => deletingInstance = null}>Cancelar</button><button class={launcherButton({variant:'danger'})} disabled={deletingInstanceBusy} aria-busy={deletingInstanceBusy} onclick={deleteInstance}>{#if deletingInstanceBusy}<LoaderCircle class="h-4 w-4 animate-spin" />{/if}Excluir definitivamente</button></div></div>
    </Modal>
{/if}
