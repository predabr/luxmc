<script lang="ts">
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { quintOut } from "svelte/easing";
	import { fade } from "svelte/transition";
	import { Check, Shuffle, X } from "lucide-svelte";
	import { button as launcherButton } from "$lib/components/ui/button";
	import { focusTrap } from "$lib/utils/focusTrap";
	import {
		ICON_GRADIENTS,
		ICON_SYMBOLS,
		composeIconDataUrl,
		loadIconRecents,
		pushIconRecent,
		randomIconCombo
	} from "$lib/utils/icons";

	interface Props {
		isOpen: boolean;
		onClose?: () => void;
		onSave?: (dataUrl: string) => void;
	}

	let { isOpen = $bindable(false), onClose, onSave }: Props = $props();

	let gradientId = $state(ICON_GRADIENTS[4].id);
	let symbolId = $state(ICON_SYMBOLS[0].id);
	let previewDataUrl = $state("");
	let previewFromRecent = $state(false);
	let recents = $state<string[]>([]);
	let composing = $state(false);
	let saving = $state(false);

	const gradient = $derived(ICON_GRADIENTS.find((item) => item.id === gradientId) ?? ICON_GRADIENTS[0]);
	const symbol = $derived(ICON_SYMBOLS.find((item) => item.id === symbolId) ?? ICON_SYMBOLS[0]);

	$effect(() => {
		if (!isOpen) return;
		const currentGradient = gradient;
		const currentSymbol = symbol;
		if (previewFromRecent) return;
		let active = true;
		composing = true;
		void composeIconDataUrl(currentGradient, currentSymbol.src)
			.then((dataUrl) => {
				if (active) previewDataUrl = dataUrl;
			})
			.catch(() => {})
			.finally(() => {
				if (active) composing = false;
			});
		return () => {
			active = false;
		};
	});

	$effect(() => {
		if (isOpen) recents = loadIconRecents();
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
	<div
		class="fixed inset-0 z-[1100] flex items-center justify-center overflow-y-auto bg-black/70 p-4"
		transition:fade={{ easing: quintOut, duration: 180 }}
		use:focusTrap
		onclick={(event) => {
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
							{#if previewDataUrl}
								<img
									src={previewDataUrl}
									alt={uiText("iconEditor.preview")}
									class="h-[152px] w-[152px] rounded-xl object-cover {composing ? 'opacity-70' : ''}"
								/>
							{:else}
								<div
									class="grid h-32 w-32 place-items-center rounded-xl border border-border"
									style:background={gradient.css}
									role="img"
									aria-label={uiText("iconEditor.preview")}
								>
									<img src={symbol.src} alt="" class="h-20 w-20 object-contain" />
								</div>
							{/if}
						</div>
						{#if previewDataUrl}
							<div class="flex items-end justify-center gap-3" aria-hidden="true">
								<img src={previewDataUrl} alt="" class="h-12 w-12 rounded-md object-cover" />
								<img src={previewDataUrl} alt="" class="h-8 w-8 rounded-sm object-cover" />
								<img src={previewDataUrl} alt="" class="h-4 w-4 rounded-xs object-cover" />
							</div>
						{/if}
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
										class="cursor-pointer overflow-hidden rounded-md border transition-colors {previewFromRecent &&
										previewDataUrl === recent
											? 'border-brand-500'
											: 'border-border hover:border-border-strong'}"
									>
										<img src={recent} alt="" class="h-9 w-9 object-cover" />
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
									class="relative aspect-square w-full cursor-pointer rounded-xl border transition-colors {selected
										? 'border-brand-400 ring-2 ring-brand-500/50'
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
						<span class="mb-3 block text-sm font-semibold text-fg">
							{uiText("iconEditor.symbol")}
						</span>
						<div class="grid grid-cols-3 gap-3 min-[480px]:grid-cols-6" role="group" aria-label={uiText("iconEditor.symbol")}>
							{#each ICON_SYMBOLS as item (item.id)}
								{@const selected = !previewFromRecent && symbolId === item.id}
								<button
									type="button"
									onclick={() => pickSymbol(item.id)}
									aria-pressed={selected}
									aria-label={item.label}
									title={item.label}
									class="relative grid aspect-square w-full cursor-pointer place-items-center rounded-lg border p-3 transition-colors {selected
										? 'border-brand-500 bg-brand-500/[0.14]'
										: 'border-border bg-bg-subtle hover:border-border-strong'}"
								>
									<img loading="lazy" decoding="async" src={item.src} alt="" class="h-full w-full object-contain" />
									{#if selected}
										<span class="absolute right-1.5 top-1.5 grid h-5 w-5 place-items-center rounded-full bg-brand-500 text-brand-foreground">
											<Check class="h-3 w-3 stroke-[3]" />
										</span>
									{/if}
								</button>
							{/each}
						</div>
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
{/if}
