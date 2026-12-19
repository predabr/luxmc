<script lang="ts">
import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
    import { button as launcherButton } from "$lib/components/ui/button";
	import { Download, PackagePlus, Layers } from "lucide-svelte";
	import type { ModVersion } from "$lib/api";

	let {
		versions = [],
		showAll = $bindable(false),
		contentType = "Mod",
		onInstall,
		loading = false,
		error = '',
		hasMore = false,
		onLoadMore,
		onRetry
	}: {
		versions: ModVersion[];
		showAll?: boolean;
		contentType?: string;
		onInstall: (versionId: string) => void;
		loading?: boolean;
		error?: string;
		hasMore?: boolean;
		onLoadMore?: () => void;
		onRetry?: () => void;
	} = $props();

	function formatBytes(bytes: number): string {
		if (!bytes || bytes === 0) return "0 B";
		const k = 1024;
		const sizes = ["B", "KB", "MB", "GB"];
		const i = Math.floor(Math.log(bytes) / Math.log(k));
		return `${parseFloat((bytes / Math.pow(k, i)).toFixed(1))} ${sizes[i]}`;
	}

	const displayedVersions = $derived(showAll ? versions : versions.slice(0, 30));
	const isModpack = $derived(contentType === "Modpack");
</script>

{#if loading && versions.length === 0}
	<p class="flex items-center gap-3 rounded-3xl border border-fg/10 bg-bg-elevated p-6 text-sm font-medium text-fg/70" role="status"><span class="h-5 w-5 shrink-0 animate-spin rounded-full border-2 border-brand-400 border-t-transparent motion-reduce:animate-none" aria-hidden="true"></span>{uiText('compatibility.loading')}</p>
{:else if versions.length === 0 && !error}
	<div class="bg-bg-elevated border border-fg/10 rounded-3xl p-12 text-center text-fg/50 text-sm">
		<Layers class="w-12 h-12 text-fg/20 mx-auto mb-4" />
		<p>{uiText("ui.9135dcfa3a4a2e7f")}</p>
	</div>
{:else}
	<div class="animate-fade-in bg-bg-elevated border border-fg/10 rounded-3xl overflow-hidden shadow-md">
		<div class="divide-y divide-white/5">
			{#each displayedVersions as ver (ver.id)}
				{@const file = ver.files[0]}
				<div class="px-5 py-4 sm:px-6 sm:py-5 flex flex-col sm:flex-row items-stretch sm:items-center justify-between hover:bg-fg/[0.03] transition-colors duration-150 motion-reduce:transition-none gap-4">
					<div class="min-w-0">
						<div class="flex items-center gap-2">
							<h4 class="text-sm font-bold text-fg truncate" title={ver.name || ver.versionNumber}>{ver.name || ver.versionNumber}</h4>
							{#if ver.versionNumber && ver.name !== ver.versionNumber}
								<span class="text-[11px] font-mono px-2.5 py-1 rounded-md bg-fg/5 border border-fg/10 text-fg/65 shrink-0">
									{ver.versionNumber}
								</span>
							{/if}
						</div>
						<div class="flex flex-wrap items-center gap-x-2 gap-y-1 text-xs text-fg/50 mt-1.5 font-mono">
							{#if file}
								<span class="truncate" title={file.filename}>{file.filename}</span>
								<span>•</span>
								<span>{formatBytes(file.size)}</span>
							{/if}
						</div>
						<div class="mt-3 flex flex-wrap gap-2 text-[11px] font-medium text-fg/75">
							{#each ver.loaders ?? [] as loader, loaderIndex (loaderIndex)}<span class="rounded-lg border border-brand-400/25 bg-brand-400/10 px-2.5 py-1 capitalize text-brand-400">{loader}</span>{/each}
							{#each ver.gameVersions ?? [] as mcVersion, mcIndex (mcIndex)}<span class="rounded-lg border border-fg/10 px-2.5 py-1">MC {mcVersion}</span>{/each}
							{#if ver.releaseType}<span class="rounded-lg border border-fg/10 px-2.5 py-1">{uiText(`compatibility.${ver.releaseType}`)}</span>{/if}
						</div>
					</div>

					<button
						type="button"
						class={launcherButton({ variant: "primary", size: "lg", class: "h-11 min-w-32 px-6 text-sm rounded-xl shrink-0 flex items-center justify-center gap-2" })}
						disabled={!file?.url}
						onclick={() => onInstall(ver.id)}
					>
						{#if isModpack}
							<PackagePlus class="w-[18px] h-[18px]" />
							<span>{uiText("common.create")}</span>
						{:else}
							<Download class="w-[18px] h-[18px]" />
							<span>{uiText("mods.install")}</span>
						{/if}
					</button>
				</div>
			{/each}
		</div>
		{#if !showAll && versions.length > 30}
			<div class="p-4 text-center border-t border-fg/10 bg-fg/[0.01]">
				<button
					type="button"
					class={launcherButton({ variant: "secondary", size: "md", class: "h-11 px-6 text-sm" })}
					onclick={() => showAll = true}
				>
					{uiText("ui.c52bf495166dfc20")} {versions.length} {uiText("ui.e270e835d3dd8b85")}
				</button>
			</div>
		{/if}
	</div>
{/if}
{#if error}
	<div class="rounded-3xl border border-danger/25 bg-danger/5 p-5 space-y-4" role="alert">
		<p class="text-sm text-fg/80">{uiText('compatibility.failed')}</p>
		{#if onRetry}<button type="button" class={launcherButton({variant: 'secondary', size: 'md', class: 'h-11 px-6 text-sm'})} onclick={onRetry} disabled={loading}>{uiText('compatibility.retry')}</button>{/if}
	</div>
{/if}
{#if hasMore && onLoadMore}
	<button type="button" class={launcherButton({variant: 'secondary', size: 'lg', block: true, class: 'h-12 text-sm rounded-xl'})} onclick={() => { showAll = true; onLoadMore?.(); }} disabled={loading}>{uiText(loading ? 'compatibility.loading' : 'compatibility.loadMore')}</button>
{/if}
