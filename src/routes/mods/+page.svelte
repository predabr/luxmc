<script lang="ts">
import { translateUi as uiText, currentUiLocale } from "$lib/i18n/useTranslation.svelte";
    import { button as launcherButton } from "$lib/components/ui/button";
    import { openUrl } from "@tauri-apps/plugin-opener";
    import { button } from "$lib/components/ui/button";
	import { onMount, untrack } from "svelte";
	import { page } from "$app/state";
	import { deepLinks } from "$lib/stores/deepLinks.svelte";
	import type { DeepLinkAction } from "$lib/utils/deepLink";
	import {
		Search, LayoutGrid, Grid2X2, Grip, Image, Loader2, AlertTriangle, Rows3, Square,
		Check, ChevronLeft, ChevronRight, ChevronDown, Server,
		Sparkles, Package, ArrowUpRight, X, Heart, Info, SlidersHorizontal, MoreHorizontal, Star, History
	} from "lucide-svelte";
	import { catalogCompatibility, matchesContentLoader } from "$lib/utils/catalogCompatibility";
	import { itemHasExcludedTag, itemMatchesEnvironment, type CatalogEnvironment } from "$lib/utils/catalogFilters";
	import { contentSourceLabel } from "$lib/utils/contentSource";
	import { galleryLoading, galleryThumbnailUrl, preloadGalleryImages } from "$lib/utils/catalogGallery";
	import { processDescriptionMedia, YOUTUBE_ID_PATTERN } from "$lib/utils/descriptionMedia";
	import { profiles } from "$lib/stores/profiles.svelte";
    import { settings } from '$lib/stores/settings.svelte';
	import { modpackInstallation } from "$lib/stores/modpackInstallation.svelte";
	import { modpackUpdates } from "$lib/stores/modpackUpdates.svelte";
	import { startVisibleInterval } from "$lib/utils/visiblePolling";
	import { downloadActivity, type DownloadKind } from "$lib/stores/downloadActivity.svelte";
	import {
		modsSearch, modsVersions, modsVersionHistory, modsInstall, modsList, modsPluginServers, modsProjectDetails, modsChangelog, modsCheckUpdates, modsUpdate,
		modsDownloadToTemp, instanceImportMrpack, instanceImportModpack, instanceCancelImport,
		curseforgeStatus,
		type ModProjectDetails, type ModVersion, type ModSearchResultItem, type ModUpdateItem, type PluginServerTarget
	} from "$lib/api";
	import { listen } from "$lib/api/client";
	import { catalogCacheKey, onCatalogCacheUpdate } from "$lib/api/catalogCache";
	import CatalogResults from "$lib/components/mods/CatalogResults.svelte";
	import CatalogNavigation from "$lib/components/mods/CatalogNavigation.svelte";
	import ModCard from "$lib/components/mods/ModCard.svelte";
	import ModCardList from "$lib/components/mods/ModCardList.svelte";
	import ModSearchBar from "$lib/components/mods/ModSearchBar.svelte";
	import ModDetailView from "$lib/components/mods/ModDetailView.svelte";
    import ModChangelog from '$lib/components/mods/ModChangelog.svelte';
	import ModVersionPicker from "$lib/components/mods/ModVersionPicker.svelte";
	import ServerCard from "$lib/components/mods/ServerCard.svelte";
	import ServerFilters from "$lib/components/mods/ServerFilters.svelte";
	import ServerPlayModal from "$lib/components/mods/ServerPlayModal.svelte";
	import { catalogServersSearch, type PublicServer, type PublicServerSort, type PublicServerType } from "$lib/api/catalogServers";
	import {
		entryFromServer, loadServerLibrary, recordServerPlay, serverFromEntry, setServerFavorite, upsertLibraryEntry,
		type ServerLibraryEntry, type ServerLibraryView
	} from "$lib/components/mods/serverLibraryAdapter";
	import { compatibleInstances, obviousInstance, type ServerPlayContext } from "$lib/components/mods/serverPlayChoice";
	import { joinWorld } from "$lib/utils/directJoin";
	import ModpackInstaller from "$lib/components/mods/ModpackInstaller.svelte";
	import InstancePickerModal from "$lib/components/mods/InstancePickerModal.svelte";
	import PluginServerPickerModal from "$lib/components/mods/PluginServerPickerModal.svelte";
	import InstallGuideModal from "$lib/components/mods/InstallGuideModal.svelte";
	import LightboxModal from "$lib/components/mods/LightboxModal.svelte";
    import { goto } from '$app/navigation';
	import { favorites } from '$lib/stores/favorites.svelte';
