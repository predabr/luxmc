<script lang="ts">
import { translateUi as uiText, currentUiLocale } from "$lib/i18n/useTranslation.svelte";
    import { button as launcherButton } from "$lib/components/ui/button";
    import { openUrl } from "@tauri-apps/plugin-opener";
    import { button } from "$lib/components/ui/button";
	import { sanitizeHtml } from "$lib/utils/sanitizeHtml";
	import { onMount, untrack } from "svelte";
	import { page } from "$app/state";
	import { deepLinks } from "$lib/stores/deepLinks.svelte";
	import type { DeepLinkAction } from "$lib/utils/deepLink";
	import {
		Search, LayoutGrid, Grid2X2, Grip, Image, Loader2, AlertTriangle, Rows3, Square,
		Check, ChevronLeft, ChevronRight, ChevronDown,
		Sparkles, Package, ArrowUpRight, X, Heart, Info, SlidersHorizontal
	} from "lucide-svelte";
	import { toast } from "$lib/stores/toasts.svelte";
	import { catalogCompatibility, matchesContentLoader } from "$lib/utils/catalogCompatibility";
	import { contentSourceLabel } from "$lib/utils/contentSource";
	import { profiles } from "$lib/stores/profiles.svelte";
    import { settings } from '$lib/stores/settings.svelte';
	import { modpackInstallation } from "$lib/stores/modpackInstallation.svelte";
	import { modpackUpdates } from "$lib/stores/modpackUpdates.svelte";
	import { downloadActivity, type DownloadKind } from "$lib/stores/downloadActivity.svelte";
	import {
		modsSearch, modsVersions, modsVersionHistory, modsInstall, modsList, modsProjectDetails, modsChangelog, modsCheckUpdates, modsUpdate,
		modsDownloadToTemp, instanceImportMrpack, instanceImportModpack, instanceCancelImport,
		curseforgeStatus,
		type ModProjectDetails, type ModVersion, type ModSearchResultItem, type ModUpdateItem
	} from "$lib/api";
	import { listen } from "$lib/api/client";
	import { marked } from "marked";
	import CatalogResults from "$lib/components/mods/CatalogResults.svelte";
	import ModCard from "$lib/components/mods/ModCard.svelte";
	import ModCardList from "$lib/components/mods/ModCardList.svelte";
	import ModSearchBar from "$lib/components/mods/ModSearchBar.svelte";
	import ModDetailView from "$lib/components/mods/ModDetailView.svelte";
    import ModChangelog from '$lib/components/mods/ModChangelog.svelte';
	import ModVersionPicker from "$lib/components/mods/ModVersionPicker.svelte";
	import ModpackInstaller from "$lib/components/mods/ModpackInstaller.svelte";
	import InstancePickerModal from "$lib/components/mods/InstancePickerModal.svelte";
	import InstallGuideModal from "$lib/components/mods/InstallGuideModal.svelte";
	import LightboxModal from "$lib/components/mods/LightboxModal.svelte";
    import { goto } from '$app/navigation';
	import { favorites } from '$lib/stores/favorites.svelte';
