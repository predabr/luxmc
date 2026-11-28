<script lang="ts">
	import type { PackCollection, PackEntry } from "$lib/api/social";
	import { instancePackReference } from "$lib/api/studio";
	import { modsProjectDetails } from "$lib/api/mods";
	import { modpackInstallation } from "$lib/stores/modpackInstallation.svelte";
	import { profiles } from "$lib/stores/profiles.svelte";
	import { translateUi as t } from "$lib/i18n/useTranslation.svelte";
	import { button } from "$lib/components/ui/button";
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

<section class="space-y-3.5 rounded-md border border-fg/10 bg-bg-subtle/35 p-4 sm:p-5">
	<div class="flex flex-wrap items-center justify-between gap-2 border-b border-fg/[0.08] pb-3">
		<div>
			<h3 class="flex items-center gap-2 text-sm font-bold text-fg">
				<Library class="h-4 w-4 text-brand-400" />
				{t("studio.collections")}
			</h3>
			<p class="mt-0.5 text-xs text-fg-muted">{t("studio.collectionsHelp")}</p>
		</div>
		{#if editing}
			<span class="rounded-xs border border-fg/12 bg-bg/60 px-2.5 py-1 font-mono text-[11px] font-semibold text-fg-muted">
				{value.length}/{maximum}
			</span>
		{/if}
	</div>

	{#if error}
		<p role="alert" class="rounded-sm border border-danger/30 bg-danger/10 p-2.5 text-xs text-danger">{error}</p>
	{/if}

	{#if editing}
		<div class="flex gap-2">
			<input
				aria-label={t("studio.collectionName")}
				bind:value={title}
				maxlength="80"
				disabled={disabled || busy}
				class="h-9 min-w-0 flex-1 rounded-sm border border-fg/12 bg-bg/75 px-3 text-xs text-fg outline-none transition-colors focus:border-brand-400/65"
				placeholder={t("studio.collectionName")}
			/>
			<button
				type="button"
				class="inline-flex h-9 shrink-0 cursor-pointer items-center gap-1.5 rounded-sm border border-fg/14 bg-bg-elevated px-3 text-xs font-semibold text-fg hover:border-brand-400/50 disabled:opacity-45"
				aria-label={t("common.add")}
				disabled={disabled || busy || !title.trim() || value.length >= maximum}
				onclick={() => {
					value = [...value, { id: crypto.randomUUID(), title: title.trim(), description: "", entries: [] }];
					title = "";
				}}
			>
				<Plus class="h-3.5 w-3.5 text-brand-400" />
				Nova coleção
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
		<div class="rounded-sm border border-dashed border-fg/15 bg-bg/35 px-4 py-5 text-center text-xs text-fg-muted">
			Crie coleções de modpacks vinculados para que seus amigos instalem com 1 clique pelo seu perfil.
		</div>
	{/if}

	{#each value as collection (collection.id)}
		<article class="space-y-3 rounded-sm border border-fg/12 bg-bg/65 p-3.5">
			<div class="flex items-center justify-between gap-3">
				<h4 class="min-w-0 truncate text-xs font-bold text-fg">{collection.title}</h4>
				{#if editing}
					<button
						type="button"
						class="grid h-7 w-7 cursor-pointer place-items-center rounded-xs border border-danger/25 bg-danger/10 text-danger hover:bg-danger/20"
						aria-label={t("common.remove") + ": " + collection.title}
						disabled={disabled || busy}
						onclick={() => (value = value.filter((item) => item.id !== collection.id))}
					>
						<X class="h-3.5 w-3.5" />
					</button>
				{/if}
			</div>

			{#if editing}
				<label class="block text-[11px] font-medium text-fg-muted">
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
						class="mt-1.5 w-full rounded-sm border border-fg/12 bg-bg-elevated p-2.5 text-xs text-fg outline-none focus:border-brand-400/65"
					></textarea>
				</label>
			{:else if collection.description}
				<p class="whitespace-pre-wrap text-xs leading-relaxed text-fg-muted">{collection.description}</p>
			{/if}

			{#each collection.entries as entry}
				<div class="flex items-center gap-2.5 rounded-xs border border-fg/10 bg-bg-elevated/80 px-3 py-2">
					<Link2 class="h-3.5 w-3.5 shrink-0 text-brand-400" />
					<div class="min-w-0 flex-1">
						<p class="truncate text-xs font-semibold text-fg">{entry.name}</p>
						<p class="mt-0.5 truncate font-mono text-[10px] text-fg-subtle">{entry.source} · {entry.projectId}</p>
					</div>
					{#if editing}
						<button
							type="button"
							disabled={disabled || busy}
							aria-label={t("common.remove") + ": " + entry.name}
							class="grid h-7 w-7 cursor-pointer place-items-center rounded-xs text-danger hover:bg-danger/15"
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
							class={button({ variant: "secondary", size: "icon", class: "h-8 w-8" })}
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
					class={button({ variant: "secondary", size: "sm" })}
					onclick={() => void add(collection)}
				>
					<Plus class="h-3.5 w-3.5" />
					{t("studio.addLinked")}
				</button>
			{/if}
		</article>
	{/each}
</section>
