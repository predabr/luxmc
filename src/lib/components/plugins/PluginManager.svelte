<script lang="ts">
	import { onMount } from "svelte";
	import {
		AlertTriangle,
		Check,
		ChevronDown,
		ExternalLink,
		FolderOpen,
		Link2,
		Loader2,
		Image as ImageIcon,
		Pencil,
		Plus,
		Puzzle,
		RefreshCw,
		Rocket,
		ShieldCheck,
		ShieldX,
		Trash2,
		Power,
		PowerOff,
		Users
	} from "lucide-svelte";
	import { goto } from "$app/navigation";
	import { button as launcherButton } from "$lib/components/ui/button";
	import { plugins, covers } from "$lib/stores/plugins.svelte";
	import { membershipState } from "$lib/stores/membership.svelte";
	import { open as openDialog } from "@tauri-apps/plugin-dialog";
	import { toast } from "$lib/stores/toasts.svelte";
	import { useTranslation } from "$lib/i18n/useTranslation.svelte";

	let { showHeader = true, catalogOnly = false }: { showHeader?: boolean; catalogOnly?: boolean } = $props();
	const { t } = useTranslation();

	let manualUrl = $state("");
	let showManual = $state(false);

	onMount(() => {
		plugins.notify = (message, kind) => toast(message, kind ?? "info");
		void plugins.init();
	});

	const busy = $derived(plugins.busyId);
	const premium = $derived(membershipState.owner || membershipState.paid || membershipState.current?.plan === "plus" || membershipState.current?.plan === "pro");
	const catalogPlugins = $derived([...(plugins.registry?.plugins ?? [])].sort((first, second) => {
		const firstScore = Number(plugins.installedId(first.id)) * 2 + Number(first.tags.includes("oficial"));
		const secondScore = Number(plugins.installedId(second.id)) * 2 + Number(second.tags.includes("oficial"));
		return secondScore - firstScore || first.name.localeCompare(second.name);
	}));

	async function pickCover(id: string) {
		if (!premium) {
			toast(t("plugins.coverPremium"), "info");
			return;
		}
		const path = await openDialog({ multiple: false, filters: [{ name: t("plugins.cover"), extensions: ["png", "jpg", "jpeg", "gif", "webp"] }] }).catch(() => null);
		if (typeof path === "string") await plugins.setCover(id, path, premium);
	}

	function bytes(value: number) {
		if (value > 1024 * 1024) return `${(value / (1024 * 1024)).toFixed(1)} MB`;
		if (value > 1024) return `${Math.round(value / 1024)} KB`;
		return `${value} B`;
	}

	function scanLabel(record: (typeof plugins.records)[number]) {
		if (!record.scan.clean) return t("plugins.shieldBlocked");
		if (record.scan.findings.length > 0) return t("plugins.shieldWarn");
		return t("plugins.shieldClean");
	}
</script>

