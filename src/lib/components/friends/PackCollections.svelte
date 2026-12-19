<script lang="ts">
	import type { PackCollection, PackEntry } from "$lib/api/social";
	import { instancePackReference } from "$lib/api/studio";
	import { modsProjectDetails } from "$lib/api/mods";
	import { modpackInstallation } from "$lib/stores/modpackInstallation.svelte";
	import { profiles } from "$lib/stores/profiles.svelte";
	import { translateUi as t } from "$lib/i18n/useTranslation.svelte";
	import GlassSelect from "$lib/components/ui/GlassSelect.svelte";
	import { Library, Plus, Download, X, Link2 } from "lucide-svelte";

	let {
		value = $bindable([]),
		editing = false,
		disabled = false,
		maximum = 6
	}: {
		maximum?: number;
		value?: PackCollection[];
		editing?: boolean;
		disabled?: boolean;
	} = $props();

	let title = $state("");
	let selected = $state("");
	let busy = $state(false);
	let error = $state("");

	async function add(collection: PackCollection) {
		if (!selected || busy) return;
		busy = true;
		error = "";
		try {
			const entry = await instancePackReference(selected);
			if (!entry) throw new Error(t("studio.linkedOnly"));
			if (
				collection.entries.some(
					(item) =>
						item.source === entry.source &&
						item.projectId === entry.projectId &&
						item.versionId === entry.versionId
				)
			) {
				return;
			}
			value = value.map((item) =>
				item.id === collection.id ? { ...item, entries: [...item.entries, entry] } : item
			);
		} catch (cause) {
			error = String(cause);
		} finally {
			busy = false;
		}
	}

	async function install(entry: PackEntry) {
		if (busy) return;
		busy = true;
		error = "";
		try {
			const project = await modsProjectDetails(entry.projectId, entry.source);
			await modpackInstallation.start(
				{
					sourceId: entry.projectId,
					source: entry.source,
					title: entry.name,
					slug: project.slug,
					description: project.description,
					iconUrl: project.iconUrl,
					bannerUrl: null,
					downloads: project.downloads,
					author: project.author?.name || null,
					versions: project.gameVersions,
					categories: project.categories
				},
				entry.name,
				0,
				"",
				entry.versionId
			);
		} catch (cause) {
			error = String(cause);
		} finally {
			busy = false;
		}
	}
</script>

