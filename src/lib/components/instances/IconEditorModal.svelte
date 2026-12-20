<script lang="ts">
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { quintOut } from "svelte/easing";
	import { fade } from "svelte/transition";
	import { Check, Search, Shuffle, X } from "lucide-svelte";
	import { button as launcherButton } from "$lib/components/ui/button";
	import { focusTrap } from "$lib/utils/focusTrap";
	import { Portal } from "bits-ui";
	import {
		ICON_GRADIENTS,
		ICON_SYMBOLS,
		composeIconDataUrl,
		filterIconSymbols,
		iconCornerRadius,
		iconSymbolBox,
		loadIconRecents,
		pushIconRecent,
		randomIconCombo,
		type IconSymbolCategory
	} from "$lib/utils/iconEditor";

	interface Props {
		isOpen: boolean;
		onClose?: () => void;
		onSave?: (dataUrl: string) => void;
	}

	let { isOpen = $bindable(false), onClose, onSave }: Props = $props();

	let gradientId = $state(ICON_GRADIENTS[4].id);
	let symbolId = $state(ICON_SYMBOLS[0].id);
	let previewDataUrl = $state("");
	let composedPreview = $state("");
	let composedPreviewKey = $state("");
	let previewFromRecent = $state(false);
	let recents = $state<string[]>([]);
	let saving = $state(false);
	let symbolCategory = $state<IconSymbolCategory | "all">("all");
	let symbolQuery = $state("");

	const symbolCategories = $derived(
		(
			[
				{ id: "all", label: uiText("iconEditor.categoryAll") },
				{ id: "items", label: uiText("iconEditor.categoryItems") },
				{ id: "blocks", label: uiText("iconEditor.categoryBlocks") },
				{ id: "mobs", label: uiText("iconEditor.categoryMobs") },
				{ id: "nature", label: uiText("iconEditor.categoryNature") },
				{ id: "food", label: uiText("iconEditor.categoryFood") },
				{ id: "logos", label: uiText("iconEditor.categoryLogos") }
			] as { id: IconSymbolCategory | "all"; label: string }[]
		).map((category) => ({
			...category,
			count:
				category.id === "all"
					? ICON_SYMBOLS.length
					: ICON_SYMBOLS.filter((item) => item.category === category.id).length
		}))
	);
	const filteredSymbols = $derived(filterIconSymbols(ICON_SYMBOLS, symbolCategory, symbolQuery));

	const gradient = $derived(ICON_GRADIENTS.find((item) => item.id === gradientId) ?? ICON_GRADIENTS[0]);
	const symbol = $derived(ICON_SYMBOLS.find((item) => item.id === symbolId) ?? ICON_SYMBOLS[0]);
	const comboKey = $derived(`${gradient.id}:${symbol.id}`);
	const previewSrc = $derived(
		previewFromRecent && previewDataUrl ? previewDataUrl : composedPreview
	);
	const previewBackground = $derived(
		`radial-gradient(circle at 28% 16%, rgb(255 255 255 / 0.16), rgb(255 255 255 / 0) 55%), linear-gradient(180deg, rgb(0 0 0 / 0) 55%, rgb(0 0 0 / 0.14)), ${gradient.css}`
	);

	let composeToken = 0;

	$effect(() => {
		if (isOpen) {
			recents = loadIconRecents();
			symbolQuery = "";
		}
	});

	$effect(() => {
		if (!isOpen || previewFromRecent) return;
		const key = comboKey;
		const currentGradient = gradient;
		const currentSymbol = symbol;
		const token = ++composeToken;
		void composeIconDataUrl(currentGradient, currentSymbol.src)
			.then((dataUrl) => {
				if (token !== composeToken) return;
				composedPreview = dataUrl;
				composedPreviewKey = key;
			})
			.catch(() => {});
	});

	function pickGradient(id: string) {
		gradientId = id;
		previewFromRecent = false;
	}

	function pickSymbol(id: string) {
		symbolId = id;
		previewFromRecent = false;
	}

	function pickRecent(dataUrl: string) {
		previewDataUrl = dataUrl;
		previewFromRecent = true;
	}

	function handleRandomize() {
		const combo = randomIconCombo({ gradientId, symbolId });
		gradientId = combo.gradient.id;
		symbolId = combo.symbol.id;
		previewFromRecent = false;
	}

	function handleCancel() {
		isOpen = false;
		onClose?.();
	}

	async function handleSave() {
		if (saving) return;
		saving = true;
		try {
			const dataUrl =
				previewFromRecent && previewDataUrl
					? previewDataUrl
					: composedPreview && composedPreviewKey === comboKey
						? composedPreview
						: await composeIconDataUrl(gradient, symbol.src);
			recents = pushIconRecent(dataUrl);
			onSave?.(dataUrl);
			isOpen = false;
			onClose?.();
		} catch {
		} finally {
			saving = false;
		}
	}
