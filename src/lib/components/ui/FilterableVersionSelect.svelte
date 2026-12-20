<script lang="ts">
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { onMount, tick } from "svelte";
	import { quintOut } from "svelte/easing";
	import { slide } from "svelte/transition";
	import { Check, ChevronDown } from "lucide-svelte";

	type Version = { id: string; versionType: string; releaseTime: string };
	type Props = { versions: Version[]; value: string; loading?: boolean; onlySupported?: boolean; onChange?: (id: string) => void };
	let { versions = [], value = $bindable(""), loading = false, onChange }: Props = $props();
	let open = $state(false);
	let showAll = $state(false);
	let root: HTMLDivElement;
	let trigger: HTMLButtonElement;
	let panel = $state<HTMLDivElement | undefined>(undefined);
	let listbox = $state<HTMLDivElement | undefined>(undefined);
	let focusSelectedOnOpen = false;
	let revealTimer: ReturnType<typeof setTimeout> | undefined;
	let typeahead = "";
	let typeaheadTimer: ReturnType<typeof setTimeout> | undefined;

	function motionReduced() {
		if (typeof window === "undefined") return true;
		const rootEl = document.documentElement;
		if (rootEl.classList.contains("no-ui-motion") || rootEl.classList.contains("no-anim")) return true;
		return window.matchMedia("(prefers-reduced-motion: reduce)").matches && !rootEl.classList.contains("force-ui-motion");
	}

	const sorted = $derived(versions.toSorted((a, b) => b.releaseTime.localeCompare(a.releaseTime) || b.id.localeCompare(a.id)));
	const hasReleases = $derived(sorted.some(version => version.versionType === "release"));
	const visible = $derived(
		showAll || !hasReleases
			? sorted
			: sorted.filter(version => version.versionType === "release" || version.id === value)
	);
	const hasHiddenVersions = $derived(visible.length < sorted.length);
	const selectedVisible = $derived(visible.some(version => version.id === value));

	function close() {
		open = false;
		showAll = false;
		focusSelectedOnOpen = false;
	}

	function choose(id: string) {
		value = id;
		close();
		onChange?.(id);
		trigger?.focus();
	}

	function closeAndRestoreFocus() {
		close();
		trigger?.focus();
	}

	function optionButtons() {
		return Array.from(listbox?.querySelectorAll<HTMLButtonElement>('[role="option"]') ?? []);
	}

	function focusOption(index: number) {
		const options = optionButtons();
		if (!options.length) return;
		const clamped = Math.max(0, Math.min(index, options.length - 1));
		options[clamped].focus();
		options[clamped].scrollIntoView({ block: "nearest" });
	}

	function focusSelectedOrFirst() {
		const options = optionButtons();
		const selectedIndex = options.findIndex(option => option.dataset.versionId === value);
		focusOption(selectedIndex >= 0 ? selectedIndex : 0);
	}

	async function expandAll() {
		showAll = true;
		await tick();
		const selected = listbox?.querySelector<HTMLButtonElement>(`[data-version-id="${CSS.escape(value)}"]`);
		selected?.scrollIntoView({ block: "center" });
		focusSelectedOrFirst();
	}

	function openAndFocusSelected() {
		if (open) {
			focusSelectedOrFirst();
			return;
		}
		focusSelectedOnOpen = true;
		open = true;
	}

	function onListKeydown(event: KeyboardEvent) {
		const options = optionButtons();
		const current = options.indexOf(document.activeElement as HTMLButtonElement);
		if (event.key === "ArrowDown") {
			event.preventDefault();
			focusOption(current + 1);
		} else if (event.key === "ArrowUp") {
			event.preventDefault();
			if (current <= 0) trigger?.focus();
			else focusOption(current - 1);
		} else if (event.key === "Home") {
			event.preventDefault();
			focusOption(0);
		} else if (event.key === "End") {
			event.preventDefault();
			focusOption(options.length - 1);
		} else if (event.key === "PageDown") {
			event.preventDefault();
			focusOption(current + 10);
		} else if (event.key === "PageUp") {
			event.preventDefault();
			focusOption(current - 10);
		} else if (event.key.length === 1 && !event.ctrlKey && !event.metaKey && !event.altKey) {
			typeahead += event.key.toLowerCase();
			if (typeaheadTimer) clearTimeout(typeaheadTimer);
			typeaheadTimer = setTimeout(() => (typeahead = ""), 700);
			const match = visible.findIndex(version => version.id.toLowerCase().startsWith(typeahead));
			if (match >= 0) focusOption(match);
		}
	}

	$effect(() => {
		if (!open) {
			focusSelectedOnOpen = false;
			if (revealTimer) clearTimeout(revealTimer);
			return;
		}
		void tick().then(() => {
			if (!open) return;
			const selected = listbox?.querySelector<HTMLButtonElement>(`[data-version-id="${CSS.escape(value)}"]`);
			selected?.scrollIntoView({ block: "center" });
			if (focusSelectedOnOpen) {
				focusSelectedOnOpen = false;
				focusSelectedOrFirst();
			}
			if (revealTimer) clearTimeout(revealTimer);
			revealTimer = setTimeout(() => {
				if (open) panel?.scrollIntoView({ block: "nearest", behavior: motionReduced() ? "auto" : "smooth" });
			}, motionReduced() ? 0 : 250);
		});
	});

	onMount(() => {
		const escape = (event: KeyboardEvent) => {
			if (!open || event.key !== "Escape") return;
			event.preventDefault();
			event.stopPropagation();
			closeAndRestoreFocus();
		};
		const outside = (event: PointerEvent) => {
			const target = event.target;
			if (target instanceof Node && !root.contains(target)) close();
		};
		document.addEventListener("pointerdown", outside);
		window.addEventListener("keydown", escape, true);
		return () => {
			document.removeEventListener("pointerdown", outside);
			window.removeEventListener("keydown", escape, true);
			if (revealTimer) clearTimeout(revealTimer);
			if (typeaheadTimer) clearTimeout(typeaheadTimer);
		};
	});
