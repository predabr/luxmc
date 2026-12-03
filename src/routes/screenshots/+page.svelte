<script lang="ts">
import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
    import { button as launcherButton } from "$lib/components/ui/button";
	import { quintOut } from "svelte/easing";
	import Heading from "$lib/components/ui/Heading.svelte";
	import Card from "$lib/components/ui/Card.svelte";
	import Button from "$lib/components/ui/Button.svelte";
	import Modal from "$lib/components/ui/Modal.svelte";
	import { Camera, X, FolderOpen, RefreshCw, Copy, Download, Trash2, ZoomIn, ZoomOut, RotateCcw, Search, Share2 } from "lucide-svelte";
	import { fade } from "svelte/transition";
	import { convertFileSrc } from "@tauri-apps/api/core";
	import { profiles } from "$lib/stores/profiles.svelte";
	import { instancesScreenshots, screenshotDelete, screenshotsOpenFolder } from "$lib/api";
	import { useTranslation } from "$lib/i18n/useTranslation.svelte";
	import { toast } from "$lib/stores/toasts.svelte";
	import Panzoom, { type PanzoomObject } from "@panzoom/panzoom";

	const { t } = useTranslation();

	let screenshots = $state<Array<{ name: string; path: string; modified: string; dataUrl?: string | null; thumbPath?: string | null }>>([]);
	let loading = $state(false);
	let selectedInstanceId = $state<string>(profiles.active?.id ?? profiles.list[0]?.id ?? "");
	let searchQuery = $state("");
	let selectedImage = $state<{ name: string; path: string; modified: string; dataUrl?: string | null } | null>(null);
	let screenshotToDelete = $state<{ name: string; path: string } | null>(null);
	let showDeleteConfirm = $state(false);
	let deleting = $state(false);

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
		if (!profiles.active) return;
		try {
			await screenshotsOpenFolder(profiles.active.id);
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

	function openImage(screenshot: { name: string; path: string; modified: string }) {
		selectedImage = screenshot;
		zoomScale = 1;
	}

	$effect(() => {
		if (!selectedImage) return;
		function onKey(e: KeyboardEvent) {
			if (e.key === "Escape") {
				selectedImage = null;
			} else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "c") {
				e.preventDefault();
				copyImage(selectedImage!);
			} else if (e.key === "+" || e.key === "=") {
				zoomIn();
			} else if (e.key === "-") {
				zoomOut();
			}
		}
		window.addEventListener("keydown", onKey);
		return () => window.removeEventListener("keydown", onKey);
	});

	function closeModal() {
		selectedImage = null;
	}

	async function copyImage(screenshot: { name: string; path: string }) {
		try {
			const res = await fetch(convertFileSrc(screenshot.path));
			const blob = await res.blob();
			const pngBlob = blob.type === "image/png" ? blob : new Blob([blob], { type: "image/png" });
			await navigator.clipboard.write([
				new ClipboardItem({ "image/png": pngBlob })
			]);
			toast("Imagem copiada para a área de transferência! Cole com Ctrl+V.", "success");
		} catch (e) {
			toast(t("screenshots.copyFailed", { error: String(e) }), "error");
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

	function promptDelete(screenshot: { name: string; path: string }, e?: Event) {
		e?.stopPropagation();
		screenshotToDelete = screenshot;
		showDeleteConfirm = true;
	}

	async function executeDelete() {
		if (!screenshotToDelete) return;
		deleting = true;
		try {
			await screenshotDelete(screenshotToDelete.path);
			screenshots = screenshots.filter((s) => s.path !== screenshotToDelete!.path);
			if (selectedImage?.path === screenshotToDelete.path) {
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

	function confirmDelete(s: { name: string; path: string; modified: string }) {
		screenshotToDelete = s;
		showDeleteConfirm = true;
	}
	async function deleteImage() {
		if (!screenshotToDelete || !activeProfile) return;
		deleting = true;
		try {
			await screenshotDelete(screenshotToDelete.path);
			showDeleteConfirm = false;
			selectedImage = null;
			await loadScreenshots();
		} catch (e) {
			toast(t("screenshots.deleteFailed", { error: String(e) }), "error");
		} finally {
			deleting = false;
		}
	}
	function copyToClipboard(path: string) {
		navigator.clipboard.writeText(path)
			.then(() => {
				toast("Caminho do arquivo copiado!", "success");
			})
			.catch((e) => {
				toast(uiText("ui.286d85cb232b3956") + String(e), "error");
			});
	}
	async function openFolder() {
		if (activeProfile) {
			try {
				await screenshotsOpenFolder(activeProfile.id);
			} catch (e) {
				toast("Could not open folder", "error");
			}
		}
	}
</script>

<div class="flex h-full flex-col gap-5">
	<div class="product-header flex flex-wrap items-center justify-between gap-4">
		<div class="flex flex-col"><Heading>{t("screenshots.title")}</Heading><p class="text-sm text-fg-subtle">{t("screenshots.subtitle")}</p></div>
		<div class="flex flex-wrap items-center gap-2.5">
			{#if profiles.list.length > 0}
				<select
					bind:value={selectedInstanceId}
					aria-label="Filtrar screenshots por instância"
					class="h-9 max-w-[220px] cursor-pointer rounded-sm border border-fg/14 bg-bg-elevated px-3 text-xs font-semibold text-fg outline-none focus:border-brand-400/60"
				>
					{#each profiles.list as p (p.id)}
						<option value={p.id} class="bg-bg-elevated text-fg">{p.name} ({p.mcVersion})</option>
					{/each}
				</select>
			{/if}
			<div class="relative">
				<Search class="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-fg-subtle" />
				<input
					type="search"
					bind:value={searchQuery}
					placeholder="Buscar captura..."
					aria-label="Buscar captura"
					class="h-9 w-44 rounded-sm border border-fg/14 bg-bg-elevated pl-8 pr-3 text-xs text-fg outline-none placeholder:text-fg-subtle focus:border-brand-400/60"
				/>
			</div>
			<Button variant="secondary" onclick={loadScreenshots} disabled={loading}>
				<RefreshCw class="h-4 w-4 {loading ? 'animate-spin' : ''}" />
				<span class="hidden sm:inline">{t("screenshots.refreshBtn")}</span>
			</Button>
			<Button variant="solid" onclick={openFolder} disabled={!activeProfile}>
				<FolderOpen class="h-4 w-4" />
				<span class="hidden sm:inline">{t("screenshots.openFolderBtn")}</span>
			</Button>
		</div>
	</div>

	{#if !activeProfile}
		<Card class="flex flex-col items-center justify-center py-20 text-center luxmc-glass">
			<div class="mb-4 flex h-16 w-16 items-center justify-center rounded-full bg-brand-500/10">
				<Camera class="h-8 w-8 text-brand-400" />
			</div>
			<h3 class="mb-2 text-lg font-bold text-fg">{t("screenshots.noInstanceSelected")}</h3>
			<p class="max-w-md text-sm text-fg-subtle">{t("screenshots.selectInstanceHint")}</p>
		</Card>
	{:else if loading && screenshots.length === 0}
		<div class="grid grid-cols-2 md:grid-cols-3 lg:grid-cols-4 gap-4">
			{#each Array(8) as _}
				<div class="aspect-video w-full animate-pulse rounded-2xl bg-fg/5 luxmc-glass border border-fg/[0.06]"></div>
			{/each}
		</div>
	{:else if filteredScreenshots.length === 0}
		<Card class="flex flex-col items-center justify-center py-20 text-center luxmc-glass">
			<div class="mb-4 flex h-16 w-16 items-center justify-center rounded-full bg-fg/5">
				<Camera class="h-8 w-8 text-fg-subtle" />
			</div>
			<h3 class="mb-2 text-lg font-bold text-fg">{t("screenshots.noScreenshotsFound")}</h3>
			<p class="max-w-md text-sm text-fg-subtle">{t("screenshots.takeSomeHint")}</p>
		</Card>
	{:else}
		<div class="grid grid-cols-2 gap-4 md:grid-cols-3 lg:grid-cols-4">
			{#each filteredScreenshots as s (s.path)}
				<div
					role="button"
					tabindex="0"
					style="content-visibility: auto; contain-intrinsic-size: 240px 150px;"
					class="group relative aspect-video overflow-hidden rounded-xl border border-fg/[0.08] bg-bg-elevated cursor-zoom-in shadow-sm transition-[border-color,box-shadow,transform] duration-200 hover:border-brand-400/40"
					onclick={() => (selectedImage = s)}
					onkeydown={(e) => {
						if (e.key === "Enter" || e.key === " ") {
							e.preventDefault();
							selectedImage = s;
						}
					}}
				>
					<img decoding="async" src={s.thumbPath ? convertFileSrc(s.thumbPath) : s.dataUrl || convertFileSrc(s.path)} alt={s.name} class="h-full w-full object-cover transition-transform duration-300 group-hover:scale-105" loading="lazy" />
					<div class="absolute inset-0 flex flex-col justify-end bg-gradient-to-t from-bg-overlay/85 via-bg-overlay/20 to-transparent p-3 opacity-0 transition-opacity duration-200 group-hover:opacity-100">
						<p class="truncate text-xs font-bold text-fg drop-shadow-md">{s.name}</p>
						<p class="text-[10px] font-medium text-brand-400">{new Date(s.modified).toLocaleString()}</p>
					</div>
					<div class="absolute right-2.5 top-2.5 flex items-center gap-1.5 opacity-0 transition-opacity duration-200 group-hover:opacity-100">
						<button
							type="button"
							title="Copiar imagem para a área de transferência"
							aria-label={`Copiar imagem ${s.name}`}
							class={launcherButton({ variant: "secondary", size: "iconSm" })}
							onclick={(e) => { e.stopPropagation(); void copyImage(s); }}
						>
							<Copy class="h-3.5 w-3.5" />
						</button>
						<button
							type="button"
							title="Salvar / Exportar captura"
							aria-label={`Exportar ${s.name}`}
							class={launcherButton({ variant: "secondary", size: "iconSm" })}
							onclick={(e) => { e.stopPropagation(); exportImage(s); }}
						>
							<Share2 class="h-3.5 w-3.5" />
						</button>
						<button
							type="button"
							title={t("screenshots.deleteBtn")}
							aria-label={`Excluir ${s.name}`}
							class={launcherButton({ variant: "danger", size: "iconSm" })}
							onclick={(e) => { e.stopPropagation(); confirmDelete(s); }}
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
	<!-- svelte-ignore a11y_click_events_have_key_events -->
	<!-- svelte-ignore a11y_no_static_element_interactions -->
	<div class="fixed inset-0 z-[100] bg-bg-overlay/95 flex flex-col items-center justify-center p-4 select-none" onclick={() => selectedImage = null} transition:fade={{ easing: quintOut, duration: 260 }}>
		<div class="absolute top-6 left-6 right-6 flex items-center justify-between z-10" onclick={(e) => e.stopPropagation()}>
			<span class="text-xs font-bold text-fg/80 truncate max-w-sm drop-shadow">{selectedImage.name}</span>
			<div class="flex items-center gap-2">
				<div class="flex items-center gap-1 bg-fg/10 rounded-full px-2 py-1 border border-fg/10">
					<button type="button" class={launcherButton({ variant: "secondary", size: "icon", class: "" })} onclick={zoomOut} title={uiText("ui.f433fd692956a9ac")}>
						<ZoomOut class="w-3.5 h-3.5" />
					</button>
					<button type="button" class={launcherButton({ variant: "ghost", size: "sm", class: "" })} onclick={resetZoom} title={uiText("ui.b3c135b66a00b0ef")}>
						{Math.round(zoomScale * 100)}%
					</button>
					<button type="button" class={launcherButton({ variant: "secondary", size: "icon", class: "" })} onclick={zoomIn} title={uiText("ui.dbdc887294502696")}>
						<ZoomIn class="w-3.5 h-3.5" />
					</button>
				</div>
				<button type="button" aria-label={uiText("ui.7c707f5c2dbe4f0d")} class={launcherButton({ variant: "secondary", size: "icon", class: "" })} onclick={() => selectedImage = null}>
					<X class="h-4 w-4" />
				</button>
			</div>
		</div>

		<div class="flex-1 w-full flex items-center justify-center overflow-hidden p-6 cursor-default" onclick={(e) => e.stopPropagation()}>
			<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
			<img loading="lazy" decoding="async" 
				bind:this={imgElement}
				src={selectedImage.dataUrl || convertFileSrc(selectedImage.path)} 
				alt={selectedImage.name} 
				class="max-w-full max-h-[75vh] object-contain rounded-2xl shadow-2xl cursor-grab active:cursor-grabbing select-none" 
				onclick={(e) => e.stopPropagation()} 
			/>
		</div>

		<div class="absolute bottom-6 flex flex-wrap items-center gap-3 z-10" onclick={(e) => e.stopPropagation()}>
			<button 
				type="button"
				class={launcherButton({ variant: "primary", size: "sm", class: "flex items-center gap-2" })}
				onclick={() => copyImage(selectedImage!)}
			>
				<Copy class="h-3.5 w-3.5" /> {uiText("ui.fcfa0a511cf841dd")}
			</button>
			<button 
				type="button"
				class={launcherButton({ variant: "secondary", size: "sm", class: "flex items-center gap-2" })}
				onclick={() => exportImage(selectedImage!)}
			>
				<Share2 class="h-3.5 w-3.5" /> Exportar PNG
			</button>
			<button 
				type="button"
				class={launcherButton({ variant: "secondary", size: "sm", class: "flex items-center gap-2" })}
				onclick={() => copyToClipboard(selectedImage!.path)}
			>
				<Copy class="h-3.5 w-3.5" /> {uiText("ui.1c031de96f1a554d")}
			</button>
			<button 
				type="button"
				class={launcherButton({ variant: "danger", size: "sm", class: "flex items-center gap-2" })}
				onclick={() => confirmDelete(selectedImage!)}
			>
				<Trash2 class="h-3.5 w-3.5" /> {t("screenshots.deleteBtn")}
			</button>
		</div>
	</div>
{/if}

<Modal isOpen={showDeleteConfirm} onClose={() => showDeleteConfirm = false} title={t("screenshots.deleteTitle")}>
	<div class="py-4">
		<p class="text-fg">{t("screenshots.deleteConfirmText")} <strong class="text-brand-300">{screenshotToDelete?.name}</strong>?</p>
		<p class="mt-2 text-sm text-fg-subtle">{t("screenshots.deleteIrreversible")}</p>
	</div>
	<div class="mt-6 flex justify-end gap-3">
		<Button variant="ghost" onclick={() => showDeleteConfirm = false}>{t("app.cancel")}</Button>
		<Button variant="danger" onclick={deleteImage} loading={deleting}>
			{t("screenshots.deleteBtn")}
		</Button>
	</div>
</Modal>
