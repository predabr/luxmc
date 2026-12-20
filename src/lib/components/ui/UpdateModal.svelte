<script lang="ts">
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { button } from "$lib/components/ui/button";
	import { onMount } from "svelte";
	import {
		X,
		Loader2,
		ArrowUpRight,
		CheckCircle2,
		ChevronDown,
		Copy,
		Check,
		Terminal
	} from "lucide-svelte";
	import { focusTrap } from "$lib/utils/focusTrap";
	import { startVisibleInterval } from "$lib/utils/visiblePolling";
	import { portal } from "$lib/actions/portal";
	import { updaterStore } from "$lib/stores/updater.svelte";
	import { settings } from "$lib/stores/settings.svelte";

	let showNotes = $state(false);
	let copiedCommand = $state(false);

	const busy = $derived(updaterStore.isUpdating || updaterStore.isRestarting);
	const isTerminalFallback = $derived(
		!updaterStore.isUpdating && updaterStore.updatePhase === "terminal" && Boolean(updaterStore.terminalCommand)
	);
	const showSystemPromptHint = $derived(
		updaterStore.updatePhase === "installing" &&
			(updaterStore.environment === "debian" ||
				updaterStore.environment === "rpm" ||
				updaterStore.environment === "pacman")
	);
	const activeStepIndex = $derived.by(() => {
		switch (updaterStore.updatePhase) {
			case "connecting":
			case "downloading":
				return 0;
			case "verifying":
				return 1;
			case "installing":
				return 2;
			case "restarting":
				return 3;
			default:
				return -1;
		}
	});
	const sizeLabel = $derived(
		updaterStore.totalBytes > 0 ? `${(updaterStore.totalBytes / 1048576).toFixed(1)} MB` : ""
	);
	const transferLabel = $derived(
		updaterStore.totalBytes > 0
			? `${(updaterStore.transferredBytes / 1048576).toFixed(1)} / ${(updaterStore.totalBytes / 1048576).toFixed(1)} MB`
			: updaterStore.transferredBytes > 0
				? `${(updaterStore.transferredBytes / 1048576).toFixed(1)} MB`
				: ""
	);
	const pulseProgress = $derived(
		updaterStore.updatePhase === "connecting" ||
			updaterStore.updatePhase === "verifying" ||
			updaterStore.updatePhase === "installing"
	);

	function close() {
		if (!updaterStore.isRestarting) {
			showNotes = false;
			updaterStore.showModal = false;
		}
	}

	async function copyTerminalCommand() {
		if (!updaterStore.terminalCommand) return;
		try {
			await navigator.clipboard.writeText(updaterStore.terminalCommand);
			copiedCommand = true;
			setTimeout(() => {
				copiedCommand = false;
			}, 1800);
		} catch {}
	}

	onMount(() => {
		const timer = setTimeout(() => {
			if (settings.value.autoCheckUpdates !== false) void updaterStore.check(false);
		}, 3500);
		const stopInterval = startVisibleInterval(() => {
			if (settings.value.autoCheckUpdates !== false) void updaterStore.check(false);
		}, 1_800_000, { catchUp: "when-due" });
		return () => {
			clearTimeout(timer);
			stopInterval();
		};
	});
</script>

