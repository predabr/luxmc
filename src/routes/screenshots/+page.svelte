<script lang="ts">
	import { translateUi as uiText, useTranslation } from "$lib/i18n/useTranslation.svelte";
	import { button as launcherButton } from "$lib/components/ui/button";
	import { quintOut } from "svelte/easing";
	import Heading from "$lib/components/ui/Heading.svelte";
	import Button from "$lib/components/ui/Button.svelte";
	import Modal from "$lib/components/ui/Modal.svelte";
	import {
		Camera,
		X,
		FolderOpen,
		RefreshCw,
		Copy,
		Trash2,
		ZoomIn,
		ZoomOut,
		Search,
		Share2,
		ImagePlus,
		Loader2
	} from "lucide-svelte";
	import { fade } from "svelte/transition";
	import { convertFileSrc } from "@tauri-apps/api/core";
	import { profiles } from "$lib/stores/profiles.svelte";
	import { instancesScreenshots, screenshotDelete, screenshotsOpenFolder, profilesUpdate } from "$lib/api";
	import { toast } from "$lib/stores/toasts.svelte";
	import Panzoom, { type PanzoomObject } from "@panzoom/panzoom";

	type ScreenshotItem = {
		name: string;
		path: string;
		modified: string;
		dataUrl?: string | null;
		thumbPath?: string | null;
	};

	const { t } = useTranslation();

	let screenshots = $state<ScreenshotItem[]>([]);
	let loading = $state(false);
	let selectedInstanceId = $state<string>(profiles.active?.id ?? profiles.list[0]?.id ?? "");
	let searchQuery = $state("");
	let selectedImage = $state<ScreenshotItem | null>(null);
	let screenshotToDelete = $state<{ name: string; path: string } | null>(null);
	let showDeleteConfirm = $state(false);
	let deleting = $state(false);
	let settingIconPath = $state<string | null>(null);

	$effect(() => {
		if (!selectedInstanceId && (profiles.active?.id || profiles.list[0]?.id)) {
			selectedInstanceId = profiles.active?.id ?? profiles.list[0]?.id ?? "";
		}
	});

	const activeProfile = $derived(
		profiles.list.find((p) => p.id === selectedInstanceId) ?? profiles.active ?? null
	);

	const filteredScreenshots = $derived(
		searchQuery.trim()
			? screenshots.filter((s) => s.name.toLowerCase().includes(searchQuery.trim().toLowerCase()))
			: screenshots
	);

	async function loadScreenshots() {
		if (!activeProfile) return;
		loading = true;
		try {
			screenshots = await instancesScreenshots(activeProfile.id);
		} catch (e) {
			screenshots = [];
			toast(t("screenshots.loadFailed", { error: String(e) }), "error");
		} finally {
			loading = false;
		}
	}

	$effect(() => {
		if (activeProfile) {
			void loadScreenshots();
		} else {
			screenshots = [];
		}
	});

	async function handleOpenFolder() {
		if (!activeProfile) return;
		try {
			await screenshotsOpenFolder(activeProfile.id);
		} catch (e) {
			toast(t("screenshots.openFolderFailed", { error: String(e) }), "error");
		}
	}

	let imgElement = $state<HTMLImageElement | null>(null);
	let panzoomInstance: PanzoomObject | null = null;
	let zoomScale = $state(1);

	$effect(() => {
		if (selectedImage && imgElement) {
			panzoomInstance = Panzoom(imgElement, {
				maxScale: 5,
				minScale: 0.5,
				contain: "outside"
			});

			const parent = imgElement.parentElement;
			const onWheel = (e: WheelEvent) => {
				if (panzoomInstance) {
					e.preventDefault();
					panzoomInstance.zoomWithWheel(e);
					zoomScale = panzoomInstance.getScale();
				}
			};
			parent?.addEventListener("wheel", onWheel, { passive: false });

			return () => {
				parent?.removeEventListener("wheel", onWheel);
				panzoomInstance?.destroy();
				panzoomInstance = null;
			};
		}
	});

	function zoomIn() {
		if (panzoomInstance) {
			panzoomInstance.zoomIn();
			zoomScale = panzoomInstance.getScale();
		}
	}

	function zoomOut() {
		if (panzoomInstance) {
			panzoomInstance.zoomOut();
			zoomScale = panzoomInstance.getScale();
		}
	}

	function resetZoom() {
		if (panzoomInstance) {
			panzoomInstance.reset();
			zoomScale = 1;
		}
	}

	$effect(() => {
		if (!selectedImage) return;
		function onKey(e: KeyboardEvent) {
			if (!selectedImage) return;
			if (e.key === "Escape") {
				selectedImage = null;
			} else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "c") {
				e.preventDefault();
				void copyImage(selectedImage);
			} else if (e.key === "+" || e.key === "=") {
				zoomIn();
			} else if (e.key === "-") {
				zoomOut();
			} else if (e.key === "ArrowRight" || e.key === "ArrowLeft") {
				const idx = filteredScreenshots.findIndex((item) => item.path === selectedImage?.path);
				if (idx !== -1 && filteredScreenshots.length > 1) {
					const delta = e.key === "ArrowRight" ? 1 : -1;
					const nextIdx = (idx + delta + filteredScreenshots.length) % filteredScreenshots.length;
					selectedImage = filteredScreenshots[nextIdx];
					zoomScale = 1;
				}
			}
		}
		window.addEventListener("keydown", onKey);
		return () => window.removeEventListener("keydown", onKey);
	});

	async function renderSquareIconDataUrl(screenshot: ScreenshotItem): Promise<string> {
		const sourceUrl = screenshot.dataUrl || convertFileSrc(screenshot.path);
		const response = await fetch(sourceUrl);
		if (!response.ok) throw new Error(t("screenshots.readFailed"));
		const blob = await response.blob();
		const objectUrl = URL.createObjectURL(blob);
		try {
			const img = await new Promise<HTMLImageElement>((resolve, reject) => {
				const el = new Image();
				el.onload = () => resolve(el);
				el.onerror = () => reject(new Error(t("screenshots.invalidImage")));
				el.src = objectUrl;
			});
			const size = 256;
			const canvas = document.createElement("canvas");
			canvas.width = size;
			canvas.height = size;
			const ctx = canvas.getContext("2d");
			if (!ctx) throw new Error(t("screenshots.canvasUnavailable"));
			const width = img.naturalWidth || img.width;
			const height = img.naturalHeight || img.height;
			const minDim = Math.min(width, height);
			const sx = Math.max(0, Math.floor((width - minDim) / 2));
			const sy = Math.max(0, Math.floor((height - minDim) / 2));
			ctx.imageSmoothingEnabled = true;
			ctx.imageSmoothingQuality = "high";
			ctx.drawImage(img, sx, sy, minDim, minDim, 0, 0, size, size);
			const webp = canvas.toDataURL("image/webp", 0.9);
			return webp.startsWith("data:image/webp") ? webp : canvas.toDataURL("image/png");
		} finally {
			URL.revokeObjectURL(objectUrl);
		}
	}

	async function useAsInstanceIcon(screenshot: ScreenshotItem) {
		if (!activeProfile) {
			toast(t("screenshots.selectInstanceFirst"), "error");
			return;
		}
		if (settingIconPath) return;
		settingIconPath = screenshot.path;
		try {
			let iconValue: string;
			try {
				iconValue = await renderSquareIconDataUrl(screenshot);
			} catch {
				iconValue = screenshot.dataUrl || screenshot.path;
			}
			await profilesUpdate({
				id: activeProfile.id,
				icon: iconValue
			});
			profiles.update(activeProfile.id, { icon: iconValue });
			toast(t("screenshots.iconUpdated", { name: activeProfile.name }), "success");
		} catch (e) {
			toast(t("screenshots.iconUpdateFailed", { error: String(e) }), "error");
		} finally {
			settingIconPath = null;
		}
	}

	async function blobToPng(blob: Blob): Promise<Blob> {
		if (blob.type === "image/png") return blob;
		const url = URL.createObjectURL(blob);
		try {
			const img = await new Promise<HTMLImageElement>((resolve, reject) => {
				const el = new Image();
				el.onload = () => resolve(el);
				el.onerror = () => reject(new Error("Falha ao decodificar imagem"));
				el.src = url;
			});
			const canvas = document.createElement("canvas");
			canvas.width = img.naturalWidth || img.width;
			canvas.height = img.naturalHeight || img.height;
			const ctx = canvas.getContext("2d");
			if (!ctx) throw new Error("Canvas indisponível");
			ctx.drawImage(img, 0, 0);
			return await new Promise<Blob>((resolve, reject) => {
				canvas.toBlob((out) => (out ? resolve(out) : reject(new Error("Falha ao converter PNG"))), "image/png");
			});
		} finally {
			URL.revokeObjectURL(url);
		}
	}

	async function copyImage(screenshot: { name: string; path: string }) {
		try {
			const res = await fetch(convertFileSrc(screenshot.path));
			const blob = await res.blob();
			const pngBlob = await blobToPng(blob);
			await navigator.clipboard.write([new ClipboardItem({ "image/png": pngBlob })]);
			toast(t("screenshots.copiedPasteHint"), "success");
		} catch (e) {
			try {
				await navigator.clipboard.writeText(screenshot.path);
				toast("Caminho da captura copiado para a área de transferência.", "info");
			} catch {
				toast(t("screenshots.copyFailed", { error: String(e) }), "error");
			}
		}
	}

	function exportImage(screenshot: { name: string; path: string }) {
		const a = document.createElement("a");
		a.href = convertFileSrc(screenshot.path);
		a.download = screenshot.name;
		document.body.appendChild(a);
		a.click();
		document.body.removeChild(a);
	}

	function confirmDelete(s: ScreenshotItem) {
		screenshotToDelete = s;
		showDeleteConfirm = true;
	}

	async function deleteImage() {
		if (!screenshotToDelete || !activeProfile) return;
		deleting = true;
		try {
			const targetPath = screenshotToDelete.path;
			await screenshotDelete(targetPath);
			screenshots = screenshots.filter((s) => s.path !== targetPath);
			if (selectedImage?.path === targetPath) {
				selectedImage = null;
			}
			showDeleteConfirm = false;
			screenshotToDelete = null;
		} catch (e) {
			toast(t("screenshots.deleteFailed", { error: String(e) }), "error");
		} finally {
			deleting = false;
		}
	}

	function copyToClipboard(path: string) {
		navigator.clipboard
			.writeText(path)
			.then(() => {
				toast(t("screenshots.pathCopied"), "success");
			})
			.catch((e) => {
				toast(uiText("ui.286d85cb232b3956") + String(e), "error");
			});
	}