import { catalogTypeState, setCatalogType } from '$lib/stores/catalogType.svelte';
	import { fade } from 'svelte/transition';
    import { pageMotion } from '$lib/actions/pageMotion';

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
		const refreshUpdates = () => {
			if (!document.hidden && targetInstanceId && targetInstanceId !== "default") void refreshInstalledUpdates(targetInstanceId);
			if (!document.hidden) void modpackUpdates.checkLibrary();
		};
		const updateTimer = window.setInterval(refreshUpdates, 300_000);
		window.addEventListener("focus", refreshUpdates);
		document.addEventListener("visibilitychange", refreshUpdates);
		void modpackUpdates.checkLibrary();
		return () => {
			window.removeEventListener("keydown", handleCatalogShortcut);
			window.removeEventListener("focus", refreshUpdates);
			document.removeEventListener("visibilitychange", refreshUpdates);
			window.clearInterval(updateTimer);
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
	let chosenWorldName = $state("");
	let chosenInstanceId = $state<string>(profiles.activeId ?? profiles.list[0]?.id ?? "");

	let curseforgeActive = $state(true);
	let searchQuery = $state("");
	let selectedSource = $state<"all" | "modrinth" | "curseforge" | "ftb" | "atlauncher" | "technic">("all");
	let selectedType = $state("Modpack");
	$effect(() => {
		const next = catalogTypeState.value;
		if (next !== untrack(() => selectedType)) untrack(() => { selectedType = next; });
	});
	$effect(() => {
		const current = selectedType;
		if (current !== untrack(() => catalogTypeState.value)) untrack(() => { setCatalogType(current); });
	});
    $effect(() => { if (selectedType !== "Modpack" && (selectedSource === "ftb" || selectedSource === "atlauncher" || selectedSource === "technic")) untrack(() => { selectedSource = "all"; }); });
	let selectedLoader = $state<string | null>(null);
	let selectedCategory = $state<string | null>(null);
	let selectedVersion = $state("Qualquer Versão");
	let selectedCompatibility = $state<"all" | "compatible">("all");
	let selectedSort = $state<"downloads" | "relevance" | "updated" | "newest">("downloads");
	$effect(() => {
		const query = page.url.search;
		untrack(() => {
			const params = new URLSearchParams(query);
			const contentTypes: Record<string, string> = { mod: "Mod", modpack: "Modpack", resourcepack: "Resource Pack", shader: "Shader", datapack: "Data Pack", world: "World" };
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
	let viewShape = $state<CatalogViewShape>(settings.value.catalogViewShape === "row" ? "row" : "square");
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
	let interactiveOrder = $state<string[]>([]);
	let draggedCatalogItemId = $state<string | null>(null);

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

	const currentSortLabel = $derived(sortOptions.find(s => s.id === selectedSort)?.label ?? "Downloads");
	const activeFilters = $derived([
        ...(selectedSource !== "all" ? [{ label: contentSourceLabel(selectedSource), clear: () => selectedSource = "all" as const }] : []),
		...(selectedVersion !== "Qualquer Versão" ? [{ label: selectedVersion, clear: () => selectedVersion = "Qualquer Versão" }] : []),
		...(selectedLoader ? [{ label: selectedLoader, clear: () => selectedLoader = null }] : []),
		...(selectedCategory ? [{ label: selectedCategory, clear: () => selectedCategory = null }] : []),
		...(selectedCompatibility === "compatible" ? [{ label: uiText("catalogFilters.compatible"), clear: () => selectedCompatibility = "all" as const }] : [])
	]);

	function resetFilters() {
		searchQuery = "";
		selectedVersion = "Qualquer Versão";
		selectedLoader = null;
		selectedCategory = null;
		selectedSource = "all";
		selectedCompatibility = "all";
		favoritesOnly = false;
	}

	let results = $state<Array<ModSearchResultItem>>([]);
	let loading = $state(false);
	let searchError = $state<string | null>(null);
	let filtersOpen = $state(false);
	let debounceTimer: ReturnType<typeof setTimeout> | null = null;
	let currentPage = $state(1);
	const pageSize = $derived(settings.value.catalogPageSize || 36);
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

	function itemIsInstalled(item: ModSearchResultItem): boolean {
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
			toast(uiText("contentInstall.updated", { instance: profiles.list.find((profile) => profile.id === profileId)?.name || profileId }), "success");
			void profiles.refresh();
		} catch (error) {
			downloadActivity.finishLocal();
			toast(String(error), "error");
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
		const items = favoritesOnly ? favoriteItems : results;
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

	function startCatalogItemDrag(event: DragEvent, itemId: string) {
		if (viewMode !== "interactive") return;
		draggedCatalogItemId = itemId;
		if (event.dataTransfer) {
			event.dataTransfer.effectAllowed = "move";
			event.dataTransfer.setData("text/plain", itemId);
		}
	}

	function dropCatalogItem(event: DragEvent, targetId: string) {
		if (viewMode !== "interactive") return;
		event.preventDefault();
		const itemId = event.dataTransfer?.getData("text/plain") || draggedCatalogItemId;
		if (itemId) reorderCatalogItem(itemId, targetId);
		draggedCatalogItemId = null;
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

	function renderMarkdown(content: string): string {
		if (!content) return "";
		try {
			return marked.parse(content, { breaks: true, gfm: true }) as string;
		} catch {
			return content;
		}
	}

	function createYouTubeVideoCard(vid: string): string {
		if (!YOUTUBE_ID_PATTERN.test(vid)) return "";
		const preview = `https://img.youtube.com/vi/${vid}/hqdefault.jpg`;
		const watchUrl = `https://www.youtube.com/watch?v=${vid}`;
		return `<section class="lux-video-card"><div class="video-player-container lux-video-player" data-video-id="${vid}"><img src="${preview}" alt="${uiText("contentMedia.previewAlt")}" loading="lazy" decoding="async"><button type="button" class="btn-play-video lux-video-play" data-video-id="${vid}" aria-label="${uiText("contentMedia.playVideo")}"><span aria-hidden="true">▶</span><span>${uiText("contentMedia.playVideo")}</span></button></div><div class="lux-video-footer"><span>${uiText("contentMedia.demoVideo")}</span><a class="btn-browser-link" href="${watchUrl}" target="_blank" rel="noopener noreferrer">${uiText("contentMedia.watchInBrowser")}</a></div></section>`;
	}

	const YOUTUBE_ID_PATTERN = /^[A-Za-z0-9_-]{11}$/;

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
		let html = isHtml ? body : renderMarkdown(body);

		html = html.replace(
			/<iframe[^>]*src=["'](?:https?:\/\/)?(?:www\.)?(?:youtube\.com\/embed\/|youtube-nocookie\.com\/embed\/|youtu\.be\/)([\w-]+)[^"']*["'][^>]*>[\s\S]*?<\/iframe>/gi,
			(_m, vid) => createYouTubeVideoCard(vid)
		);

		html = html.replace(
			/<a[^>]*href=["'](?:https?:\/\/)?(?:www\.)?(?:youtube\.com\/(?:watch\?v=|embed\/)|youtu\.be\/)([\w-]{11})[^"']*["'][^>]*>([\s\S]*?)<\/a>/gi,
			(match, vid, text) => {
				const lowerText = String(text || "").toLowerCase();
				if (
					lowerText.includes("youtube") ||
					lowerText.includes("trailer") ||
					lowerText.includes("vídeo") ||
					lowerText.includes("video") ||
					lowerText.includes("watch") ||
					lowerText.includes("showcase") ||
					lowerText.includes("youtu.be") ||
					String(text || "").trim() === match.trim()
				) {
					return createYouTubeVideoCard(vid);
				}
				return `<a href="https://www.youtube.com/watch?v=${vid}" target="_blank" rel="noopener noreferrer" class="text-brand-400 hover:text-brand-300 underline font-bold">${text} ↗</a>`;
			}
		);

		html = html.replace(/<iframe[^>]*src=["']([^"']+)["'][^>]*>[\s\S]*?<\/iframe>/gi, (_m, rawUrl) => {
			let url: URL;
			try { url = new URL(rawUrl, window.location.href); } catch { return ""; }
			if (url.protocol !== "https:" && url.protocol !== "http:") return "";
			const href = url.href.replaceAll("&", "&amp;").replaceAll('"', "&quot;");
			return `<div class="lux-video-card lux-video-external"><p>${uiText("contentMedia.externalEmbed")}</p><a href="${href}" target="_blank" rel="noopener noreferrer">${uiText("contentMedia.openInBrowser")}</a></div>`;
		});

		html = html.replace(/<a\s+(?![^>]*\btarget=)([^>]+)>/gi, '<a target="_blank" rel="noopener noreferrer" $1>');

		return sanitizeHtml(html);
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
        } catch (error) { toast(uiText("ui.67ea146a2d807fae", {arg0: (String(error))}), "error"); }
    }

	let detailsToken = 0;
	const detailCache = new Map<string, { detail: Awaited<ReturnType<typeof modsProjectDetails>>; versions: ModVersion[]; nextOffset: number | null; time: number }>();
	async function openDetails(item: ModSearchResultItem) {
		const token = ++detailsToken;
		const key = `${item.source}:${item.sourceId}`;
		const cached = detailCache.get(key);
		versionsError = ''; nextVersionOffset = null;
		if (cached && Date.now() - cached.time < 300000) {
			selectedItem = item; modDetails = cached.detail; modVersionsList = cached.versions;
			loadingDetails = false; loadingVersions = false; nextVersionOffset = cached.nextOffset; activeDetailTab = "overview";
			return;
		} else {
			selectedItem = item; modDetails = null; modVersionsList = [];
			loadingDetails = true; activeDetailTab = "overview";
		}
		loadingVersions = true;
		try {
			const detailRequest = modsProjectDetails(item.sourceId, item.source).then(detail => {
				if (token === detailsToken) { modDetails = detail; loadingDetails = false; }
				return detail;
			});
			const versionRequest = (item.source === 'curseforge'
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
			toast(uiText("ui.64e3285c73f9cf91") + String(e), "error");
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
		if (isItemModpack(item)) { openModpackInstall(item, versionId); return; }
		if (profiles.list.length === 0) { toast(uiText("ui.f00ac39128b9de9d"), "error"); return; }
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
        void modpackInstallation.start(modpackToInstall, modpackInstanceName.trim() || modpackToInstall.title, modpackRamMb, selectedVersion, modpackVersionId, selectedLoader ?? undefined);
        showModpackInstallModal = false;
    }
    function cancelModpackInstall() { return modpackInstallation.cancel(); }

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
			toast(activationKey ? `${installedMessage} ${uiText(activationKey)}` : installedMessage, "success");
		} catch (e) {
			downloadActivity.finishLocal();
			toast(uiText("ui.523804d745b0d9e4", {arg0: (item.title), arg1: (e instanceof Error ? e.message : String(e))}), "error");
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
							{#each modDetails.gallery as img}
								<!-- svelte-ignore a11y_click_events_have_key_events -->
								<!-- svelte-ignore a11y_no_static_element_interactions -->
								<div class="group relative bg-bg-elevated/95 border border-fg/[0.08] rounded-2xl overflow-hidden cursor-pointer hover:border-brand-400/35 hover:-translate-y-0.5 transition-[border-color,transform] duration-150 shadow-sm" onclick={() => lightboxImage = img}>
									<div class="h-44 w-full bg-bg-subtle overflow-hidden">
										<img decoding="async"
											src={img.url}
											alt={img.title || "Screenshot"}
											loading="lazy"
											class="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300"
											onerror={(e) => { (e.currentTarget as HTMLImageElement).style.display = 'none'; }}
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
        <header use:pageMotion={'catalog-header'} class="catalog-hero flex flex-wrap items-center justify-between gap-3" data-motion-surface>
            <div><p class="page-eyebrow">Luxmc / Discover</p><h1 class="page-title mt-2">{uiText('catalogDesign.title')}</h1></div>
            <div class="flex flex-wrap items-center gap-2">
                <button type="button" class="catalog-library" aria-label={uiText('catalogDesign.openLibrary')} onclick={() => { void goto('/instances'); }}><Package class="h-4 w-4" /><span>{uiText('catalogDesign.library')} · {profiles.list.length}</span><ArrowUpRight class="h-4 w-4" /></button>
            </div>
        </header>
        <div class="catalog-layout">
        <div class="catalog-content">
        <div class="catalog-main flex flex-col min-w-0" class:catalog-compact={viewMode === "compact" || settings.value.catalogCompactCards === true}>
            <div class="catalog-search-row">
            <div class="catalog-search relative w-full mb-4">
				<Search class="absolute left-4 top-1/2 -translate-y-1/2 w-4 h-4 text-fg-subtle pointer-events-none" />
				{#if loading}
					<Loader2 class="catalog-search-spinner absolute right-11 top-1/2 -translate-y-1/2 w-4 h-4 animate-spin text-brand-400" />
				{/if}
				{#if searchQuery}
					<button type="button" class="catalog-search-clear" aria-label={uiText("mods.clearSearch")} onclick={() => (searchQuery = '')}>
						<X class="h-3.5 w-3.5" />
					</button>
				{/if}
				<input bind:this={catalogSearchInput} type="search" aria-label={uiText("ui.659ee868fc163d0e")} bind:value={searchQuery} placeholder={uiText("ui.859c2b032a83e5c7", {arg0: (selectedType.toLowerCase())})}
					class="w-full h-10 bg-bg-elevated/95 border border-fg/[0.1] focus:border-brand-500/70 focus:bg-bg-elevated rounded-xl py-2.5 pl-11 pr-11 text-sm text-fg placeholder:text-fg-subtle focus:outline-none transition-[background-color,border-color] duration-150" />
			</div>
            </div>
                <button type="button" class="catalog-filter-toggle" aria-expanded={filtersOpen} aria-controls="catalog-filter-panel" onclick={() => (filtersOpen = !filtersOpen)}><SlidersHorizontal class="h-4 w-4" />{uiText('ui.57ac13ce3d5bedff')}{#if activeFilters.length}<span>{activeFilters.length}</span>{/if}</button>
			{#if activeFilters.length > 0 || searchQuery}
				<div class="mb-4 flex flex-wrap items-center gap-2" aria-label={uiText("ui.505d23a2b73a2c49")}>
					{#each activeFilters as filter}
						<button type="button" class={button({ variant: "secondary", size: "sm" })} aria-label={uiText("ui.1333e427c3efc526", {arg0: (filter.label)})} onclick={filter.clear}>{filter.label} ×</button>
					{/each}
					<button type="button" class={button({ variant: "ghost", size: "sm" })} onclick={resetFilters}>{uiText("ui.937f8ee080a9f405")}</button>
				</div>
			{/if}

			<div class="catalog-toolbar flex flex-wrap items-center justify-between gap-3 mb-5">
				<div class="flex items-center gap-2">
					<span class="text-xs font-extrabold text-fg">{favoritesOnly ? uiText("mods.favorites") : selectedType}</span>
					{#if loading}
						<span class="text-[10px] text-brand-400 font-mono font-medium flex items-center gap-1 ml-1">
							<Loader2 class="w-3 h-3 animate-spin text-brand-400" /> {uiText("ui.5f0db2a236d0014f")}
						</span>
					{/if}
				</div>
				<div class="flex flex-wrap items-center justify-end gap-2">
					<button type="button" class="catalog-favorites-toggle" aria-pressed={favoritesOnly} onclick={() => (favoritesOnly = !favoritesOnly)} title={uiText("mods.favorites")}>
						<Heart class="h-4 w-4 {favoritesOnly ? 'filled-heart' : ''}" />
						<span>{uiText("mods.favorites")}</span>
						{#if favorites.items.length}<span class="fav-count">{favorites.forType(selectedType).length}</span>{/if}
					</button>
					<div class="relative">
						<button type="button" class={button({ variant: "secondary", size: "sm" })} onclick={() => sortMenuOpen = !sortMenuOpen}>
							<span>{currentSortLabel}</span>
							<ChevronDown class="w-3.5 h-3.5 text-fg-subtle transition-transform duration-150 {sortMenuOpen ? 'rotate-180' : ''}" />
						</button>
						{#if sortMenuOpen}
							<button type="button" aria-label={uiText("ui.7ff31408d36adf67")} class="fixed inset-0 z-20 border-0 bg-transparent outline-none" onclick={() => sortMenuOpen = false}></button>
							<div class="lux-floating-menu absolute right-0 mt-1.5 w-52 bg-bg-elevated/95 border border-fg/[0.1] rounded-2xl shadow-elevated p-1.5 z-30 space-y-0.5">
								{#each sortOptions as opt}
									<button type="button" class="w-full text-left px-3 py-2 text-xs rounded-xl transition-colors flex items-center justify-between cursor-pointer {selectedSort === opt.id ? 'bg-brand-500/15 text-brand-300 font-bold' : 'text-fg-muted hover:bg-fg/[0.06] hover:text-fg'}" onclick={() => { selectedSort = opt.id; sortMenuOpen = false; }}>
										<span>{opt.label}</span>
										{#if selectedSort === opt.id}<Check class="w-3.5 h-3.5 text-brand-400" />{/if}
									</button>
								{/each}
							</div>
						{/if}
					</div>
					<div class="catalog-view-modes" role="group" aria-label={uiText("catalogDesign.views.label")}>
						<button type="button" class={button({ variant: viewMode === "compact" ? "primary" : "ghost", size: "icon" })} aria-pressed={viewMode === "compact"} onclick={() => selectViewMode("compact")} title={uiText("catalogDesign.views.compact")} aria-label={uiText("catalogDesign.views.compact")}><Grid2X2 class="w-3.5 h-3.5" /></button>
						<button type="button" class={button({ variant: viewMode === "grid" ? "primary" : "ghost", size: "icon" })} aria-pressed={viewMode === "grid"} onclick={() => selectViewMode("grid")} title={uiText("catalogDesign.views.grid")} aria-label={uiText("catalogDesign.views.grid")}><LayoutGrid class="w-3.5 h-3.5" /></button>
						<button type="button" class={button({ variant: viewMode === "large" ? "primary" : "ghost", size: "icon" })} aria-pressed={viewMode === "large"} onclick={() => selectViewMode("large")} title={uiText("catalogDesign.views.large")} aria-label={uiText("catalogDesign.views.large")}><Image class="w-3.5 h-3.5" /></button>
						<button type="button" class={button({ variant: viewMode === "interactive" ? "primary" : "ghost", size: "icon" })} aria-pressed={viewMode === "interactive"} onclick={() => selectViewMode("interactive")} title={uiText("catalogDesign.views.interactive")} aria-label={uiText("catalogDesign.views.interactive")}><Grip class="w-3.5 h-3.5" /></button>
					</div>
					<div class="catalog-view-shapes" role="group" aria-label={uiText("catalogDesign.views.shapeLabel")}>
						<button type="button" class={button({ variant: viewShape === "row" ? "primary" : "ghost", size: "icon" })} aria-pressed={viewShape === "row"} onclick={() => selectViewShape("row")} title={uiText("catalogDesign.views.row")} aria-label={uiText("catalogDesign.views.row")}><Rows3 class="w-3.5 h-3.5" /></button>
						<button type="button" class={button({ variant: viewShape === "square" ? "primary" : "ghost", size: "icon" })} aria-pressed={viewShape === "square"} onclick={() => selectViewShape("square")} title={uiText("catalogDesign.views.square")} aria-label={uiText("catalogDesign.views.square")}><Square class="w-3.5 h-3.5" /></button>
					</div>
				</div>
			</div>


			{#if searchError}
				<div class="flex items-center gap-3 bg-danger/10 border border-danger/25 rounded-2xl p-4 mb-4">
					<AlertTriangle class="w-5 h-5 text-danger shrink-0" />
					<div>
						<p class="text-xs font-bold text-danger">{uiText("ui.d134bad3ef637359")}</p>
						<p class="text-[11px] text-danger/80 mt-0.5">{searchError}</p>
					</div>
				</div>
			{/if}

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
						<p class="text-xs text-fg/35 font-medium">{selectedCompatibility === "compatible" && results.length > 0 ? uiText("catalogFilters.noCompatibleResults") : uiText("ui.61c53e10c67742dc")}</p>
						<p class="text-[10px] text-fg/30">{uiText("ui.08061693739daef1")}</p>
						<button type="button" class={button({ variant: "secondary", size: "sm" })} onclick={resetFilters}>{uiText("ui.937f8ee080a9f405")}</button>
					</div>
				</div>
			{:else}
                {#if loading}
                    <div class="catalog-loading-track" role="progressbar" aria-label={uiText('ui.268872b3efb06a70')} aria-valuetext={uiText("ui.5f0db2a236d0014f")}><span></span></div>
                {/if}
                <div bind:clientWidth={resultsWidth} aria-busy={loading} class={loading ? "opacity-75 transition-opacity duration-150" : ""}>
                    <CatalogResults items={catalogItems} columns={resultColumns} layout={viewShape === "row" ? "rows" : "grid"} rowHeight={viewMode === "compact" ? 400 : viewMode === "large" ? 520 : 480}>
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
                                    onCatalogDragStart={(event) => startCatalogItemDrag(event, id)}
                                    onCatalogDragOver={(event) => { if (viewMode === "interactive") event.preventDefault(); }}
                                    onCatalogDrop={(event) => dropCatalogItem(event, id)}
                                    onCatalogDragEnd={() => draggedCatalogItemId = null}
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
                                    onCatalogDragStart={(event) => startCatalogItemDrag(event, id)}
                                    onCatalogDragOver={(event) => { if (viewMode === "interactive") event.preventDefault(); }}
                                    onCatalogDrop={(event) => dropCatalogItem(event, id)}
                                    onCatalogDragEnd={() => draggedCatalogItemId = null}
                                    onCatalogReorderKeydown={(event) => handleCatalogItemKeydown(event, id)}
                                />
                            {/if}
                        {/snippet}
                    </CatalogResults>
                </div>
			{/if}
			</div>
			{/key}

			{#if showPager && !favoritesOnly}
				<div class="flex items-center justify-between pt-4 pb-8 border-t border-fg/[0.08]">
					<div class="text-xs text-fg-muted font-medium">
						{#if results.length > 0}
							{uiText("ui.7c1679025ff67cf0")} <span class="text-fg font-bold">{(currentPage - 1) * pageSize + 1} - {(currentPage - 1) * pageSize + results.length}</span> {uiText("ui.959a45d44e6fcf58")} <span class="text-fg font-bold">{totalEstimate}</span>
						{:else}
							{uiText("ui.8f63f4d7594a823e")} <span class="text-fg font-bold">{currentPage}</span> {uiText("ui.9bddc2d54d195ce8")}
						{/if}
					</div>
					<div class="flex items-center gap-1 text-xs">
						<button type="button" aria-label={uiText("ui.9bcad734827a849a")} class={button({ variant: "secondary", size: "icon" })} onclick={() => goToPage(currentPage - 1)} disabled={currentPage <= 1 || loading}><ChevronLeft class="w-4 h-4" /></button>
						{#if pageNumbers[0] > 1}
							<button type="button" class={launcherButton({ variant: "secondary", size: "sm", class: "" })} onclick={() => goToPage(1)}>1</button>
							{#if pageNumbers[0] > 2}
								<span class="px-1 text-fg-subtle">...</span>
							{/if}
						{/if}
						{#each pageNumbers as p}
							<button type="button" class="h-8 w-8 rounded-xl font-semibold transition-[color,background-color,border-color] duration-150 cursor-pointer {currentPage === p ? 'bg-brand-500/15 text-brand-300 border border-brand-400/35' : 'text-fg-muted hover:text-fg hover:bg-fg/[0.06]'}" onclick={() => goToPage(p)}>{p}</button>
						{/each}
						{#if pageNumbers[pageNumbers.length - 1] < totalPages}
							{#if pageNumbers[pageNumbers.length - 1] < totalPages - 1}
								<span class="px-1 text-fg-subtle">...</span>
							{/if}
							<button type="button" class="h-8 w-8 rounded-xl font-semibold transition-[color,background-color,border-color] duration-150 cursor-pointer {currentPage === totalPages ? 'bg-brand-500/15 text-brand-300 border border-brand-400/35' : 'text-fg-muted hover:text-fg hover:bg-fg/[0.06]'}" onclick={() => goToPage(totalPages)}>{totalPages}</button>
						{/if}
						<button type="button" aria-label={uiText("ui.d537f9b442ea6fa2")} class={button({ variant: "secondary", size: "icon" })} onclick={() => goToPage(currentPage + 1)} disabled={currentPage >= totalPages || loading}><ChevronRight class="w-4 h-4" /></button>
					</div>
				</div>
			{/if}
		</div>
		</div>
		<aside class="catalog-rail" class:open={filtersOpen} aria-label={uiText('ui.57ac13ce3d5bedff')}>
			<ModSearchBar bind:selectedType bind:selectedSource bind:selectedVersion bind:selectedLoader bind:selectedCategory bind:selectedCompatibility targetProfileId={targetInstanceId} />
		</aside>
		</div>
	{/if}
</div>
{#if showInstallGuide}
	<InstallGuideModal onClose={() => showInstallGuide = false} />
{/if}

{#if showModpackInstallModal && modpackToInstall}
	<ModpackInstaller modpack={modpackToInstall} bind:instanceName={modpackInstanceName} bind:ramMb={modpackRamMb} isInstalling={false} queueMode={isInstallingModpack} progressText={modpackProgressText} progressPercent={modpackProgressPercent} onConfirm={confirmModpackInstall} onCancel={cancelModpackInstall} cancelling={cancelRequested} onClose={() => { showModpackInstallModal = false; }} />
{/if}

{#if showInstancePickerModal && itemToInstall}
	<InstancePickerModal item={itemToInstall.item} {selectedType} bind:chosenInstanceId bind:chosenWorldName onConfirm={confirmInstanceInstall} onClose={() => showInstancePickerModal = false} />
{/if}

{#if lightboxImage}
	<LightboxModal imageUrl={lightboxImage.url} title={lightboxImage.title} description={lightboxImage.description} onClose={() => (lightboxImage = null)} />
{/if}

<style>
    .catalog-layout { display: grid; grid-template-columns: minmax(0, 1fr); gap: 18px; align-items: start; min-width: 0; }
    .catalog-content { position: relative; min-width: 0; }
    .catalog-layout { position: relative; }
    .catalog-rail { min-width: 0; }
    @media (min-width: 1101px) { .catalog-layout { grid-template-columns: minmax(0, 1fr) 300px; } }
    @media (max-width: 1100px) {
        .catalog-rail { position: absolute; top: 10px; right: 0; z-index: 40; width: min(340px, calc(100vw - 48px)); display: none; border-radius: 18px; box-shadow: 0 24px 64px rgb(0 0 0 / .5); }
        .catalog-rail.open { display: block; }
    }
    .catalog-main { margin-top: 22px; }
    :global(.catalog-item-dragging) { opacity: .42; }
    .catalog-compact :global(.catalog-card:not(.catalog-list-card) .catalog-cover) { height:156px; }
    .catalog-compact :global(.catalog-card:not(.catalog-list-card) .catalog-logo) { top:128px; height:48px; width:48px; }
    .catalog-search-clear { position: absolute; display: grid; place-items: center; width: 26px; height: 26px; border-radius: 10px; border: 1px solid rgb(var(--fg) / .08); background: rgb(var(--fg) / .05); color: rgb(var(--fg-muted)); right: 10px; top: 50%; translate: 0 -50%; transition: color 140ms ease, border-color 140ms ease, background-color 140ms ease; }
    .catalog-filter-toggle { display: inline-flex; align-self: flex-start; align-items: center; gap: 8px; margin: 2px 0 10px; padding: 8px 13px; border: 1px solid rgb(var(--fg) / .08); border-radius: 12px; background: rgb(var(--bg-elevated) / .95); color: rgb(var(--fg-muted)); font-size: 12px; font-weight: 650; transition: color 140ms ease, border-color 140ms ease, background-color 140ms ease, transform 140ms ease; }
    .catalog-filter-toggle:hover { color: rgb(var(--fg)); border-color: rgb(var(--brand-400) / .4); transform: translateY(-1px); }
    .catalog-filter-toggle[aria-expanded="true"] { color: rgb(var(--brand-action)); border-color: rgb(var(--brand-400) / .45); background: rgb(var(--brand-500) / .12); }
    .catalog-filter-toggle:focus-visible { outline: 2px solid rgb(var(--brand-action)); outline-offset: 2px; }
    .catalog-filter-toggle span { padding: 1px 6px; border-radius: 8px; background: rgb(var(--brand-500) / .16); color: rgb(var(--brand-action)); font-size: 10px; font-weight: 700; }
    @media (min-width: 1101px) { .catalog-filter-toggle { display: none; } }
    .catalog-search-clear:hover { color: rgb(var(--fg)); border-color: rgb(var(--brand-400) / .4); background: rgb(var(--fg) / .09); }
    .catalog-search-clear:focus-visible { outline: 2px solid rgb(var(--brand-action)); outline-offset: 2px; }
    .catalog-search-spinner { pointer-events: none; }
    .catalog-favorites-toggle { display: inline-flex; align-items: center; gap: 8px; padding: 7px 12px; border: 1px solid rgb(var(--fg) / .08); border-radius: 12px; background: rgb(var(--bg-elevated) / .95); color: rgb(var(--fg-muted)); font-size: 12px; font-weight: 650; transition: color 140ms ease, border-color 140ms ease, background-color 140ms ease, transform 140ms ease; }
    .catalog-favorites-toggle:hover { color: rgb(var(--fg)); border-color: rgb(var(--danger) / .4); transform: translateY(-1px); }
    .catalog-favorites-toggle[aria-pressed="true"] { color: rgb(var(--danger)); border-color: rgb(var(--danger) / .45); background: rgb(var(--danger) / .1); }
    .catalog-favorites-toggle:focus-visible { outline: 2px solid rgb(var(--brand-action)); outline-offset: 2px; }
    .catalog-favorites-toggle .fav-count { padding: 1px 6px; border-radius: 8px; background: rgb(var(--fg) / .08); font-size: 10px; font-weight: 700; }
    .catalog-favorites-toggle[aria-pressed="true"] :global(.filled-heart) { fill: rgb(var(--danger)); color: rgb(var(--danger)); }
    .catalog-hero { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 16px; margin-bottom: 18px; padding: 4px 0; }
    .catalog-hero :global(.page-title) { font-size: clamp(24px, 2.2vw, 32px); letter-spacing: -.045em; }
    .catalog-library { display: flex; align-items: center; gap: 8px; padding: 9px 14px; border: 1px solid rgb(var(--fg) / .08); border-radius: 12px; color: rgb(var(--fg-muted)); font-size: 12px; font-weight: 600; background: rgb(var(--bg-elevated) / .95); transition: color 140ms ease, border-color 140ms ease, background-color 140ms ease, transform 140ms ease; }
    .catalog-library:hover { color: rgb(var(--fg)); border-color: rgb(var(--brand-400) / .45); background: rgb(var(--bg-elevated)); transform: translateY(-1px); }
    .catalog-search-row { display: flex; align-items: stretch; gap: 8px; margin-bottom: 12px; }
    .catalog-search { flex: 1; min-width: 0; margin: 0; border-radius: 12px; }
    .catalog-search:focus-within { box-shadow: 0 0 0 3px rgb(var(--brand-500) / .08); }
    .catalog-library:focus-visible { outline: 2px solid rgb(var(--brand-action)); outline-offset: 3px; }
    
    .catalog-toolbar { padding: 0 2px; }
    .catalog-view-modes { display: flex; gap: 3px; padding: 3px; border: 1px solid rgb(var(--fg) / .08); border-radius: 12px; background: rgb(var(--bg-elevated) / .95); }
    .catalog-view-shapes { display: flex; gap: 3px; padding: 3px; border: 1px solid rgb(var(--fg) / .08); border-radius: 12px; background: rgb(var(--bg-elevated) / .95); }
    .catalog-view-modes :global(button) { border-radius: 9px; }
    .catalog-view-shapes :global(button) { border-radius: 9px; }
    .catalog-skeleton-grid { display: grid; gap: 16px; }
    .catalog-skeleton { height: 480px; border: 1px solid rgb(var(--fg) / .08); border-radius: 16px; overflow: hidden; background: rgb(var(--bg-elevated) / .95); }
    .catalog-skeleton-art { height: 224px; background: linear-gradient(120deg, rgb(var(--bg-subtle)), rgb(var(--brand-500) / .06), rgb(var(--bg-subtle))); }
    .catalog-skeleton-compact .catalog-skeleton { height: 384px; }
    .catalog-skeleton-compact .catalog-skeleton-art { height: 156px; }
    .catalog-skeleton-large .catalog-skeleton { height: 520px; }
    .catalog-skeleton-large .catalog-skeleton-art { height: 260px; }
    .catalog-loading-track { position: relative; height: 3px; margin: -7px 2px 14px; overflow: hidden; border-radius: 999px; background: rgb(var(--brand-500) / .14); }
    .catalog-loading-track span { position: absolute; inset: 0 auto 0 -35%; width: 35%; border-radius: inherit; background: rgb(var(--brand-action)); animation: catalog-loading-sweep 1.15s ease-in-out infinite; }
    @keyframes catalog-loading-sweep { to { transform: translateX(390%); } }
    :global(html.has-custom-wallpaper) .catalog-view-modes,
    :global(html.has-custom-wallpaper) .catalog-view-shapes,
    :global(html.has-custom-wallpaper) .catalog-favorites-toggle,
    :global(html.has-custom-wallpaper) .catalog-search input { background-color: rgb(var(--bg-elevated) / max(.78, var(--interface-opacity, .78))) !important; }
    @media (prefers-reduced-motion: no-preference) { :global(html:not(.no-anim):not(.no-ui-motion)) .catalog-skeleton-art { animation: catalog-pulse 1.8s ease-in-out infinite alternate; } @keyframes catalog-pulse { from { opacity: .45; } to { opacity: 1; } } }
    @media (max-width: 760px) {
        .catalog-layout { gap: 14px; }
    }
    @media (max-width: 420px) { .catalog-search-row { gap: 6px; } }
</style>
