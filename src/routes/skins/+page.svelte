<script lang="ts">
import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
    import { button as launcherButton } from "$lib/components/ui/button";
    import Button from "$lib/components/ui/Button.svelte";
    import Modal from '$lib/components/ui/Modal.svelte';
    let showApplyPrompt = $state(false);
    import NameMcPicker from "$lib/components/skins/NameMcPicker.svelte";
    import { defaultSkinById, defaultSkinForUrl, defaultSkinUrl, filterDefaultSkins, isDefaultSkinId, type DefaultSkin } from "$lib/components/skins/defaultSkins";
    import type { NameMcSkin } from "$lib/api/namemc";
	import { quintOut } from "svelte/easing";
    import { skinAvatar, createSkinAvatar, inferSkinModelType, classifyTexture, textureCanvas } from "$lib/utils/textureImage";
	import { onDestroy, onMount, untrack, tick } from "svelte";
	import { deepLinks } from "$lib/stores/deepLinks.svelte";
	import { authChangeSkin } from "$lib/api/auth";
	import {
		RefreshCw,
		Upload,
		Search,
		RotateCcw,
		Play,
		Pause,
		Layers,
		CheckCircle2,
		Share2,
		Pencil,
		Plus,
		Check,
		Info,
		ChevronDown,
		ChevronUp,
		Move,
		Trash2,
		X,
		ArrowLeft,
		ChevronRight,
		Shirt,
        ZoomIn,
        ZoomOut,
        Globe2,
        ArrowUpRight
	} from "lucide-svelte";
	import { openUrl } from "@tauri-apps/plugin-opener";
	import { open } from "@tauri-apps/plugin-dialog";

	import SkinViewer3D from "$lib/components/ui/SkinViewer3D.svelte";
	import Skin2DPreview from "$lib/components/ui/Skin2DPreview.svelte";
	import { activeSkinStore, saveAppearance, type CapeType } from "$lib/stores/skin.svelte";
	import { account } from "$lib/stores/account.svelte";
	import { toast } from "$lib/stores/toasts.svelte";
	import { getCapePreviewDataUrl, getFullCapeDataUrl, migrateGeneratedCape } from "$lib/utils/capeTextures";
	import { loadTextureImage, normalizeCape } from "$lib/utils/textureImage";
	import { goto } from "$app/navigation";
	import { authResolveTexture, authReadLocalTexture } from "$lib/api/auth";
	import { slide } from "svelte/transition";

	let syncError = $state("");
	let skinType = $state<"steve" | "alex">("steve");
	let isRotating = $state(true);
	let activeAnimation = $state<"idle" | "walk" | "run" | "fly" | "none">("walk");
	let activeCameraView = $state<"front" | "back" | "iso" | "custom">("iso");
	let viewerRef = $state<SkinViewer3D | null>(null);

	let searchNick = $state("");
	let isSearchingNick = $state(false);
	let selectedCape = $state<CapeType>("none");
    let showNameMc = $state(false);
    let nameMcPicker = $state<NameMcPicker | null>(null);
	let customCapeDataUrl = $state("");
    let customCapePreview = $state("");
	let showEditModal = $state(false);
	let appliedSelection = $state("");
	let hydrated = $state(false);
    let draftOwner = $state("");
	let saving = $state(false);
	let saveError = $state("");

	let savedSkinsExpanded = $state(true);
	let defaultSkinsExpanded = $state(true);
	let capesExpanded = $state(true);
	type SavedSkinItem = { id: string; name: string; url: string; model: "steve" | "alex"; capeType?: CapeType; capeUrl?: string };
	type SavedCapeItem = { id: string; name: string; url: string; preview: string };
	const defaultSavedSkins: SavedSkinItem[] = [];
	let savedSkins = $state<SavedSkinItem[]>(defaultSavedSkins);
	let savedCapes = $state<SavedCapeItem[]>([]);
	let selectedCapeId = $state("");

	async function buildCapePreviewDataUrl(source: string): Promise<string> {
		try {
			const image = await loadTextureImage(source, new AbortController().signal, 4000);
			const full = normalizeCape(image);
			const scale = full.width / 64;
			const canvas = document.createElement("canvas");
			canvas.width = 40;
			canvas.height = 64;
			const context = canvas.getContext("2d");
			if (!context) return "";
			context.imageSmoothingEnabled = false;
			context.drawImage(full, scale, scale, 10 * scale, 16 * scale, 0, 0, 40, 64);
			return canvas.toDataURL("image/png");
		} catch {
			return "";
		}
	}

	function persistSavedCapes(next: SavedCapeItem[]) {
		savedCapes = next;
		try {
			localStorage.setItem("luxmc_saved_capes_v1", JSON.stringify(next));
		} catch {}
	}

	async function addSavedCape(name: string, dataUrl: string) {
		const existing = savedCapes.find((c) => c.url === dataUrl);
		if (existing) {
			selectedCapeId = existing.id;
			customCapeDataUrl = existing.url;
			selectedCape = "custom";
			return;
		}
		const preview = await buildCapePreviewDataUrl(dataUrl);
		const item: SavedCapeItem = {
			id: crypto.randomUUID(),
			name: name.trim() || `Capa ${savedCapes.length + 1}`,
			url: dataUrl,
			preview
		};
		persistSavedCapes([item, ...savedCapes]);
		selectedCapeId = item.id;
		customCapeDataUrl = item.url;
		selectedCape = "custom";
	}

	function capeRemovedKey() {
		return `luxmc_cape_removed:${account.value?.id || "local"}`;
	}

	function markCapeRemoved(removed: boolean) {
		try {
			if (removed) localStorage.setItem(capeRemovedKey(), "1");
			else localStorage.removeItem(capeRemovedKey());
		} catch {}
	}

	function isCapeExplicitlyRemoved(): boolean {
		try {
			return localStorage.getItem(capeRemovedKey()) === "1";
		} catch {
			return false;
		}
	}

	function selectSavedCape(cape: SavedCapeItem) {
		markCapeRemoved(false);
		selectedCapeId = cape.id;
		customCapeDataUrl = cape.url;
		selectedCape = "custom";
	}

	async function removeCurrentCape() {
		selectedCape = "none";
		selectedCapeId = "";
		customCapeDataUrl = "";
		markCapeRemoved(true);
		activeSkinStore.setCape("none", "");
		const skinUrl = previewSkinUrl || account.value?.skinUrl || activeSkinStore.current.skinUrl || "/steve.png";
		if (account.value) {
			try {
				await saveAppearance(skinUrl, skinType === "alex" ? "slim" : "classic", null);
			} catch {}
		}
	}

	function deleteSavedCape(id: string) {
		const target = savedCapes.find((c) => c.id === id);
		const next = savedCapes.filter((c) => c.id !== id);
		persistSavedCapes(next);
		if (selectedCapeId === id || (target && customCapeDataUrl === target.url)) {
			removeCurrentCape();
		}
		toast("Capa removida da lista.", "info");
	}
    let collectionSearch = $state("");
    const normalizeSkinName = (value: string) => value.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLocaleLowerCase();
    const matchingSkins = $derived(savedSkins.filter(skin => normalizeSkinName(skin.name).includes(normalizeSkinName(collectionSearch.trim()))));
    const matchingDefaultSkins = $derived(filterDefaultSkins(collectionSearch));
    const searching = $derived(collectionSearch.trim().length > 0);

	let selectedSkinId = $state("");
	let selectedSkinNick = $state(uiText("ui.0419454263a82604"));
	let editingSkinId = $state<string | null>(null);
	let editingSkinName = $state("");

	const isMicrosoft = $derived(
		Boolean(
			account.value?.minecraftToken && account.value.minecraftToken.length > 100 &&
			!account.value?.id.startsWith("offline_") &&
			!account.value?.id.startsWith("offline-")
		)
	);

	const username = $derived(account.value?.username || "Steve");

	let previewSkinUrl = $state("");

	const currentSkinUrl = $derived(
		previewSkinUrl ||
		activeSkinStore.current.skinUrl ||
		account.value?.skinUrl ||
		"/steve.png"
	);

	const selection = $derived(JSON.stringify([currentSkinUrl, skinType, selectedCape, customCapeDataUrl]));
	const hasPendingChange = $derived(hydrated && selection !== appliedSelection);
    const canApplyAppearance = $derived(hydrated && Boolean(account.value && currentSkinUrl) && !saving);

    const capeTypes: readonly CapeType[] = ["none", "custom", "luxmc", "optifine", "migrator", "cherry", "vanilla", "minecon2011", "minecon2012", "minecon2013", "minecon2015", "minecon2016", "tiktok", "twitch"];
    let openingCapePicker = $state(false);
    let importingNameMcCape = $state(false);

    async function openNameMcCapePicker() {
        if (openingCapePicker) return;
        openingCapePicker = true;
        try {
            const { nameMcOpenCapePicker } = await import("$lib/api/namemc");
            await nameMcOpenCapePicker();
        } catch (err) {
            toast("Não foi possível abrir o seletor de capas NameMC: " + String(err), "error");
        } finally {
            openingCapePicker = false;
        }
    }

    $effect(() => {
        let disposed = false;
        let stop: (() => void) | undefined;
        const controller = new AbortController();
        void import("$lib/api/namemc").then(({ listenNameMcCapeSelection, nameMcImportCape, nameMcClosePicker }) =>
            listenNameMcCapeSelection(async (capeUrl) => {
                if (disposed || importingNameMcCape) return;
                importingNameMcCape = true;
                try {
                    const imported = await nameMcImportCape(capeUrl);
                    if (disposed) return;
                    const image = await loadTextureImage(imported.capeUrl, controller.signal);
                    const normalized = normalizeCape(image).toDataURL("image/png");
                    await addSavedCape(`NameMC #${savedCapes.length + 1}`, normalized);
                    await nameMcClosePicker().catch(() => {});
                    toast("Capa do NameMC salva na sua lista! Clique em Aplicar para equipar.", "success");
                } catch (err) {
                    if (!disposed) toast("Falha ao importar capa do NameMC: " + String(err), "error");
                } finally {
                    importingNameMcCape = false;
                }
            })
        ).then((unsub) => {
            if (disposed) unsub();
            else stop = unsub;
        }).catch(() => {});
        return () => {
            disposed = true;
            controller.abort();
            stop?.();
        };
    });
    const currentCapePreview = $derived(selectedCape === "none" ? "" : selectedCape === "custom" ? customCapePreview : getCapePreviewDataUrl(selectedCape));
    const accountCapeUrl = $derived(account.value?.capeUrl || "");

	function hydrateAppearance() {
		if (activeSkinStore.current.type) {
			skinType = activeSkinStore.current.type;
		}
		if (activeSkinStore.current.capeType) {
			selectedCape = activeSkinStore.current.capeType;
		}
		if (activeSkinStore.current.customCapeUrl) {
			customCapeDataUrl = activeSkinStore.current.customCapeUrl;
		}
		if (activeSkinStore.current.skinUrl) {
			previewSkinUrl = activeSkinStore.current.skinUrl;
		}
		try {
			const saved = localStorage.getItem("luxmc_saved_skins");
			if (saved) {
				const parsed = JSON.parse(saved);
				if (Array.isArray(parsed)) {
                    savedSkins = parsed.filter((item): item is SavedSkinItem => item && typeof item.id === "string" && typeof item.name === "string" && typeof item.url === "string" &&
                        item.id !== "default_steve" && item.id !== "default_alex");
                    if (savedSkins.length !== parsed.length && !localStorage.getItem("luxmc_saved_skins_before_cleanup")) localStorage.setItem("luxmc_saved_skins_before_cleanup", saved);
                    localStorage.setItem("luxmc_saved_skins", JSON.stringify(savedSkins));
                }
			}
		} catch {}
		try {
			const storedCapes = localStorage.getItem("luxmc_saved_capes_v1");
			if (storedCapes) {
				const parsedCapes = JSON.parse(storedCapes);
				if (Array.isArray(parsedCapes)) {
					savedCapes = parsedCapes.filter((item): item is SavedCapeItem => item && typeof item.id === "string" && typeof item.name === "string" && typeof item.url === "string");
				}
			}
		} catch {}
        const storedSkin = activeSkinStore.current.skinUrl && activeSkinStore.current.skinUrl !== "/steve.png" ? activeSkinStore.current.skinUrl : "";
        const storedCape = activeSkinStore.current.customCapeUrl || "";
        if (account.value) {
            previewSkinUrl = account.value.skinUrl || storedSkin || "/steve.png";
            skinType = account.value.skinVariant?.toLowerCase() === "slim" ? "alex" : (activeSkinStore.current.type || "steve");
            if (isCapeExplicitlyRemoved()) {
                selectedCape = "none";
                customCapeDataUrl = "";
            } else {
                const effectiveCape = account.value.capeUrl || (activeSkinStore.current.capeType === "custom" ? storedCape : "");
                selectedCape = effectiveCape ? "custom" : (activeSkinStore.current.capeType || "none");
                customCapeDataUrl = effectiveCape || "";
            }
        }
		const appliedAccountSkin = account.value?.skinUrl || storedSkin || "/steve.png";
		const appliedAccountModel = account.value ? (account.value.skinVariant?.toLowerCase() === "slim" ? "alex" : (activeSkinStore.current.type || "steve")) : skinType;
		const appliedAccountCape = account.value ? (customCapeDataUrl ? "custom" : selectedCape) : selectedCape;
		const appliedAccountCapeUrl = customCapeDataUrl;
		const accountAppearance = JSON.stringify([account.value?.skinUrl || "", account.value?.skinVariant || "", account.value?.capeUrl || ""]);
		const initialSkin = previewSkinUrl || account.value?.skinUrl || activeSkinStore.current.skinUrl || "/steve.png";
		if (initialSkin && initialSkin !== "/steve.png" && initialSkin !== "/alex.png") {
			void loadTextureImage(initialSkin, new AbortController().signal).then(img => {
				const canvas = textureCanvas(img);
				const inferred = inferSkinModelType(canvas);
				if (!account.value?.skinVariant && !selectedSkinId && previewSkinUrl === initialSkin) {
					skinType = inferred;
				}
			}).catch(() => {});
		}
		if (customCapeDataUrl) {
			const matchCape = savedCapes.find((c) => c.url === customCapeDataUrl);
			if (matchCape) {
				selectedCapeId = matchCape.id;
			} else {
				void addSavedCape("Capa atual", customCapeDataUrl);
			}
		}
		let persistedSkinId = "";
		try {
			persistedSkinId = localStorage.getItem(`luxmc_selected_skin_id:${account.value?.id || "local"}`) || localStorage.getItem("luxmc_selected_skin_id") || "";
		} catch {}

		const hasAppliedSkin = Boolean(initialSkin && initialSkin !== "/steve.png");
		if (persistedSkinId) {
			const defaultMatch = defaultSkinById(persistedSkinId);
			if (defaultMatch && defaultSkinForUrl(initialSkin)?.id === defaultMatch.id) {
				selectedSkinId = defaultMatch.id;
				selectedSkinNick = defaultMatch.name;
			}
			const savedMatch = savedSkins.find(s => s.id === persistedSkinId);
			if (savedMatch) {
				selectedSkinId = savedMatch.id;
				selectedSkinNick = savedMatch.name;
				if (!hasAppliedSkin) {
					previewSkinUrl = savedMatch.url;
					skinType = savedMatch.model;
				}
			}
		}
		if (!savedSkins.some(skin => skin.id === selectedSkinId) && !isDefaultSkinId(selectedSkinId)) {
			const matchSaved = savedSkins.find(s => s.url === initialSkin);
			const matchDefault = defaultSkinForUrl(initialSkin);
			if (matchSaved) {
				selectedSkinId = matchSaved.id;
				selectedSkinNick = matchSaved.name;
			} else if (matchDefault) {
				selectedSkinId = matchDefault.id;
				selectedSkinNick = matchDefault.name;
			} else {
				selectedSkinId = "";
				selectedSkinNick = account.value?.username || uiText("ui.0419454263a82604");
			}
		}
        appliedSelection = JSON.stringify([appliedAccountSkin, appliedAccountModel, appliedAccountCape, appliedAccountCapeUrl]);
        draftOwner = account.value?.id || "local";
        try {
            const savedApplication = JSON.parse(localStorage.getItem(`luxmc_applied_skin_selection:${draftOwner}`) || "null");
            if (savedApplication?.accountAppearance === accountAppearance && Array.isArray(savedApplication.selection)) {
                appliedSelection = JSON.stringify(savedApplication.selection);
                const [skin, model, cape, capeUrl] = savedApplication.selection;
                if ((savedApplication.skinId === selectedSkinId || skin === previewSkinUrl) && typeof skin === "string" &&
                    (model === "steve" || model === "alex") && capeTypes.includes(cape) && typeof capeUrl === "string") {
                    previewSkinUrl = skin; skinType = model; selectedCape = cape; customCapeDataUrl = capeUrl;
                }
            }
        } catch {}
        try {
            const draft = JSON.parse(sessionStorage.getItem(`luxmc_skin_draft:${draftOwner}`) || "null");
            if (draft && typeof draft.skinUrl === "string" && /^(data:image\/png;base64,|https:\/\/|\/)/.test(draft.skinUrl) &&
                (draft.model === "steve" || draft.model === "alex") && capeTypes.includes(draft.cape) &&
                typeof draft.customCapeUrl === "string" && typeof draft.id === "string" && typeof draft.name === "string" && (savedSkins.some(saved => saved.id === draft.id) || isDefaultSkinId(draft.id))) {
                previewSkinUrl = draft.skinUrl;
                skinType = draft.model;
                selectedCape = draft.cape;
                customCapeDataUrl = draft.customCapeUrl;
                selectedSkinId = draft.id;
                selectedSkinNick = draft.name;
            }
        } catch {}
        const pairedSkin = savedSkins.find(skin => skin.id === selectedSkinId);
        if (pairedSkin?.capeType && capeTypes.includes(pairedSkin.capeType)) {
            selectedCape = pairedSkin.capeType;
            customCapeDataUrl = pairedSkin.capeUrl || "";
        }
        hydrated = true;
	}
    onMount(hydrateAppearance);
    $effect(() => {
        const id = account.value?.id || "local";
        if (hydrated && draftOwner !== id) untrack(hydrateAppearance);
    });

    $effect(() => {
        if (!hydrated || draftOwner !== (account.value?.id || "local")) return;
        const key = `luxmc_skin_draft:${draftOwner}`;
        try {
            if (!hasPendingChange) sessionStorage.removeItem(key);
            else sessionStorage.setItem(key, JSON.stringify({ skinUrl: currentSkinUrl, model: skinType, cape: selectedCape, customCapeUrl: customCapeDataUrl, id: selectedSkinId, name: selectedSkinNick }));
        } catch {}
    });

    $effect(() => {
        if (!hydrated || !selectedSkinId) return;
        const id = selectedSkinId;
        const cape = selectedCape;
        const url = cape === "custom" ? customCapeDataUrl : "";
        untrack(() => {
            const skin = savedSkins.find(item => item.id === id);
            if (!skin || (skin.capeType === cape && skin.capeUrl === url)) return;
            savedSkins = savedSkins.map(item => item.id === id ? { ...item, capeType: cape, capeUrl: url } : item);
            try { localStorage.setItem("luxmc_saved_skins", JSON.stringify(savedSkins)); } catch {}
        });
    });

    async function openNameMcCatalog() {
        showNameMc = true;
        await tick();
        await nameMcPicker?.browse();
    }

    $effect(() => {
        const skin = deepLinks.skin;
        if (!skin) return;
        untrack(() => {
            const saved: SavedSkinItem = { id: crypto.randomUUID(), name: "Skin da Web", url: skin.url, model: skin.model === "slim" ? "alex" : "steve" };
            savedSkins = [saved, ...savedSkins];
            try { localStorage.setItem("luxmc_saved_skins", JSON.stringify(savedSkins)); } catch {}
            selectValidatedSkin(saved, saved.model);
            deepLinks.skin = null;
            toast("Skin recebida do portal web!", "info");
        });
    });

    onDestroy(() => viewerRef?.dispose());

    $effect(() => {
        if (!hydrated) return;
        const source = currentSkinUrl;
        const model = skinType;
        if (!source) return;
        const controller = new AbortController();
        void createSkinAvatar(source, controller.signal, model).then(head => {
            if (!controller.signal.aborted && head) {
                activeSkinStore.setSkin({ avatarUrl: head });
            }
        }).catch(() => {});
        return () => controller.abort();
    });

    async function selectSavedSkin(skin: SavedSkinItem) {
        importController?.abort();
        const controller = new AbortController();
        importController = controller;
        try {
            const image = await loadTextureImage(skin.url, controller.signal);
            if (controller.signal.aborted) return;
            const canvas = textureCanvas(image);
            if (classifyTexture(canvas, skin.name) === "cape") {
                customCapeDataUrl = normalizeCape(image).toDataURL("image/png");
                selectedCape = "custom";
                removeSavedSkin(skin.id);
                toast(uiText("ui.14a0c4f82ef22bf5"), "success");
                return;
            }
            selectValidatedSkin(skin, (skin.model as string === "alex" || skin.model as string === "slim") ? "alex" : (skin.model as string === "steve" || skin.model as string === "classic") ? "steve" : inferSkinModelType(canvas));
        } catch (error) {
            if (!controller.signal.aborted) toast(uiText("ui.787f24e28eef8258") + String(error), "error");
        }
    }

    function selectValidatedSkin(skin: SavedSkinItem, model: "steve" | "alex") {
        selectedSkinId = skin.id;
        selectedSkinNick = skin.name;
        skinType = model;
        previewSkinUrl = skin.url;
        selectedCape = skin.capeType && capeTypes.includes(skin.capeType) ? skin.capeType : "none";
        customCapeDataUrl = selectedCape === "custom" ? skin.capeUrl || "" : "";
        void tick().then(() => { if (hasPendingChange) showApplyPrompt = true; });
        try {
            localStorage.setItem("luxmc_selected_skin_id", skin.id);
            localStorage.setItem("luxmc_selected_skin_nick", skin.name);
        } catch {}
    }

	function isDefaultSelected(skin: DefaultSkin): boolean {
		return selectedSkinId === skin.id || defaultSkinForUrl(currentSkinUrl)?.id === skin.id;
	}

	function selectDefaultSkin(skin: DefaultSkin) {
		importController?.abort();
		selectedSkinId = skin.id;
		selectedSkinNick = skin.name;
		skinType = skin.model;
		previewSkinUrl = defaultSkinUrl(skin);
		void tick().then(() => { if (hasPendingChange) showApplyPrompt = true; });
		try {
			localStorage.setItem("luxmc_selected_skin_id", skin.id);
			localStorage.setItem("luxmc_selected_skin_nick", skin.name);
		} catch {}
	}

	function openMicrosoftLogin() {
		window.dispatchEvent(new Event("luxmc:open-account-login"));
	}

	function removeSavedSkin(id: string) {
		savedSkins = savedSkins.filter(s => s.id !== id);
		if (selectedSkinId === id) {
			if (savedSkins.length > 0) {
				void selectSavedSkin(savedSkins[0]);
			} else {
				selectedSkinId = "";
				selectedSkinNick = uiText("ui.0419454263a82604");
				previewSkinUrl = "";
			}
		}
		try {
			localStorage.setItem("luxmc_saved_skins", JSON.stringify(savedSkins));
		} catch {}
	}

	function startRenameSkin(skin: SavedSkinItem) {
		editingSkinId = skin.id;
		editingSkinName = skin.name;
	}

	function saveRenameSkin(id: string) {
		const name = editingSkinName.trim();
		if (name) {
			savedSkins = savedSkins.map(s => s.id === id ? { ...s, name } : s);
			if (selectedSkinId === id) {
				selectedSkinNick = name;
			}
			try {
				localStorage.setItem("luxmc_saved_skins", JSON.stringify(savedSkins));
			} catch {}
		}
		editingSkinId = null;
		editingSkinName = "";
	}

	function setModelType(model: "steve" | "alex") {
		skinType = model;
		const selectedDefault = defaultSkinById(selectedSkinId);
		if (selectedDefault) {
			previewSkinUrl = defaultSkinUrl(selectedDefault, model);
		}
		if (savedSkins.some(skin => skin.id === selectedSkinId)) {
			savedSkins = savedSkins.map(s => s.id === selectedSkinId ? { ...s, model } : s);
			try {
				localStorage.setItem("luxmc_saved_skins", JSON.stringify(savedSkins));
			} catch {}
		}
	}

    async function importNameMcSkin(skin: NameMcSkin) {
        importController?.abort();
        const controller = new AbortController();
        importController = controller;
        const image = await loadTextureImage(skin.skinUrl, controller.signal);
        if (controller.signal.aborted) return;
        const canvas = textureCanvas(image);
        if (classifyTexture(canvas) !== "skin") throw new Error(uiText("ui.4b23da27cc1f6901"));
        const model = inferSkinModelType(canvas);
        const existing = savedSkins.find(item => item.url === skin.skinUrl);
        const saved: SavedSkinItem = existing || { id: crypto.randomUUID(), name: `NameMC ${skin.skinId}`, url: skin.skinUrl, model };
        if (!existing) {
            const next = [saved, ...savedSkins];
            localStorage.setItem("luxmc_saved_skins", JSON.stringify(next));
            savedSkins = next;
        }
        selectValidatedSkin(saved, model);
        toast(uiText("skinsStudio.pendingApply"), "info");
    }

    let importController: AbortController | null = null;
    onMount(() => () => importController?.abort());
    async function handleAddSkinFile() {
        try {
            const selected = await open({ multiple: false, filters: [{ name: uiText("ui.74f0c431111d3350"), extensions: ["png", "webp", "jpeg", "jpg"] }] });
            if (!selected || typeof selected !== "string") return;
            importController?.abort();
            const controller = new AbortController();
            importController = controller;
            const texture = await authReadLocalTexture(selected);
            if (controller.signal.aborted) return;
            const image = await loadTextureImage(texture, controller.signal);
            if (controller.signal.aborted) return;
            const canvas = textureCanvas(image);
            const filename = selected.split(/[/\\]/).pop() || "";
            if (classifyTexture(canvas, filename) === "cape") {
                customCapeDataUrl = normalizeCape(image).toDataURL("image/png");
                selectedCape = "custom";
                toast(uiText("ui.14a0c4f82ef22bf5"), "success");
                return;
            }
            const name = filename.replace(/\.(png|webp|jpe?g)$/i, "").replace(/[-_]+/g, " ").trim() || `Skin ${savedSkins.length + 1}`;
            const model = inferSkinModelType(canvas);
            const url = texture;
            const skin: SavedSkinItem = { id: crypto.randomUUID(), name, url, model };
            const nextSkins = [skin, ...savedSkins];
            localStorage.setItem("luxmc_saved_skins", JSON.stringify(nextSkins));
            if (controller.signal.aborted) return;
            savedSkins = nextSkins;
            selectValidatedSkin(skin, model);
        } catch (error) {
            if (!(error instanceof DOMException && error.name === "AbortError")) toast(uiText("ui.97bfa663aaafe580") + String(error), "error");
        }
    }

    let searchController: AbortController | null = null;
    onMount(() => () => searchController?.abort());
    async function handleSearchNick() {
        const nick = searchNick.trim();
        if (!/^[A-Za-z0-9_]{3,16}$/.test(nick)) { toast(uiText("ui.c5679f576d780243"), "info"); return; }
        searchController?.abort();
        const controller = new AbortController();
        searchController = controller;
        isSearchingNick = true;
        try {
            const url = `https://mineskin.eu/skin/${encodeURIComponent(nick)}`;
            const resolved = await authResolveTexture(url);
            const image = await loadTextureImage(resolved, controller.signal);
            if (controller.signal.aborted) return;
            const canvas = textureCanvas(image);
            const model = inferSkinModelType(canvas);
            const saved: SavedSkinItem = { id: crypto.randomUUID(), name: nick, url: resolved, model };
            savedSkins = [saved, ...savedSkins];
            localStorage.setItem("luxmc_saved_skins", JSON.stringify(savedSkins));
            selectValidatedSkin(saved, model);

        } catch (error) { if (!controller.signal.aborted) toast(String(error), "error"); }
        finally { if (!controller.signal.aborted) isSearchingNick = false; }
    }

	async function handleCustomCapeUpload() {
		try {
			const selected = await open({
				multiple: false,
				filters: [{ name: uiText("ui.1ffd2b659842ed2b"), extensions: ["png", "webp", "jpeg", "jpg"] }]
			});
			if (!selected || typeof selected !== "string") return;

            importController?.abort();
            const controller = new AbortController();
            importController = controller;
            const image = await loadTextureImage(await authReadLocalTexture(selected), controller.signal);
            const normalized = normalizeCape(image).toDataURL("image/png");
            const fileName = selected.split(/[/\\]/).pop()?.replace(/\.[^.]+$/, "") || `Capa ${savedCapes.length + 1}`;
            await addSavedCape(fileName, normalized);
            toast(`Capa "${fileName}" adicionada à sua lista!`, "success");
		} catch (e) {
			toast(uiText("ui.b57990d4f3de61f4") + String(e), "error");
		}
	}

    $effect(() => {
        const source = customCapeDataUrl;
        customCapePreview = "";
        if (!source) return;
        const controller = new AbortController();
        void loadTextureImage(source, controller.signal).then(image => {
            if (controller.signal.aborted) return;
            const full = normalizeCape(image);
            const scale = full.width / 64;
            const canvas = document.createElement("canvas");
            canvas.width = 40; canvas.height = 64;
            const context = canvas.getContext("2d");
            if (!context) return;
            context.imageSmoothingEnabled = false;
            context.drawImage(full, scale, scale, 10 * scale, 16 * scale, 0, 0, 40, 64);
            customCapePreview = canvas.toDataURL("image/png");
        }).catch(() => {});
        return () => controller.abort();
    });

    $effect(() => {
        if (!hydrated || selectedCape !== "custom" || !customCapeDataUrl) return;
        const source = customCapeDataUrl;
        const controller = new AbortController();
        void migrateGeneratedCape(source, controller.signal).then(corrected => {
            if (!controller.signal.aborted && corrected !== source) customCapeDataUrl = corrected;
        }).catch(() => {});
        return () => controller.abort();
    });

    async function applyAppearance() {
        if (!canApplyAppearance) return;
        const applied = selection;
        const owner = account.value?.uuid;
        const source = currentSkinUrl;
        const model = skinType;
        const cape = selectedCape;
        const capeSource = cape === "custom" ? customCapeDataUrl : cape === "none" ? "" : getFullCapeDataUrl(cape);
        const controller = new AbortController();
        saving = true;
        saveError = "";
        syncError = "";
        const normalize = async (url: string, isCape = false) => {
            if (url.startsWith("https://")) url = await authResolveTexture(url);
            const image = await loadTextureImage(url, controller.signal);
            if (isCape) return normalizeCape(image).toDataURL("image/png");
            const canvas = document.createElement("canvas");
            canvas.width = image.naturalWidth;
            canvas.height = image.naturalHeight;
            if (canvas.width > 2048 || canvas.height > 2048) throw new Error("Textura muito grande");
            const ctx = canvas.getContext("2d");
            if (!ctx) throw new Error(uiText("ui.facb67b092a4f99b"));
            ctx.drawImage(image, 0, 0);
            if (classifyTexture(canvas) !== "skin") throw new Error(uiText("ui.4b23da27cc1f6901"));
            return url.startsWith("data:image/png;base64,") ? url : canvas.toDataURL("image/png");
        };
        await Promise.all([normalize(source), capeSource ? normalize(capeSource, true) : Promise.resolve(null)]).then(async ([skin, capeUrl]) => {
            if (controller.signal.aborted) return;
            const avatarUrl = await createSkinAvatar(skin, controller.signal, model);
            if (controller.signal.aborted) return;
            await saveAppearance(skin, model === "alex" ? "slim" : "classic", capeUrl, avatarUrl);
            if (account.value?.uuid !== owner) throw new Error(uiText("ui.10552831b711a961"));
            if (controller.signal.aborted) return;
            appliedSelection = applied;
            try {
                localStorage.setItem(`luxmc_applied_skin_selection:${account.value?.id || "local"}`, JSON.stringify({
                    accountAppearance: JSON.stringify([account.value?.skinUrl || "", account.value?.skinVariant || "", account.value?.capeUrl || ""]),
                    skinId: selectedSkinId,
                    selection: JSON.parse(applied)
                }));
            } catch {}
            activeSkinStore.setSkin({ id: selectedSkinId, name: selectedSkinNick, avatarUrl, skinUrl: skin, type: model, capeType: cape, hasCape: cape !== "none", customCapeUrl: capeUrl || "" });
            try {
                localStorage.setItem("luxmc_selected_skin_id", selectedSkinId);
                localStorage.setItem(`luxmc_selected_skin_id:${account.value?.id || "local"}`, selectedSkinId);
                localStorage.setItem("luxmc_selected_skin_nick", selectedSkinNick);
            } catch {}
            if (isMicrosoft && account.value) {
                try {
                    await authChangeSkin(account.value.id, model === "alex" ? "slim" : "classic", skin);
                    toast(uiText("ui.5ee886e3e6e1e5b9"), "success");
                } catch (error) {
                    syncError = uiText("ui.ae2e64d560aac426", {arg0: (String(error))});
                    toast(syncError, "error");
                }
            } else {
                toast(uiText("ui.74dcc7a5ad4bea2f"), "success");
            }
        }).catch(error => {
            if (!controller.signal.aborted) { saveError = String(error); toast(saveError, "error"); }
        }).finally(() => { if (!controller.signal.aborted) saving = false; });
    }


