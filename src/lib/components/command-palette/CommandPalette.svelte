<script lang="ts">
	import { Portal } from "bits-ui";
	import { ArrowDown, ArrowUp, CornerDownLeft, LoaderCircle, Search, SearchX, X } from "lucide-svelte";
	import { useTranslation } from "$lib/i18n/useTranslation.svelte";
	import { focusTrap } from "$lib/utils/focusTrap";
	import { getIconSrc } from "$lib/utils/icons";
	import {
		groupPaletteItems,
		rankPaletteItems,
		type PaletteItem
	} from "$lib/utils/commandPalette";

	interface Props {
		open: boolean;
		items: PaletteItem[];
		loading?: boolean;
		onClose: () => void;
		onSelect: (item: PaletteItem) => void;
		onQuery?: (query: string) => void;
	}

	let { open, items, loading = false, onClose, onSelect, onQuery }: Props = $props();

	const { t } = useTranslation();
	const uid = $props.id();
	const listboxId = `${uid}-listbox`;
	const optionId = (item: PaletteItem) => `${uid}-option-${item.id}`;

	let query = $state("");
	let activeIndex = $state(0);
	let inputEl = $state<HTMLInputElement | null>(null);
	let listEl = $state<HTMLDivElement | null>(null);
	let pressedBackdrop = false;
	let wasOpen = false;

	const ranked = $derived(rankPaletteItems(items, query));
	const groups = $derived(groupPaletteItems(ranked));
	const activeItem = $derived(ranked[activeIndex]);

	$effect(() => {
		if (open && !wasOpen) {
			query = "";
			activeIndex = 0;
			onQuery?.("");
			queueMicrotask(() => inputEl?.focus({ preventScroll: true }));
		}
		wasOpen = open;
	});

	$effect(() => {
		if (activeIndex > ranked.length - 1) activeIndex = Math.max(ranked.length - 1, 0);
	});

	$effect(() => {
		if (!open || !activeItem || !listEl) return;
		listEl
			.querySelector(`#${CSS.escape(optionId(activeItem))}`)
			?.scrollIntoView({ block: "nearest" });
	});

	function handleInput(event: Event) {
		query = (event.currentTarget as HTMLInputElement).value;
		activeIndex = 0;
		onQuery?.(query);
	}

	function clearQuery() {
		query = "";
		activeIndex = 0;
		onQuery?.("");
		inputEl?.focus({ preventScroll: true });
	}

	function select(item: PaletteItem) {
		onSelect(item);
		onClose();
	}

	function move(delta: number) {
		if (ranked.length === 0) return;
		activeIndex = (activeIndex + delta + ranked.length) % ranked.length;
	}

	function handleKeydown(event: KeyboardEvent) {
		if (event.key === "Escape") {
			event.preventDefault();
			event.stopPropagation();
			onClose();
		} else if (event.key === "ArrowDown") {
			event.preventDefault();
			move(1);
		} else if (event.key === "ArrowUp") {
			event.preventDefault();
			move(-1);
		} else if (event.key === "Home") {
			event.preventDefault();
			activeIndex = 0;
		} else if (event.key === "End") {
			event.preventDefault();
			activeIndex = Math.max(ranked.length - 1, 0);
		} else if (event.key === "Enter" && !event.isComposing && activeItem) {
			event.preventDefault();
			select(activeItem);
		}
	}

	function flatIndex(groupIndex: number, itemIndex: number): number {
		return groups.slice(0, groupIndex).reduce((sum, group) => sum + group.items.length, 0) + itemIndex;
	}
</script>