</script>

<div class="relative min-w-0" bind:this={root}>
	<button bind:this={trigger} type="button" aria-haspopup="listbox" aria-expanded={open} aria-label={uiText("ui.be772845450077f0")} class="flex h-10 w-full items-center justify-between gap-3 rounded-md border bg-bg-subtle px-3.5 text-left transition-[border-color,background-color,transform] duration-150 ease-out hover:border-border-strong hover:bg-fg/[0.04] active:translate-y-px focus-visible:outline-2 focus-visible:outline-brand-400 {open ? 'border-brand-400/70' : 'border-border'}" onclick={() => (open ? close() : (open = true))} onkeydown={event => { if (event.key === "Escape" && open) { event.preventDefault(); event.stopPropagation(); closeAndRestoreFocus(); } if (event.key === "ArrowDown" || event.key === "ArrowUp") { event.preventDefault(); openAndFocusSelected(); } }}>
		<span class="min-w-0 truncate font-mono text-[13px] font-semibold text-fg">{value || (loading ? uiText("app.loading") : uiText("ui.a7114af0c26462f5"))}</span>
		<ChevronDown class="h-4 w-4 shrink-0 text-fg-muted transition-transform duration-200 ease-out {open ? 'rotate-180' : ''}" />
	</button>
	{#if open}
		<div bind:this={panel} role="group" aria-label={uiText("ui.be772845450077f0")} transition:slide={{ easing: quintOut, duration: motionReduced() ? 0 : 240 }} class="version-select-panel mt-2 overflow-hidden rounded-lg border border-border bg-bg-elevated">
			<div class="version-select-panel-inner flex flex-col">
				<div bind:this={listbox} class="custom-scrollbar overflow-y-auto overscroll-contain p-1.5 {showAll ? 'max-h-[320px]' : 'max-h-[264px]'}" role="listbox" tabindex="-1" aria-label={uiText("ui.be772845450077f0")} onkeydown={onListKeydown}>
					{#if loading && versions.length === 0}
						<p class="py-8 text-center text-xs text-fg-muted">{uiText("versionSelect.loadingVersions")}</p>
					{:else if visible.length === 0}
						<p class="py-8 text-center text-xs text-fg-muted">{uiText("versionSelect.noMatches")}</p>
					{:else}
						{#each visible as version (version.id)}
							{@const selected = value === version.id}
							<button type="button" role="option" data-version-id={version.id} aria-selected={selected} tabindex={selected || (!selectedVisible && version.id === visible[0]?.id) ? 0 : -1} class="flex h-9 w-full min-w-0 items-center justify-between gap-3 rounded-md px-3 text-left transition-[background-color,transform] duration-150 ease-out focus-visible:outline-2 focus-visible:outline-brand-400 active:scale-[0.995] {selected ? 'bg-brand-500/15' : 'hover:bg-fg/[0.04]'}" onclick={() => choose(version.id)}>
								<span class="min-w-0 truncate font-mono text-[13px] {selected ? 'font-semibold text-brand-300' : 'font-medium text-fg'}">{version.id}</span>
								{#if selected}<span class="version-check flex shrink-0"><Check class="h-4 w-4 text-brand-400" /></span>{/if}
							</button>
						{/each}
					{/if}
				</div>
				{#if hasHiddenVersions}
					<div class="border-t border-border px-3 py-2">
						<button type="button" aria-expanded={showAll} class="font-semibold text-brand-400 transition-[color,transform] duration-150 ease-out hover:text-brand-300 focus-visible:outline-2 focus-visible:outline-brand-400 active:scale-[0.97]" onclick={expandAll}>{uiText("versionSelect.showAllVersions")}</button>
					</div>
				{/if}
			</div>
		</div>
	{/if}
</div>

<style>
	.version-select-panel-inner { animation: version-select-reveal 220ms cubic-bezier(0.16, 1, 0.3, 1); }
	@keyframes version-select-reveal { from { opacity: 0; transform: translateY(-6px); } to { opacity: 1; transform: translateY(0); } }
	.version-check { animation: version-check-in 160ms cubic-bezier(0.16, 1, 0.3, 1); }
	@keyframes version-check-in { from { opacity: 0; transform: scale(0.6); } to { opacity: 1; transform: scale(1); } }
	:global(.no-ui-motion) .version-select-panel-inner,
	:global(.no-anim) .version-select-panel-inner,
	:global(.no-ui-motion) .version-check,
	:global(.no-anim) .version-check { animation: none; }
	@media (prefers-reduced-motion: reduce) {
		:global(html:not(.force-ui-motion)) .version-select-panel-inner,
		:global(html:not(.force-ui-motion)) .version-check { animation: none; }
	}
</style>