</script>

<div class="appearance-studio lux-page-enter flex h-full select-none flex-col gap-5 pb-20 text-left">
	<header class="flex flex-wrap items-center justify-between gap-4 py-1">
		<div class="flex items-center gap-3.5">
			<div data-solid-surface class="inline-flex items-center overflow-hidden rounded-xl border border-border bg-surface-card shadow-soft" role="group" aria-label={uiText("skinsStudio.navigation")}>
				<button
					type="button"
					class="lux-press grid h-[42px] w-[42px] cursor-pointer place-items-center text-fg-muted transition-colors hover:bg-surface-hover hover:text-fg focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70"
					title={uiText("common.back")}
					aria-label={uiText("common.back")}
					onclick={() => history.back()}
				>
					<ArrowLeft class="h-5 w-5 shrink-0" />
				</button>
				<span class="h-5 w-px bg-border" aria-hidden="true"></span>
				<button
					type="button"
					class="lux-press grid h-[42px] w-[42px] cursor-pointer place-items-center text-fg-muted transition-colors hover:bg-surface-hover hover:text-fg focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70"
					title={uiText("ui.859e48c3c9333657")}
					aria-label={uiText("ui.859e48c3c9333657")}
					onclick={() => history.forward()}
				>
					<ChevronRight class="h-5 w-5 shrink-0" />
				</button>
			</div>

			<div class="flex items-center gap-3.5">
				<span class="studio-mark hidden h-11 w-11 items-center justify-center rounded-2xl border border-brand-400/25 bg-brand-500/10 sm:flex">
					<Shirt class="h-5 w-5 text-brand-400" />
				</span>
				<div>
					<h1 class="text-2xl font-bold tracking-tight text-fg">{uiText("skinsStudio.selectorTitle")}</h1>
				</div>
			</div>
		</div>

		<div class="flex flex-wrap items-center gap-2.5">
			<label data-solid-surface class="flex h-[44px] w-64 max-w-full items-center gap-2.5 rounded-[11px] border border-border bg-surface-input px-3.5 text-left text-fg-muted transition-colors hover:border-border-strong focus-within:border-brand-400 focus-within:ring-2 focus-within:ring-brand-400/70">
				<Search class="h-4 w-4 shrink-0 text-fg-subtle" />
				<input
					type="search"
					aria-label={uiText("skinsStudio.searchSkins")}
					placeholder={uiText("skinsStudio.searchSkins")}
					bind:value={collectionSearch}
					class="w-full min-w-0 bg-transparent text-left text-sm text-fg placeholder:text-fg-subtle outline-none"
				/>
			</label>
			<button type="button" onclick={handleAddSkinFile} class={launcherButton({ variant: "primary", size: "lg" })}>
				<Plus class="h-5 w-5 shrink-0" />
				{uiText("skinsStudio.addSkin")}
			</button>
		</div>
	</header>

	<Modal isOpen={showApplyPrompt && hasPendingChange} onClose={() => { if (!saving) showApplyPrompt = false; }} title={uiText("skinsStudio.confirmTitle")}>
		<div class="space-y-5">
			<div class="flex items-center gap-4">
				<div class="flex h-20 w-20 shrink-0 items-center justify-center rounded-2xl border border-border bg-bg-subtle">
					<Skin2DPreview src={currentSkinUrl} model={skinType} className="h-16 w-12" />
				</div>
				<div>
					<p class="font-semibold text-fg">{selectedSkinNick || username}</p>
					<p class="mt-2 text-sm leading-6 text-fg-muted">{uiText("skinsStudio.pendingApply")}</p>
				</div>
			</div>
			{#if saveError || syncError}
				<p role="alert" class="text-sm text-danger">{saveError || syncError}</p>
			{/if}
			<Button variant="primary" block loading={saving} disabled={!canApplyAppearance} onclick={async () => { await applyAppearance(); if (!hasPendingChange) showApplyPrompt = false; }}>
				{uiText("skinsStudio.confirmApply")}
			</Button>
			<Button variant="ghost" block disabled={saving} onclick={() => (showApplyPrompt = false)}>
				{uiText("skinsStudio.keepEditing")}
			</Button>
		</div>
	</Modal>

	{#if hasPendingChange || saving || saveError || syncError}
	<div data-solid-surface class="appearance-apply sticky top-0 z-20 flex shrink-0 flex-wrap items-center justify-between gap-3 shadow-soft" class:has-pending={hasPendingChange}>
		<div class="flex min-w-0 flex-1 items-center gap-3">
			<span class="studio-state flex h-10 w-10 shrink-0 items-center justify-center rounded-full">
				{#if hasPendingChange}
					<Pencil class="h-5 w-5 shrink-0" />
				{:else}
					<CheckCircle2 class="h-5 w-5 shrink-0" />
				{/if}
			</span>
			<p class="text-xs font-medium {hasPendingChange && !saving ? 'text-brand-300' : 'text-fg-muted'}" role="status">
				{saving
					? isMicrosoft
						? uiText("skinsStudio.syncing")
						: uiText("ui.c96a5ffa4c9a8e9c")
					: saveError
						? uiText("ui.f3e4295a34844bee") + saveError
						: syncError || (hasPendingChange ? uiText("skinsStudio.pendingApply") : uiText("ui.0d8e3ff973d2531e"))}
			</p>
		</div>
		<div class="flex gap-2">
			<Button variant="primary" size="lg" loading={saving} disabled={!canApplyAppearance} onclick={applyAppearance}>
				{saving ? uiText("skinsStudio.applying") : isMicrosoft ? uiText("ui.96d74ee46d837a1f") : uiText("ui.24e056555b501d83")}
			</Button>
		</div>
	</div>
	{/if}

	<div class="appearance-workspace grid grid-cols-1 items-start gap-5 lg:grid-cols-[minmax(320px,400px)_minmax(0,1fr)]">
		<div class="studio-preview flex min-w-0 flex-col items-center lg:sticky lg:top-2">
			<div class="skin-preview-stage relative flex h-[520px] w-full flex-col items-center justify-center">
				<SkinViewer3D
					interactive
					bind:this={viewerRef}
					skinUrl={currentSkinUrl || "/steve.png"}
					slim={skinType === "alex"}
					cape={selectedCape}
					customCapeUrl={customCapeDataUrl}
					animation={activeAnimation}
					autoRotate={isRotating}
					className="w-full h-full"
				/>
			</div>

			<p class="mt-1 inline-flex items-center gap-1.5 text-[11px] text-fg-muted">
				<Move class="h-3 w-3 text-brand-400/80" />
				<span>{uiText("ui.7d6a6d773e0cd710")}</span>
			</p>

			<div class="studio-toolbar mt-3" role="group" aria-label={uiText("skinsStudio.animation")}>
				{#each [
					{ id: "idle" as const, label: uiText("ui.31e8729fef873dd7") },
					{ id: "walk" as const, label: uiText("ui.e3691dd454b50eb6") },
					{ id: "run" as const, label: uiText("ui.f58a67a713c98dd0") },
					{ id: "fly" as const, label: uiText("ui.011029a4827dc053") }
				] as anim}
					<button
						type="button"
						onclick={() => (activeAnimation = anim.id)}
						aria-pressed={activeAnimation === anim.id}
						class="studio-tool-btn {activeAnimation === anim.id ? 'studio-tool-btn-active' : ''}"
					>
						{anim.label}
					</button>
				{/each}

				<span class="studio-tool-divider" aria-hidden="true"></span>

				<div class="flex items-center gap-0.5" role="group" aria-label={uiText("skinsStudio.cameraAngle")}>
					<button
						type="button"
						onclick={() => { activeCameraView = "front"; isRotating = false; viewerRef?.setFrontView(); }}
						aria-pressed={activeCameraView === "front"}
						class="studio-tool-btn {activeCameraView === 'front' ? 'studio-tool-btn-active' : ''}"
						title={uiText("ui.ce1785248bf1aa9e")}
					>
						{uiText("ui.ba711a7a53056618")}
					</button>
					<button
						type="button"
						onclick={() => { activeCameraView = "back"; isRotating = false; viewerRef?.setBackView(); }}
						aria-pressed={activeCameraView === "back"}
						class="studio-tool-btn {activeCameraView === 'back' ? 'studio-tool-btn-active' : ''}"
						title={uiText("ui.bddf50fe294ea9a8")}
					>
						{uiText("ui.357ac3567b470c10")}
					</button>
					<button
						type="button"
						onclick={() => { activeCameraView = "iso"; viewerRef?.setIsometricView(); }}
						aria-pressed={activeCameraView === "iso"}
						class="studio-tool-btn {activeCameraView === 'iso' ? 'studio-tool-btn-active' : ''}"
						title={uiText("ui.3618d6380d8c5b40")}
					>
						3D
					</button>
				</div>

				<span class="studio-tool-divider" aria-hidden="true"></span>

				<div class="flex items-center gap-0.5" role="group" aria-label={uiText("skinsStudio.zoomReset")}>
					<button
						type="button"
						onclick={() => (isRotating = !isRotating)}
						aria-pressed={isRotating}
						class="studio-tool-icon {isRotating ? 'studio-tool-btn-active' : ''}"
						title={isRotating ? uiText("ui.6ed3c3a7bd4a365f") : uiText("ui.e7d44cc64970d022")}
						aria-label={isRotating ? uiText("ui.6ed3c3a7bd4a365f") : uiText("ui.e7d44cc64970d022")}
					>
						{#if isRotating}
							<Pause class="h-4 w-4 shrink-0" />
						{:else}
							<Play class="h-4 w-4 shrink-0" />
						{/if}
					</button>
					<button
						type="button"
						onclick={() => { activeCameraView = "iso"; viewerRef?.resetCamera(); }}
						class="studio-tool-icon"
						title={uiText("ui.3fdd339b0d171ddb")}
						aria-label={uiText("ui.3fdd339b0d171ddb")}
					>
						<RotateCcw class="h-4 w-4 shrink-0" />
					</button>
					<button
						type="button"
						onclick={() => viewerRef?.zoomIn()}
						class="studio-tool-icon"
						title={uiText("skinsStudio.zoomIn")}
						aria-label={uiText("skinsStudio.zoomIn")}
					>
						<ZoomIn class="h-4 w-4 shrink-0" />
					</button>
					<button
						type="button"
						onclick={() => viewerRef?.zoomOut()}
						class="studio-tool-icon"
						title={uiText("skinsStudio.zoomOut")}
						aria-label={uiText("skinsStudio.zoomOut")}
					>
						<ZoomOut class="h-4 w-4 shrink-0" />
					</button>
				</div>
			</div>

			<button
				type="button"
				onclick={() => (showEditModal = true)}
				class={launcherButton({ variant: "secondary", size: "lg", class: "mt-4" })}
			>
				<Pencil class="h-4 w-4 shrink-0" />
				{uiText("skinsStudio.editSkin")}
			</button>
		</div>

		<div class="studio-library flex min-w-0 flex-col gap-5">
			<section data-solid-surface class="studio-panel shadow-soft" aria-label={uiText("skinsStudio.defaultSkins")}>
				<button
					type="button"
					onclick={() => (defaultSkinsExpanded = !defaultSkinsExpanded)}
					aria-expanded={defaultSkinsExpanded || searching}
					class="lux-press flex min-h-[44px] w-full cursor-pointer items-center gap-2 px-5 py-3.5 text-left focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70"
				>
					{#if defaultSkinsExpanded || searching}
						<ChevronUp class="h-5 w-5 shrink-0 text-fg-muted" />
					{:else}
						<ChevronDown class="h-5 w-5 shrink-0 text-fg-muted" />
					{/if}
					<span class="text-base font-semibold text-fg">{uiText("skinsStudio.defaultSkins")}</span>
					<span class="studio-pill tabular-nums">{matchingDefaultSkins.length}</span>
				</button>

				{#if defaultSkinsExpanded || searching}
					<div class="px-5 pb-5" transition:slide={{ easing: quintOut, duration: 200 }}>
						{#if matchingDefaultSkins.length === 0}
							<p role="status" class="py-2 text-sm text-fg-muted">{uiText("skinsStudio.noSearchResults")}</p>
						{:else}
							<div class="studio-skin-grid lux-list-stagger">
								{#each matchingDefaultSkins as skin (skin.id)}
									{@const isSelected = isDefaultSelected(skin)}
									<button
										type="button"
										onclick={() => selectDefaultSkin(skin)}
										aria-pressed={isSelected}
										aria-label={skin.name}
										data-solid-surface
										class="studio-skin-card lux-card-interactive group relative flex cursor-pointer flex-col items-center gap-1 rounded-2xl border px-3 pb-3 pt-4 text-center focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 {isSelected
											? 'border-brand-400 ring-1 ring-brand-400/70'
											: 'border-fg/10 hover:border-brand-400/40'}"
									>
										{#if isSelected}
											<span class="absolute right-2.5 top-2.5 z-10 flex h-6 w-6 items-center justify-center rounded-full bg-brand-500 text-brand-foreground shadow-soft">
												<Check class="h-3.5 w-3.5 stroke-[3]" />
											</span>
										{/if}
										<Skin2DPreview src={defaultSkinUrl(skin)} alt={skin.name} model={skin.model} lazy className="h-36" />
										<span class="mt-1 w-full truncate text-xs font-semibold text-fg">{skin.name}</span>
										<span class="text-[10px] uppercase tracking-wide text-fg-subtle">{skin.model === "alex" ? uiText("skinsStudio.alexSlim") : uiText("skinsStudio.steveClassic")}</span>
									</button>
								{/each}
							</div>
						{/if}
					</div>
				{/if}
			</section>

			<section data-solid-surface class="studio-panel shadow-soft">
				<div class="studio-collection-heading flex flex-col gap-3.5 p-5">
					<div class="min-w-0 flex-1">
						<div class="flex items-center justify-between gap-3">
							<h2 class="text-base font-semibold text-fg">{uiText("skinsStudio.collection")}</h2>
							<span class="studio-pill tabular-nums">{savedSkins.length}</span>
						</div>
						<p class="mt-0.5 text-xs text-fg-muted">{uiText("skinsStudio.collectionDescription")}</p>
					</div>
					<div class="flex flex-wrap items-center gap-2">
						<button
							type="button"
							onclick={async () => {
								showNameMc = true;
								await tick();
								nameMcPicker?.showLinkImport();
							}}
							class={launcherButton({ variant: "secondary", size: "md" })}
						>
							{uiText("skinsStudio.nameMcLink")}
						</button>
						<button
							type="button"
							onclick={openNameMcCatalog}
							class={launcherButton({ variant: "primary", size: "md" })}
						>
							<Globe2 class="h-5 w-5 shrink-0" />
							{uiText("skinsStudio.nameMcBrowse")}
							<ArrowUpRight class="h-5 w-5 shrink-0" />
						</button>
					</div>
				</div>

				<div class="space-y-3.5 p-5 pt-4">
					<button
						type="button"
						onclick={() => (savedSkinsExpanded = !savedSkinsExpanded)}
						aria-expanded={savedSkinsExpanded || searching}
						class="lux-press inline-flex min-h-[42px] cursor-pointer items-center gap-2 rounded-[11px] px-2 text-left text-sm font-semibold text-fg-muted transition-colors hover:text-fg focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70"
					>
						{#if savedSkinsExpanded}
							<ChevronUp class="h-5 w-5 shrink-0" />
						{:else}
							<ChevronDown class="h-5 w-5 shrink-0" />
						{/if}
						<span>{uiText("ui.a28ec08e13c3486e")}</span>
					</button>

					{#if savedSkinsExpanded || searching}

						{#if searching && matchingSkins.length === 0 && matchingDefaultSkins.length > 0}
							<p role="status" class="p-3 text-xs text-fg-muted">{uiText("skinsStudio.noSearchResults")}</p>
						{/if}

						<div class="studio-skin-grid lux-list-stagger" transition:slide={{ easing: quintOut, duration: 200 }}>
							<button
								type="button"
								onclick={handleAddSkinFile}
								data-solid-surface class="studio-add-skin lux-card-interactive group flex min-h-[120px] cursor-pointer flex-col items-start justify-end gap-2 rounded-2xl border border-dashed border-border px-4 py-4 text-left focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70"
							>
								<div data-solid-surface class="grid h-11 w-11 place-items-center rounded-xl border border-brand-500/30 bg-brand-500/15 text-brand-400">
									<Plus class="h-5 w-5 shrink-0" />
								</div>
								<div class="space-y-0.5">
									<span class="block text-xs font-semibold text-fg">{uiText("ui.4c9f7bf72839140b")}</span>
									<span class="block text-[10px] text-fg-subtle">{uiText("ui.bff1b507008c4ae1")}</span>
								</div>
							</button>

							{#each matchingSkins as s (s.id)}
								{@const isSelected = selectedSkinId === s.id}
								<div
									role="button"
									tabindex="0"
									onclick={() => selectSavedSkin(s)}
									onkeydown={(e) => {
										if (e.target === e.currentTarget && (e.key === "Enter" || e.key === " ")) {
											e.preventDefault();
											selectSavedSkin(s);
										}
									}}
									aria-pressed={isSelected}
									data-solid-surface class="studio-skin-card lux-card-interactive group relative flex cursor-pointer flex-col gap-2 rounded-2xl border p-3 text-left focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 {isSelected
										? 'border-brand-500 ring-1 ring-brand-500/60'
										: 'border-fg/10 hover:border-brand-400/40'}"
								>
									{#if isSelected}
										<div class="absolute right-2.5 top-2.5 z-10 flex h-6 w-6 items-center justify-center rounded-full bg-brand-500 text-brand-foreground shadow-soft">
											<Check class="h-3.5 w-3.5 stroke-[3]" />
										</div>
									{/if}

									<div class="studio-skin-preview flex w-full items-center justify-center overflow-hidden rounded-xl py-1">
										<Skin2DPreview src={s.url} alt={s.name} model={s.model} lazy className="h-36" />
									</div>

									<div class="flex w-full items-center justify-between gap-1.5 px-0.5">
										{#if editingSkinId === s.id}
											<!-- svelte-ignore a11y_autofocus -->
											<input
												type="text"
												bind:value={editingSkinName}
												onkeydown={(e) => {
													e.stopPropagation();
													if (e.key === "Enter") saveRenameSkin(s.id);
													if (e.key === "Escape") editingSkinId = null;
												}}
												onclick={(e) => e.stopPropagation()}
												class="w-full rounded-md border border-brand-500 bg-bg px-1.5 py-0.5 text-[11px] text-fg outline-none"
												autofocus
												onblur={() => saveRenameSkin(s.id)}
											/>
										{:else}
											<span title={s.name} class="min-w-0 flex-1 truncate text-[11px] font-semibold text-fg">{s.name}</span>
											<span class="shrink-0 text-[9px] uppercase tracking-wide text-fg-subtle">{s.model === "alex" ? "Alex" : "Steve"}</span>
											<div class="flex shrink-0 items-center gap-0.5 opacity-0 transition-opacity focus-within:opacity-100 group-hover:opacity-100">
												<button
													type="button"
													onclick={(e) => {
														e.stopPropagation();
														startRenameSkin(s);
													}}
													class={launcherButton({ variant: "ghost", size: "iconSm" })}
													title={uiText("ui.a8a60a5f8ce44324")}
												>
													<Pencil class="h-4 w-4 shrink-0" />
												</button>
												<button
													type="button"
													onclick={(e) => {
														e.stopPropagation();
														removeSavedSkin(s.id);
													}}
													class={launcherButton({ variant: "ghostDanger", size: "iconSm" })}
													title={uiText("ui.02a395e8e81169aa")}
												>
													<Trash2 class="h-4 w-4 shrink-0" />
												</button>
											</div>
										{/if}
									</div>
								</div>
							{/each}

							{#if savedSkins.length === 0 && !searching}
								<div role="status" data-solid-surface class="col-span-full flex min-h-[168px] flex-col items-start justify-center gap-2 rounded-2xl border border-dashed border-border bg-surface-raised p-6 text-left">
									<Shirt class="h-7 w-7 text-brand-400" />
									<p class="text-sm font-semibold text-fg">{uiText("ui.ed03cfca46dfa4bd")}</p>
									<p class="max-w-sm text-xs text-fg-muted">{uiText("ui.1447b4b57ec95585")}</p>
									<button
										type="button"
										onclick={handleAddSkinFile}
										class={launcherButton({ variant: "brandOutline", size: "md", class: "mt-2" })}
									>
										{uiText("ui.c59a739c055d2700")}
									</button>
								</div>
							{/if}
						</div>
					{/if}
				</div>
			</section>

			<section data-solid-surface class="studio-panel space-y-4 p-5 shadow-soft" aria-label={uiText("ui.cd41a52072c213e4")}>
				<div class="flex flex-wrap items-center justify-between gap-3">
					<div>
						<div class="flex items-center gap-2">
							<h2 class="flex items-center gap-2 text-base font-semibold text-fg">
								<Layers class="h-5 w-5 shrink-0 text-brand-400" />
								{uiText("ui.cd41a52072c213e4")}
							</h2>
							<span class="studio-pill tabular-nums">{savedCapes.length}</span>
						</div>
						<p class="mt-0.5 text-xs text-fg-muted">{uiText("skinsStudio.capeDescription")}</p>
					</div>
					<div class="flex flex-wrap items-center gap-2">
						<button
							type="button"
							onclick={() => (capesExpanded = !capesExpanded)}
							aria-expanded={capesExpanded}
							aria-label={uiText("ui.cd41a52072c213e4")}
							class={launcherButton({ variant: "ghost", size: "icon" })}
						>
							{#if capesExpanded}
								<ChevronUp class="h-5 w-5 shrink-0" />
							{:else}
								<ChevronDown class="h-5 w-5 shrink-0" />
							{/if}
						</button>
						<button
							type="button"
							disabled={openingCapePicker || importingNameMcCape}
							onclick={openNameMcCapePicker}
							class={launcherButton({ variant: "brandOutline", size: "md" })}
						>
							<Globe2 class="h-5 w-5 shrink-0" />
							{importingNameMcCape ? uiText("skinsStudio.importing") : "NameMC"}
						</button>
						<button
							type="button"
							onclick={handleCustomCapeUpload}
							class={launcherButton({ variant: "secondary", size: "md" })}
						>
							<Upload class="h-5 w-5 shrink-0" />
							{uiText("skinsStudio.addCapeFile")}
						</button>
						{#if selectedCape !== "none"}
							<button
								type="button"
								onclick={removeCurrentCape}
								class={launcherButton({ variant: "danger", size: "md" })}
							>
								<X class="h-5 w-5 shrink-0" />
								{uiText("skinsStudio.removeCapeFile")}
							</button>
						{/if}
					</div>
				</div>

				{#if capesExpanded}
				{#if savedCapes.length > 0 || (accountCapeUrl && !savedCapes.some((c) => c.url === accountCapeUrl))}
					<div class="grid grid-cols-1 gap-2 sm:grid-cols-2">
						{#each savedCapes as item (item.id)}
							{@const isActiveCape = selectedCape === "custom" && (selectedCapeId === item.id || customCapeDataUrl === item.url)}
							<div
								role="button"
								tabindex="0"
								onclick={() => selectSavedCape(item)}
								onkeydown={(e) => {
									if (e.target === e.currentTarget && (e.key === "Enter" || e.key === " ")) {
										e.preventDefault();
										selectSavedCape(item);
									}
								}}
								aria-pressed={isActiveCape}
								data-solid-surface class="lux-card-interactive group relative flex min-h-[42px] cursor-pointer items-center gap-3 rounded-xl border px-3.5 py-3 text-left focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 {isActiveCape ? 'border-brand-500 bg-brand-500/15' : 'border-border bg-surface-raised hover:border-border-strong hover:bg-surface-hover'}"
							>
								<div data-solid-surface class="flex h-14 w-9 shrink-0 items-center justify-center overflow-hidden rounded-lg border border-border bg-surface-card p-0.5">
									{#if item.preview}
										<img src={item.preview} alt={item.name} class="h-full w-full object-fill [image-rendering:pixelated]" />
									{:else}
										<Layers class="h-4 w-4 text-fg-subtle" />
									{/if}
								</div>
								<div class="min-w-0 flex-1">
									<p title={item.name} class="truncate text-xs font-semibold text-fg">{item.name}</p>
									<p class="mt-0.5 text-[10.5px] {isActiveCape ? 'font-semibold text-brand-300' : 'text-fg-muted'}">
										{isActiveCape ? uiText("skinsStudio.capeEquipped") : uiText("skinsStudio.capeClickToEquip")}
									</p>
								</div>
								<div class="flex shrink-0 items-center gap-1">
									{#if isActiveCape}
										<span class="flex h-5 w-5 items-center justify-center rounded-full bg-brand-500 text-brand-foreground">
											<Check class="h-3 w-3 stroke-[3]" />
										</span>
									{/if}
									<button
										type="button"
										onclick={(e) => {
											e.stopPropagation();
											deleteSavedCape(item.id);
										}}
										aria-label={`Remover capa ${item.name}`}
										title="Excluir capa da lista"
										class={launcherButton({ variant: "ghostDanger", size: "iconSm", class: "opacity-0 focus-visible:opacity-100 group-hover:opacity-100" })}
									>
										<Trash2 class="h-5 w-5 shrink-0" />
									</button>
								</div>
							</div>
						{/each}

						{#if accountCapeUrl && !savedCapes.some((c) => c.url === accountCapeUrl)}
							<button
								type="button"
								onclick={() => void addSavedCape("Capa da conta", accountCapeUrl)}
								data-solid-surface class="lux-card-interactive flex min-h-[42px] cursor-pointer items-center gap-3 rounded-xl border border-dashed border-border bg-surface-raised px-3.5 py-3 text-left text-fg-muted focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70"
							>
								<span data-solid-surface class="grid h-12 w-9 shrink-0 place-items-center rounded-lg border border-border bg-surface-card text-brand-400">
									<Layers class="h-4 w-4" />
								</span>
								<div class="min-w-0 flex-1">
									<p class="truncate text-xs font-semibold text-fg">{uiText("skinsStudio.accountCape")}</p>
									<p class="mt-0.5 text-xs text-fg-muted">{uiText("skinsStudio.addToList")}</p>
								</div>
							</button>
						{/if}
					</div>
				{:else}
					<p role="status" data-solid-surface class="rounded-xl border border-dashed border-border bg-surface-raised px-4 py-3.5 text-left text-sm leading-relaxed text-fg-muted">
						{uiText("skinsStudio.noCapesSaved")}
					</p>
				{/if}
				{/if}
			</section>

			{#if !isMicrosoft}
				<section data-solid-surface class="studio-demo flex flex-wrap items-center justify-between gap-4 rounded-2xl border border-border p-5 shadow-soft" aria-label={uiText("skinsStudio.demoTitle")}>
					<div class="flex min-w-0 items-start gap-3">
						<span class="grid h-10 w-10 shrink-0 place-items-center rounded-full border border-brand-400/30 bg-brand-500/10 text-brand-400">
							<Info class="h-5 w-5 shrink-0" />
						</span>
						<div class="min-w-0">
							<p class="text-sm font-semibold text-fg">{account.value ? uiText("skinsStudio.localAccountTitle") : uiText("skinsStudio.demoTitle")}</p>
							<p class="mt-0.5 max-w-xl text-xs leading-5 text-fg-muted">{uiText("skinsStudio.demoHelp")}</p>
						</div>
					</div>
					<button type="button" onclick={openMicrosoftLogin} class={launcherButton({ variant: "primary", size: "lg" })}>
						{uiText("skinsStudio.signInMicrosoft")}
					</button>
				</section>
			{/if}

			<details data-solid-surface class="studio-visibility rounded-2xl border border-border p-4 text-left shadow-soft">
				<summary class="flex min-h-[42px] cursor-pointer items-center gap-2 rounded-[11px] text-left text-sm font-medium text-fg-muted focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70">
					<Info class="h-5 w-5 shrink-0 text-brand-400" />
					{uiText("skinsStudio.visibility")}
				</summary>
				<p class="mt-3 text-xs leading-6 text-fg-muted">
					{isMicrosoft
						? uiText("ui.bd7f21aa535401a7")
						: account.value?.id.startsWith("luxmc:")
							? uiText("profileCard.luxmcSkins")
							: uiText("profileCard.offlineSkins")}
				</p>
			</details>
		</div>
	</div>

	<NameMcPicker bind:this={nameMcPicker} isOpen={showNameMc} onClose={() => (showNameMc = false)} onImport={importNameMcSkin} onImportFile={handleAddSkinFile} />

	{#if showEditModal}
		<div class="lux-backdrop-enter fixed inset-0 z-50 flex items-center justify-center bg-bg-overlay/85 p-4" role="dialog" aria-modal="true">
			<div data-solid-surface class="lux-modal-enter max-h-[92vh] w-full max-w-xl space-y-5 overflow-y-auto rounded-2xl border border-border bg-surface-card p-6 text-left shadow-elevated">
				<div class="flex items-center justify-between border-b border-fg/[0.08] pb-3">
					<div class="flex items-center gap-2.5">
						<Pencil class="h-5 w-5 shrink-0 text-brand-400" />
						<h3 class="text-base font-semibold text-fg">{uiText("ui.71d4b9b16931a1e6")}</h3>
					</div>
					<button
						type="button"
						class={launcherButton({ variant: "ghost", size: "icon", class: "" })}
						onclick={() => (showEditModal = false)}
					>
						<X class="h-5 w-5 shrink-0" />
					</button>
				</div>

				<div class="space-y-2">
					<span class="block text-xs font-semibold text-fg-muted">{uiText("ui.cba1dbb98b38725c")}</span>
					<div class="grid grid-cols-2 gap-2.5">
						<button
							type="button"
							onclick={() => setModelType("steve")}
							aria-pressed={skinType === 'steve'} data-solid-surface class="lux-card-interactive min-h-[42px] cursor-pointer rounded-2xl border p-4 text-left focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 {skinType === 'steve' ? 'border-brand-500 bg-brand-500/15 text-brand-300' : 'border-border bg-surface-raised text-fg-muted hover:bg-surface-hover hover:text-fg'}"
						>
							<div class="text-sm font-semibold">{uiText("ui.96a64cbea1a373fc")}</div>
							<div class="mt-1 text-xs text-fg-muted">{uiText("ui.1ff20d38849b2834")}</div>
						</button>
						<button
							type="button"
							onclick={() => setModelType("alex")}
							aria-pressed={skinType === 'alex'} data-solid-surface class="lux-card-interactive min-h-[42px] cursor-pointer rounded-2xl border p-4 text-left focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 {skinType === 'alex' ? 'border-brand-500 bg-brand-500/15 text-brand-300' : 'border-border bg-surface-raised text-fg-muted hover:bg-surface-hover hover:text-fg'}"
						>
							<div class="text-sm font-semibold">{uiText("ui.d3371d4701fa915a")}</div>
							<div class="mt-1 text-xs text-fg-muted">{uiText("ui.9d48e239645d29a3")}</div>
						</button>
					</div>
				</div>

				<div class="space-y-2">
					<label for="search-nickname-input" class="block text-xs font-semibold text-fg-muted">{uiText("ui.2482dbad375ed2ad")}</label>
					<div class="flex items-center gap-2">
						<input
							id="search-nickname-input"
							type="text"
							placeholder={uiText("ui.745ee544a80d6267")}
							bind:value={searchNick}
							onkeydown={(e) => e.key === "Enter" && handleSearchNick()}
							data-solid-surface class="h-[42px] min-w-0 flex-1 rounded-[11px] border border-border bg-surface-input px-3.5 text-left text-sm text-fg placeholder:text-fg-subtle outline-none transition-colors hover:border-border-strong focus:border-brand-400 focus-visible:ring-2 focus-visible:ring-brand-400/70"
						/>
						<button
							type="button"
							onclick={handleSearchNick}
							disabled={isSearchingNick}
							class={launcherButton({ variant: "primary", size: "md" })}
						>
							{#if isSearchingNick}
								<RefreshCw class="h-5 w-5 shrink-0 animate-spin" />
							{:else}
								<span>{uiText("mods.searchButton")}</span>
							{/if}
						</button>
					</div>
				</div>

				<div class="flex flex-wrap items-center justify-start gap-2 border-t border-border pt-4">
					<button
						type="button"
						onclick={() => (showEditModal = false)}
						class={launcherButton({ variant: "primary", size: "lg" })}
					>
						{uiText("ui.039eb59231cce07c")}
					</button>
				</div>
			</div>
		</div>
	{/if}
</div>

<style>
	.appearance-studio {
		max-width: 1400px;
		margin-inline: auto;
	}
	.appearance-apply {
		background: rgb(var(--surface-card));
		border: 1px solid rgb(var(--border));
		border-radius: 16px;
		padding: 12px 16px;
	}
	.appearance-apply.has-pending {
		border-color: rgb(var(--brand-400) / 0.35);
	}
	.studio-state {
		background: rgb(var(--success) / 0.12);
		color: rgb(var(--success));
	}
	.has-pending .studio-state {
		background: rgb(var(--brand-500) / 0.15);
		color: rgb(var(--brand-400));
	}
	.studio-panel {
		border: 1px solid rgb(var(--border));
		border-radius: 16px;
		background: rgb(var(--surface-card));
		overflow: hidden;
	}
	.studio-pill {
		padding: 4px 10px;
		border-radius: 8px;
		border: 1px solid rgb(var(--brand-400) / 0.22);
		background: rgb(var(--brand-500) / 0.1);
		color: rgb(var(--brand-300));
		font-size: 11px;
		font-weight: 600;
	}
	.skin-preview-stage {
		isolation: isolate;
	}
	.skin-preview-stage::before {
		content: "";
		position: absolute;
		inset: 8% 4% 0;
		background: radial-gradient(ellipse 62% 52% at 50% 46%, rgb(var(--brand-500) / 0.13), transparent 70%);
		pointer-events: none;
	}
	.skin-preview-stage::after {
		content: "";
		position: absolute;
		left: 50%;
		bottom: 34px;
		width: 46%;
		height: 26px;
		translate: -50% 0;
		border-radius: 50%;
		background: radial-gradient(ellipse at center, rgb(0 0 0 / 0.42), transparent 70%);
		pointer-events: none;
	}
	.studio-toolbar {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: center;
		gap: 2px;
		max-width: 100%;
		padding: 4px;
		border-radius: 999px;
		border: 1px solid rgb(var(--fg) / 0.08);
		background: rgb(var(--surface-card) / 0.55);
	}
	.studio-tool-divider {
		width: 1px;
		height: 18px;
		margin-inline: 4px;
		background: rgb(var(--fg) / 0.1);
	}
	.studio-tool-btn {
		height: 32px;
		padding-inline: 10px;
		border-radius: 999px;
		font-size: 12px;
		font-weight: 600;
		color: rgb(var(--fg-muted));
		cursor: pointer;
		transition: background-color var(--motion-fast) var(--ease-standard), color var(--motion-fast) var(--ease-standard), transform var(--motion-fast) var(--ease-out);
	}
	.studio-tool-icon {
		display: grid;
		place-items: center;
		width: 32px;
		height: 32px;
		border-radius: 999px;
		color: rgb(var(--fg-muted));
		cursor: pointer;
		transition: background-color var(--motion-fast) var(--ease-standard), color var(--motion-fast) var(--ease-standard), transform var(--motion-fast) var(--ease-out);
	}
	.studio-tool-btn:focus-visible, .studio-tool-icon:focus-visible { outline: 2px solid rgb(var(--brand-action)); outline-offset: 2px; }
	.studio-tool-btn:hover, .studio-tool-icon:hover {
		color: rgb(var(--fg));
		background: rgb(var(--fg) / 0.07);
	}
	.studio-tool-btn:active, .studio-tool-icon:active {
		transform: scale(0.96);
	}
	.studio-tool-btn-active {
		background: rgb(var(--brand-500) / 0.16);
		color: rgb(var(--brand-300));
	}
	.studio-tool-btn-active:hover {
		background: rgb(var(--brand-500) / 0.22);
		color: rgb(var(--brand-300));
	}
	.studio-collection-heading {
		border-bottom: 1px solid rgb(var(--fg) / 0.08);
	}
	.studio-skin-grid {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(158px, 1fr));
		gap: 10px;
	}
	.studio-skin-card {
		background: rgb(var(--surface-raised));
		transition: border-color 160ms ease, translate 160ms ease;
	}
	.studio-skin-card[aria-pressed="true"] {
		background: rgb(var(--brand-500) / 0.1);
	}
	.studio-skin-card:hover {
		translate: 0 -2px;
	}
	.studio-skin-preview {
		background: rgb(var(--surface-card));
		border: 1px solid rgb(var(--border));
	}
	.studio-add-skin {
		background: rgb(var(--surface-raised));
	}
	.studio-add-skin:hover {
		background: rgb(var(--surface-hover));
	}
	.studio-visibility,
	.studio-demo {
		background: rgb(var(--surface-card));
	}
	:global(.no-ui-motion) .studio-skin-card,
	:global(.no-anim) .studio-skin-card {
		translate: none;
		transition: none;
	}
	@media (prefers-reduced-motion: reduce) {
		:global(html:not(.force-ui-motion)) .studio-skin-card {
			translate: none;
			transition: none;
		}
	}
	@media (max-width: 1023px) {
		.studio-preview {
			width: 100%;
		}
		.skin-preview-stage {
			height: 400px;
		}
	}
	@media (max-width: 639px) {
		.studio-skin-grid {
			grid-template-columns: repeat(2, minmax(0, 1fr));
		}
	}
</style>