{#if open}
	<Portal to="body">
		<div
			class="lux-backdrop-enter fixed inset-0 z-[1000] flex items-start justify-center bg-bg-overlay/75 p-4 pt-[10dvh] backdrop-blur-md"
			role="dialog"
			aria-modal="true"
			aria-label={t("commandPalette.title")}
			tabindex="-1"
			use:focusTrap
			onkeydown={handleKeydown}
			onpointerdown={(event) => {
				pressedBackdrop = event.target === event.currentTarget;
			}}
			onclick={(event) => {
				if (pressedBackdrop && event.target === event.currentTarget) onClose();
				pressedBackdrop = false;
			}}
		>
			<div
				data-solid-surface
				class="lux-modal-enter flex max-h-[min(640px,calc(100dvh-2rem))] w-full max-w-2xl flex-col overflow-hidden rounded-2xl border border-border-strong bg-bg-elevated shadow-elevated"
			>
				<div class="flex shrink-0 items-center gap-3 border-b border-border px-4 py-3">
					<Search size={22} class="shrink-0 text-brand-400" aria-hidden="true" />
					<input
						bind:this={inputEl}
						value={query}
						oninput={handleInput}
						type="text"
						role="combobox"
						aria-haspopup="listbox"
						aria-expanded="true"
						aria-controls={listboxId}
						aria-activedescendant={activeItem ? optionId(activeItem) : undefined}
						aria-autocomplete="list"
						aria-label={t("commandPalette.title")}
						placeholder={t("commandPalette.placeholder")}
						autocomplete="off"
						spellcheck="false"
						class="h-11 min-w-0 flex-1 bg-transparent text-base font-medium text-fg outline-none placeholder:text-fg-subtle"
					/>
					{#if query}
						<button
							type="button"
							onclick={clearQuery}
							aria-label={t("common.clear")}
							class="lux-press grid h-11 w-11 shrink-0 cursor-pointer place-items-center rounded-lg text-fg-muted transition-colors duration-fast hover:bg-surface-hover hover:text-fg focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400"
						>
							<X size={20} />
						</button>
					{/if}
					<button
						type="button"
						onclick={onClose}
						aria-label={t("common.close")}
						class="lux-press flex h-11 shrink-0 cursor-pointer items-center gap-2 rounded-lg border border-border bg-surface-input px-3 text-sm font-semibold text-fg-muted transition-colors duration-fast hover:bg-surface-hover hover:text-fg focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400"
					>
						<kbd class="font-sans text-xs font-bold tracking-wide">ESC</kbd>
					</button>
				</div>

				<p class="sr-only" role="status" aria-live="polite">
					{loading ? t("common.loading") : t("commandPalette.results", { count: ranked.length })}
				</p>

				<div
					bind:this={listEl}
					id={listboxId}
					role="listbox"
					aria-label={t("commandPalette.title")}
					aria-busy={loading}
					class="min-h-0 flex-1 overflow-y-auto p-2"
				>
					{#if loading && ranked.length === 0}
						<div class="flex min-h-44 flex-col items-center justify-center gap-3 px-6 py-10 text-center" role="status">
							<LoaderCircle size={28} class="animate-spin text-brand-400" aria-hidden="true" />
							<p class="text-sm font-medium text-fg-muted">{t("common.loading")}</p>
						</div>
					{:else if ranked.length === 0}
						<div class="flex min-h-44 flex-col items-center justify-center gap-2 px-6 py-10 text-center">
							<SearchX size={28} class="text-fg-subtle" aria-hidden="true" />
							<p class="text-base font-semibold text-fg">{t("commandPalette.emptyTitle")}</p>
							<p class="max-w-sm text-sm text-fg-muted">{t("commandPalette.emptyHint")}</p>
						</div>
					{:else}
						{#each groups as group, groupIndex (group.group)}
							<div role="group" aria-label={group.group}>
								<p class="px-3 pb-1 text-[11px] font-bold uppercase tracking-[0.14em] text-fg-subtle {groupIndex === 0 ? 'pt-1' : 'pt-3'}">
									{group.group}
								</p>
								{#each group.items as item, itemIndex (item.id)}
									{@const index = flatIndex(groupIndex, itemIndex)}
									<div
										id={optionId(item)}
										role="option"
										aria-selected={index === activeIndex}
										tabindex="-1"
										title={item.subtitle ? `${item.title} — ${item.subtitle}` : item.title}
										onclick={() => select(item)}
									onkeydown={(event) => { if (event.key === "Enter") select(item); }}
										onmousemove={() => {
											if (activeIndex !== index) activeIndex = index;
										}}
										class="flex min-h-14 cursor-pointer items-center gap-3 rounded-xl border px-3 py-2 text-left transition-colors duration-fast {index ===
										activeIndex
											? 'border-brand-400/50 bg-brand-500/15'
											: 'border-transparent hover:bg-surface-hover'}"
									>
										{#if item.icon}
											<img
												src={getIconSrc(item.icon)}
												alt=""
												class="h-10 w-10 shrink-0 rounded-lg border border-border bg-surface-input object-cover"
											/>
										{/if}
										<span class="min-w-0 flex-1">
											<span class="block truncate text-[15px] font-semibold leading-5 text-fg">{item.title}</span>
											{#if item.subtitle}
												<span class="block truncate text-[13px] leading-5 text-fg-muted">{item.subtitle}</span>
											{/if}
										</span>
										{#if index === activeIndex}
											<CornerDownLeft size={18} class="shrink-0 text-brand-400" aria-hidden="true" />
										{/if}
									</div>
								{/each}
							</div>
						{/each}
						{#if loading}
							<div class="flex min-h-11 items-center gap-2 px-3 py-2 text-sm font-medium text-fg-muted" role="status">
								<LoaderCircle size={18} class="animate-spin text-brand-400" aria-hidden="true" />
								{t("common.loading")}
							</div>
						{/if}
					{/if}
				</div>

				<div class="flex min-h-11 shrink-0 flex-wrap items-center gap-x-5 gap-y-1 border-t border-border bg-surface-card px-4 py-2 text-[13px] font-medium text-fg-muted">
					<span class="flex items-center gap-1.5">
						<kbd class="grid h-6 w-6 place-items-center rounded-md border border-border bg-surface-input text-fg">
							<ArrowUp size={14} aria-hidden="true" />
						</kbd>
						<kbd class="grid h-6 w-6 place-items-center rounded-md border border-border bg-surface-input text-fg">
							<ArrowDown size={14} aria-hidden="true" />
						</kbd>
						{t("commandPalette.hintNavigate")}
					</span>
					<span class="flex items-center gap-1.5">
						<kbd class="grid h-6 min-w-6 place-items-center rounded-md border border-border bg-surface-input px-1 text-fg">
							<CornerDownLeft size={14} aria-hidden="true" />
						</kbd>
						{t("commandPalette.hintOpen")}
					</span>
					<span class="flex items-center gap-1.5">
						<kbd class="grid h-6 place-items-center rounded-md border border-border bg-surface-input px-1.5 text-[11px] font-bold text-fg">ESC</kbd>
						{t("commandPalette.hintClose")}
					</span>
				</div>
			</div>
		</div>
	</Portal>
{/if}
