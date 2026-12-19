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
	import type { PanzoomObject } from "@panzoom/panzoom";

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
			const img = imgElement;
			const parent = img.parentElement;
			let cancelled = false;
			const onWheel = (e: WheelEvent) => {
				if (panzoomInstance) {
					e.preventDefault();
					panzoomInstance.zoomWithWheel(e);
					zoomScale = panzoomInstance.getScale();
				}
			};
			parent?.addEventListener("wheel", onWheel, { passive: false });
			void import("@panzoom/panzoom")
				.then(({ default: Panzoom }) => {
					if (cancelled) return;
					panzoomInstance = Panzoom(img, {
						maxScale: 5,
						minScale: 0.5,
						contain: "outside"
					});
				})
				.catch(() => {});
			return () => {
				cancelled = true;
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
				el.onerror = () => reject(new Error(t("screenshots.decodeFailed")));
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
				toast(t("screenshots.pathCopied"), "info");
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

<div class="lux-page-enter flex h-full flex-col gap-5 text-left">
	<div data-solid-surface class="product-header flex flex-wrap items-center justify-between gap-4 rounded-2xl border border-border bg-surface-card p-5 shadow-soft">
		<div class="flex items-center gap-3 min-w-0">
			<div class="grid h-12 w-12 shrink-0 place-items-center rounded-xl border border-brand-500/30 bg-brand-500/15 text-brand-400">
				<Camera class="h-6 w-6" />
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
					data-solid-surface class="h-[42px] max-w-[240px] cursor-pointer rounded-[11px] border border-border bg-surface-input px-3.5 text-left text-sm font-semibold text-fg outline-none transition-colors hover:border-border-strong focus:border-brand-400 focus-visible:ring-2 focus-visible:ring-brand-400/70"
				>
					{#each profiles.list as p (p.id)}
						<option value={p.id} class="bg-bg-elevated text-fg">{p.name} ({p.mcVersion})</option>
					{/each}
				</select>
			{/if}

			<div class="relative">
				<Search class="pointer-events-none absolute left-3.5 top-1/2 h-5 w-5 -translate-y-1/2 text-fg-subtle" />
				<input
					type="search"
					bind:value={searchQuery}
					placeholder={t("screenshots.searchPlaceholder")}
					aria-label={t("screenshots.searchLabel")}
					data-solid-surface class="h-[42px] w-56 rounded-[11px] border border-border bg-surface-input pl-11 pr-11 text-left text-sm text-fg outline-none placeholder:text-fg-subtle transition-colors hover:border-border-strong focus:border-brand-400 focus-visible:ring-2 focus-visible:ring-brand-400/70"
				/>
				{#if searchQuery}
					<button
						type="button"
						aria-label={t("screenshots.clearSearch")}
						onclick={() => (searchQuery = "")}
						class="lux-press absolute right-1 top-1/2 grid h-9 w-9 -translate-y-1/2 cursor-pointer place-items-center rounded-[10px] text-fg-subtle transition-colors hover:bg-surface-hover hover:text-fg focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70"
					>
						<X class="h-5 w-5" />
					</button>
				{/if}
			</div>

			<Button variant="secondary" size="md" onclick={loadScreenshots} disabled={loading || !activeProfile}>
				<RefreshCw class="h-5 w-5 shrink-0 {loading ? 'animate-spin' : ''}" />
				<span class="hidden sm:inline">{t("screenshots.refreshBtn")}</span>
			</Button>
			<Button variant="solid" size="lg" onclick={handleOpenFolder} disabled={!activeProfile}>
				<FolderOpen class="h-5 w-5 shrink-0" />
				<span class="hidden sm:inline">{t("screenshots.openFolderBtn")}</span>
			</Button>
		</div>
	</div>

	{#if !activeProfile}
		<div role="status" data-solid-surface class="flex flex-col items-start justify-center rounded-2xl border border-dashed border-border bg-surface-card px-6 py-14 text-left shadow-soft">
			<div class="mb-4 grid h-14 w-14 place-items-center rounded-2xl border border-brand-500/20 bg-brand-500/10 text-brand-400">
				<Camera class="h-7 w-7" />
			</div>
			<h3 class="mb-1.5 text-base font-bold text-fg">{t("screenshots.noInstanceSelected")}</h3>
			<p class="max-w-md text-xs leading-relaxed text-fg-muted">{t("screenshots.selectInstanceHint")}</p>
		</div>
	{:else if loading && screenshots.length === 0}
		<div class="grid grid-cols-2 gap-4 md:grid-cols-3 lg:grid-cols-4" role="status" aria-label={t("common.loading")}>
			{#each Array(8) as _, idx (idx)}
				<div class="lux-skeleton-surface aspect-video w-full rounded-2xl border border-border"></div>
			{/each}
		</div>
	{:else if filteredScreenshots.length === 0}
		<div role="status" data-solid-surface class="flex flex-col items-start justify-center rounded-2xl border border-dashed border-border bg-surface-card px-6 py-14 text-left shadow-soft">
			<div class="mb-4 grid h-14 w-14 place-items-center rounded-2xl border border-fg/[0.08] bg-bg-subtle text-fg-subtle">
				<Camera class="h-7 w-7" />
			</div>
			{#if searchQuery.trim()}
				<h3 class="mb-1.5 text-base font-bold text-fg">{t("screenshots.noSearchResults", { query: searchQuery.trim() })}</h3>
				<p class="mb-4 max-w-md text-xs leading-relaxed text-fg-muted">
					{t("screenshots.noSearchResultsHint", { count: screenshots.length, instance: activeProfile.name })}
				</p>
				<Button variant="secondary" size="md" onclick={() => (searchQuery = "")}>{t("screenshots.clearSearch")}</Button>
			{:else}
				<h3 class="mb-1.5 text-base font-bold text-fg">{t("screenshots.noScreenshotsFound")}</h3>
				<p class="mb-4 max-w-md text-xs leading-relaxed text-fg-muted">{t("screenshots.takeSomeHint")}</p>
				<Button variant="secondary" size="md" onclick={handleOpenFolder}>
					<FolderOpen class="h-5 w-5 shrink-0" />
					<span>{t("screenshots.openFolderBtn")}</span>
				</Button>
			{/if}
		</div>
	{:else}
		<div class="lux-list-stagger grid grid-cols-2 gap-4 md:grid-cols-3 lg:grid-cols-4">
			{#each filteredScreenshots as s (s.path)}
				{@const isSettingIcon = settingIconPath === s.path}
				<div
					role="button"
					tabindex="0"
					style="content-visibility: auto; contain-intrinsic-size: 240px 150px;"
					data-solid-surface class="lux-card-interactive group flex cursor-zoom-in flex-col gap-3 rounded-2xl border border-border bg-surface-card p-3 text-left shadow-soft focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70"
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
					<span data-solid-surface class="block aspect-video w-full overflow-hidden rounded-xl border border-border bg-surface-raised">
						<img
							decoding="async"
							src={s.thumbPath ? convertFileSrc(s.thumbPath) : s.dataUrl || convertFileSrc(s.path)}
							alt={s.name}
							class="h-full w-full object-cover"
							loading="lazy"
						/>
					</span>
					<span class="block min-w-0 px-1 text-left">
						<span class="block truncate text-sm font-semibold text-fg" title={s.name}>{s.name}</span>
						<span class="mt-0.5 block text-xs font-medium text-fg-muted">{new Date(s.modified).toLocaleString()}</span>
					</span>
					<div class="flex flex-wrap items-center justify-start gap-2 px-1 pb-1">
						<button
							type="button"
							title={t("screenshots.useAsIconOf", { name: activeProfile.name })}
							aria-label={t("screenshots.useFileAsIcon", { file: s.name })}
							disabled={Boolean(settingIconPath)}
							class={launcherButton({ variant: "primary", size: "icon" })}
							onclick={(e) => {
								e.stopPropagation();
								void useAsInstanceIcon(s);
							}}
						>
							{#if isSettingIcon}
								<Loader2 class="h-5 w-5 shrink-0 animate-spin" />
							{:else}
								<ImagePlus class="h-5 w-5 shrink-0" />
							{/if}
						</button>
						<button
							type="button"
							title={t("screenshots.copyToClipboard")}
							aria-label={t("screenshots.copyFile", { file: s.name })}
							class={launcherButton({ variant: "secondary", size: "icon" })}
							onclick={(e) => {
								e.stopPropagation();
								void copyImage(s);
							}}
						>
							<Copy class="h-5 w-5 shrink-0" />
						</button>
						<button
							type="button"
							title={t("screenshots.saveExport")}
							aria-label={t("screenshots.exportFile", { file: s.name })}
							class={launcherButton({ variant: "secondary", size: "icon" })}
							onclick={(e) => {
								e.stopPropagation();
								exportImage(s);
							}}
						>
							<Share2 class="h-5 w-5 shrink-0" />
						</button>
						<button
							type="button"
							title={t("screenshots.deleteBtn")}
							aria-label={t("screenshots.deleteFile", { file: s.name })}
							class={launcherButton({ variant: "danger", size: "icon" })}
							onclick={(e) => {
								e.stopPropagation();
								confirmDelete(s);
							}}
						>
							<Trash2 class="h-5 w-5 shrink-0" />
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
		role="dialog" aria-modal="true" tabindex="-1" aria-label={selectedImage.name} class="lux-backdrop-enter fixed inset-0 z-[100] flex select-none flex-col gap-4 bg-surface-content p-4 text-left sm:p-6"
		onclick={() => (selectedImage = null)}
		transition:fade={{ easing: quintOut, duration: 180 }}
	>
		<div data-solid-surface class="flex flex-wrap items-center justify-between gap-4 rounded-2xl border border-border bg-surface-card px-5 py-4 shadow-soft" onclick={(e) => e.stopPropagation()}>
			<div class="min-w-0">
				<span class="block max-w-md truncate text-left text-sm font-semibold text-fg" title={selectedImage.name}>{selectedImage.name}</span>
				<span class="mt-0.5 block text-left text-xs text-fg-muted">{new Date(selectedImage.modified).toLocaleString()}</span>
			</div>
			<div class="flex items-center gap-2 shrink-0">
				<div data-solid-surface class="flex items-center gap-1 rounded-xl border border-border bg-surface-raised p-1">
					<button
						type="button"
						class={launcherButton({ variant: "ghost", size: "icon" })}
						onclick={zoomOut}
						title={uiText("ui.f433fd692956a9ac")}
					>
						<ZoomOut class="h-5 w-5 shrink-0" />
					</button>
					<button
						type="button"
						class={launcherButton({ variant: "ghost", size: "md", class: "font-mono tabular-nums" })}
						onclick={resetZoom}
						title={uiText("ui.b3c135b66a00b0ef")}
					>
						{Math.round(zoomScale * 100)}%
					</button>
					<button
						type="button"
						class={launcherButton({ variant: "ghost", size: "icon" })}
						onclick={zoomIn}
						title={uiText("ui.dbdc887294502696")}
					>
						<ZoomIn class="h-5 w-5 shrink-0" />
					</button>
				</div>
				<button
					type="button"
					aria-label={uiText("ui.7c707f5c2dbe4f0d")}
					class={launcherButton({ variant: "secondary", size: "icon" })}
					onclick={() => (selectedImage = null)}
				>
					<X class="h-5 w-5 shrink-0" />
				</button>
			</div>
		</div>

		<div data-solid-surface class="lux-modal-enter flex w-full min-h-0 flex-1 cursor-default items-center justify-center overflow-hidden rounded-2xl border border-border bg-surface-card p-4 shadow-soft" onclick={(e) => e.stopPropagation()}>
			<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
			<img
				loading="lazy"
				decoding="async"
				bind:this={imgElement}
				src={selectedImage.dataUrl || convertFileSrc(selectedImage.path)}
				alt={selectedImage.name}
				class="max-h-full max-w-full cursor-grab select-none rounded-xl border border-border object-contain active:cursor-grabbing"
				onclick={(e) => e.stopPropagation()}
			/>
		</div>

		<div
			data-solid-surface class="flex flex-wrap items-center justify-start gap-2 rounded-2xl border border-border bg-surface-card px-4 py-3 shadow-soft"
			onclick={(e) => e.stopPropagation()}
		>
			<button
				type="button"
				disabled={Boolean(settingIconPath) || !activeProfile}
				class={launcherButton({ variant: "primary", size: "lg" })}
				onclick={() => void useAsInstanceIcon(selectedImage!)}
			>
				{#if isSettingLightboxIcon}
					<Loader2 class="h-5 w-5 shrink-0 animate-spin" />
					<span>{t("screenshots.applying")}</span>
				{:else}
					<ImagePlus class="h-5 w-5 shrink-0" />
					<span>{t("screenshots.useAsIcon")}</span>
				{/if}
			</button>
			<button
				type="button"
				class={launcherButton({ variant: "secondary", size: "md" })}
				onclick={() => void copyImage(selectedImage!)}
			>
				<Copy class="h-5 w-5 shrink-0" />
				<span>{uiText("ui.fcfa0a511cf841dd")}</span>
			</button>
			<button
				type="button"
				class={launcherButton({ variant: "secondary", size: "md" })}
				onclick={() => exportImage(selectedImage!)}
			>
				<Share2 class="h-5 w-5 shrink-0" />
				<span>{t("screenshots.exportPng")}</span>
			</button>
			<button
				type="button"
				class={launcherButton({ variant: "secondary", size: "md" })}
				onclick={() => copyToClipboard(selectedImage!.path)}
			>
				<Copy class="h-5 w-5 shrink-0" />
				<span>{uiText("ui.1c031de96f1a554d")}</span>
			</button>
			<button
				type="button"
				class={launcherButton({ variant: "danger", size: "md" })}
				onclick={() => confirmDelete(selectedImage!)}
			>
				<Trash2 class="h-5 w-5 shrink-0" />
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
	<div class="mt-6 flex flex-wrap justify-start gap-3">
		<Button variant="ghost" size="md" onclick={() => (showDeleteConfirm = false)}>{t("app.cancel")}</Button>
		<Button variant="danger" size="lg" onclick={deleteImage} loading={deleting}>
			{t("screenshots.deleteBtn")}
		</Button>
	</div>
</Modal>