<section class="space-y-4 rounded-[12px] border border-fg/[0.07] bg-fg/[0.025] p-4 sm:p-5">
	<div class="flex flex-wrap items-center justify-between gap-2 pb-1">
		<div>
			<h3 class="flex items-center gap-2 text-sm font-semibold tracking-tight text-fg">
				<Library class="h-4 w-4 text-brand-400" />
				{t("studio.collections")}
			</h3>
			<p class="mt-0.5 text-xs text-fg-muted">{t("studio.collectionsHelp")}</p>
		</div>
		{#if editing}
			<span class="rounded-[8px] bg-bg/80 px-2.5 py-1 font-mono text-[11px] font-medium tabular-nums text-fg-muted">
				{value.length}/{maximum}
			</span>
		{/if}
	</div>

	{#if error}
		<p role="alert" class="rounded-[10px] border border-danger/25 bg-danger/10 p-2.5 text-xs text-danger">{error}</p>
	{/if}

	{#if editing}
		<div class="flex gap-2">
			<input
				aria-label={t("studio.collectionName")}
				bind:value={title}
				maxlength="80"
				disabled={disabled || busy}
				class="h-9 min-w-0 flex-1 rounded-[10px] border border-fg/[0.08] bg-bg/80 px-3 text-xs text-fg outline-none transition-colors placeholder:text-fg-subtle focus:border-brand-400/70"
				placeholder={t("studio.collectionName")}
			/>
			<button
				type="button"
				class="inline-flex h-9 shrink-0 cursor-pointer items-center gap-1.5 rounded-[10px] bg-fg/[0.06] px-3.5 text-xs font-medium text-fg transition-colors hover:bg-fg/10 disabled:opacity-45"
				aria-label={t("common.add")}
				disabled={disabled || busy || !title.trim() || value.length >= maximum}
				onclick={() => {
					value = [...value, { id: crypto.randomUUID(), title: title.trim(), description: "", entries: [] }];
					title = "";
				}}
			>
				<Plus class="h-3.5 w-3.5 text-brand-400" />
				{t("studio.newCollection")}
			</button>
		</div>
		{#if value.length > 0 && profiles.list.length > 0}
			<GlassSelect
				bind:value={selected}
				options={profiles.list.map((profile) => ({ value: profile.id, label: profile.name }))}
				label={t("studio.chooseLinked")}
				disabled={disabled || busy}
			/>
		{/if}
	{/if}

	{#if value.length === 0 && editing}
		<div class="rounded-[10px] border border-dashed border-fg/10 bg-bg/40 px-4 py-5 text-center text-xs leading-relaxed text-fg-muted">
			{t("studio.collectionsEmpty")}
		</div>
	{/if}

	{#each value as collection (collection.id)}
		<article class="space-y-3 rounded-[10px] border border-fg/[0.07] bg-bg/65 p-3.5">
			<div class="flex items-center justify-between gap-3">
				<h4 class="min-w-0 truncate text-xs font-semibold text-fg">{collection.title}</h4>
				{#if editing}
					<button
						type="button"
						class="grid h-7 w-7 cursor-pointer place-items-center !rounded-[8px] bg-danger/10 text-danger transition-colors hover:bg-danger/20 disabled:opacity-40"
						aria-label={t("common.remove") + ": " + collection.title}
						disabled={disabled || busy}
						onclick={() => (value = value.filter((item) => item.id !== collection.id))}
					>
						<X class="h-3.5 w-3.5" />
					</button>
				{/if}
			</div>

			{#if editing}
				<label class="block text-xs font-medium text-fg-muted">
					{t("publicProfile.about")}
					<textarea
						maxlength="240"
						rows="2"
						disabled={disabled || busy}
						value={collection.description}
						oninput={(event) =>
							(value = value.map((item) =>
								item.id === collection.id ? { ...item, description: event.currentTarget.value } : item
							))}
						class="mt-1.5 w-full rounded-[10px] border border-fg/[0.08] bg-bg/80 p-2.5 text-xs text-fg outline-none transition-colors focus:border-brand-400/70"
					></textarea>
				</label>
			{:else if collection.description}
				<p class="whitespace-pre-wrap text-xs leading-relaxed text-fg-muted">{collection.description}</p>
			{/if}

			{#each collection.entries as entry}
				<div class="flex items-center gap-2.5 rounded-[10px] border border-fg/[0.06] bg-bg-elevated/80 px-3 py-2">
					<Link2 class="h-3.5 w-3.5 shrink-0 text-brand-400" />
					<div class="min-w-0 flex-1">
						<p class="truncate text-xs font-medium text-fg">{entry.name}</p>
						<p class="mt-0.5 truncate font-mono text-[10px] text-fg-subtle">{entry.source} · {entry.projectId}</p>
					</div>
					{#if editing}
						<button
							type="button"
							disabled={disabled || busy}
							aria-label={t("common.remove") + ": " + entry.name}
							class="grid h-7 w-7 cursor-pointer place-items-center !rounded-[8px] text-danger transition-colors hover:bg-danger/15 disabled:opacity-40"
							onclick={() =>
								(value = value.map((item) =>
									item.id === collection.id
										? { ...item, entries: item.entries.filter((candidate) => candidate !== entry) }
										: item
								))}
						>
							<X class="h-3.5 w-3.5" />
						</button>
					{:else}
						<button
							type="button"
							disabled={disabled || busy}
							aria-label={t("studio.installExact") + ": " + entry.name}
							class="grid h-8 w-8 cursor-pointer place-items-center !rounded-[8px] bg-fg/[0.06] text-fg transition-colors hover:bg-fg/10 disabled:opacity-45"
							onclick={() => void install(entry)}
						>
							<Download class="h-3.5 w-3.5" />
						</button>
					{/if}
				</div>
			{/each}

			{#if editing}
				<button
					type="button"
					disabled={disabled || busy || !selected || collection.entries.length >= 8}
					class="inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-[10px] bg-fg/[0.06] px-3 text-xs font-medium text-fg transition-colors hover:bg-fg/10 disabled:opacity-45"
					onclick={() => void add(collection)}
				>
					<Plus class="h-3.5 w-3.5 text-brand-400" />
					{t("studio.addLinked")}
				</button>
			{/if}
		</article>
	{/each}
</section>