</script>

<div class="flex h-full flex-col gap-5">
	<!-- Clean Modrinth-inspired Toolbar Header -->
	<div class="product-header flex flex-wrap items-center justify-between gap-4 rounded-2xl border border-fg/[0.08] bg-bg-elevated p-4">
		<div class="flex items-center gap-3 min-w-0">
			<div class="grid h-10 w-10 shrink-0 place-items-center rounded-xl border border-brand-500/25 bg-brand-500/15 text-brand-400">
				<Camera class="h-5 w-5" />
			</div>
			<div class="min-w-0">
				<div class="flex items-center gap-2">
					<Heading>{t("screenshots.title")}</Heading>
					{#if activeProfile && !loading}
						<span class="rounded-md border border-fg/[0.08] bg-bg-subtle px-2 py-0.5 font-mono text-[11px] font-semibold text-fg-muted">
							{filteredScreenshots.length}
						</span>
					{/if}
				</div>
				<p class="text-xs text-fg-muted truncate">{t("screenshots.subtitle")}</p>
			</div>
		</div>

		<div class="flex flex-wrap items-center gap-2">
			{#if profiles.list.length > 0}
				<select
					bind:value={selectedInstanceId}
					aria-label={t("screenshots.filterByInstance")}
					class="h-9 max-w-[220px] cursor-pointer rounded-xl border border-fg/[0.1] bg-bg-subtle px-3 text-xs font-semibold text-fg outline-none transition-colors focus:border-brand-400/60"
				>
					{#each profiles.list as p (p.id)}
						<option value={p.id} class="bg-bg-elevated text-fg">{p.name} ({p.mcVersion})</option>
					{/each}
				</select>
			{/if}

			<div class="relative">
				<Search class="pointer-events-none absolute left-3 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-fg-subtle" />
				<input
					type="search"
					bind:value={searchQuery}
					placeholder={t("screenshots.searchPlaceholder")}
					aria-label={t("screenshots.searchLabel")}
					class="h-9 w-48 rounded-xl border border-fg/[0.1] bg-bg-subtle pl-8 pr-7 text-xs text-fg outline-none placeholder:text-fg-subtle transition-colors focus:border-brand-400/60"
				/>
				{#if searchQuery}
					<button
						type="button"
						aria-label={t("screenshots.clearSearch")}
						onclick={() => (searchQuery = "")}
						class="absolute right-2 top-1/2 -translate-y-1/2 grid h-5 w-5 cursor-pointer place-items-center rounded-md text-fg-subtle transition-colors hover:bg-fg/[0.08] hover:text-fg"
					>
						<X class="h-3 w-3" />
					</button>
				{/if}
			</div>

			<Button variant="secondary" onclick={loadScreenshots} disabled={loading || !activeProfile}>
				<RefreshCw class="h-4 w-4 {loading ? 'animate-spin' : ''}" />
				<span class="hidden sm:inline">{t("screenshots.refreshBtn")}</span>
			</Button>
			<Button variant="solid" onclick={handleOpenFolder} disabled={!activeProfile}>
				<FolderOpen class="h-4 w-4" />
				<span class="hidden sm:inline">{t("screenshots.openFolderBtn")}</span>
			</Button>
		</div>
	</div>

	{#if !activeProfile}
		<div class="flex flex-col items-center justify-center rounded-2xl border border-fg/[0.08] bg-bg-elevated px-6 py-20 text-center">
			<div class="mb-4 grid h-14 w-14 place-items-center rounded-2xl border border-brand-500/20 bg-brand-500/10 text-brand-400">
				<Camera class="h-7 w-7" />
			</div>
			<h3 class="mb-1.5 text-base font-bold text-fg">{t("screenshots.noInstanceSelected")}</h3>
			<p class="max-w-md text-xs leading-relaxed text-fg-muted">{t("screenshots.selectInstanceHint")}</p>
		</div>
	{:else if loading && screenshots.length === 0}
		<div class="grid grid-cols-2 gap-4 md:grid-cols-3 lg:grid-cols-4">
			{#each Array(8) as _, idx (idx)}
				<div class="aspect-video w-full animate-pulse rounded-xl border border-fg/[0.08] bg-bg-elevated"></div>
			{/each}
		</div>
	{:else if filteredScreenshots.length === 0}
		<div class="flex flex-col items-center justify-center rounded-2xl border border-fg/[0.08] bg-bg-elevated px-6 py-20 text-center">
			<div class="mb-4 grid h-14 w-14 place-items-center rounded-2xl border border-fg/[0.08] bg-bg-subtle text-fg-subtle">
				<Camera class="h-7 w-7" />
			</div>
			{#if searchQuery.trim()}
				<h3 class="mb-1.5 text-base font-bold text-fg">{t("screenshots.noSearchResults", { query: searchQuery.trim() })}</h3>
				<p class="mb-4 max-w-md text-xs leading-relaxed text-fg-muted">
					{t("screenshots.noSearchResultsHint", { count: screenshots.length, instance: activeProfile.name })}
				</p>
				<Button variant="secondary" onclick={() => (searchQuery = "")}>{t("screenshots.clearSearch")}</Button>
			{:else}
				<h3 class="mb-1.5 text-base font-bold text-fg">{t("screenshots.noScreenshotsFound")}</h3>
				<p class="mb-4 max-w-md text-xs leading-relaxed text-fg-muted">{t("screenshots.takeSomeHint")}</p>
				<Button variant="secondary" onclick={handleOpenFolder}>
					<FolderOpen class="h-4 w-4" />
					<span>{t("screenshots.openFolderBtn")}</span>
				</Button>
			{/if}
		</div>
	{:else}
		<div class="grid grid-cols-2 gap-4 md:grid-cols-3 lg:grid-cols-4">
			{#each filteredScreenshots as s (s.path)}
				{@const isSettingIcon = settingIconPath === s.path}
				<div
					role="button"
					tabindex="0"
					style="content-visibility: auto; contain-intrinsic-size: 240px 150px;"
					class="group relative aspect-video overflow-hidden rounded-xl border border-fg/[0.08] bg-bg-elevated cursor-zoom-in transition-[border-color,transform] duration-200 hover:border-brand-400/50"
					onclick={() => {
						selectedImage = s;
						zoomScale = 1;
					}}
					onkeydown={(e) => {
						if (e.key === "Enter" || e.key === " ") {
							e.preventDefault();
							selectedImage = s;
							zoomScale = 1;
						}
					}}
				>
					<img
						decoding="async"
						src={s.thumbPath ? convertFileSrc(s.thumbPath) : s.dataUrl || convertFileSrc(s.path)}
						alt={s.name}
						class="h-full w-full object-cover transition-transform duration-200 ease-out group-hover:scale-[1.04]"
						loading="lazy"
					/>
					<div class="pointer-events-none absolute inset-0 flex flex-col justify-end bg-gradient-to-t from-bg/90 via-bg/25 to-transparent p-3 opacity-0 transition-opacity duration-150 group-hover:opacity-100 group-focus-within:opacity-100">
						<p class="truncate text-xs font-semibold text-fg">{s.name}</p>
						<p class="text-[10.5px] font-medium text-brand-400">{new Date(s.modified).toLocaleString()}</p>
					</div>
					<div class="absolute right-2 top-2 flex items-center gap-1 opacity-0 transition-opacity duration-150 group-hover:opacity-100 group-focus-within:opacity-100">
						<button
							type="button"
							title={t("screenshots.useAsIconOf", { name: activeProfile.name })}
							aria-label={t("screenshots.useFileAsIcon", { file: s.name })}
							disabled={Boolean(settingIconPath)}
							class={launcherButton({ variant: "primary", size: "iconSm", class: "disabled:opacity-60" })}
							onclick={(e) => {
								e.stopPropagation();
								void useAsInstanceIcon(s);
							}}
						>
							{#if isSettingIcon}
								<Loader2 class="h-3.5 w-3.5 animate-spin" />
							{:else}
								<ImagePlus class="h-3.5 w-3.5" />
							{/if}
						</button>
						<button
							type="button"
							title={t("screenshots.copyToClipboard")}
							aria-label={t("screenshots.copyFile", { file: s.name })}
							class={launcherButton({ variant: "secondary", size: "iconSm" })}
							onclick={(e) => {
								e.stopPropagation();
								void copyImage(s);
							}}
						>
							<Copy class="h-3.5 w-3.5" />
						</button>
						<button
							type="button"
							title={t("screenshots.saveExport")}
							aria-label={t("screenshots.exportFile", { file: s.name })}
							class={launcherButton({ variant: "secondary", size: "iconSm" })}
							onclick={(e) => {
								e.stopPropagation();
								exportImage(s);
							}}
						>
							<Share2 class="h-3.5 w-3.5" />
						</button>
						<button
							type="button"
							title={t("screenshots.deleteBtn")}
							aria-label={t("screenshots.deleteFile", { file: s.name })}
							class={launcherButton({ variant: "danger", size: "iconSm" })}
							onclick={(e) => {
								e.stopPropagation();
								confirmDelete(s);
							}}
						>
							<Trash2 class="h-3.5 w-3.5" />
						</button>
					</div>
				</div>
			{/each}
		</div>
	{/if}
</div>

{#if selectedImage}
	{@const isSettingLightboxIcon = settingIconPath === selectedImage.path}
	<!-- svelte-ignore a11y_click_events_have_key_events -->
	<!-- svelte-ignore a11y_no_static_element_interactions -->
	<div
		class="fixed inset-0 z-[100] flex select-none flex-col items-center justify-center bg-bg/95 p-4"
		onclick={() => (selectedImage = null)}
		transition:fade={{ easing: quintOut, duration: 180 }}
	>
		<div class="absolute left-6 right-6 top-5 z-10 flex items-center justify-between gap-4" onclick={(e) => e.stopPropagation()}>
			<div class="min-w-0">
				<span class="block max-w-md truncate text-xs font-bold text-fg">{selectedImage.name}</span>
				<span class="block text-[10.5px] text-fg-muted">{new Date(selectedImage.modified).toLocaleString()}</span>
			</div>
			<div class="flex items-center gap-2 shrink-0">
				<div class="flex items-center gap-1 rounded-xl border border-fg/[0.1] bg-bg-elevated px-1.5 py-1">
					<button
						type="button"
						class={launcherButton({ variant: "ghost", size: "iconSm" })}
						onclick={zoomOut}
						title={uiText("ui.f433fd692956a9ac")}
					>
						<ZoomOut class="h-3.5 w-3.5" />
					</button>
					<button
						type="button"
						class={launcherButton({ variant: "ghost", size: "sm", class: "font-mono text-[11px] h-7 px-2" })}
						onclick={resetZoom}
						title={uiText("ui.b3c135b66a00b0ef")}
					>
						{Math.round(zoomScale * 100)}%
					</button>
					<button
						type="button"
						class={launcherButton({ variant: "ghost", size: "iconSm" })}
						onclick={zoomIn}
						title={uiText("ui.dbdc887294502696")}
					>
						<ZoomIn class="h-3.5 w-3.5" />
					</button>
				</div>
				<button
					type="button"
					aria-label={uiText("ui.7c707f5c2dbe4f0d")}
					class={launcherButton({ variant: "secondary", size: "icon" })}
					onclick={() => (selectedImage = null)}
				>
					<X class="h-4 w-4" />
				</button>
			</div>
		</div>

		<div class="flex w-full flex-1 cursor-default items-center justify-center overflow-hidden p-6" onclick={(e) => e.stopPropagation()}>
			<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
			<img
				loading="lazy"
				decoding="async"
				bind:this={imgElement}
				src={selectedImage.dataUrl || convertFileSrc(selectedImage.path)}
				alt={selectedImage.name}
				class="max-h-[75vh] max-w-full cursor-grab select-none rounded-xl border border-fg/[0.1] object-contain active:cursor-grabbing"
				onclick={(e) => e.stopPropagation()}
			/>
		</div>

		<div
			class="absolute bottom-5 z-10 flex flex-wrap items-center justify-center gap-2 rounded-2xl border border-fg/[0.1] bg-bg-elevated px-3 py-2"
			onclick={(e) => e.stopPropagation()}
		>
			<button
				type="button"
				disabled={Boolean(settingIconPath) || !activeProfile}
				class={launcherButton({ variant: "primary", size: "sm", class: "flex items-center gap-1.5 disabled:opacity-60" })}
				onclick={() => void useAsInstanceIcon(selectedImage!)}
			>
				{#if isSettingLightboxIcon}
					<Loader2 class="h-3.5 w-3.5 animate-spin" />
					<span>{t("screenshots.applying")}</span>
				{:else}
					<ImagePlus class="h-3.5 w-3.5" />
					<span>{t("screenshots.useAsIcon")}</span>
				{/if}
			</button>
			<button
				type="button"
				class={launcherButton({ variant: "secondary", size: "sm", class: "flex items-center gap-1.5" })}
				onclick={() => void copyImage(selectedImage!)}
			>
				<Copy class="h-3.5 w-3.5" />
				<span>{uiText("ui.fcfa0a511cf841dd")}</span>
			</button>
			<button
				type="button"
				class={launcherButton({ variant: "secondary", size: "sm", class: "flex items-center gap-1.5" })}
				onclick={() => exportImage(selectedImage!)}
			>
				<Share2 class="h-3.5 w-3.5" />
				<span>{t("screenshots.exportPng")}</span>
			</button>
			<button
				type="button"
				class={launcherButton({ variant: "secondary", size: "sm", class: "flex items-center gap-1.5" })}
				onclick={() => copyToClipboard(selectedImage!.path)}
			>
				<Copy class="h-3.5 w-3.5" />
				<span>{uiText("ui.1c031de96f1a554d")}</span>
			</button>
			<button
				type="button"
				class={launcherButton({ variant: "danger", size: "sm", class: "flex items-center gap-1.5" })}
				onclick={() => confirmDelete(selectedImage!)}
			>
				<Trash2 class="h-3.5 w-3.5" />
				<span>{t("screenshots.deleteBtn")}</span>
			</button>
		</div>
	</div>
{/if}

<Modal isOpen={showDeleteConfirm} onClose={() => (showDeleteConfirm = false)} title={t("screenshots.deleteTitle")}>
	<div class="py-4">
		<p class="text-fg">
			{t("screenshots.deleteConfirmText")} <strong class="text-brand-300">{screenshotToDelete?.name}</strong>?
		</p>
		<p class="mt-2 text-sm text-fg-subtle">{t("screenshots.deleteIrreversible")}</p>
	</div>
	<div class="mt-6 flex justify-end gap-3">
		<Button variant="ghost" onclick={() => (showDeleteConfirm = false)}>{t("app.cancel")}</Button>
		<Button variant="danger" onclick={deleteImage} loading={deleting}>
			{t("screenshots.deleteBtn")}
		</Button>
	</div>
</Modal>