import { catalogTypeState, setCatalogType } from '$lib/stores/catalogType.svelte';
	import { fade } from 'svelte/transition';
    import { pageMotion } from '$lib/actions/pageMotion';
	import GlassSelect from "$lib/components/ui/GlassSelect.svelte";

	let targetInstanceId = $state<string>(profiles.activeId ?? profiles.list[0]?.id ?? "default");
	let catalogSearchInput = $state<HTMLInputElement | null>(null);

	onMount(() => {
		function handleCatalogShortcut(event: KeyboardEvent) {
			if (event.key !== "/" || event.ctrlKey || event.metaKey || event.altKey) return;
			const el = event.target as HTMLElement | null;
			if (el && (el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.tagName === "SELECT" || el.isContentEditable)) return;
			if (!catalogSearchInput) return;
			event.preventDefault();
			catalogSearchInput.focus();
		}
		window.addEventListener("keydown", handleCatalogShortcut);
		const stopUpdates = startVisibleInterval(() => {
			if (targetInstanceId && targetInstanceId !== "default") void refreshInstalledUpdates(targetInstanceId);
			void modpackUpdates.checkLibrary();
		}, 300_000);
		void modpackUpdates.checkLibrary();
		return () => {
			window.removeEventListener("keydown", handleCatalogShortcut);
			stopUpdates();
		};
	});

	$effect(() => {
		const active = profiles.activeId ?? profiles.list[0]?.id;
		if (active && active !== untrack(() => targetInstanceId)) untrack(() => { targetInstanceId = active; });
	});

	function normalizedCatalogType(type = selectedType): string {
		return type.toLowerCase().replace(/\s+/g, "");
	}

	function installedKey(profileId: string, item: { source: string; sourceId: string }, type = selectedType): string {
		return `${profileId}:${normalizedCatalogType(type)}:${item.source}:${item.sourceId}`;
	}

	let showModpackInstallModal = $state(false);
	let modpackToInstall = $state<ModSearchResultItem | null>(null);
	let modpackVersionId = $state<string | undefined>();
	let modpackInstanceName = $state("");
	let modpackRamMb = $state(0);
	const isInstallingModpack = $derived(modpackInstallation.state.busy);
    const cancelRequested = $derived(modpackInstallation.state.cancelling);
	let modpackProgressText = $state("");
	let modpackProgressPercent = $state(0);

	let showInstancePickerModal = $state(false);
	let itemToInstall = $state<{ item: ModSearchResultItem; versionId?: string } | null>(null);
	let showPluginServerPickerModal = $state(false);
	let pluginServers = $state<PluginServerTarget[]>([]);
	let pluginServersLoading = $state(false);
	let pluginServersError = $state("");
	let chosenPluginServerId = $state("");
	let chosenWorldName = $state("");
	let chosenInstanceId = $state<string>(profiles.activeId ?? profiles.list[0]?.id ?? "");

	let curseforgeActive = $state(true);
	let searchQuery = $state("");
	let selectedSource = $state<"all" | "modrinth" | "curseforge" | "ftb" | "atlauncher" | "technic" | "hangar">("all");
	let selectedType = $state("Modpack");
	$effect(() => {
		const next = catalogTypeState.value;
		if (next !== untrack(() => selectedType)) untrack(() => { selectedType = next; });
	});
	$effect(() => {
		const current = selectedType;
		if (current !== untrack(() => catalogTypeState.value)) untrack(() => { setCatalogType(current); });
	});
    $effect(() => {
		if (selectedType === "Plugin" && selectedSource !== "hangar") untrack(() => { selectedSource = "hangar"; });
		if (selectedType !== "Plugin" && selectedSource === "hangar") untrack(() => { selectedSource = "all"; });
		if (selectedType !== "Modpack" && (selectedSource === "ftb" || selectedSource === "atlauncher" || selectedSource === "technic")) untrack(() => { selectedSource = "all"; });
	});
	let selectedLoader = $state<string | null>(null);
	let selectedCategory = $state<string | null>(null);
	let selectedVersion = $state("Qualquer Versão");
	let selectedCompatibility = $state<"all" | "compatible">("all");
	let selectedSort = $state<"downloads" | "relevance" | "updated" | "newest">("downloads");
	const pageSize = $derived(settings.value.catalogPageSize || 36);
	const isServers = $derived(selectedType === "Servers");
	let serverSort = $state<PublicServerSort>("relevance");
	let serverVersion = $state("");
	let serverTypeFilter = $state<PublicServerType>("all");
	let serverCategories = $state<string[]>([]);
	let serverResults = $state<PublicServer[]>([]);
	let serverTotal = $state(0);
	let serverLoading = $state(false);
	let serverError = $state<string | null>(null);
	let serverPage = $state(1);
	let serverHasSearched = $state(false);
	let serverToPlay = $state<PublicServer | null>(null);
	let pendingServerJoin = $state<{ projectId: string; address: string; server: PublicServer } | null>(null);
	let serverLibraryView = $state<ServerLibraryView>("all");
	let serverLibrary = $state<ServerLibraryEntry[]>([]);
	let serverLibraryLoaded = $state(false);
	const serverLibraryById = $derived(new Map(serverLibrary.map(entry => [entry.projectId, entry])));
	const favoriteServers = $derived(serverLibrary.filter(entry => entry.favorite)
		.sort((a, b) => a.name.localeCompare(b.name)));
	const historyServers = $derived(serverLibrary.filter(entry => entry.lastPlayedAt)
		.sort((a, b) => (b.lastPlayedAt ?? "").localeCompare(a.lastPlayedAt ?? "")));
	const libraryServers = $derived.by(() => {
		const source = serverLibraryView === "favorites" ? favoriteServers : historyServers;
		const query = searchQuery.trim().toLowerCase();
		return source.filter(entry =>
			(!query || entry.name.toLowerCase().includes(query) || entry.address.toLowerCase().includes(query)) &&
			(!serverVersion || entry.gameVersions.includes(serverVersion)) &&
			(serverTypeFilter === "all" || (serverTypeFilter === "modded") === (entry.contentKind === "modpack")) &&
			serverCategories.every(category => entry.categories.includes(category)));
	});
	const showServerSections = $derived(serverLibraryView === "all" && serverPage === 1 && !searchQuery.trim() &&
		!serverVersion && serverTypeFilter === "all" && serverCategories.length === 0 &&
		(historyServers.length > 0 || favoriteServers.length > 0));
	async function refreshServerLibrary() {
		try {
			serverLibrary = await loadServerLibrary();
		} catch {
			serverLibrary = [];
		} finally {
			serverLibraryLoaded = true;
		}
	}
	$effect(() => {
		if (selectedType === "Servers" && !serverLibraryLoaded) void refreshServerLibrary();
	});
	const serverTotalPages = $derived(Math.max(1, Math.ceil(serverTotal / pageSize)));
	const serverPageNumbers = $derived.by(() => {
		const windowSize = Math.min(4, serverTotalPages);
		const start = Math.max(1, Math.min(serverPage - 1, serverTotalPages - windowSize + 1));
		return Array.from({ length: windowSize }, (_, index) => start + index);
	});
	$effect(() => {
		const query = page.url.search;
		untrack(() => {
			const params = new URLSearchParams(query);
			const contentTypes: Record<string, string> = { mod: "Mod", modpack: "Modpack", resourcepack: "Resource Pack", shader: "Shader", datapack: "Data Pack", world: "World", plugin: "Plugin", servers: "Servers" };
			selectedType = contentTypes[params.get("type") ?? ""] ?? "Modpack";
			searchQuery = params.get("search") ?? "";
			const profile = profiles.list.find(profile => profile.id === params.get("instance"));
			if (profile) {
				targetInstanceId = profile.id;
				chosenInstanceId = profile.id;
				selectedVersion = profile.mcVersion;
				selectedLoader = selectedType === "Mod" && profile.loader !== "vanilla" ? profile.loader : null;
			}
		});
	});
	let sortMenuOpen = $state(false);
	let overflowMenuOpen = $state(false);
	let viewMode = $state<"grid" | "compact" | "large" | "interactive">(settings.value.catalogViewMode ?? "grid");
	let viewModeChanged = false;
	$effect(() => {
		const savedMode = settings.value.catalogViewMode;
		if (!viewModeChanged && savedMode) untrack(() => viewMode = savedMode);
	});
	function selectViewMode(mode: "grid" | "compact" | "large" | "interactive") {
		viewModeChanged = true;
		viewMode = mode;
		settings.patch({ catalogViewMode: mode });
	}
	type CatalogViewShape = "square" | "row";
	let viewShape = $state<CatalogViewShape>(settings.value.catalogViewShape === "square" ? "square" : "row");
	let viewShapeChanged = false;
	$effect(() => {
		const savedShape = settings.value.catalogViewShape;
		if (!viewShapeChanged && savedShape) {
			const nextShape: CatalogViewShape = savedShape === "row" ? "row" : "square";
			if (viewShape !== nextShape) untrack(() => viewShape = nextShape);
			if (savedShape !== nextShape) settings.patch({ catalogViewShape: nextShape });
		}
	});
	function selectViewShape(shape: CatalogViewShape) {
		viewShapeChanged = true;
		viewShape = shape;
		settings.patch({ catalogViewShape: shape });
	}
	let favoritesOnly = $state(false);
	let hideAlreadyInstalled = $state(false);
	let selectedEnvironment = $state<CatalogEnvironment>("all");
	let excludedLoaders = $state<string[]>([]);
	let excludedCategories = $state<string[]>([]);
	let interactiveOrder = $state<string[]>([]);
	let draggedCatalogItemId = $state<string | null>(null);
	let catalogDropTargetId = $state<string | null>(null);

    let resultsWidth = $state(0);
    const resultColumns = $derived(viewShape === "row" ? 1 : viewMode === "large"
        ? resultsWidth >= 900 ? 2 : 1
        : viewMode === "compact"
            ? resultsWidth >= 1350 ? 5 : resultsWidth >= 1050 ? 4 : resultsWidth >= 760 ? 3 : resultsWidth >= 500 ? 2 : 1
            : resultsWidth >= 1050 ? 3 : resultsWidth >= 650 ? 2 : 1);

	const sortOptions = [
		{ id: "downloads", label: uiText("mods.downloads") },
		{ id: "relevance", label: uiText("mods.relevance") },
		{ id: "updated", label: uiText("ui.115b65962f4c2815") },
		{ id: "newest", label: uiText("ui.ade822bf50f985e6") }
	] as const;

	const serverSortOptions = $derived([
		{ id: "relevance", label: uiText("catalogServers.sort.relevance") },
		{ id: "downloads", label: uiText("catalogServers.sort.downloads") },
		{ id: "follows", label: uiText("catalogServers.sort.follows") },
		{ id: "newest", label: uiText("catalogServers.sort.newest") },
		{ id: "updated", label: uiText("catalogServers.sort.updated") }
	] as const);
	const currentSortLabel = $derived(isServers
		? serverSortOptions.find(s => s.id === serverSort)?.label ?? uiText("catalogServers.sort.relevance")
		: sortOptions.find(s => s.id === selectedSort)?.label ?? "Downloads");
	const activeFilters = $derived(isServers ? [
		...(serverLibraryView !== "all" ? [{ label: uiText(serverLibraryView === "favorites" ? "mods.favorites" : "catalogServers.library.history"), clear: () => serverLibraryView = "all" as const }] : []),
		...(serverVersion ? [{ label: serverVersion, clear: () => serverVersion = "" }] : []),
		...(serverTypeFilter !== "all" ? [{ label: uiText(serverTypeFilter === "vanilla" ? "catalogServers.vanilla" : "catalogServers.modded"), clear: () => serverTypeFilter = "all" as const }] : []),
		...serverCategories.map(category => ({ label: uiText(`catalogServers.categories.${category}`), clear: () => serverCategories = serverCategories.filter(entry => entry !== category) }))
	] : [
        ...(selectedSource !== "all" ? [{ label: contentSourceLabel(selectedSource), clear: () => selectedSource = "all" as const }] : []),
		...(selectedVersion !== "Qualquer Versão" ? [{ label: selectedVersion, clear: () => selectedVersion = "Qualquer Versão" }] : []),
		...(selectedLoader ? [{ label: selectedLoader, clear: () => selectedLoader = null }] : []),
		...(selectedCategory ? [{ label: selectedCategory, clear: () => selectedCategory = null }] : []),
		...(selectedCompatibility === "compatible" ? [{ label: uiText("catalogFilters.compatible"), clear: () => selectedCompatibility = "all" as const }] : []),
		...(hideAlreadyInstalled ? [{ label: uiText("catalogFilters.hideInstalled"), clear: () => hideAlreadyInstalled = false }] : []),
		...(selectedEnvironment !== "all" ? [{ label: uiText(`catalogFilters.environment.${selectedEnvironment}`), clear: () => selectedEnvironment = "all" as const }] : []),
		...excludedLoaders.map(name => ({ label: uiText("catalogFilters.excluded", { name }), clear: () => excludedLoaders = excludedLoaders.filter(entry => entry !== name) })),
		...excludedCategories.map(name => ({ label: uiText("catalogFilters.excluded", { name }), clear: () => excludedCategories = excludedCategories.filter(entry => entry !== name) })),
		...(favoritesOnly ? [{ label: uiText("mods.favorites"), clear: () => favoritesOnly = false }] : [])
	]);

	function resetFilters() {
		searchQuery = "";
		if (isServers) { serverVersion = ""; serverTypeFilter = "all"; serverCategories = []; serverLibraryView = "all"; return; }
		selectedVersion = "Qualquer Versão";
		selectedLoader = null;
		selectedCategory = null;
		selectedSource = "all";
		selectedCompatibility = "all";
		favoritesOnly = false;
		hideAlreadyInstalled = false;
		selectedEnvironment = "all";
		excludedLoaders = [];
		excludedCategories = [];
	}

	let results = $state<Array<ModSearchResultItem>>([]);
	let loading = $state(false);
	let searchError = $state<string | null>(null);
	let filtersOpen = $state(false);
	let debounceTimer: ReturnType<typeof setTimeout> | null = null;
	let currentPage = $state(1);
	let catalogPageSizeSelection = $state("36");
	$effect(() => {
		const value = String(settings.value.catalogPageSize || 36);
		if (value !== untrack(() => catalogPageSizeSelection)) untrack(() => catalogPageSizeSelection = value);
	});
	function changeCatalogPageSize(value: string) {
		const size = Number(value);
		if (size !== 24 && size !== 36 && size !== 48) return;
		settings.patch({ catalogPageSize: size });
		currentPage = 1;
	}
	let installingIds = $state<Set<string>>(new Set());
	let installedIds = $state<Set<string>>(new Set());
	let installedUpdates = $state<ModUpdateItem[]>([]);
	let updatingIds = $state<Set<string>>(new Set());
	let updateCheckProfile = "";
	let updateCheckAt = 0;
	let updateCheckRequest: Promise<void> | null = null;
	let hasSearched = $state(false);

	async function refreshInstalledUpdates(profileId: string, force = false): Promise<void> {
		if (!profileId || profileId === "default") { installedUpdates = []; updateCheckProfile = profileId; return; }
		if (!force && updateCheckProfile === profileId && Date.now() - updateCheckAt < 300_000) return;
		if (updateCheckRequest) {
			await updateCheckRequest;
			if (profileId !== targetInstanceId) return;
			if (!force && updateCheckProfile === profileId && Date.now() - updateCheckAt < 300_000) return;
		}
		let request!: Promise<void>;
		request = modsCheckUpdates(profileId)
			.then((updates) => {
				if (profileId === targetInstanceId) {
					installedUpdates = updates;
					updateCheckProfile = profileId;
					updateCheckAt = Date.now();
				}
			})
			.catch(() => {})
			.finally(() => { if (updateCheckRequest === request) updateCheckRequest = null; });
		updateCheckRequest = request;
		return request;
	}

	$effect(() => {
		const profileId = targetInstanceId;
		if (profileId && profileId !== "default") void refreshInstalledUpdates(profileId);
	});

	function updateFor(item: ModSearchResultItem, contentType = selectedType): ModUpdateItem | undefined {
		const normalizedType = contentType.toLowerCase().replace(/\s+|_/g, "");
		return installedUpdates.find((update) => update.projectId === item.sourceId && update.source === item.source && update.contentType.toLowerCase().replace(/\s+|_/g, "") === normalizedType);
	}

	function modpackUpdateFor(item: ModSearchResultItem) {
		if (selectedType !== "Modpack" || !targetInstanceId || targetInstanceId === "default") return undefined;
		const info = modpackUpdates.forProfile(targetInstanceId)?.info;
		return info?.projectId === item.sourceId && info.source === item.source ? info : undefined;
	}

	async function refreshPluginServers() {
		pluginServersLoading = true;
		pluginServersError = "";
		try {
			pluginServers = await modsPluginServers();
			if (!pluginServers.some((server) => server.id === chosenPluginServerId && !server.running)) {
				chosenPluginServerId = pluginServers.find((server) => !server.running)?.id ?? "";
			}
		} catch (error) {
			pluginServers = [];
			pluginServersError = error instanceof Error ? error.message : String(error);
		} finally {
			pluginServersLoading = false;
		}
	}

	$effect(() => {
		if (selectedType === "Plugin") void refreshPluginServers();
	});

	function itemIsInstalled(item: ModSearchResultItem): boolean {
		if (selectedType === "Plugin") return pluginServers.some((server) => server.installed.some((plugin) => plugin.projectId === item.sourceId));
		return installedIds.has(installedKey(targetInstanceId, item)) || Boolean(modpackUpdateFor(item));
	}

	function itemHasUpdate(item: ModSearchResultItem): boolean {
		return Boolean(updateFor(item) || (modpackUpdateFor(item)?.hasUpdate && modpackUpdateFor(item)?.versionId));
	}

	function itemIsUpdating(item: ModSearchResultItem): boolean {
		return updatingIds.has(installedKey(targetInstanceId, item));
	}

	async function applyCatalogUpdate(item: ModSearchResultItem): Promise<void> {
		const profileId = targetInstanceId;
		const contentUpdate = updateFor(item);
		if (!profileId || profileId === "default") return;
		const key = installedKey(profileId, item);
		if (updatingIds.has(key)) return;
		updatingIds = new Set([...updatingIds, key]);
		try {
			if (selectedType === "Modpack") {
				const info = modpackUpdateFor(item);
				if (!info?.versionId || !info.projectId) throw new Error(uiText("contentInstall.updateUnavailable"));
				await modpackUpdates.apply(profileId, info.versionId, info.source, info.projectId, info.latestVersion ?? info.versionId);
				await modpackUpdates.check(profileId, true).catch(() => {});
				return;
			}
			if (!contentUpdate) throw new Error(uiText("contentInstall.updateUnavailable"));
			const kind = (contentUpdate.contentType === "resourcepack" ? "resourcepack" : contentUpdate.contentType) as DownloadKind;
			downloadActivity.beginLocal(item.title, { kind, iconUrl: item.iconUrl || "" });
			await modsUpdate(contentUpdate.projectId, contentUpdate.latestVersionId, profileId, contentUpdate.contentType, contentUpdate.worldName);
			downloadActivity.completeInstall(item.title, `${contentUpdate.contentType}:${item.source}:${item.sourceId}`, item.iconUrl || "", kind);
			installedUpdates = installedUpdates.filter((entry) => entry.projectId !== contentUpdate.projectId || entry.source !== contentUpdate.source || entry.contentType !== contentUpdate.contentType);
			void profiles.refresh();
		} catch (error) {
			downloadActivity.finishLocal();
			console.error(String(error));
		} finally {
			const next = new Set(updatingIds);
			next.delete(key);
			updatingIds = next;
		}
	}

	$effect(() => {
		const pid = targetInstanceId;
		const type = normalizedCatalogType();
		if (!pid || pid === "default") { installedIds = new Set(); return; }
		let cancelled = false;
		installedIds = new Set();
		void modsList(pid)
			.then((installed) => {
				if (cancelled || pid !== untrack(() => targetInstanceId) || type !== untrack(() => normalizedCatalogType())) return;
				const next = new Set<string>();
				for (const m of installed) {
					if (!m.projectId || !m.source) continue;
					const contentType = (m.contentType || "mod").toLowerCase().replace(/\s+|_/g, "");
					if (contentType === type) next.add(`${pid}:${type}:${m.source}:${m.projectId}`);
				}
				installedIds = next;
			})
			.catch(() => {});
		return () => {
			cancelled = true;
		};
	});

	const favoriteItems = $derived(favorites.forType(selectedType));
	const displayResults = $derived.by(() => {
		let items = favoritesOnly ? favoriteItems : results;
		if (hideAlreadyInstalled) items = items.filter((item) => !itemIsInstalled(item));
		if (selectedEnvironment !== "all") items = items.filter((item) => itemMatchesEnvironment(item, selectedEnvironment));
		if (excludedLoaders.length || excludedCategories.length) items = items.filter((item) => !itemHasExcludedTag(item, [...excludedLoaders, ...excludedCategories]));
		if (selectedCompatibility !== "compatible") return items;
		const profile = profiles.list.find(entry => entry.id === targetInstanceId);
		if (!profile) return items;
		return items.filter(item => !catalogCompatibility(item, profile, selectedType, true));
	});
	const catalogItems = $derived.by(() => {
		if (viewMode !== "interactive" || interactiveOrder.length === 0) return displayResults;
		const itemsById = new Map(displayResults.map(item => [`${item.source}:${item.sourceId}`, item]));
		const orderedItems = interactiveOrder.flatMap(id => {
			const item = itemsById.get(id);
			return item ? [item] : [];
		});
		const orderedIds = new Set(interactiveOrder);
		return [...orderedItems, ...displayResults.filter(item => !orderedIds.has(`${item.source}:${item.sourceId}`))];
	});

	function catalogItemId(item: ModSearchResultItem): string {
		return `${item.source}:${item.sourceId}`;
	}

	function reorderCatalogItem(itemId: string, targetId: string) {
		const fromIndex = catalogItems.findIndex(item => catalogItemId(item) === itemId);
		const targetIndex = catalogItems.findIndex(item => catalogItemId(item) === targetId);
		if (fromIndex < 0 || targetIndex < 0 || fromIndex === targetIndex) return;
		const reordered = [...catalogItems];
		const [item] = reordered.splice(fromIndex, 1);
		reordered.splice(targetIndex, 0, item);
		interactiveOrder = reordered.map(catalogItemId);
	}

	function startCatalogItemDrag(itemId: string) {
		if (viewMode !== "interactive") return;
		draggedCatalogItemId = itemId;
	}

	function dropCatalogItem(itemId: string, targetId: string | null) {
		if (viewMode !== "interactive" || !targetId) return;
		reorderCatalogItem(itemId, targetId);
	}

	function handleCatalogItemKeydown(event: KeyboardEvent, itemId: string) {
		if (viewMode !== "interactive" || !["ArrowUp", "ArrowDown"].includes(event.key)) return;
		event.preventDefault();
		const index = catalogItems.findIndex(item => catalogItemId(item) === itemId);
		const target = catalogItems[index + (event.key === "ArrowUp" ? -1 : 1)];
		if (target) reorderCatalogItem(itemId, catalogItemId(target));
	}

	const hasMoreResults = $derived(results.length >= pageSize);
	const totalPages = $derived(hasMoreResults ? currentPage + 1 : Math.max(1, currentPage));
	const totalEstimate = $derived(
		hasMoreResults
			? `${(currentPage * pageSize).toLocaleString(currentUiLocale())}+`
			: `${Math.max(results.length, (currentPage - 1) * pageSize + results.length)}`
	);
	const pageNumbers = $derived.by(() => {
		const windowSize = Math.min(4, Math.max(1, totalPages));
		const start = Math.max(1, Math.min(currentPage - 1, totalPages - windowSize + 1));
		const end = Math.min(totalPages, start + windowSize - 1);
		const pages: number[] = [];
		for (let p = start; p <= end; p++) pages.push(p);
		return pages;
	});
	const showPager = $derived(hasSearched && !loading && !searchError && (results.length > 0 || currentPage > 1));

	let selectedItem = $state<ModSearchResultItem | null>(null);
	let modDetails = $state<ModProjectDetails | null>(null);
	let modVersionsList = $state<ModVersion[]>([]);
	let loadingVersions = $state(false);
	let versionsError = $state('');
	let nextVersionOffset = $state<number | null>(null);
	let loadingDetails = $state(false);
	let activeDetailTab = $state<"overview" | "gallery" | "changelog" | "versions">("overview");
	let lightboxImage = $state<{ url: string; title?: string | null; description?: string | null } | null>(null);
	let showInstallGuide = $state(false);

	let markdownTools = $state<{
		parse: (content: string) => string;
		sanitize: (html: string) => string;
	} | null>(null);
	let markdownToolsPromise: Promise<void> | null = null;

	function loadMarkdownTools(): Promise<void> {
		markdownToolsPromise ??= Promise.all([import("marked"), import("$lib/utils/sanitizeHtml")])
			.then(([markedModule, sanitizeModule]) => {
				markdownTools = {
					parse: (content) => markedModule.marked.parse(content, { breaks: true, gfm: true }) as string,
					sanitize: sanitizeModule.sanitizeHtml
				};
			})
			.catch(() => {
				markdownToolsPromise = null;
			});
		return markdownToolsPromise;
	}

	function renderMarkdown(content: string): string {
		if (!content) return "";
		if (!markdownTools) return content;
		try {
			return markdownTools.parse(content);
		} catch {
			return content;
		}
	}


	function playVideoFromElement(element: EventTarget | null): boolean {
		const target = element as HTMLElement | null;
		const playBtn = target?.closest(".btn-play-video");
		if (!playBtn) return false;
		const container = playBtn.closest(".video-player-container");
		const vid = playBtn.getAttribute("data-video-id");
		if (!container || !vid || !YOUTUBE_ID_PATTERN.test(vid)) return false;

		const iframe = document.createElement("iframe");
		iframe.src = `https://www.youtube-nocookie.com/embed/${encodeURIComponent(vid)}?autoplay=1&rel=0&modestbranding=1`;
		iframe.referrerPolicy = "strict-origin-when-cross-origin";
		iframe.title = "YouTube video player";
		iframe.className = "w-full h-full border-0";
		iframe.setAttribute(
			"allow",
			"accelerometer; autoplay; clipboard-write; encrypted-media; gyroscope; picture-in-picture; web-share"
		);
		iframe.setAttribute("sandbox", "allow-scripts allow-same-origin allow-presentation allow-popups allow-forms");
		iframe.setAttribute("allowfullscreen", "");
		container.replaceChildren(iframe);
		return true;
	}

	function processDescription(body: string, isHtml: boolean): string {
		if (!body) return "";
		if (!markdownTools) {
			void loadMarkdownTools();
			return body.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
		}
		const html = isHtml ? body : renderMarkdown(body);
		const processed = processDescriptionMedia(html, {
			previewAlt: uiText("contentMedia.previewAlt"),
			playVideo: uiText("contentMedia.playVideo"),
			demoVideo: uiText("contentMedia.demoVideo"),
			watchInBrowser: uiText("contentMedia.watchInBrowser"),
			externalEmbed: uiText("contentMedia.externalEmbed"),
			openInBrowser: uiText("contentMedia.openInBrowser")
		});

		return markdownTools.sanitize(processed);
	}

	let searchToken = 0;
    let previousQuery: string | undefined;

	async function doSearch(page = 1) {
		const token = ++searchToken;
		const root = document.querySelector<HTMLElement>("[data-scroll-root]");
		if (root) root.scrollTop = 0;
		loading = true; searchError = null; hasSearched = true; currentPage = page;
		try {
			const ver = selectedVersion === "Qualquer Versão" ? "" : selectedVersion;
			const found = await modsSearch(searchQuery.trim(), ver, pageSize, (page - 1) * pageSize,
				selectedType.toLowerCase().replace(/\s+/g, ""), selectedSort,
				selectedLoader ?? undefined, selectedCategory ?? undefined, selectedSource);
			if (token !== searchToken) return;
			results = found;
			interactiveOrder = found.map(catalogItemId);
		} catch (e) {
			if (token !== searchToken) return;
			searchError = e instanceof Error ? e.message : String(e); results = []; interactiveOrder = [];
		} finally { if (token === searchToken) loading = false; }
	}

	function goToPage(p: number) {
		if (p < 1 || loading) return;
		const root = document.querySelector<HTMLElement>("[data-scroll-root]");
		if (root) root.scrollTop = 0;
		void doSearch(p);
	}

	$effect(() => {
		if (selectedType === "Servers") return;
		searchQuery; selectedVersion; selectedType; selectedSource;
		selectedLoader; selectedCategory; selectedSort; pageSize;
        const typing = previousQuery !== undefined && previousQuery !== searchQuery;
        previousQuery = searchQuery;
		searchToken++;
		loading = true;
		if (debounceTimer) clearTimeout(debounceTimer);
		debounceTimer = setTimeout(() => doSearch(1), typing ? 250 : 0);
		return () => { searchToken++; if (debounceTimer) clearTimeout(debounceTimer); };
	});

	onMount(() => {
		curseforgeStatus().then(s => { curseforgeActive = s; }).catch(() => { curseforgeActive = true; });
	});

    $effect(() => {
        const request = deepLinks.install;
        if (!request || showInstancePickerModal || showModpackInstallModal) return;
        untrack(() => { deepLinks.install = null; void openLinkedProject(request); });
    });

    async function openLinkedProject(request: Extract<DeepLinkAction, { kind: "install" }>): Promise<void> {
        try {
            const details = await modsProjectDetails(request.id, request.source);
            const item: ModSearchResultItem = {
                sourceId: details.id, source: request.source, slug: details.slug,
                title: details.title, description: details.description, downloads: details.downloads,
                iconUrl: details.iconUrl, bannerUrl: details.gallery[0]?.url ?? null,
                author: details.author?.name ?? null, categories: details.categories, versions: details.gameVersions
            };
            selectedSource = request.source;
            selectedType = request.content === "modpack" ? "Modpack" : "Mod";
            if (request.content === "modpack") { openModpackInstall(item); return; }
            const compatible = profiles.list.filter(profile =>
                (!details.gameVersions.length || details.gameVersions.includes(profile.mcVersion)) &&
                profile.loader !== 'vanilla' &&
                (!details.loaders.length || matchesContentLoader(details.loaders, profile.loader, true)));
            targetInstanceId = compatible.find(profile => profile.id === profiles.activeId)?.id ?? compatible[0]?.id ?? "";
            if (!targetInstanceId) throw new Error(uiText("ui.844ab9e35683af6e"));
            itemToInstall = { item };
            chosenInstanceId = targetInstanceId;
            showInstancePickerModal = true;
        } catch (error) { console.error(uiText("ui.67ea146a2d807fae", {arg0: (String(error))})); }
    }

	let serverSearchToken = 0;
	let serverDebounceTimer: ReturnType<typeof setTimeout> | null = null;
	let previousServerQuery: string | undefined;
	async function doServerSearch(page = 1) {
		const token = ++serverSearchToken;
		const root = document.querySelector<HTMLElement>("[data-scroll-root]");
		if (root) root.scrollTop = 0;
		serverLoading = true; serverError = null; serverHasSearched = true; serverPage = page;
		try {
			const found = await catalogServersSearch({
				query: searchQuery.trim(),
				gameVersion: serverVersion || null,
				serverType: serverTypeFilter,
				categories: serverCategories,
				limit: pageSize,
				offset: (page - 1) * pageSize,
				sortBy: serverSort
			});
			if (token !== serverSearchToken) return;
			serverResults = found.items;
			serverTotal = found.totalHits;
		} catch (e) {
			if (token !== serverSearchToken) return;
			serverError = e instanceof Error ? e.message : String(e);
			serverResults = []; serverTotal = 0;
		} finally { if (token === serverSearchToken) serverLoading = false; }
	}
	function selectCatalogType(typeId: string) {
		favoritesOnly = false; excludedCategories = []; currentPage = 1;
		selectedEnvironment = "all"; selectedCompatibility = "all"; hideAlreadyInstalled = false;
		if (typeId !== "Plugin" && selectedSource === "hangar") selectedSource = "all";
		if (typeId !== "Modpack" && (selectedSource === "ftb" || selectedSource === "atlauncher" || selectedSource === "technic")) selectedSource = "all";
		if (typeId === "Plugin") {
			selectedSource = "hangar";
			if (selectedLoader && !["paper", "velocity", "waterfall"].includes(selectedLoader)) selectedLoader = null;
			if (selectedCategory && !["admin_tools", "chat", "dev_tools", "economy", "gameplay", "games", "protection", "role_playing", "world_management", "misc"].includes(selectedCategory)) selectedCategory = null;
			excludedLoaders = []; excludedCategories = []; selectedEnvironment = "all"; selectedCompatibility = "all";
		} else if (typeId !== "Mod" && typeId !== "Modpack") { selectedLoader = null; excludedLoaders = []; selectedCategory = null; }
		else if (selectedCategory) {
			const valid = typeId === "Mod" ? ["adventure","technology","magic","utility","optimization","worldgen","equipment","food","storage","transportation"] : ["Adventure","Challenging","Combat","Kitchen-Sink","Lightweight","Magic","Multiplayer","Optimization","Quests","Technology"];
			selectedCategory = valid.find(entry => entry.toLowerCase() === selectedCategory!.toLowerCase()) ?? null;
		}
	}
	function goToServerPage(page: number) {
		if (page < 1 || page > serverTotalPages || serverLoading) return;
		void doServerSearch(page);
	}
	let silentServerRefreshKey: string | null = null;
	let silentServerRefreshAt = 0;
	let silentServerRefreshing = false;
	function mergeServerLive(fresh: PublicServer[]) {
		if (!fresh.length || !serverResults.length) return;
		const byId = new Map(fresh.map(server => [server.projectId, server]));
		let changed = false;
		const merged = serverResults.map(server => {
			const next = byId.get(server.projectId);
			if (!next || (next.playersOnline === server.playersOnline && next.playersMax === server.playersMax && next.latencyMs === server.latencyMs && next.pingAt === server.pingAt && next.verifiedPlays2w === server.verifiedPlays2w)) return server;
			changed = true;
			return { ...server, playersOnline: next.playersOnline, playersMax: next.playersMax, latencyMs: next.latencyMs, pingAt: next.pingAt, verifiedPlays2w: next.verifiedPlays2w };
		});
		if (changed) serverResults = merged;
	}
	const liveServerById = $derived(new Map(serverResults.map(server => [server.projectId, server])));
	function withLiveServer(server: PublicServer): PublicServer {
		const live = liveServerById.get(server.projectId);
		if (!live || live === server) return server;
		return { ...server, playersOnline: live.playersOnline, playersMax: live.playersMax, latencyMs: live.latencyMs, pingAt: live.pingAt, verifiedPlays2w: live.verifiedPlays2w };
	}
	async function silentRefreshServers() {
		if (silentServerRefreshing || serverLoading || !serverHasSearched || !serverResults.length) return;
		if (typeof document !== "undefined" && document.hidden) return;
		silentServerRefreshing = true;
		silentServerRefreshAt = Date.now();
		const request = {
			query: searchQuery.trim(),
			gameVersion: serverVersion || null,
			serverType: serverTypeFilter,
			categories: [...serverCategories],
			limit: pageSize,
			offset: (serverPage - 1) * pageSize,
			sortBy: serverSort
		};
		silentServerRefreshKey = catalogCacheKey({
			cmd: "catalog_servers_search",
			query: request.query,
			gameVersion: request.gameVersion,
			serverType: request.serverType !== "all" ? request.serverType : null,
			categories: request.categories,
			limit: request.limit,
			offset: request.offset,
			sortBy: request.sortBy
		});
		try {
			const found = await catalogServersSearch({ ...request, refresh: true });
			mergeServerLive(found.items);
		} catch {
		} finally {
			silentServerRefreshing = false;
		}
	}
	$effect(() => {
		if (selectedType !== "Servers") return;
		silentServerRefreshAt = Date.now();
		const timer = setInterval(() => void silentRefreshServers(), 60_000);
		const onVisibility = () => {
			if (!document.hidden && Date.now() - silentServerRefreshAt >= 60_000) void silentRefreshServers();
		};
		document.addEventListener("visibilitychange", onVisibility);
		return () => {
			clearInterval(timer);
			document.removeEventListener("visibilitychange", onVisibility);
			silentServerRefreshKey = null;
		};
	});
	$effect(() => {
		if (selectedType !== "Servers") return;
		searchQuery; serverVersion; serverTypeFilter; serverCategories; serverSort; pageSize; serverLibraryView;
		if (serverLibraryView !== "all") { serverLoading = false; return; }
		const typing = previousServerQuery !== undefined && previousServerQuery !== searchQuery;
		previousServerQuery = searchQuery;
		serverSearchToken++;
		serverLoading = true;
		if (serverDebounceTimer) clearTimeout(serverDebounceTimer);
		serverDebounceTimer = setTimeout(() => void doServerSearch(1), typing ? 250 : 0);
		return () => { serverSearchToken++; if (serverDebounceTimer) clearTimeout(serverDebounceTimer); };
	});
	function serverPlayContext(server: PublicServer): ServerPlayContext {
		return {
			activeId: profiles.activeId,
			lastInstanceId: serverLibraryById.get(server.projectId)?.lastInstanceId ?? null,
			modpackProjectByProfile: new Map(profiles.list.map(profile => [profile.id, modpackUpdates.forProfile(profile.id)?.info?.projectId ?? null]))
		};
	}
	function handleServerPlay(server: PublicServer) {
		const context = serverPlayContext(server);
		const choice = obviousInstance(server, compatibleInstances(server, profiles.list, context), context);
		if (choice) {
			joinServer(server, choice.id);
			return;
		}
		serverToPlay = server;
	}
	onMount(() =>
		onCatalogCacheUpdate((update) => {
			if (update.namespace === "mods-search") {
				const ver = selectedVersion === "Qualquer Versão" ? "" : selectedVersion;
				const expected = catalogCacheKey({
					cmd: "mods_search",
					query: searchQuery.trim(),
					mcVersion: ver,
					limit: pageSize,
					offset: (currentPage - 1) * pageSize,
					contentType: selectedType.toLowerCase().replace(/\s+/g, ""),
					sortBy: selectedSort,
					loader: selectedLoader ?? undefined,
					category: selectedCategory ?? undefined,
					source: selectedSource
				});
				if (update.key === expected && Array.isArray(update.value)) {
					results = update.value as ModSearchResultItem[];
					interactiveOrder = results.map(catalogItemId);
				}
			} else if (update.namespace === "catalog-servers") {
				if (silentServerRefreshKey && update.key === silentServerRefreshKey && Date.now() - silentServerRefreshAt < 45_000 && update.value && typeof update.value === "object") {
					silentServerRefreshKey = null;
					mergeServerLive((update.value as { items: PublicServer[] }).items ?? []);
					return;
				}
				const expected = catalogCacheKey({
					cmd: "catalog_servers_search",
					query: searchQuery.trim(),
					gameVersion: serverVersion || null,
					serverType: serverTypeFilter && serverTypeFilter !== "all" ? serverTypeFilter : null,
					categories: serverCategories,
					limit: pageSize,
					offset: (serverPage - 1) * pageSize,
					sortBy: serverSort
				});
				if (update.key === expected && update.value && typeof update.value === "object") {
					const found = update.value as { items: PublicServer[]; totalHits: number };
					serverResults = found.items;
					serverTotal = found.totalHits;
				}
			}
		})
	);

	async function toggleServerFavorite(server: PublicServer) {
		const previous = serverLibrary;
		const current = serverLibraryById.get(server.projectId);
		const favorite = !(current?.favorite ?? false);
		serverLibrary = upsertLibraryEntry(serverLibrary, current
			? { ...current, favorite }
			: entryFromServer(server, { favorite }));
		try {
			serverLibrary = upsertLibraryEntry(serverLibrary, await setServerFavorite(server, favorite));
		} catch (error) {
			serverLibrary = previous;
			console.error(uiText("catalogServers.library.updateError", { error: String(error) }));
		}
	}
	async function joinServer(server: PublicServer, profileId: string) {
		serverToPlay = null;
		const profile = profiles.list.find(entry => entry.id === profileId);
		try {
			await joinWorld(server.address, undefined, profileId);
			try {
				serverLibrary = upsertLibraryEntry(serverLibrary, await recordServerPlay(server, profileId));
			} catch {
				const current = serverLibraryById.get(server.projectId);
				serverLibrary = upsertLibraryEntry(serverLibrary, current
					? { ...current, lastPlayedAt: new Date().toISOString(), playCount: current.playCount + 1, lastInstanceId: profileId }
					: entryFromServer(server, { lastPlayedAt: new Date().toISOString(), playCount: 1, lastInstanceId: profileId }));
			}
		} catch (error) {
			console.error(String(error));
		}
	}
	function installServerModpackAndPlay(server: PublicServer) {
		if (!server.modpackProjectId) return;
		pendingServerJoin = { projectId: server.modpackProjectId, address: server.address, server };
		serverToPlay = null;
		openModpackInstall({
			sourceId: server.modpackProjectId,
			source: "modrinth",
			slug: server.slug,
			title: server.modpackName ?? server.name,
			description: server.summary,
			downloads: server.downloads,
			iconUrl: server.iconUrl,
			bannerUrl: null,
			author: server.author,
			categories: server.categories,
			versions: server.gameVersions
		}, server.modpackVersionId ?? undefined);
	}
	$effect(() => {
		const pending = pendingServerJoin;
		const installation = modpackInstallation.state;
		if (!pending || installation.busy || installation.item?.sourceId !== pending.projectId) return;
		if (installation.error) { pendingServerJoin = null; return; }
		if (!installation.profileId) return;
		pendingServerJoin = null;
		void joinServer(pending.server, installation.profileId);
	});

	let detailsToken = 0;
	const detailCache = new Map<string, { detail: Awaited<ReturnType<typeof modsProjectDetails>>; versions: ModVersion[]; nextOffset: number | null; time: number }>();
	async function openDetails(item: ModSearchResultItem) {
		void loadMarkdownTools();
		const token = ++detailsToken;
		const key = `${item.source}:${item.sourceId}`;
		const cached = detailCache.get(key);
		versionsError = ''; nextVersionOffset = null;
		if (cached && Date.now() - cached.time < 300000) {
			selectedItem = item; modDetails = cached.detail; modVersionsList = cached.versions;
			preloadGalleryImages(cached.detail.gallery);
			loadingDetails = false; loadingVersions = false; nextVersionOffset = cached.nextOffset; activeDetailTab = "overview";
			return;
		} else {
			selectedItem = item; modDetails = null; modVersionsList = [];
			loadingDetails = true; activeDetailTab = "overview";
		}
		loadingVersions = true;
		try {
			const detailRequest = modsProjectDetails(item.sourceId, item.source).then(detail => {
				if (token === detailsToken) { modDetails = detail; loadingDetails = false; preloadGalleryImages(detail.gallery); }
				return detail;
			});
			const versionRequest = (item.source === 'curseforge' || item.source === 'hangar'
				? modsVersionHistory(item.sourceId, item.source, 0)
				: modsVersions(item.sourceId, '', item.source).then(versions => ({ versions, nextOffset: null })))
				.catch(error => { if (token === detailsToken) versionsError = String(error); return { versions: [], nextOffset: null }; });
			const [d, page] = await Promise.all([detailRequest, versionRequest]);
			if (detailCache.size >= 30) detailCache.delete(detailCache.keys().next().value!);
			if (token !== detailsToken) return;
			if (!versionsError) detailCache.set(key, { detail: d, versions: page.versions, nextOffset: page.nextOffset, time: Date.now() });
			modDetails = d; modVersionsList = page.versions; nextVersionOffset = page.nextOffset;
		} catch (e) {
			if (token !== detailsToken) return;
			console.error(uiText("ui.64e3285c73f9cf91") + String(e));
		} finally { if (token === detailsToken) { loadingDetails = false; loadingVersions = false; } }
	}

	async function loadMoreVersions() {
		if (!selectedItem || nextVersionOffset === null || loadingVersions) return;
		const item = selectedItem;
		const token = detailsToken;
		loadingVersions = true; versionsError = '';
		try {
			const page = await modsVersionHistory(item.sourceId, item.source, nextVersionOffset);
			if (token !== detailsToken) return;
			const existing = new Set(modVersionsList.map(version => version.id));
			modVersionsList = [...modVersionsList, ...page.versions.filter(version => !existing.has(version.id))];
			nextVersionOffset = page.nextOffset;
			if (modDetails) detailCache.set(`${item.source}:${item.sourceId}`, {detail: modDetails, versions: modVersionsList, nextOffset: nextVersionOffset, time: Date.now()});
		} catch (error) { if (token === detailsToken) versionsError = String(error); }
		finally { if (token === detailsToken) loadingVersions = false; }
	}

	function closeDetails() { detailsToken++; selectedItem = null; modDetails = null; modVersionsList = []; loadingDetails = false; loadingVersions = false; versionsError = ''; nextVersionOffset = null; }

	function isItemModpack(_item: ModSearchResultItem): boolean {
		return selectedType === "Modpack";
	}

	function promptInstall(item: ModSearchResultItem, versionId?: string) {
		if (selectedType === "Plugin") {
			itemToInstall = { item, versionId };
			showPluginServerPickerModal = true;
			void refreshPluginServers();
			return;
		}
		if (isItemModpack(item)) { openModpackInstall(item, versionId); return; }
		if (profiles.list.length === 0) { console.error(uiText("ui.f00ac39128b9de9d")); return; }
		const compatible = profiles.list.filter(profile => !catalogCompatibility(item, profile, selectedType, false));
		const currentIsInstalled = installedIds.has(installedKey(targetInstanceId, item));
		const alternate = compatible.find(profile => profile.id !== targetInstanceId);
		itemToInstall = { item, versionId };
		chosenInstanceId = currentIsInstalled && normalizedCatalogType() !== "datapack" && alternate
			? alternate.id
			: compatible.find(profile => profile.id === targetInstanceId)?.id ?? compatible.find(profile => profile.id === profiles.activeId)?.id ?? compatible[0]?.id ?? "";
		showInstancePickerModal = true;
	}

	function openModpackInstall(item: ModSearchResultItem, versionId?: string) {
		modpackVersionId = versionId;
		modpackToInstall = item; modpackInstanceName = item.title; modpackRamMb = 0;
        modpackProgressText = ""; showModpackInstallModal = true;
	}

    function confirmModpackInstall() {
        if (!modpackToInstall) return;
        void modpackInstallation.start(modpackToInstall, modpackInstanceName.trim() || modpackToInstall.title, modpackRamMb, pendingServerJoin ? "Qualquer Versão" : selectedVersion, modpackVersionId, pendingServerJoin ? undefined : selectedLoader ?? undefined);
        showModpackInstallModal = false;
    }
    function cancelModpackInstall() { return modpackInstallation.cancel(); }

	async function confirmPluginInstall() {
		if (!itemToInstall || !chosenPluginServerId) return;
		const { item, versionId } = itemToInstall;
		const server = pluginServers.find((entry) => entry.id === chosenPluginServerId);
		showPluginServerPickerModal = false;
		if (!server) return;
		const key = installedKey(server.id, item, "Plugin");
		if (installingIds.has(key)) return;
		installingIds = new Set([...installingIds, key]);
		try {
			let chosenVersion = versionId ? modVersionsList.find((version) => version.id === versionId) : undefined;
			if (!chosenVersion) {
				const versions = await modsVersions(item.sourceId, server.mcVersion, item.source);
				chosenVersion = versionId
					? versions.find((version) => version.id === versionId)
					: versions.find((version) => version.loaders?.includes("paper"));
			}
			if (!chosenVersion || !chosenVersion.loaders?.includes("paper")) {
				throw new Error(uiText("catalogFilters.pluginNoCompatibleVersion", { version: server.mcVersion }));
			}
			downloadActivity.beginLocal(item.title, { kind: "content", iconUrl: item.iconUrl || "" });
			await modsInstall({ profileId: server.id, projectId: item.sourceId, versionId: chosenVersion.id, source: item.source, contentType: "plugin", iconUrl: item.iconUrl });
			downloadActivity.completeInstall(item.title, `plugin:${item.sourceId}`, item.iconUrl || "", "content");
			await refreshPluginServers();
		} catch (error) {
			downloadActivity.finishLocal();
			pluginServersError = error instanceof Error ? error.message : String(error);
			showPluginServerPickerModal = true;
		} finally {
			const next = new Set(installingIds); next.delete(key); installingIds = next;
			if (!showPluginServerPickerModal) itemToInstall = null;
		}
	}

	async function confirmInstanceInstall() {
		if (!itemToInstall) return;
		const { item, versionId } = itemToInstall;
		const targetProfileId = chosenInstanceId;
		showInstancePickerModal = false;
		targetInstanceId = targetProfileId;
		await executeInstallItem(item, targetProfileId, versionId);
		chosenWorldName = "";
		itemToInstall = null;
	}

	async function executeInstallItem(item: ModSearchResultItem, profileId: string, versionId?: string) {
		const installType = selectedType;
		const installWorld = chosenWorldName;
		const pid = profileId || targetInstanceId || profiles.activeId || profiles.list[0]?.id || "default";
		const key = installedKey(pid, item, installType);
		if (installingIds.has(key)) return;
		installingIds = new Set([...installingIds, key]);
		try {
			const prof = profiles.list.find(p => p.id === pid);
			if (!prof) throw new Error(uiText("ui.57d70370f60875d9"));
			const incompatibility = catalogCompatibility(item, prof, installType, false);
			if (incompatibility) throw new Error(incompatibility);
            const tv = prof.mcVersion;
            let chosenVersion = versionId
                ? modVersionsList.find(version => version.id === versionId)
                : undefined;
            if (!chosenVersion) {
                const vs = await modsVersions(item.sourceId, tv, item.source);
                const candidates = vs.filter(version => installType !== "Mod" || !version.loaders?.length || matchesContentLoader(version.loaders, prof.loader, true));
                chosenVersion = versionId ? candidates.find(version => version.id === versionId) : candidates[0];
            }
            if (!chosenVersion) throw new Error(uiText("ui.6c519ffd1be4eabf", {arg0: (item.title), arg1: (tv), arg2: (installType === "Mod" ? ` / ${prof.loader}` : "")}));
            const vid = chosenVersion.id;

			const ct = installType.toLowerCase().replace(/\s+/g, "");
			const kind = (["mod", "resourcepack", "shader", "datapack", "world"].includes(ct) ? ct : "content") as DownloadKind;
			downloadActivity.beginLocal(item.title, { kind, iconUrl: item.iconUrl || "" });
			await modsInstall({ profileId: pid, projectId: item.sourceId, versionId: vid, source: item.source, contentType: ct, worldName: ct === "datapack" ? installWorld : undefined, iconUrl: item.iconUrl });
			downloadActivity.completeInstall(item.title, `${ct}:${item.sourceId}`, item.iconUrl || "", kind);
			if (pid && pid !== "default") { void profiles.refresh(); }
			targetInstanceId = pid;
			installedIds = new Set([...installedIds, installedKey(pid, item, installType)]);
			const pn = profiles.list.find(p => p.id === pid)?.name;
			const installedMessage = pn ? uiText("contentInstall.inInstance", {name: item.title, instance: pn}) : uiText("ui.8cb332040d3078ab", {arg0: item.title});
			const activationKey = ({resourcepack: "contentInstall.resourcepack", shader: "contentInstall.shader", datapack: "contentInstall.datapack", world: "contentInstall.world"} as Record<string, string>)[ct];
		} catch (e) {
			downloadActivity.finishLocal();
			console.error(uiText("ui.523804d745b0d9e4", {arg0: (item.title), arg1: (e instanceof Error ? e.message : String(e))}));
		} finally { const n = new Set(installingIds); n.delete(key); installingIds = n; }
	}