{#if updaterStore.showModal}
	<div
		use:portal
		class="fixed inset-0 z-[100] flex items-center justify-center bg-bg-overlay/65 p-4"
		role="dialog"
		aria-modal="true"
		aria-labelledby="update-title"
		use:focusTrap
		tabindex="-1"
		onkeydown={(event) => {
			if (event.key === "Escape") {
				event.stopPropagation();
				close();
			}
		}}
		onclick={(event) => {
			if (event.target === event.currentTarget) close();
		}}
	>
		<section
			class="relative w-full max-w-[392px] overflow-hidden rounded-2xl border border-fg/12 bg-bg-elevated shadow-elevated"
		>
			<div class="h-0.5 w-full bg-gradient-to-r from-brand-500/80 via-brand-300/60 to-transparent"></div>
			<div class="p-5">
				<div class="flex items-start justify-between gap-3">
					<div class="flex items-center gap-3">
						<span class="grid h-9 w-9 shrink-0 place-items-center rounded-xl border border-brand-400/25 bg-brand-500/12 text-brand-300">
							{#if updaterStore.isRestarting}
								<CheckCircle2 class="h-4 w-4 text-success" />
							{:else if isTerminalFallback}
								<Terminal class="h-4 w-4" />
							{:else if updaterStore.isUpdating}
								<Loader2 class="h-4 w-4 animate-spin" />
							{:else}
								<ArrowUpRight class="h-4 w-4" />
							{/if}
						</span>
						<div>
							<h2 id="update-title" class="text-sm font-bold tracking-tight text-fg">
								{#if updaterStore.isRestarting}
									Reiniciando Luxmc…
								{:else if updaterStore.isUpdating}
									Atualizando Luxmc…
								{:else if isTerminalFallback}
									Concluir no terminal
								{:else}
									Nova atualização disponível
								{/if}
							</h2>
							<div class="mt-1 flex flex-wrap items-center gap-1.5 font-mono text-[11px] tabular-nums text-fg-muted">
								<span>v{updaterStore.currentVersion}</span>
								<span class="text-fg-subtle">→</span>
								<span class="rounded-md bg-brand-500/15 px-1.5 py-0.5 font-bold text-brand-300">v{updaterStore.latestVersion}</span>
								{#if sizeLabel}
									<span class="text-fg-subtle">· {sizeLabel}</span>
								{/if}
							</div>
						</div>
					</div>
					{#if !busy}
						<button
							type="button"
							class="grid h-7 w-7 cursor-pointer place-items-center rounded-lg text-fg-muted transition-colors hover:bg-fg/10 hover:text-fg"
							aria-label={uiText("common.close")}
							onclick={close}
						>
							<X class="h-4 w-4" />
						</button>
					{/if}
				</div>

				{#if updaterStore.releaseNotes && !busy && !isTerminalFallback}
					<div class="mt-3.5">
						<button
							type="button"
							class="inline-flex cursor-pointer items-center gap-1 text-[11px] font-medium text-fg-muted transition-colors hover:text-fg"
							onclick={() => {
								showNotes = !showNotes;
							}}
						>
							<span>{showNotes ? "Ocultar novidades" : "Ver novidades"}</span>
							<ChevronDown class={`h-3.5 w-3.5 transition-transform duration-150 ${showNotes ? "rotate-180" : ""}`} />
						</button>
						{#if showNotes}
							<div class="mt-2 max-h-36 overflow-y-auto rounded-xl border border-fg/10 bg-fg/[0.03] px-3 py-2 text-[11.5px] leading-relaxed text-fg-muted whitespace-pre-line">
								{updaterStore.releaseNotes}
							</div>
						{/if}
					</div>
				{/if}

				{#if updaterStore.updateError && !busy}
					<div class="mt-3.5 rounded-xl border border-danger/25 bg-danger/10 px-3 py-2 text-[11.5px] text-danger">
						<p class="font-semibold">Não foi possível concluir a atualização</p>
						<p class="mt-0.5 text-danger/90">{updaterStore.updateError}</p>
					</div>
				{/if}

				{#if busy}
					<div class="mt-4" role="status" aria-live="polite">
						<div class="mb-2.5 grid grid-cols-3 gap-1.5 text-[10.5px] font-medium">
							{#each ["Baixar", "Verificar", "Instalar"] as stepLabel, index}
								{@const completed = activeStepIndex > index}
								{@const current = activeStepIndex === index}
								<div class="flex items-center gap-1.5 rounded-lg border border-fg/8 bg-fg/[0.03] px-2 py-1">
									<span
										class={`h-1.5 w-1.5 rounded-full ${
											completed
												? "bg-success"
												: current
													? "animate-pulse bg-brand-400"
													: "bg-fg/20"
										}`}
									></span>
									<span class={completed || current ? "text-fg" : "text-fg-subtle"}>{stepLabel}</span>
								</div>
							{/each}
						</div>

						<div class="flex items-center justify-between gap-2 text-[11.5px] text-fg-muted">
							<span class="truncate">{updaterStore.statusText || "Preparando atualização..."}</span>
							<span class="shrink-0 font-mono font-bold tabular-nums text-brand-300">
								{updaterStore.progressPercent}%
							</span>
						</div>
						<div
							role="progressbar"
							aria-valuemin="0"
							aria-valuemax="100"
							aria-valuenow={updaterStore.progressPercent}
							class="mt-2 h-1.5 overflow-hidden rounded-full bg-fg/10"
						>
							<div
								class={`h-full rounded-full transition-[width] duration-150 ${
									updaterStore.isRestarting
										? "bg-success"
										: pulseProgress
											? "animate-pulse bg-brand-400"
											: "bg-brand-500"
								}`}
								style:width={`${updaterStore.progressPercent}%`}
							></div>
						</div>
						{#if transferLabel || showSystemPromptHint}
							<div class="mt-2 flex items-center justify-between gap-2 text-[11px] text-fg-subtle">
								<span>{showSystemPromptHint ? "Confirme a autorização do sistema." : ""}</span>
								{#if transferLabel}
									<span class="ml-auto font-mono tabular-nums">{transferLabel}</span>
								{/if}
							</div>
						{/if}
						{#if !updaterStore.isRestarting}
							<div class="mt-3 flex justify-end">
								<button
									type="button"
									class={button({ variant: "ghost", size: "sm", class: "rounded-xl text-xs" })}
									onclick={close}
								>
									Continuar em segundo plano
								</button>
							</div>
						{/if}
					</div>
				{:else if isTerminalFallback}
					<div class="mt-4">
						<p class="text-[11.5px] text-fg-muted">
							O gerenciador gráfico de permissão não está disponível. Execute no terminal:
						</p>
						<div class="mt-2 flex items-center gap-2 rounded-xl border border-fg/12 bg-fg/[0.04] px-3 py-2">
							<code class="flex-1 overflow-x-auto font-mono text-[11px] text-fg whitespace-nowrap">
								{updaterStore.terminalCommand}
							</code>
							<button
								type="button"
								class="inline-flex shrink-0 cursor-pointer items-center gap-1 rounded-lg border border-fg/12 bg-bg-elevated px-2 py-1 text-[11px] font-medium text-fg transition-colors hover:bg-fg/10"
								onclick={copyTerminalCommand}
							>
								{#if copiedCommand}
									<Check class="h-3 w-3 text-success" />
									<span>Copiado</span>
								{:else}
									<Copy class="h-3 w-3" />
									<span>Copiar</span>
								{/if}
							</button>
						</div>
						<div class="mt-4 flex justify-end">
							<button
								type="button"
								class={button({ variant: "ghost", size: "sm", class: "rounded-xl" })}
								onclick={close}
							>
								Fechar
							</button>
						</div>
					</div>
				{:else}
					<div class="mt-5 flex items-center gap-2">
						<button
							type="button"
							class={button({ variant: "primary", size: "sm", class: "flex-1 rounded-xl" })}
							disabled={!updaterStore.downloadUrl}
							onclick={() => updaterStore.startUpdate()}
						>
							<ArrowUpRight class="h-3.5 w-3.5" />
							{updaterStore.updateError ? "Tentar atualizar novamente" : "Atualizar agora"}
						</button>
						<button
							type="button"
							class={button({ variant: "ghost", size: "sm", class: "rounded-xl" })}
							onclick={close}
						>
							Depois
						</button>
					</div>
				{/if}
			</div>
		</section>
	</div>
{/if}