<section class="plugins-manager flex flex-col gap-5">
	{#if showHeader}
		<header class="flex flex-wrap items-start gap-4">
			<span class="flex h-12 w-12 shrink-0 items-center justify-center rounded-2xl border border-brand-500/35 bg-surface-raised text-brand-400"><Puzzle class="h-6 w-6" /></span>
			<div class="min-w-0 flex-1">
				<p class="page-eyebrow">Luxmc</p>
				<h2 class="mt-1 text-2xl font-semibold tracking-tight text-fg">{t("plugins.title")}</h2>
				<p class="mt-1.5 max-w-2xl text-sm leading-relaxed text-fg-muted">{t("plugins.subtitle")}</p>
			</div>
			<div class="flex flex-wrap items-center gap-2">
				<button type="button" class={launcherButton({ variant: "primary", size: "md", class: "gap-2" })} onclick={() => goto("/plugins/editor")}>
					<Plus class="h-[18px] w-[18px]" /> {t("plugins.create")}
				</button>
				<button type="button" class={launcherButton({ variant: "secondary", size: "md", class: "gap-2" })} onclick={() => plugins.openFolder()}>
					<FolderOpen class="h-[18px] w-[18px]" /> {t("plugins.openFolder")}
				</button>
				<button type="button" class={launcherButton({ variant: "tinted", size: "md", class: "gap-2" })} disabled={plugins.scanning} onclick={() => plugins.scanAll()}>
					{#if plugins.scanning}<Loader2 class="h-[18px] w-[18px] animate-spin" />{:else}<RefreshCw class="h-[18px] w-[18px]" />{/if}
					{t("plugins.rescanAll")}
				</button>
			</div>
		</header>
	{/if}

	{#if !showHeader}
		<div class="plugin-actionbar">
			<button type="button" class={launcherButton({ variant: "primary", size: "md", class: "gap-2" })} onclick={() => goto("/plugins/editor")}>
				<Plus class="h-[18px] w-[18px]" /> {t("plugins.create")}
			</button>
			<button type="button" class={launcherButton({ variant: "secondary", size: "md", class: "gap-2" })} onclick={() => plugins.openFolder()}>
				<FolderOpen class="h-[18px] w-[18px]" /> {t("plugins.openFolder")}
			</button>
			<button type="button" class={launcherButton({ variant: "tinted", size: "md", class: "gap-2" })} disabled={plugins.scanning} onclick={() => plugins.scanAll()}>
				{#if plugins.scanning}<Loader2 class="h-[18px] w-[18px] animate-spin" />{:else}<RefreshCw class="h-[18px] w-[18px]" />{/if}
				{t("plugins.rescanAll")}
			</button>
		</div>
	{/if}

	<div class="plugin-shield-band">
		<ShieldCheck class="h-5 w-5 shrink-0 text-brand-400" />
		<p>{t("plugins.providerNote")}</p>
	</div>

	{#if !catalogOnly}
		<div class="plugin-block">
			<div class="plugin-block-head">
				<h3>{t("plugins.installed")}</h3>
				<span class="plugin-count">{plugins.records.length}</span>
			</div>

			{#if plugins.records.length === 0}
				<div class="plugin-empty-state">
					<span class="plugin-empty-icon"><Puzzle class="h-6 w-6" /></span>
					<p class="plugin-empty">{t("plugins.empty")} {t("plugins.emptyHint")}</p>
					<button type="button" class={launcherButton({ variant: "primary", size: "md", class: "gap-2" })} onclick={() => goto("/plugins/editor")}>
						<Plus class="h-[18px] w-[18px]" /> {t("plugins.create")}
					</button>
				</div>
			{:else}
				<ul class="plugin-list">
					{#each plugins.records as record (record.manifest.id)}
						{@const blocked = !record.scan.clean}
						<li class="plugin-row" class:is-blocked={blocked} aria-busy={busy === record.manifest.id}>
							<button type="button" class="plugin-icon plugin-icon-cover" class:is-blocked={blocked} title={premium ? t("plugins.coverChange") : t("plugins.coverPremiumTitle")} aria-label={t("plugins.coverChange")} onclick={() => pickCover(record.manifest.id)}>
								{#if covers[record.manifest.id]}
									<img src={covers[record.manifest.id]} alt="" />
								{:else if blocked}<ShieldX class="h-5 w-5" />{:else}<Puzzle class="h-5 w-5" />{/if}
							</button>
							<div class="plugin-info">
								<p class="plugin-name">
									<span class="plugin-name-text" title={record.manifest.name}>{record.manifest.name}</span>
									<span class="plugin-version">v{record.manifest.version || "1.0.0"}</span>
									<span class="plugin-badge" class:is-blocked={blocked} class:is-off={!record.enabled && !blocked}>
										{#if blocked}<ShieldX class="h-3.5 w-3.5" />{:else if record.enabled}<Check class="h-3.5 w-3.5" />{:else}<PowerOff class="h-3.5 w-3.5" />{/if}
										{blocked ? t("plugins.shieldBlocked") : record.enabled ? t("plugins.enabled") : t("plugins.disabled")}
									</span>
								</p>
								<p class="plugin-meta">
									<span>{t("plugins.author")} {record.manifest.author || "—"}</span>
									<span class="plugin-dot">·</span>
									<span>{record.scan.files} {t("plugins.files")}</span>
									<span class="plugin-dot">·</span>
									<span>{bytes(record.sizeBytes)}</span>
									{#if record.manifest.permissions.length}
										<span class="plugin-dot">·</span>
										<span class="inline-flex items-center gap-1"><Users class="h-4 w-4 shrink-0" />{record.manifest.permissions.join(", ")}</span>
									{/if}
								</p>
								{#if record.scan.findings.length}
									<ul class="plugin-findings">
										{#each record.scan.findings.slice(0, 3) as finding}
											<li class={finding.severity === "critical" ? "is-critical" : "is-warning"}>
												<AlertTriangle class="mt-0.5 h-4 w-4 shrink-0" /> {finding.message}
											</li>
										{/each}
									</ul>
								{/if}
							</div>
							<div class="plugin-actions">
								{#if !blocked && record.enabled}
									<button type="button" class={launcherButton({ variant: "ghostBrand", size: "icon" })} title={t("plugins.run")} aria-label={t("plugins.run")} onclick={() => goto(`/plugins/${record.manifest.id}`)}>
										<ExternalLink class="h-[18px] w-[18px]" />
									</button>
								{/if}
								<button type="button" class={launcherButton({ variant: "ghost", size: "icon" })} title={t("plugins.cover")} aria-label={t("plugins.cover")} onclick={() => pickCover(record.manifest.id)}>
									<ImageIcon class="h-[18px] w-[18px]" />
								</button>
								<button type="button" class={launcherButton({ variant: "ghost", size: "icon" })} title={t("plugins.publish")} aria-label={t("plugins.publish")} disabled={busy === record.manifest.id} onclick={() => plugins.publish(record.manifest.id)}>
									<Rocket class="h-[18px] w-[18px]" />
								</button>
								<button type="button" class={launcherButton({ variant: "ghost", size: "icon" })} title={t("plugins.edit")} aria-label={t("plugins.edit")} onclick={() => goto(`/plugins/editor?id=${record.manifest.id}`)}>
									<Pencil class="h-[18px] w-[18px]" />
								</button>
								<button type="button" class={launcherButton({ variant: "ghost", size: "icon" })} title={t("plugins.rescan")} aria-label={t("plugins.rescan")} disabled={busy === record.manifest.id} onclick={() => plugins.rescan(record.manifest.id)}>
									<RefreshCw class={busy === record.manifest.id ? "h-[18px] w-[18px] animate-spin" : "h-[18px] w-[18px]"} />
								</button>
								<button type="button" class={launcherButton({ variant: blocked || !record.enabled ? "secondary" : "ghost", size: "icon" })} title={record.enabled ? t("plugins.disable") : t("plugins.enable")} aria-label={record.enabled ? t("plugins.disable") : t("plugins.enable")} disabled={busy === record.manifest.id} onclick={() => plugins.toggle(record.manifest.id, !record.enabled)}>
									{#if record.enabled}<PowerOff class="h-[18px] w-[18px]" />{:else}<Power class="h-[18px] w-[18px]" />{/if}
								</button>
								<button type="button" class={launcherButton({ variant: "ghostDanger", size: "icon" })} title={t("plugins.remove")} aria-label={t("plugins.remove")} disabled={busy === record.manifest.id} onclick={() => plugins.remove(record.manifest.id)}>
									<Trash2 class="h-[18px] w-[18px]" />
								</button>
							</div>
						</li>
					{/each}
				</ul>
			{/if}
		</div>
	{/if}

	<div class="plugin-block">
		<div class="plugin-block-head">
			<h3>{t("plugins.catalog")}</h3>
			{#if plugins.registry?.source}
				<span class="plugin-source">{plugins.registry.source.replace(/^https?:\/\//, "").replace(/\/.*$/, "")}</span>
			{/if}
		</div>

		{#if plugins.registryLoading}
			<p class="plugin-empty inline-flex items-center gap-2.5" role="status"><Loader2 class="h-5 w-5 animate-spin text-brand-400" /> {t("plugins.scanning")}</p>
		{:else if catalogPlugins.length > 0}
			<ul class="plugin-catalog">
				{#each catalogPlugins as plugin (plugin.id)}
					{@const installed = plugins.installedId(plugin.id)}
					<li class="plugin-card">
						<div class="plugin-card-head">
							<span class="plugin-icon"><Puzzle class="h-5 w-5" /></span>
							<div class="min-w-0">
								<p class="plugin-name"><span class="plugin-name-text" title={plugin.name}>{plugin.name}</span><span class="plugin-version">v{plugin.version || "1.0.0"}</span></p>
								<p class="plugin-meta"><span>{t("plugins.author")} {plugin.author || "—"}</span>{#if plugin.tags.includes("oficial")}<span class="plugin-dot">·</span><span class="plugin-official">{t("plugins.official")}</span>{/if}</p>
							</div>
						</div>
						{#if covers[plugin.id]}<img class="plugin-card-cover" src={covers[plugin.id]} alt="" />{/if}
						<p class="plugin-description">{plugin.description}</p>
						<div class="plugin-card-tags">
							{#each plugin.tags.slice(0, 3) as tag}<span class="plugin-tag">{tag}</span>{/each}
						</div>
						<div class="plugin-card-foot">
							{#if installed}
								<span class="plugin-installed"><Check class="h-4 w-4" /> {t("plugins.installed")}</span>
							{:else}
								<button type="button" class={launcherButton({ variant: "primary", size: "md", class: "gap-2" })} disabled={busy === plugin.id} onclick={() => plugins.install(plugin)}>
									{#if busy === plugin.id}<Loader2 class="h-[18px] w-[18px] animate-spin" />{/if}
									{busy === plugin.id ? t("plugins.installing") : t("plugins.install")}
								</button>
							{/if}
							{#if plugin.homepage}
								<a class="plugin-link" href={plugin.homepage} target="_blank" rel="noreferrer noopener">{t("plugins.detail")} <ExternalLink class="h-4 w-4 shrink-0" /></a>
							{/if}
						</div>
					</li>
				{/each}
			</ul>
		{:else if plugins.error}
			<div class="plugin-catalog-error" role="alert">
				<ShieldX class="h-5 w-5 shrink-0" />
				<p>{t("plugins.registryError")}</p>
				<button type="button" class={launcherButton({ variant: "secondary", size: "md", class: "gap-2" })} onclick={() => plugins.init()}>
					<RefreshCw class="h-[18px] w-[18px]" /> {t("plugins.rescan")}
				</button>
			</div>
		{:else}
			<p class="plugin-empty">{t("plugins.emptyCatalog")}</p>
		{/if}

		<div class="plugin-manual">
			<button type="button" class="plugin-manual-toggle" aria-expanded={showManual} aria-controls="plugin-manual-form" onclick={() => (showManual = !showManual)}>
				<Link2 class="h-[18px] w-[18px]" /> {t("plugins.installUrlLabel")}
				<ChevronDown class="plugin-manual-chevron h-[18px] w-[18px]" />
			</button>
			{#if showManual}
				<form id="plugin-manual-form" class="plugin-manual-form" onsubmit={(event) => { event.preventDefault(); if (!manualUrl.trim()) return; void plugins.installUrl(manualUrl.trim()); manualUrl = ""; }}>
					<input class="luxmc-control plugin-manual-input" type="url" aria-label={t("plugins.installUrlLabel")} placeholder={t("plugins.installUrlPlaceholder")} bind:value={manualUrl} required />
					<button type="submit" class={launcherButton({ variant: "secondary", size: "md" })} disabled={!manualUrl.trim() || plugins.busyId !== null}>{t("plugins.installUrlAction")}</button>
				</form>
			{/if}
		</div>
	</div>
</section>

<style>
	.plugins-manager { container-type: inline-size; }

	.plugin-actionbar { display: flex; flex-wrap: wrap; gap: 10px; }

	.plugin-icon-cover { padding: 0; overflow: hidden; cursor: pointer; }
	.plugin-icon-cover img { width: 100%; height: 100%; object-fit: cover; }
	.plugin-icon-cover:hover { border-color: rgb(var(--brand-400) / 0.65); }
	.plugin-icon-cover:focus-visible { outline: 2px solid rgb(var(--brand-400) / 0.75); outline-offset: 2px; }

	.plugin-empty-state { display: flex; flex-direction: column; align-items: flex-start; gap: 14px; padding: 16px 4px 8px; }
	.plugin-empty-icon { display: inline-flex; align-items: center; justify-content: center; width: 52px; height: 52px; border-radius: 16px; border: 1px solid rgb(var(--border)); background: rgb(var(--surface-raised)); color: rgb(var(--brand-400)); }

	.plugin-card-cover { width: 100%; height: 120px; object-fit: cover; border-radius: 12px; border: 1px solid rgb(var(--border)); background: rgb(var(--surface-raised)); }

	.plugin-shield-band {
		display: flex;
		align-items: center;
		gap: 12px;
		padding: 14px 16px;
		border-radius: 14px;
		border: 1px solid rgb(var(--brand-500) / 0.35);
		background: rgb(var(--surface-card));
		color: rgb(var(--fg) / 0.88);
		font-size: 13px;
		line-height: 1.5;
	}
	.plugin-shield-band p { margin: 0; min-width: 0; }

	.plugin-block {
		display: flex;
		flex-direction: column;
		gap: 14px;
		padding: 20px;
		border-radius: 18px;
		border: 1px solid rgb(var(--border));
		background: rgb(var(--surface-card));
	}

	.plugin-block-head { display: flex; align-items: center; flex-wrap: wrap; gap: 10px; }
	.plugin-block-head h3 { margin: 0; font-size: 15px; font-weight: 700; color: rgb(var(--fg)); }
	.plugin-count { font-size: 12px; font-weight: 700; padding: 2px 9px; border-radius: 999px; border: 1px solid rgb(var(--border)); background: rgb(var(--surface-raised)); color: rgb(var(--fg-muted)); }
	.plugin-source { margin-left: auto; font-size: 12px; color: rgb(var(--fg-subtle)); overflow-wrap: anywhere; }
	.plugin-empty { margin: 0; padding: 6px 2px; font-size: 13.5px; line-height: 1.55; color: rgb(var(--fg-muted)); max-width: 560px; }

	.plugin-catalog-error { display: flex; align-items: center; flex-wrap: wrap; gap: 12px; padding: 16px; border-radius: 14px; border: 1px solid rgb(var(--danger) / 0.4); background: rgb(var(--surface-raised)); color: rgb(var(--danger)); }
	.plugin-catalog-error p { margin: 0; flex: 1; min-width: 200px; font-size: 13.5px; font-weight: 600; }

	.plugin-list { display: flex; flex-direction: column; gap: 10px; margin: 0; padding: 0; list-style: none; }

	.plugin-row {
		display: flex;
		align-items: flex-start;
		gap: 14px;
		padding: 16px;
		border-radius: 14px;
		border: 1px solid rgb(var(--border));
		background: rgb(var(--surface-raised));
	}
	.plugin-row.is-blocked { border-color: rgb(var(--danger) / 0.45); }
	.plugin-row[aria-busy="true"] { opacity: 0.75; }

	.plugin-icon {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 44px;
		height: 44px;
		flex-shrink: 0;
		border-radius: 12px;
		border: 1px solid rgb(var(--brand-500) / 0.35);
		background: rgb(var(--surface-input));
		color: rgb(var(--brand-400));
	}
	.plugin-icon.is-blocked { border-color: rgb(var(--danger) / 0.45); color: rgb(var(--danger)); }

	.plugin-info { min-width: 0; flex: 1; display: flex; flex-direction: column; gap: 4px; padding-top: 2px; }
	.plugin-name { display: flex; align-items: center; flex-wrap: wrap; gap: 8px; margin: 0; font-size: 14px; font-weight: 700; color: rgb(var(--fg)); min-width: 0; }
	.plugin-name-text { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
	.plugin-version { font-size: 12px; font-weight: 600; color: rgb(var(--fg-subtle)); flex-shrink: 0; }
	.plugin-official { font-size: 11.5px; font-weight: 700; color: rgb(var(--brand-400)); }
	.plugin-badge { display: inline-flex; align-items: center; gap: 4px; flex-shrink: 0; font-size: 11px; font-weight: 700; padding: 3px 9px; border-radius: 999px; border: 1px solid rgb(var(--brand-500) / 0.4); background: rgb(var(--surface-input)); color: rgb(var(--brand-400)); text-transform: uppercase; letter-spacing: 0.02em; }
	.plugin-badge.is-blocked { border-color: rgb(var(--danger) / 0.45); color: rgb(var(--danger)); }
	.plugin-badge.is-off { border-color: rgb(var(--border-strong)); color: rgb(var(--fg-muted)); }

	.plugin-meta { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; margin: 0; font-size: 12.5px; color: rgb(var(--fg-muted)); overflow-wrap: anywhere; }
	.plugin-dot { color: rgb(var(--fg-subtle)); }
	.plugin-findings { display: flex; flex-direction: column; gap: 4px; margin: 4px 0 0; padding: 0; list-style: none; font-size: 12.5px; }
	.plugin-findings li { display: flex; align-items: flex-start; gap: 6px; color: rgb(var(--fg-muted)); overflow-wrap: anywhere; }
	.plugin-findings li.is-critical { color: rgb(var(--danger)); }
	.plugin-findings li.is-warning { color: rgb(var(--warning)); }

	.plugin-actions { display: flex; align-items: center; flex-wrap: wrap; justify-content: flex-end; gap: 6px; flex-shrink: 0; }

	.plugin-catalog { display: grid; grid-template-columns: repeat(auto-fill, minmax(264px, 1fr)); gap: 14px; margin: 0; padding: 0; list-style: none; }

	.plugin-card {
		display: flex;
		flex-direction: column;
		gap: 10px;
		padding: 16px;
		border-radius: 16px;
		border: 1px solid rgb(var(--border));
		background: rgb(var(--surface-raised));
		min-width: 0;
	}
	.plugin-card-head { display: flex; align-items: center; gap: 12px; min-width: 0; }
	.plugin-description { margin: 0; font-size: 13px; line-height: 1.55; color: rgb(var(--fg-muted)); display: -webkit-box; -webkit-line-clamp: 3; line-clamp: 3; -webkit-box-orient: vertical; overflow: hidden; overflow-wrap: anywhere; }
	.plugin-card-tags { display: flex; flex-wrap: wrap; gap: 6px; }
	.plugin-tag { font-size: 11.5px; font-weight: 600; padding: 3px 9px; border-radius: 999px; border: 1px solid rgb(var(--border)); background: rgb(var(--surface-input)); color: rgb(var(--fg-muted)); }
	.plugin-card-foot { display: flex; align-items: center; flex-wrap: wrap; gap: 10px; margin-top: auto; padding-top: 4px; }
	.plugin-card-foot > button { flex: 1; }
	.plugin-installed { display: inline-flex; align-items: center; gap: 6px; min-height: 42px; padding: 0 14px; border-radius: 11px; border: 1px solid rgb(var(--brand-500) / 0.4); background: rgb(var(--surface-input)); font-size: 13px; font-weight: 700; color: rgb(var(--brand-400)); }
	.plugin-link { margin-left: auto; display: inline-flex; align-items: center; gap: 5px; min-height: 42px; padding: 0 8px; border-radius: 10px; font-size: 13px; font-weight: 600; color: rgb(var(--fg-muted)); text-decoration: none; }
	.plugin-link:hover { color: rgb(var(--fg)); background: rgb(var(--surface-hover)); }
	.plugin-link:focus-visible { outline: 2px solid rgb(var(--brand-400) / 0.75); outline-offset: 2px; }

	.plugin-manual { display: flex; flex-direction: column; gap: 10px; border-top: 1px solid rgb(var(--border)); padding-top: 14px; }
	.plugin-manual-toggle { display: inline-flex; align-items: center; gap: 8px; align-self: flex-start; min-height: 42px; padding: 0 14px; border-radius: 11px; border: 1px solid rgb(var(--border)); background: rgb(var(--surface-raised)); font-size: 13.5px; font-weight: 600; color: rgb(var(--fg-muted)); cursor: pointer; }
	.plugin-manual-toggle:hover { color: rgb(var(--fg)); border-color: rgb(var(--border-strong)); background: rgb(var(--surface-hover)); }
	.plugin-manual-toggle:focus-visible { outline: 2px solid rgb(var(--brand-400) / 0.75); outline-offset: 2px; }
	:global(.plugin-manual-chevron) { transition: transform var(--motion-fast) var(--ease-out); }
	:global(.plugin-manual-toggle[aria-expanded="true"] .plugin-manual-chevron) { transform: rotate(180deg); }
	.plugin-manual-form { display: flex; flex-wrap: wrap; gap: 10px; }
	.plugins-manager .plugin-manual-input { flex: 1; min-width: 220px; height: 42px; border-radius: 11px; padding: 0 14px; font-size: 14px; background: rgb(var(--surface-input)); border: 1px solid rgb(var(--border)); color: rgb(var(--fg)); }

	:global(html:not(.no-ui-motion):not(.no-anim)) .plugin-row,
	:global(html:not(.no-ui-motion):not(.no-anim)) .plugin-card { transition: border-color var(--motion-fast) var(--ease-out), translate var(--motion-base) var(--ease-out); animation: plugin-enter var(--motion-base) var(--ease-out) both; }
	:global(html:not(.no-ui-motion):not(.no-anim)) .plugin-row:hover,
	:global(html:not(.no-ui-motion):not(.no-anim)) .plugin-card:hover { border-color: rgb(var(--border-strong)); translate: 0 var(--motion-hover-lift); }
	:global(html:not(.no-ui-motion):not(.no-anim)) .plugin-manual-form { animation: plugin-enter var(--motion-base) var(--ease-out) both; }
	@keyframes plugin-enter { from { opacity: 0; transform: translateY(6px); } to { opacity: 1; transform: translateY(0); } }
	@media (prefers-reduced-motion: reduce) {
		.plugin-row, .plugin-card, .plugin-manual-form, .plugin-manual-chevron { animation: none; transition: none; }
	}

	@container (max-width: 720px) {
		.plugin-block { padding: 16px; }
		.plugin-row { flex-wrap: wrap; }
		.plugin-actions { width: 100%; justify-content: flex-start; }
		.plugin-source { margin-left: 0; }
	}
</style>
