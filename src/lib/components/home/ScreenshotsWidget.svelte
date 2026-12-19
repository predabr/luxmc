<script lang="ts">
import { translateUi as uiText, currentUiLocale } from "$lib/i18n/useTranslation.svelte";
    import { button as launcherButton } from "$lib/components/ui/button";
    import { z } from "zod";
	import { Camera, Image, ExternalLink, ChevronLeft, ChevronRight } from "lucide-svelte";
	import { goto } from "$app/navigation";
	import { onMount } from "svelte";

	type Screenshot = {
		id: string;
		url: string;
		timestamp: string;
	};

	let screenshots = $state<Screenshot[]>([]);
	let loading = $state(true);
	let scrollEl = $state<HTMLDivElement | null>(null);

	onMount(async () => {
		try {
			const saved = localStorage.getItem("luxmc_screenshots");
			if (saved) {
				const data = z.array(z.object({ id: z.union([z.string(), z.number()]).optional(), url: z.string().optional(), path: z.string().optional(), timestamp: z.union([z.string(), z.number()]).optional() })).parse(JSON.parse(saved));
				if (Array.isArray(data)) {
					screenshots = data.slice(0, 10).map((s) => ({
						id: String(s.id || Date.now()),
						url: s.url || s.path || "",
						timestamp: s.timestamp ? new Date(s.timestamp).toLocaleDateString(currentUiLocale(), { day: "2-digit", month: "short" }) : ""
					}));
				}
			}
		} catch {
			// ignore
		} finally {
			loading = false;
		}
	});

	function scroll(dir: "left" | "right") {
		if (!scrollEl) return;
		const amount = 220;
		scrollEl.scrollBy({ left: dir === "left" ? -amount : amount, behavior: "smooth" });
	}
</script>

<section class="space-y-3">
	<div class="flex items-center justify-between gap-2">
		<h2 class="text-xs font-semibold uppercase tracking-wide text-fg-subtle">
			{uiText("files.screenshots")}
		</h2>
		{#if screenshots.length > 0}
			<div class="flex items-center gap-1">
				<button
					type="button"
					class={launcherButton({ variant: "ghost", size: "iconSm" })}
					onclick={() => scroll("left")}
				>
					<ChevronLeft class="w-3 h-3" />
				</button>
				<button
					type="button"
					class={launcherButton({ variant: "ghost", size: "iconSm" })}
					onclick={() => scroll("right")}
				>
					<ChevronRight class="w-3 h-3" />
				</button>
				<a
					href="/screenshots"
					class="ml-1 text-[11px] font-medium text-fg-muted transition-colors hover:text-fg"
				>
					{uiText("ui.1687a2e63017520d")}
				</a>
			</div>
		{/if}
	</div>

	{#if loading}
		<div class="flex gap-3 overflow-hidden">
			{#each [1, 2, 3] as _}
				<div class="h-28 w-40 shrink-0 rounded-md border border-border bg-bg-subtle"></div>
			{/each}
		</div>
	{:else if screenshots.length === 0}
		<div class="flex flex-col items-center gap-3 rounded-lg border border-border bg-bg-elevated px-6 py-12 text-center">
			<Image class="h-10 w-10 text-fg-subtle" />
			<p class="text-sm font-semibold text-fg">{uiText("ui.1c944f552cd8e61b")}</p>
			<p class="text-xs text-fg-muted">{uiText("ui.c91df366ae337aea")}</p>
		</div>
	{:else}
		<div
			bind:this={scrollEl}
			class="flex gap-3 overflow-x-auto custom-scrollbar pb-1 scroll-smooth"
			style="scrollbar-width: none; -ms-overflow-style: none;"
		>
			{#each screenshots as shot (shot.id)}
				<div class="group relative h-28 w-40 shrink-0 cursor-pointer overflow-hidden rounded-md border border-border bg-bg-elevated transition-colors hover:border-border-strong">
					{#if shot.url}
						<img loading="lazy" decoding="async" src={shot.url} alt={uiText("ui.029320ad166c1807")} class="h-full w-full object-cover" />
					{:else}
						<div class="flex h-full w-full items-center justify-center">
							<Camera class="w-6 h-6 text-fg-subtle" />
						</div>
					{/if}
					{#if shot.timestamp}
						<span class="absolute bottom-1.5 left-2 rounded-full bg-bg-overlay/85 px-2 py-0.5 text-[10px] font-medium text-fg">
							{shot.timestamp}
						</span>
					{/if}
				</div>
			{/each}
		</div>
	{/if}
</section>