</script>

{#if isOpen}
	<Portal to="body">
	<div
		class="fixed inset-0 z-[1100] flex items-center justify-center overflow-y-auto bg-black/70 p-4"
		transition:fade={{ easing: quintOut, duration: 180 }}
		use:focusTrap
		onclick={(event) => {
			event.stopPropagation();
			if (event.target === event.currentTarget) handleCancel();
		}}
		onkeydown={(event) => {
			if (event.key === "Escape") {
				event.stopPropagation();
				handleCancel();
			}
		}}
		role="dialog"
		tabindex="-1"
		aria-modal="true"
		aria-label={uiText("iconEditor.title")}
	>
		<div
			class="m-auto flex max-h-[min(94dvh,760px)] w-full max-w-[960px] flex-col overflow-hidden rounded-xl border border-border bg-bg-elevated shadow-elevated"
			in:fade={{ easing: quintOut, duration: 180 }}
		>
			<div class="flex items-center justify-between gap-4 border-b border-border px-5 py-3.5">
				<h3 class="truncate text-lg font-bold tracking-tight text-fg">{uiText("iconEditor.title")}</h3>
				<button
					type="button"
					class="grid h-9 w-9 shrink-0 cursor-pointer place-items-center rounded-lg border border-border bg-bg-subtle text-fg-muted transition-colors hover:border-border-strong hover:text-fg"
					onclick={handleCancel}
					title={uiText("statusBanner.dismiss")}
					aria-label={uiText("statusBanner.dismiss")}
				>
					<X class="h-4 w-4" />
				</button>
			</div>

			<div class="custom-scrollbar grid min-h-0 flex-1 gap-0 overflow-y-auto sm:grid-cols-[252px_minmax(0,1fr)]">
				<div class="flex flex-col items-center gap-4 border-b border-border px-5 py-5 sm:items-stretch sm:border-b-0 sm:border-r">
					<div class="flex w-full max-w-[212px] flex-col items-center gap-3 self-center rounded-xl border border-border bg-bg-subtle/60 p-4 sm:max-w-none">
						<div class="grid place-items-center">
						{#if previewSrc}
							<img
								src={previewSrc}
								alt={uiText("iconEditor.preview")}
								class="h-[152px] w-[152px] object-cover ring-1 ring-fg/10"
								style:border-radius="{iconCornerRadius(152)}px"
							/>
						{:else}
							<div
								class="grid h-[152px] w-[152px] place-items-center shadow-[inset_0_1px_0_rgb(255_255_255/0.16)] ring-1 ring-fg/10"
								style:background={previewBackground}
								style:border-radius="{iconCornerRadius(152)}px"
								role="img"
								aria-label={uiText("iconEditor.preview")}
							>
								<img
									src={symbol.src}
									alt=""
									class="object-contain drop-shadow-[0_3px_8px_rgb(0_0_0/0.3)] {symbol.src.startsWith(
										'/icons/minecraft/'
									)
										? '[image-rendering:pixelated]'
										: ''}"
									style:width="{iconSymbolBox(152)}px"
									style:height="{iconSymbolBox(152)}px"
								/>
							</div>
						{/if}
					</div>
					<span class="max-w-full truncate text-[13px] font-semibold text-fg">
							{previewFromRecent ? uiText("iconEditor.recents") : symbol.label}
						</span>
						<div class="flex items-end justify-center gap-4" aria-hidden="true">
							{#each [64, 56, 36] as size (size)}
								<span class="flex flex-col items-center gap-1.5">
									{#if previewSrc}
										<img
											src={previewSrc}
											alt=""
											class="object-cover ring-1 ring-fg/10"
											style:width="{size}px"
											style:height="{size}px"
											style:border-radius="{iconCornerRadius(size)}px"
										/>
									{:else}
										<span
											class="grid place-items-center shadow-[inset_0_1px_0_rgb(255_255_255/0.16)] ring-1 ring-fg/10"
											style:width="{size}px"
											style:height="{size}px"
											style:background={previewBackground}
											style:border-radius="{iconCornerRadius(size)}px"
										>
											<img
												src={symbol.src}
												alt=""
												class="object-contain {symbol.src.startsWith('/icons/minecraft/')
													? '[image-rendering:pixelated]'
													: ''}"
												style:width="{iconSymbolBox(size)}px"
												style:height="{iconSymbolBox(size)}px"
											/>
										</span>
									{/if}
									<span class="text-[10px] font-medium leading-none text-fg-subtle">{size}px</span>
								</span>
							{/each}
						</div>
					</div>
					<button
						type="button"
						onclick={handleRandomize}
						class={launcherButton({ variant: "secondary", size: "sm", class: "w-full" })}
					>
						<Shuffle class="h-3.5 w-3.5 text-fg-muted" />
						{uiText("iconEditor.randomize")}
					</button>
					<div class="w-full">
						<span class="mb-1.5 block text-[13px] font-semibold text-fg">
							{uiText("iconEditor.recents")}
						</span>
						{#if recents.length > 0}
							<div class="flex flex-wrap gap-1.5">
								{#each recents as recent (recent)}
									<button
										type="button"
										onclick={() => pickRecent(recent)}
										aria-pressed={previewFromRecent && previewDataUrl === recent}
										aria-label={uiText("iconEditor.recents")}
										class="cursor-pointer overflow-hidden border transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 {previewFromRecent &&
										previewDataUrl === recent
											? 'border-brand-400 ring-2 ring-brand-500/70'
											: 'border-border hover:border-border-strong'}"
										style:border-radius="{iconCornerRadius(36)}px"
									>
										<img src={recent} alt="" class="block h-9 w-9 object-cover" />
									</button>
								{/each}
							</div>
						{:else}
							<p class="text-xs text-fg-subtle">{uiText("iconEditor.noRecents")}</p>
						{/if}
					</div>
				</div>

				<div class="min-w-0 space-y-6 px-5 py-5">
					<div>
						<span class="mb-3 block text-sm font-semibold text-fg">
							{uiText("iconEditor.background")}
						</span>
						<div class="grid grid-cols-3 gap-3 min-[480px]:grid-cols-6" role="group" aria-label={uiText("iconEditor.background")}>
							{#each ICON_GRADIENTS as item (item.id)}
								{@const selected = !previewFromRecent && gradientId === item.id}
								<button
									type="button"
									onclick={() => pickGradient(item.id)}
									aria-pressed={selected}
									aria-label={item.id}
									title={item.id}
									class="relative aspect-square w-full cursor-pointer rounded-xl border shadow-[inset_0_1px_0_rgb(255_255_255/0.16)] transition-[border-color,transform] duration-150 hover:-translate-y-px focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 motion-reduce:transform-none {selected
										? 'border-brand-400 ring-2 ring-brand-500/70'
										: 'border-border hover:border-border-strong'}"
									style:background={item.css}
								>
									{#if selected}
										<Check class="absolute inset-0 m-auto h-4 w-4 stroke-[3] text-white drop-shadow" />
									{/if}
								</button>
							{/each}
						</div>
					</div>
					<div>
						<div class="mb-3 flex flex-wrap items-center justify-between gap-2">
							<span class="text-sm font-semibold text-fg">
								{uiText("iconEditor.symbol")}
							</span>
							<span class="text-xs font-medium text-fg-subtle">
								{filteredSymbols.length} / {ICON_SYMBOLS.length}
							</span>
						</div>
						<div class="relative mb-3">
							<Search
								class="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-fg-subtle"
							/>
							<input
								type="search"
								bind:value={symbolQuery}
								placeholder={uiText("iconEditor.searchSymbols")}
								aria-label={uiText("iconEditor.searchSymbols")}
								class="h-10 w-full rounded-lg border border-border bg-bg-subtle pl-9 pr-3 text-sm text-fg outline-none transition-colors placeholder:text-fg-subtle hover:border-border-strong focus:border-brand-500"
							/>
						</div>
						<div
							class="mb-3 flex flex-wrap gap-1.5"
							role="group"
							aria-label={uiText("iconEditor.symbol")}
						>
							{#each symbolCategories as category (category.id)}
								{@const active = symbolCategory === category.id}
								<button
									type="button"
									onclick={() => (symbolCategory = category.id)}
									aria-pressed={active}
									class="inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-full border px-3 text-xs font-semibold transition-colors {active
										? 'border-brand-500 bg-brand-500 text-brand-foreground'
										: 'border-border bg-bg-subtle text-fg-muted hover:border-border-strong hover:text-fg'}"
								>
									{category.label}
									<span class={active ? "opacity-70" : "text-fg-subtle"}>{category.count}</span>
								</button>
							{/each}
						</div>
						{#if filteredSymbols.length > 0}
							<div
								class="custom-scrollbar grid max-h-[318px] grid-cols-4 gap-2.5 overflow-y-auto pr-1 min-[480px]:grid-cols-6"
								role="group"
								aria-label={uiText("iconEditor.symbol")}
							>
								{#each filteredSymbols as item (item.id)}
									{@const selected = !previewFromRecent && symbolId === item.id}
									<button
										type="button"
										onclick={() => pickSymbol(item.id)}
										aria-pressed={selected}
										aria-label={item.label}
										title={item.label}
										class="group relative flex w-full cursor-pointer flex-col items-center gap-1.5 rounded-xl border px-1.5 py-2.5 transition-colors [content-visibility:auto] [contain-intrinsic-size:auto_86px] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 {selected
											? 'border-brand-400 bg-brand-500/[0.16] ring-2 ring-brand-500/70'
											: 'border-border bg-bg-subtle hover:border-border-strong hover:bg-bg-elevated'}"
									>
										<img
											loading="lazy"
											decoding="async"
											src={item.src}
											alt=""
											class="h-12 w-12 shrink-0 object-contain transition-transform duration-150 group-hover:scale-105 motion-reduce:transform-none {item.src.startsWith(
												'/icons/minecraft/'
											)
												? '[image-rendering:pixelated]'
												: ''}"
										/>
										<span
											class="w-full truncate text-center text-[11px] font-medium leading-tight {selected
												? 'text-fg'
												: 'text-fg-muted'}"
										>
											{item.label}
										</span>
										{#if selected}
											<span
												class="absolute right-1.5 top-1.5 grid h-[18px] w-[18px] place-items-center rounded-full bg-brand-500 text-brand-foreground shadow ring-2 ring-bg-elevated"
											>
												<Check class="h-3 w-3 stroke-[3]" />
											</span>
										{/if}
									</button>
								{/each}
							</div>
						{:else}
							<p
								class="rounded-lg border border-dashed border-border px-4 py-8 text-center text-sm text-fg-muted"
							>
								{uiText("iconEditor.noSymbols")}
							</p>
						{/if}
					</div>
				</div>
			</div>

			<div class="flex flex-wrap items-center justify-between gap-3 border-t border-border bg-bg-subtle/60 px-5 py-3.5">
				<p class="min-w-0 flex-1 text-xs text-fg-muted">{uiText("iconEditor.hint")}</p>
				<div class="flex items-center gap-2.5">
					<button type="button" onclick={handleCancel} class={launcherButton({ variant: "secondary", size: "md" })}>
						{uiText("common.cancel")}
					</button>
					<button
						type="button"
						onclick={handleSave}
						disabled={saving}
						class={launcherButton({ variant: "primary", size: "md", class: "px-5" })}
					>
						{#if saving}
							<span class="h-4 w-4 animate-spin rounded-full border-2 border-brand-foreground border-t-transparent"></span>
						{:else}
							<Check class="h-4 w-4 stroke-[2.5]" />
						{/if}
						{uiText("iconEditor.saveIcon")}
					</button>
				</div>
			</div>
		</div>
	</div>
	</Portal>
{/if}