</script>

<svelte:window onkeydown={(event) => { if (event.key === 'Escape' && filtersOpen) filtersOpen = false; }} />

<div class="catalog-page min-h-full flex flex-col select-none">

	{#if selectedItem}
		{@const id = `${selectedItem.source}:${selectedItem.sourceId}`}
		<ModDetailView
			item={selectedItem}
			details={modDetails}
			versions={modVersionsList}
			{loadingDetails}
			bind:activeTab={activeDetailTab}
			isInstalling={installingIds.has(installedKey(targetInstanceId, selectedItem))}
			isUpdating={itemIsUpdating(selectedItem)}
			isInstalled={itemIsInstalled(selectedItem)}
			updateAvailable={itemHasUpdate(selectedItem)}
			contentType={selectedType}
			onBack={closeDetails}
			onInstall={() => (selectedItem && isItemModpack(selectedItem)) ? openModpackInstall(selectedItem) : promptInstall(selectedItem!)}
			onUpdate={() => selectedItem && void applyCatalogUpdate(selectedItem)}
			onOpenGuide={() => showInstallGuide = true}
			onInstallVersion={(verId) => promptInstall(selectedItem!, verId)}
			onToggleFavorite={() => selectedItem && favorites.toggle(selectedItem, selectedType)}
		>
			{#if loadingDetails}
				<div class="bg-bg-elevated/95 border border-fg/[0.08] rounded-2xl p-12 flex flex-col items-center justify-center gap-3">
					<Loader2 class="w-8 h-8 text-brand-500 animate-spin" />
					<p class="text-xs text-fg-muted font-medium">{uiText("ui.271713677d349e0f")}</p>
				</div>
			{:else if modDetails}
				{#if activeDetailTab === 'overview'}
					<div class="bg-bg-elevated/95 border border-fg/[0.08] rounded-2xl p-6 shadow-sm overflow-hidden">
						<!-- svelte-ignore a11y_click_events_have_key_events -->
						<!-- svelte-ignore a11y_no_static_element_interactions -->
						<div
							class="prose prose-invert max-w-none text-xs text-fg/80 leading-relaxed font-sans [&_a]:text-brand-400 [&_a]:underline [&_a]:underline-offset-2 hover:[&_a]:text-brand-300 [&_h1]:text-fg [&_h1]:font-black [&_h2]:text-fg [&_h2]:font-bold [&_h3]:text-fg [&_h3]:font-bold [&_img]:rounded-2xl [&_img]:max-w-full [&_img]:shadow-md [&_table]:w-full [&_table]:border-collapse [&_th]:border [&_th]:border-fg/10 [&_td]:border [&_td]:border-fg/10 [&_th]:p-2.5 [&_td]:p-2.5 [&_th]:bg-fg/5 [&_code]:bg-fg/10 [&_code]:px-1.5 [&_code]:py-0.5 [&_code]:rounded-md [&_code]:font-mono [&_pre]:bg-bg-subtle [&_pre]:p-4 [&_pre]:rounded-2xl [&_pre]:overflow-x-auto overflow-x-auto break-words select-text"
							onclick={(e) => {
								if (playVideoFromElement(e.target)) {
									e.preventDefault();
									e.stopPropagation();
									return;
								}
								const target = e.target as HTMLElement | null;
								const a = target?.closest('a');
								if (a && a.href && (a.href.startsWith('http://') || a.href.startsWith('https://') || a.href.startsWith('mailto:'))) {
									e.preventDefault();
									e.stopPropagation();
									openUrl(a.href).catch(() => {});
								}
							}}
							onkeydown={(e) => {
								if (e.key === "Enter" || e.key === " ") {
									if (playVideoFromElement(e.target)) {
										e.preventDefault();
										e.stopPropagation();
									}
								}
							}}
						>
							{@html processDescription(modDetails.body, modDetails.bodyType === 'html')}
						</div>
					</div>
				{:else if activeDetailTab === 'gallery'}
					{#if modDetails.gallery.length === 0}
						<div class="bg-bg-elevated/95 border border-fg/[0.08] rounded-2xl p-12 text-center text-fg-muted text-xs">
							<p>{uiText("ui.eff657a1305cfb79")}</p>
						</div>
					{:else}
						<div class="grid grid-cols-1 md:grid-cols-2 gap-4">
							{#each modDetails.gallery as img, index (img.url)}
								<!-- svelte-ignore a11y_click_events_have_key_events -->
								<!-- svelte-ignore a11y_no_static_element_interactions -->
								<div class="group relative bg-bg-elevated/95 border border-fg/[0.08] rounded-2xl overflow-hidden cursor-pointer hover:border-brand-400/35 hover:-translate-y-0.5 transition-[border-color,transform] duration-150 shadow-sm" onclick={() => lightboxImage = img}>
									<div class="h-44 w-full bg-bg-subtle animate-pulse overflow-hidden">
										<img decoding="async"
											src={galleryThumbnailUrl(img)}
											alt={img.title || "Screenshot"}
											loading={galleryLoading(index).loading}
											fetchpriority={galleryLoading(index).fetchPriority}
											sizes="(max-width: 768px) 100vw, 50vw"
											referrerpolicy="no-referrer"
											class="w-full h-full object-cover opacity-0 group-hover:scale-105 transition-[opacity,transform] duration-300"
											onload={(e) => { (e.currentTarget as HTMLImageElement).classList.remove('opacity-0'); (e.currentTarget as HTMLImageElement).parentElement?.classList.remove('animate-pulse'); }}
											onerror={(e) => { const el = e.currentTarget as HTMLImageElement; if (el.src !== img.url) { el.src = img.url; } else { el.style.display = 'none'; } }}
										/>
									</div>
									{#if img.title}
										<div class="p-3 bg-bg-elevated">
											<h4 class="text-xs font-bold text-fg truncate">{img.title}</h4>
											{#if img.description}
												<p class="text-[10px] text-fg/35 line-clamp-1 mt-0.5">{img.description}</p>
											{/if}
										</div>
									{/if}
								</div>
							{/each}
						</div>
					{/if}
                {:else if activeDetailTab === 'changelog'}
                    <ModChangelog projectId={selectedItem.sourceId} source={selectedItem.source} versions={modVersionsList} renderBody={body => processDescription(body, selectedItem!.source === 'curseforge')} />
				{:else if activeDetailTab === 'versions'}
					<ModVersionPicker
						versions={modVersionsList}
						loading={loadingVersions}
						error={versionsError}
						hasMore={nextVersionOffset !== null}
						onLoadMore={() => void loadMoreVersions()}
						onRetry={() => nextVersionOffset !== null ? void loadMoreVersions() : selectedItem && void openDetails(selectedItem)}
						contentType={selectedType}
						onInstall={(verId) => promptInstall(selectedItem!, verId)}
					/>
				{/if}
			{/if}
		</ModDetailView>

	{:else}
		<header use:pageMotion={'catalog-header'} class="catalog-hero" data-motion-surface>
			<CatalogNavigation bind:selectedType onSelect={selectCatalogType} />
			<a href="/instances" class="catalog-library" aria-label={uiText('catalogDesign.openLibrary')}><Package class="h-[18px] w-[18px]" /><span>{uiText('catalogDesign.library')} · {profiles.list.length}</span><ArrowUpRight class="h-[18px] w-[18px]" /></a>
		</header>
        <div class="catalog-layout">
        <div class="catalog-content">
        <div class="catalog-main flex flex-col min-w-0" class:catalog-compact={viewMode === "compact" || settings.value.catalogCompactCards === true}>
            <div class="catalog-toolbar-row flex flex-wrap items-center gap-2 mb-3">
            <div class="catalog-search relative min-w-44 flex-1">
				<Search class="absolute left-4 top-1/2 -translate-y-1/2 w-5 h-5 text-fg-subtle pointer-events-none" />
				{#if loading}
					<Loader2 class="catalog-search-spinner absolute right-11 top-1/2 -translate-y-1/2 w-4 h-4 animate-spin text-brand-400" />
				{/if}
				{#if searchQuery}
					<button type="button" class="catalog-search-clear" aria-label={uiText("mods.clearSearch")} onclick={() => (searchQuery = '')}>
						<X class="h-4 w-4" />
					</button>
				{/if}
				<input bind:this={catalogSearchInput} type="search" aria-label={uiText("ui.659ee868fc163d0e")} bind:value={searchQuery} placeholder={isServers ? uiText("catalogServers.searchPlaceholder") : uiText("ui.859c2b032a83e5c7", {arg0: (selectedType.toLowerCase())})}
					class="h-11 w-full rounded-[10px] border border-border bg-bg-subtle py-2 pl-12 pr-12 text-[15px] text-fg placeholder:text-fg-subtle transition-[border-color,box-shadow] duration-150 focus:border-brand-500 focus:outline-none" />
			</div>
			<GlassSelect size="md" bind:value={catalogPageSizeSelection} label={uiText("settings.catalog.pageSize")} options={[{value:"24",label:"24"},{value:"36",label:"36"},{value:"48",label:"48"}]} onchange={changeCatalogPageSize} />
			{#if !isServers || serverLibraryView === "all"}
			<div class="relative">
				<button type="button" class={button({ variant: "secondary", size: "xl", class: "px-5 text-sm" })} aria-haspopup="menu" aria-expanded={sortMenuOpen} onclick={() => { sortMenuOpen = !sortMenuOpen; overflowMenuOpen = false; }}>
					<span>{currentSortLabel}</span>
					<ChevronDown class="w-4 h-4 text-fg-subtle transition-transform duration-200 {sortMenuOpen ? 'rotate-180' : ''}" />
				</button>
				{#if sortMenuOpen}
					<button type="button" aria-label={uiText("ui.7ff31408d36adf67")} class="fixed inset-0 z-20 border-0 bg-transparent outline-none" onclick={() => sortMenuOpen = false}></button>
					<div class="lux-floating-menu catalog-dropdown absolute right-0 mt-2 w-60 rounded-xl border border-border bg-bg-elevated p-2 shadow-elevated z-30 space-y-0.5" role="menu">
						{#each (isServers ? serverSortOptions : sortOptions) as opt}
							{@const active = isServers ? serverSort === opt.id : selectedSort === opt.id}
							<button type="button" role="menuitemradio" aria-checked={active} class="flex min-h-11 w-full cursor-pointer items-center justify-between rounded-lg px-3.5 py-2.5 text-left text-sm transition-[background-color,color,transform] duration-150 active:scale-[0.98] {active ? 'bg-brand-500/15 font-bold text-brand-300' : 'text-fg-muted hover:bg-fg/[0.06] hover:text-fg'}" onclick={() => { if (isServers) serverSort = opt.id as PublicServerSort; else selectedSort = opt.id as typeof selectedSort; sortMenuOpen = false; }}>
								<span>{opt.label}</span>
								{#if active}<Check class="w-4 h-4 text-brand-400" />{/if}
							</button>
						{/each}
					</div>
				{/if}
			</div>
			{/if}
			{#if isServers && serverLibraryView === "all" && serverHasSearched && serverTotal > 0}
				<div class="flex items-center gap-1.5" aria-label={uiText("ui.8f63f4d7594a823e")}>
					<button type="button" aria-label={uiText("ui.9bcad734827a849a")} class={button({ variant: "secondary", size: "icon", class: "h-11 w-11" })} onclick={() => goToServerPage(serverPage - 1)} disabled={serverPage <= 1 || serverLoading}><ChevronLeft class="w-5 h-5" /></button>
					<span class="min-w-10 text-center text-sm font-semibold text-fg">{serverPage} / {serverTotalPages}</span>
					<button type="button" aria-label={uiText("ui.d537f9b442ea6fa2")} class={button({ variant: "secondary", size: "icon", class: "h-11 w-11" })} onclick={() => goToServerPage(serverPage + 1)} disabled={serverPage >= serverTotalPages || serverLoading}><ChevronRight class="w-5 h-5" /></button>
				</div>
			{:else if showPager && !favoritesOnly}
				<div class="flex items-center gap-1.5" aria-label={uiText("ui.8f63f4d7594a823e")}>
					<button type="button" aria-label={uiText("ui.9bcad734827a849a")} class={button({ variant: "secondary", size: "icon", class: "h-11 w-11" })} onclick={() => goToPage(currentPage - 1)} disabled={currentPage <= 1 || loading}><ChevronLeft class="w-5 h-5" /></button>
					<span class="min-w-8 text-center text-sm font-semibold text-fg" title={totalEstimate}>{currentPage}</span>
					<button type="button" aria-label={uiText("ui.d537f9b442ea6fa2")} class={button({ variant: "secondary", size: "icon", class: "h-11 w-11" })} onclick={() => goToPage(currentPage + 1)} disabled={currentPage >= totalPages || loading}><ChevronRight class="w-5 h-5" /></button>
				</div>
			{/if}
			<button type="button" class="catalog-filter-toggle" aria-expanded={filtersOpen} aria-controls="catalog-filter-panel" onclick={() => (filtersOpen = !filtersOpen)}><SlidersHorizontal class="h-[18px] w-[18px]" />{uiText('ui.57ac13ce3d5bedff')}{#if activeFilters.length}<span>{activeFilters.length}</span>{/if}</button>
			{#if !isServers}
			<div class="relative">
				<button type="button" class={button({ variant: favoritesOnly ? "primary" : "secondary", size: "icon", class: "h-11 w-11" })} aria-haspopup="menu" aria-expanded={overflowMenuOpen} aria-label={uiText("catalogDesign.views.label")} title={uiText("catalogDesign.views.label")} onclick={() => { overflowMenuOpen = !overflowMenuOpen; sortMenuOpen = false; }}>
					<MoreHorizontal class="h-5 w-5" />
				</button>
				{#if overflowMenuOpen}
					<button type="button" aria-label={uiText("ui.7ff31408d36adf67")} class="fixed inset-0 z-20 border-0 bg-transparent outline-none" onclick={() => overflowMenuOpen = false}></button>
					<div class="lux-floating-menu catalog-dropdown absolute right-0 z-30 mt-2 w-64 space-y-3 rounded-lg border border-border bg-bg-elevated p-3 shadow-elevated" role="menu">
						<button type="button" class="catalog-favorites-toggle w-full justify-start" aria-pressed={favoritesOnly} onclick={() => (favoritesOnly = !favoritesOnly)} title={uiText("mods.favorites")}>
							<Heart class="h-4 w-4 {favoritesOnly ? 'filled-heart' : ''}" />
							<span>{uiText("mods.favorites")}</span>
							{#if favorites.items.length}<span class="fav-count">{favorites.forType(selectedType).length}</span>{/if}
						</button>
						<div>
							<p class="mb-1.5 text-[11px] font-semibold uppercase tracking-wide text-fg-subtle">{uiText("catalogDesign.views.label")}</p>
							<div class="catalog-view-modes" role="group" aria-label={uiText("catalogDesign.views.label")}>
								<button type="button" class={button({ variant: viewMode === "compact" ? "primary" : "ghost", size: "icon" })} aria-pressed={viewMode === "compact"} onclick={() => selectViewMode("compact")} title={uiText("catalogDesign.views.compact")} aria-label={uiText("catalogDesign.views.compact")}><Grid2X2 class="w-3.5 h-3.5" /></button>
								<button type="button" class={button({ variant: viewMode === "grid" ? "primary" : "ghost", size: "icon" })} aria-pressed={viewMode === "grid"} onclick={() => selectViewMode("grid")} title={uiText("catalogDesign.views.grid")} aria-label={uiText("catalogDesign.views.grid")}><LayoutGrid class="w-3.5 h-3.5" /></button>
								<button type="button" class={button({ variant: viewMode === "large" ? "primary" : "ghost", size: "icon" })} aria-pressed={viewMode === "large"} onclick={() => selectViewMode("large")} title={uiText("catalogDesign.views.large")} aria-label={uiText("catalogDesign.views.large")}><Image class="w-3.5 h-3.5" /></button>
								<button type="button" class={button({ variant: viewMode === "interactive" ? "primary" : "ghost", size: "icon" })} aria-pressed={viewMode === "interactive"} onclick={() => selectViewMode("interactive")} title={uiText("catalogDesign.views.interactive")} aria-label={uiText("catalogDesign.views.interactive")}><Grip class="w-3.5 h-3.5" /></button>
							</div>
						</div>
						<div>
							<p class="mb-1.5 text-[11px] font-semibold uppercase tracking-wide text-fg-subtle">{uiText("catalogDesign.views.shapeLabel")}</p>
							<div class="catalog-view-shapes" role="group" aria-label={uiText("catalogDesign.views.shapeLabel")}>
								<button type="button" class={button({ variant: viewShape === "row" ? "primary" : "ghost", size: "icon" })} aria-pressed={viewShape === "row"} onclick={() => selectViewShape("row")} title={uiText("catalogDesign.views.row")} aria-label={uiText("catalogDesign.views.row")}><Rows3 class="w-3.5 h-3.5" /></button>
								<button type="button" class={button({ variant: viewShape === "square" ? "primary" : "ghost", size: "icon" })} aria-pressed={viewShape === "square"} onclick={() => selectViewShape("square")} title={uiText("catalogDesign.views.square")} aria-label={uiText("catalogDesign.views.square")}><Square class="w-3.5 h-3.5" /></button>
							</div>
						</div>
					</div>
				{/if}
			</div>
			{/if}
            </div>
			{#if activeFilters.length > 0 || searchQuery}
				<div class="mb-4 flex flex-wrap items-center gap-2" aria-label={uiText("ui.505d23a2b73a2c49")}>
					{#each activeFilters as filter}
						<button type="button" class={button({ variant: "secondary", size: "lg", class: "px-4 text-sm" })} aria-label={uiText("ui.1333e427c3efc526", {arg0: (filter.label)})} onclick={filter.clear}>{filter.label} ×</button>
					{/each}
					<button type="button" class={button({ variant: "ghost", size: "lg", class: "px-4 text-sm" })} onclick={resetFilters}>{uiText("ui.937f8ee080a9f405")}</button>
				</div>
			{/if}

			{#if searchError && !isServers}
				<div class="flex items-center gap-3 bg-danger/10 border border-danger/25 rounded-lg p-4 mb-4">
					<AlertTriangle class="w-5 h-5 text-danger shrink-0" />
					<div>
						<p class="text-xs font-bold text-danger">{uiText("ui.d134bad3ef637359")}</p>
						<p class="text-[11px] text-danger/80 mt-0.5">{searchError}</p>
					</div>
				</div>
			{/if}

			{#if isServers}
				{#key `servers-${serverPage}`}
				<div in:fade={{ duration: 160 }}>
					{#if serverLibraryView !== "all"}
						<div class="mb-4 flex flex-wrap items-center gap-3">
							<h2 class="flex items-center gap-2.5 text-lg font-bold tracking-tight text-fg">
								{#if serverLibraryView === "favorites"}<Star class="h-5 w-5 fill-current text-brand-400" />{uiText("mods.favorites")}{:else}<History class="h-5 w-5 text-brand-400" />{uiText("catalogServers.library.history")}{/if}
								<span class="server-section-count">{libraryServers.length}</span>
							</h2>
							<button type="button" class={button({ variant: "secondary", size: "lg", class: "ml-auto px-5 text-sm" })} onclick={() => serverLibraryView = "all"}>{uiText("catalogServers.library.explore")}</button>
						</div>
						{#if libraryServers.length === 0}
							<div class="flex flex-1 items-center justify-center py-20">
								<div class="flex flex-col items-center gap-3 text-center">
									{#if serverLibraryView === "favorites"}<Star class="h-10 w-10 text-fg/20" />{:else}<History class="h-10 w-10 text-fg/20" />{/if}
									<p class="text-sm font-medium text-fg-muted">{uiText(serverLibraryView === "favorites" ? "catalogServers.library.emptyFavorites" : "catalogServers.library.emptyHistory")}</p>
									<p class="max-w-sm text-[13px] text-fg-subtle">{uiText(serverLibraryView === "favorites" ? "catalogServers.library.emptyFavoritesHint" : "catalogServers.library.emptyHistoryHint")}</p>
									<button type="button" class={button({ variant: "primary", size: "lg", class: "mt-1 px-5 text-sm" })} onclick={() => serverLibraryView = "all"}>{uiText("catalogServers.library.explore")}</button>
								</div>
							</div>
						{:else}
							<div class="space-y-3 pb-8">
								{#each libraryServers as entry, index (entry.projectId)}
									<ServerCard server={withLiveServer(serverFromEntry(entry))} {index} favorite={entry.favorite} lastPlayedAt={entry.lastPlayedAt} playCount={entry.playCount} onPlay={handleServerPlay} onToggleFavorite={(server) => void toggleServerFavorite(server)} />
								{/each}
							</div>
						{/if}
					{:else if serverError}
						<div class="flex items-center gap-4 rounded-xl border border-danger/25 bg-danger/10 p-5">
							<AlertTriangle class="h-6 w-6 shrink-0 text-danger" />
							<div class="min-w-0 flex-1">
								<p class="text-sm font-bold text-danger">{uiText("catalogServers.error")}</p>
								<p class="mt-0.5 break-words text-[13px] text-danger/80">{serverError}</p>
							</div>
							<button type="button" class={button({ variant: "secondary", size: "lg", class: "px-5 text-sm" })} onclick={() => void doServerSearch(serverPage)}>{uiText("catalogServers.retry")}</button>
						</div>
					{:else if serverLoading && serverResults.length === 0}
						<div role="status" aria-label={uiText("ui.268872b3efb06a70")} class="space-y-3">
							{#each Array(5) as _}<div class="catalog-server-skeleton" aria-hidden="true"><div class="catalog-skeleton-art"></div><div class="flex-1 space-y-3 p-1"><div class="h-5 w-1/3 rounded-lg bg-fg/10"></div><div class="h-3.5 w-full rounded bg-fg/5"></div><div class="h-3.5 w-2/3 rounded bg-fg/5"></div></div></div>{/each}
						</div>
					{:else if serverResults.length === 0 && serverHasSearched}
						<div class="flex flex-1 items-center justify-center py-20">
							<div class="flex flex-col items-center gap-3 text-center">
								<Server class="h-10 w-10 text-fg/20" />
								<p class="text-sm font-medium text-fg-muted">{uiText("catalogServers.empty")}</p>
								<p class="text-[13px] text-fg-subtle">{uiText("catalogServers.emptyHint")}</p>
								<button type="button" class={button({ variant: "secondary", size: "lg", class: "mt-1 px-5 text-sm" })} onclick={resetFilters}>{uiText("ui.937f8ee080a9f405")}</button>
							</div>
						</div>
					{:else}
						{#if serverLoading}
							<div class="catalog-loading-track" role="progressbar" aria-label={uiText("ui.268872b3efb06a70")} aria-valuetext={uiText("ui.5f0db2a236d0014f")}><span></span></div>
						{/if}
						{#if showServerSections}
							{#if historyServers.length}
								<h2 class="server-section-title"><History class="h-5 w-5 text-brand-400" />{uiText("catalogServers.library.continuePlaying")}</h2>
								<div class="mb-7 space-y-3">
									{#each historyServers.slice(0, 3) as entry, index (entry.projectId)}
										<ServerCard server={withLiveServer(serverFromEntry(entry))} {index} favorite={entry.favorite} lastPlayedAt={entry.lastPlayedAt} playCount={entry.playCount} onPlay={handleServerPlay} onToggleFavorite={(server) => void toggleServerFavorite(server)} />
									{/each}
								</div>
							{/if}
							{#if favoriteServers.length}
								<div class="flex flex-wrap items-center gap-3">
									<h2 class="server-section-title !mb-0"><Star class="h-5 w-5 fill-current text-brand-400" />{uiText("mods.favorites")}</h2>
									{#if favoriteServers.length > 3}
										<button type="button" class={button({ variant: "ghost", size: "lg", class: "ml-auto px-4 text-sm" })} onclick={() => serverLibraryView = "favorites"}>{uiText("catalogServers.library.viewAll")}</button>
									{/if}
								</div>
								<div class="mb-7 mt-3.5 space-y-3">
									{#each favoriteServers.slice(0, 3) as entry, index (entry.projectId)}
										<ServerCard server={withLiveServer(serverFromEntry(entry))} {index} favorite={entry.favorite} lastPlayedAt={entry.lastPlayedAt} playCount={entry.playCount} onPlay={handleServerPlay} onToggleFavorite={(server) => void toggleServerFavorite(server)} />
									{/each}
								</div>
							{/if}
							<h2 class="server-section-title"><Server class="h-5 w-5 text-brand-400" />{uiText("catalogServers.library.explore")}</h2>
						{/if}
						<div aria-busy={serverLoading} class="space-y-3 {serverLoading ? 'opacity-75 transition-opacity duration-150' : ''}">
							{#each serverResults as server, index (server.projectId)}
								<ServerCard {server} {index} favorite={serverLibraryById.get(server.projectId)?.favorite ?? false} lastPlayedAt={serverLibraryById.get(server.projectId)?.lastPlayedAt ?? null} playCount={serverLibraryById.get(server.projectId)?.playCount ?? 0} onPlay={handleServerPlay} onToggleFavorite={(entry) => void toggleServerFavorite(entry)} />
							{/each}
						</div>
						{#if serverTotal > 0}
							<div class="flex flex-wrap items-center justify-between gap-3 border-t border-fg/[0.08] pb-8 pt-5">
								<div class="text-sm font-medium text-fg-muted">
									{uiText("catalogServers.results", { from: (serverPage - 1) * pageSize + 1, to: (serverPage - 1) * pageSize + serverResults.length, total: serverTotal.toLocaleString(currentUiLocale()) })}
								</div>
								<div class="flex items-center gap-1.5">
									<button type="button" aria-label={uiText("ui.9bcad734827a849a")} class={button({ variant: "secondary", size: "icon", class: "h-11 w-11" })} onclick={() => goToServerPage(serverPage - 1)} disabled={serverPage <= 1 || serverLoading}><ChevronLeft class="h-5 w-5" /></button>
									{#if serverPageNumbers[0] > 1}
										<button type="button" class="catalog-page-number" onclick={() => goToServerPage(1)}>1</button>
										{#if serverPageNumbers[0] > 2}<span class="px-1 text-fg-subtle">...</span>{/if}
									{/if}
									{#each serverPageNumbers as pageNumber (pageNumber)}
										<button type="button" class="catalog-page-number" class:catalog-page-number--active={serverPage === pageNumber} aria-current={serverPage === pageNumber ? "page" : undefined} onclick={() => goToServerPage(pageNumber)}>{pageNumber}</button>
									{/each}
									{#if serverPageNumbers[serverPageNumbers.length - 1] < serverTotalPages}
										{#if serverPageNumbers[serverPageNumbers.length - 1] < serverTotalPages - 1}<span class="px-1 text-fg-subtle">...</span>{/if}
										<button type="button" class="catalog-page-number" onclick={() => goToServerPage(serverTotalPages)}>{serverTotalPages}</button>
									{/if}
									<button type="button" aria-label={uiText("ui.d537f9b442ea6fa2")} class={button({ variant: "secondary", size: "icon", class: "h-11 w-11" })} onclick={() => goToServerPage(serverPage + 1)} disabled={serverPage >= serverTotalPages || serverLoading}><ChevronRight class="h-5 w-5" /></button>
								</div>
							</div>
						{/if}
					{/if}
				</div>
				{/key}
			{:else}
			{#key selectedType + (favoritesOnly ? ':favorites' : '')}
			<div in:fade={{ duration: 160 }}>
			{#if favoritesOnly && favoriteItems.length === 0}
				<div class="flex-1 flex items-center justify-center py-20">
					<div class="flex flex-col items-center gap-3">
						<Heart class="w-8 h-8 text-fg/20" />
						<p class="text-xs text-fg/35 font-medium">{uiText("mods.noFavoritesInType", { type: selectedType.toLowerCase() })}</p>
						<p class="text-[10px] text-fg/30">{uiText("mods.favoritesHint")}</p>
						<button type="button" class={button({ variant: "secondary", size: "sm" })} onclick={() => (favoritesOnly = false)}>{uiText("mods.exploreType", { type: selectedType.toLowerCase() })}</button>
					</div>
				</div>
			{:else if loading && results.length === 0}
                <div role="status" aria-label={uiText('ui.268872b3efb06a70')} class="catalog-skeleton-grid" class:catalog-skeleton-compact={viewMode === "compact"} class:catalog-skeleton-large={viewMode === "large"} style:grid-template-columns={`repeat(${resultColumns}, minmax(0, 1fr))`}>
                    {#each Array(6) as _}<div class="catalog-skeleton" aria-hidden="true"><div class="catalog-skeleton-art"></div><div class="p-5 space-y-3"><div class="h-5 w-3/4 rounded-lg bg-fg/10"></div><div class="h-3 w-full rounded bg-fg/5"></div><div class="h-3 w-2/3 rounded bg-fg/5"></div></div></div>{/each}
                </div>
			{:else if displayResults.length === 0 && hasSearched}
				<div class="flex-1 flex items-center justify-center py-20">
					<div class="flex flex-col items-center gap-3">
						<Search class="w-8 h-8 text-fg/20" />
						<p class="text-xs text-fg/35 font-medium">{selectedCompatibility === "compatible" && results.length > 0 ? uiText("catalogFilters.noCompatibleResults") : (selectedEnvironment !== "all" || excludedLoaders.length || excludedCategories.length) && results.length > 0 ? uiText("catalogFilters.noFilteredResults") : uiText("ui.61c53e10c67742dc")}</p>
						<p class="text-[10px] text-fg/30">{uiText("ui.08061693739daef1")}</p>
						<button type="button" class={button({ variant: "secondary", size: "sm" })} onclick={resetFilters}>{uiText("ui.937f8ee080a9f405")}</button>
					</div>
				</div>
			{:else}
                {#if loading}
                    <div class="catalog-loading-track" role="progressbar" aria-label={uiText('ui.268872b3efb06a70')} aria-valuetext={uiText("ui.5f0db2a236d0014f")}><span></span></div>
                {/if}
                <div bind:clientWidth={resultsWidth} aria-busy={loading} class={loading ? "opacity-75 transition-opacity duration-150" : ""}>
                    <CatalogResults items={catalogItems} columns={resultColumns} layout={viewShape === "row" ? "rows" : "grid"} listRowHeight={viewMode === "compact" ? 164 : 172} rowHeight={viewMode === "compact" ? 464 : viewMode === "large" ? 624 : viewMode === "interactive" ? 566 : 556}>
                        {#snippet children(item)}
                            {@const id = `${item.source}:${item.sourceId}`}
                            {#if viewShape === "row"}
                                <ModCardList
                                    {item}
                                    isInstalling={installingIds.has(installedKey(targetInstanceId, item))}
									isUpdating={itemIsUpdating(item)}
									isInstalled={itemIsInstalled(item)}
									updateAvailable={itemHasUpdate(item)}
                                    contentType={selectedType}
                                    cardSize={viewMode}
                                    onOpenDetails={openDetails}
                                    onInstall={promptInstall}
									onUpdate={(entry) => void applyCatalogUpdate(entry)}
                                    interactive={viewMode === "interactive"}
                                    isDragging={draggedCatalogItemId === id}
                                    isDropTarget={catalogDropTargetId === id && draggedCatalogItemId !== id}
                                    catalogItemId={id}
                                    onCatalogDragStart={() => startCatalogItemDrag(id)}
                                    onCatalogDragOver={(targetId) => catalogDropTargetId = targetId}
                                    onCatalogDrop={(targetId) => dropCatalogItem(id, targetId)}
                                    onCatalogDragEnd={() => { draggedCatalogItemId = null; catalogDropTargetId = null; }}
                                    onCatalogReorderKeydown={(event) => handleCatalogItemKeydown(event, id)}
                                />
                            {:else}
                                <ModCard
                                    {item}
                                    isInstalling={installingIds.has(installedKey(targetInstanceId, item))}
									isUpdating={itemIsUpdating(item)}
									isInstalled={itemIsInstalled(item)}
									updateAvailable={itemHasUpdate(item)}
                                    contentType={selectedType}
									presentation={viewShape}
									cardSize={viewMode}
                                    onOpenDetails={openDetails}
                                    onInstall={promptInstall}
									onUpdate={(entry) => void applyCatalogUpdate(entry)}
                                    interactive={viewMode === "interactive"}
                                    isDragging={draggedCatalogItemId === id}
                                    isDropTarget={catalogDropTargetId === id && draggedCatalogItemId !== id}
                                    catalogItemId={id}
                                    onCatalogDragStart={() => startCatalogItemDrag(id)}
                                    onCatalogDragOver={(targetId) => catalogDropTargetId = targetId}
                                    onCatalogDrop={(targetId) => dropCatalogItem(id, targetId)}
                                    onCatalogDragEnd={() => { draggedCatalogItemId = null; catalogDropTargetId = null; }}
                                    onCatalogReorderKeydown={(event) => handleCatalogItemKeydown(event, id)}
                                />
                            {/if}
                        {/snippet}
                    </CatalogResults>
                </div>
			{/if}
			</div>
			{/key}
			{/if}

			{#if showPager && !favoritesOnly && !isServers}
				<div class="flex items-center justify-between pt-4 pb-8 border-t border-fg/[0.08]">
					<div class="text-xs text-fg-muted font-medium">
						{#if results.length > 0}
							{uiText("ui.7c1679025ff67cf0")} <span class="text-fg font-bold">{(currentPage - 1) * pageSize + 1} - {(currentPage - 1) * pageSize + results.length}</span> {uiText("ui.959a45d44e6fcf58")} <span class="text-fg font-bold">{totalEstimate}</span>
						{:else}
							{uiText("ui.8f63f4d7594a823e")} <span class="text-fg font-bold">{currentPage}</span> {uiText("ui.9bddc2d54d195ce8")}
						{/if}
					</div>
					<div class="flex items-center gap-1 text-xs">
						<button type="button" aria-label={uiText("ui.9bcad734827a849a")} class={button({ variant: "secondary", size: "icon", class: "h-11 w-11" })} onclick={() => goToPage(currentPage - 1)} disabled={currentPage <= 1 || loading}><ChevronLeft class="w-4 h-4" /></button>
						{#if pageNumbers[0] > 1}
							<button type="button" class={launcherButton({ variant: "secondary", size: "sm", class: "" })} onclick={() => goToPage(1)}>1</button>
							{#if pageNumbers[0] > 2}
								<span class="px-1 text-fg-subtle">...</span>
							{/if}
						{/if}
						{#each pageNumbers as p}
							<button type="button" class="catalog-page-number" class:catalog-page-number--active={currentPage === p} onclick={() => goToPage(p)}>{p}</button>
						{/each}
						{#if pageNumbers[pageNumbers.length - 1] < totalPages}
							{#if pageNumbers[pageNumbers.length - 1] < totalPages - 1}
								<span class="px-1 text-fg-subtle">...</span>
							{/if}
							<button type="button" class="catalog-page-number" class:catalog-page-number--active={currentPage === totalPages} onclick={() => goToPage(totalPages)}>{totalPages}</button>
						{/if}
						<button type="button" aria-label={uiText("ui.d537f9b442ea6fa2")} class={button({ variant: "secondary", size: "icon", class: "h-11 w-11" })} onclick={() => goToPage(currentPage + 1)} disabled={currentPage >= totalPages || loading}><ChevronRight class="w-4 h-4" /></button>
					</div>
				</div>
			{/if}
		</div>
		</div>
		<aside class="catalog-rail" class:open={filtersOpen} aria-label={uiText('ui.57ac13ce3d5bedff')}>
			{#if isServers}
				<ServerFilters bind:selectedVersion={serverVersion} bind:serverType={serverTypeFilter} bind:selectedCategories={serverCategories} bind:libraryView={serverLibraryView} favoriteCount={favoriteServers.length} historyCount={historyServers.length} />
			{:else}
				<ModSearchBar bind:selectedType bind:selectedSource bind:selectedVersion bind:selectedLoader bind:selectedCategory bind:selectedCompatibility bind:hideAlreadyInstalled bind:selectedEnvironment bind:excludedLoaders bind:excludedCategories targetProfileId={targetInstanceId} />
			{/if}
		</aside>
		</div>
	{/if}
</div>
{#if showInstallGuide}
	<InstallGuideModal onClose={() => showInstallGuide = false} />
{/if}

{#if showModpackInstallModal && modpackToInstall}
	<ModpackInstaller modpack={modpackToInstall} bind:instanceName={modpackInstanceName} bind:ramMb={modpackRamMb} isInstalling={false} queueMode={isInstallingModpack} progressText={modpackProgressText} progressPercent={modpackProgressPercent} onConfirm={confirmModpackInstall} onCancel={cancelModpackInstall} cancelling={cancelRequested} onClose={() => { showModpackInstallModal = false; pendingServerJoin = null; }} />
{/if}

{#if serverToPlay}
	<ServerPlayModal server={serverToPlay} favorite={serverLibraryById.get(serverToPlay.projectId)?.favorite ?? false} lastInstanceId={serverLibraryById.get(serverToPlay.projectId)?.lastInstanceId ?? null} onClose={() => serverToPlay = null} onJoin={(profileId) => serverToPlay && void joinServer(serverToPlay, profileId)} onInstallAndPlay={() => serverToPlay && installServerModpackAndPlay(serverToPlay)} onToggleFavorite={(server) => void toggleServerFavorite(server)} />
{/if}

{#if showPluginServerPickerModal && itemToInstall}
	<PluginServerPickerModal item={itemToInstall.item} servers={pluginServers} loading={pluginServersLoading} error={pluginServersError} bind:chosenServerId={chosenPluginServerId} onConfirm={confirmPluginInstall} onClose={() => { showPluginServerPickerModal = false; itemToInstall = null; }} />
{/if}

{#if showInstancePickerModal && itemToInstall}
	<InstancePickerModal item={itemToInstall.item} {selectedType} bind:chosenInstanceId bind:chosenWorldName onConfirm={confirmInstanceInstall} onClose={() => showInstancePickerModal = false} />
{/if}

{#if lightboxImage}
	<LightboxModal imageUrl={lightboxImage.url} title={lightboxImage.title} description={lightboxImage.description} onClose={() => (lightboxImage = null)} />
{/if}

<style>
    .catalog-layout { display: grid; grid-template-columns: minmax(0, 1fr); gap: 12px; align-items: start; min-width: 0; }
    .catalog-content { position: relative; min-width: 0; }
    .catalog-layout { position: relative; }
    .catalog-rail { min-width: 0; }
    @media (min-width: 1101px) { .catalog-layout { grid-template-columns: minmax(0, 1fr) 300px; }  .catalog-content { grid-column: 1; grid-row: 1; } .catalog-rail { grid-column: 2; grid-row: 1; position: sticky; top: 16px; max-height: calc(100dvh - 32px); overflow-y: auto; scrollbar-width: thin; } }
    @media (max-width: 1100px) {
        .catalog-rail { position: absolute; top: 10px; right: 0; z-index: 40; width: min(340px, calc(100vw - 48px)); display: none; border-radius: 18px; box-shadow: 0 24px 64px rgb(0 0 0 / .5); }
        .catalog-rail.open { display: block; }
    }
    .catalog-main { margin-top: 0; }
    :global(.catalog-item-dragging) { opacity: .42; }
    .catalog-compact :global(.catalog-card:not(.catalog-list-card) .catalog-cover) { height:156px; }
    .catalog-compact :global(.catalog-card:not(.catalog-list-card) .catalog-logo) { height:56px; width:56px; }
    .catalog-search-clear { position: absolute; display: grid; place-items: center; width: 34px; height: 34px; border-radius: 8px; border: 1px solid rgb(var(--border)); background: rgb(var(--bg-subtle)); color: rgb(var(--fg-muted)); right: 8px; top: 50%; translate: 0 -50%; transition: color 150ms ease, border-color 150ms ease, background-color 150ms ease, transform 120ms ease; }
    .catalog-search-clear:active { transform: scale(.94); }
    .catalog-filter-toggle { display: inline-flex; align-items: center; gap: 8px; min-height: 44px; margin: 0; padding: 10px 18px; border: 1px solid rgb(var(--border)); border-radius: 10px; background: rgb(var(--bg-elevated)); color: rgb(var(--fg-muted)); font-size: 14px; font-weight: 650; transition: color 150ms ease, border-color 150ms ease, background-color 150ms ease, transform 120ms ease; }
    .catalog-filter-toggle:active { transform: scale(.97); }
    .catalog-filter-toggle:hover { color: rgb(var(--fg)); border-color: rgb(var(--border-strong)); }
    .catalog-filter-toggle[aria-expanded="true"] { color: rgb(var(--brand-action)); border-color: rgb(var(--brand-400) / .45); background: rgb(var(--brand-500) / .12); }
    .catalog-filter-toggle:focus-visible { outline: 2px solid rgb(var(--brand-action)); outline-offset: 2px; }
    .catalog-filter-toggle span { padding: 1px 7px; border-radius: 8px; background: rgb(var(--brand-500) / .16); color: rgb(var(--brand-action)); font-size: 11px; font-weight: 700; }
    @media (min-width: 1101px) { .catalog-filter-toggle { display: none; } }
    .catalog-search-clear:hover { color: rgb(var(--fg)); border-color: rgb(var(--brand-400) / .4); background: rgb(var(--fg) / .09); }
    .catalog-search-clear:focus-visible { outline: 2px solid rgb(var(--brand-action)); outline-offset: 2px; }
    .catalog-search-spinner { pointer-events: none; }
    .catalog-favorites-toggle { display: inline-flex; align-items: center; gap: 8px; min-height: 44px; padding: 10px 14px; border: 1px solid rgb(var(--border)); border-radius: 9px; background: rgb(var(--bg-subtle)); color: rgb(var(--fg-muted)); font-size: 14px; font-weight: 650; transition: color 150ms ease, border-color 150ms ease, background-color 150ms ease, transform 120ms ease; }
    .catalog-favorites-toggle:active { transform: scale(.98); }
    .catalog-favorites-toggle:hover { color: rgb(var(--fg)); border-color: rgb(var(--border-strong)); }
    .catalog-favorites-toggle[aria-pressed="true"] { color: rgb(var(--danger)); border-color: rgb(var(--danger) / .45); background: rgb(var(--danger) / .1); }
    .catalog-favorites-toggle:focus-visible { outline: 2px solid rgb(var(--brand-action)); outline-offset: 2px; }
    .catalog-favorites-toggle .fav-count { padding: 1px 6px; border-radius: 8px; background: rgb(var(--fg) / .08); font-size: 10px; font-weight: 700; }
    .catalog-favorites-toggle[aria-pressed="true"] :global(.filled-heart) { fill: rgb(var(--danger)); color: rgb(var(--danger)); }
    .catalog-hero { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 10px; margin-bottom: 14px; padding: 0; }
    .catalog-hero :global(.page-title) { font-size: clamp(24px, 2.2vw, 32px); letter-spacing: -.045em; }
    .catalog-dropdown { transform-origin:top right; animation:catalog-dropdown-in 180ms cubic-bezier(.16,1,.3,1); }
    @keyframes catalog-dropdown-in { from { opacity:0; transform:translateY(-6px) scale(.98); } to { opacity:1; transform:translateY(0) scale(1); } }
    .catalog-page-number { display:grid; place-items:center; min-width:44px; height:44px; padding:0 10px; border:1px solid transparent; border-radius:10px; color:rgb(var(--fg-muted)); font-size:14px; font-weight:600; cursor:pointer; transition:background-color 150ms ease,color 150ms ease,border-color 150ms ease,transform 120ms ease; }
    .catalog-page-number:hover { color:rgb(var(--fg)); background:rgb(var(--fg) / .06); }
    .catalog-page-number:active { transform:scale(.95); }
    .catalog-page-number--active { color:rgb(var(--brand-300)); background:rgb(var(--brand-500) / .15); border-color:rgb(var(--brand-400) / .35); }
    .server-section-title { display: flex; align-items: center; gap: 10px; margin-bottom: 14px; font-size: 17px; font-weight: 700; letter-spacing: -.01em; color: rgb(var(--fg)); }
    .server-section-count { padding: 2px 9px; border-radius: 999px; background: rgb(var(--brand-500) / .15); color: rgb(var(--brand-400)); font-size: 12px; font-weight: 700; font-variant-numeric: tabular-nums; }
    .catalog-server-skeleton { display:flex; gap:16px; align-items:flex-start; padding:18px; border:1px solid rgb(var(--border)); border-radius:14px; background:rgb(var(--bg-elevated)); }
    .catalog-server-skeleton .catalog-skeleton-art { width:96px; height:96px; flex-shrink:0; border-radius:12px; }
    .catalog-library { display: flex; align-items: center; gap: 9px; min-height: 48px; padding: 12px 18px; border: 1px solid rgb(var(--border)); border-radius: 10px; color: rgb(var(--fg-muted)); font-size: 14px; font-weight: 600; background: rgb(var(--bg-elevated)); transition: color 150ms ease, border-color 150ms ease, background-color 150ms ease, transform 120ms ease; }
    .catalog-library:active { transform: scale(.97); }
    .catalog-library:hover { color: rgb(var(--fg)); border-color: rgb(var(--border-strong)); background: rgb(var(--bg-elevated)); }
    .catalog-toolbar-row { min-width: 0; }
    .catalog-search { margin: 0; }
    .catalog-search:focus-within { box-shadow: 0 0 0 3px rgb(var(--brand-500) / .08); }
    .catalog-library:focus-visible { outline: 2px solid rgb(var(--brand-action)); outline-offset: 3px; }
    
    .catalog-toolbar-row { padding: 0; }
    .catalog-view-modes { display: flex; gap: 3px; padding: 3px; border: 1px solid rgb(var(--fg) / .08); border-radius: 8px; background: rgb(var(--bg-subtle)); }
    .catalog-view-shapes { display: flex; gap: 3px; padding: 3px; border: 1px solid rgb(var(--fg) / .08); border-radius: 8px; background: rgb(var(--bg-subtle)); }
    .catalog-view-modes :global(button) { border-radius: 6px; }
    .catalog-view-shapes :global(button) { border-radius: 6px; }
    .catalog-skeleton-grid { display: grid; gap: 16px; }
    .catalog-skeleton { height: 540px; border: 1px solid rgb(var(--border)); border-radius: 12px; overflow: hidden; background: rgb(var(--bg-elevated)); }
    .catalog-skeleton-art { height: 224px; background: rgb(var(--bg-subtle)); }
    .catalog-skeleton-compact .catalog-skeleton { height: 448px; }
    .catalog-skeleton-compact .catalog-skeleton-art { height: 156px; }
    .catalog-skeleton-large .catalog-skeleton { height: 608px; }
    .catalog-skeleton-large .catalog-skeleton-art { height: 260px; }
    .catalog-loading-track { position: relative; height: 3px; margin: -7px 2px 14px; overflow: hidden; border-radius: 999px; background: rgb(var(--brand-500) / .14); }
    .catalog-loading-track span { position: absolute; inset: 0 auto 0 -35%; width: 35%; border-radius: inherit; background: rgb(var(--brand-action)); animation: catalog-loading-sweep 1.15s ease-in-out infinite; }
    @keyframes catalog-loading-sweep { to { transform: translateX(390%); } }
    :global(html.has-custom-wallpaper) .catalog-view-modes,
    :global(html.has-custom-wallpaper) .catalog-view-shapes,
    :global(html.has-custom-wallpaper) .catalog-favorites-toggle { background-color: rgb(var(--bg-subtle)) !important; backdrop-filter: none !important; }
    :global(html.has-custom-wallpaper) .catalog-search input { background-color: rgb(var(--bg-subtle)) !important; backdrop-filter: none !important; }
    :global(html.has-custom-wallpaper) .catalog-library { background-color: rgb(var(--bg-elevated)) !important; backdrop-filter: none !important; }
    @media (max-width: 1100px) { .catalog-rail { border-radius: 12px; box-shadow: var(--shadow-elevated); } }
    @media (max-width: 760px) {
        .catalog-layout { gap: 14px; }
    }
    @media (max-width: 420px) { .catalog-toolbar-row { gap: 6px; } }
    @media (max-width: 700px) { .catalog-hero { align-items:stretch; } .catalog-library { min-height:48px; } }
    @media (prefers-reduced-motion: reduce) {
        .catalog-dropdown { animation:none; }
        .catalog-library, .catalog-filter-toggle, .catalog-favorites-toggle, .catalog-page-number, .catalog-search-clear { transition:none; }
        .catalog-library:active, .catalog-filter-toggle:active, .catalog-favorites-toggle:active, .catalog-page-number:active { transform:none; }
    }
</style>
