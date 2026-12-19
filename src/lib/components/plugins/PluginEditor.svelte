<script lang="ts">
	import { onDestroy, onMount } from "svelte";
	import { goto } from "$app/navigation";
	import { page } from "$app/state";
	import {
		ArrowLeft,
		Check,
		Code2,
		Eye,
		Loader2,
		Play,
		Plus,
		RefreshCw,
		Save,
		ShieldCheck,
		ShieldX,
		Sparkles
	} from "lucide-svelte";
	import { button as launcherButton } from "$lib/components/ui/button";
	import { pluginsApi, type PluginPermission } from "$lib/api/plugins";
	import { plugins } from "$lib/stores/plugins.svelte";
	import { toast } from "$lib/stores/toasts.svelte";
	import { useTranslation } from "$lib/i18n/useTranslation.svelte";
	import {
		PLUGIN_TEMPLATE_HTML,
		PLUGIN_TEMPLATE_JS,
		buildSandboxDocument,
		slugifyPluginId
	} from "$lib/utils/pluginSandbox";

	const { t } = useTranslation();
	const editingId = $derived(page.url.searchParams.get("id"));

	let pluginId = $state("");
	let name = $state("");
	let author = $state("");
	let description = $state("");
	let permissions = $state<PluginPermission[]>([]);
	let source = $state(PLUGIN_TEMPLATE_JS);
	let dirty = $state(false);
	let loading = $state(false);
	let saving = $state(false);
	let previewFrame = $state<HTMLIFrameElement | null>(null);
	let previewTimer: ReturnType<typeof setTimeout> | null = null;

	const permissionOptions: { id: PluginPermission; label: () => string }[] = [
		{ id: "storage", label: () => t("plugins.permissionStorage") },
		{ id: "network", label: () => t("plugins.permissionNetwork") },
		{ id: "profiles", label: () => t("plugins.permissionProfiles") },
		{ id: "ui", label: () => t("plugins.permissionUi") },
		{ id: "navigation", label: () => t("plugins.permissionNavigation") },
	];

	const idValid = $derived(/^[a-z0-9][a-z0-9._-]*$/.test(pluginId));
	const canSave = $derived(!saving && idValid && name.trim().length > 0 && source.trim().length > 0);

	function applyTemplate(kind: "panel" | "html" | "blank") {
		source = kind === "panel" ? PLUGIN_TEMPLATE_JS : kind === "html" ? PLUGIN_TEMPLATE_HTML : "// escreve aqui\n";
		dirty = true;
		schedulePreview();
	}

	function togglePermission(id: PluginPermission) {
		permissions = permissions.includes(id) ? permissions.filter((value) => value !== id) : [...permissions, id];
	}

	function renderPreview() {
		if (!previewFrame) return;
		previewFrame.srcdoc = buildSandboxDocument(
			{ id: pluginId || "preview", name: name || "Preview", version: "0.1.0", author, permissions },
			source
		);
	}

	function schedulePreview() {
		if (previewTimer) clearTimeout(previewTimer);
		previewTimer = setTimeout(renderPreview, 600);
	}

	function onKeydown(event: KeyboardEvent) {
		if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "s") {
			event.preventDefault();
			void save();
		}
		if (event.key === "Tab" && event.target instanceof HTMLTextAreaElement && event.target.classList.contains("plugin-code")) {
			event.preventDefault();
			const target = event.target;
			const start = target.selectionStart;
			source = `${source.slice(0, start)}\t${source.slice(target.selectionEnd)}`;
			requestAnimationFrame(() => target.setSelectionRange(start + 1, start + 1));
		}
	}

	let listener: ((event: MessageEvent) => void) | null = null;

	onMount(() => {
		listener = (event: MessageEvent) => {
			const data = event.data;
			if (!data || data.source !== "luxmc-plugin") return;
			if (event.source !== previewFrame?.contentWindow) return;
			if (data.type === "toast") toast(`${name || "Plugin"}: ${data.payload}`, "info");
			if (data.type === "error") toast(`${name || "Plugin"}: ${data.payload}`, "error");
			if (data.type === "storage:get") {
				previewFrame?.contentWindow?.postMessage({ source: "luxmc-host", type: "storage:value", payload: { key: data.payload, value: null } }, "*");
			}
		};
		window.addEventListener("message", listener);
		if (editingId) void loadExisting(editingId);
		else renderPreview();
	});

	async function loadExisting(id: string) {
		loading = true;
		try {
			const record = plugins.records.find((entry) => entry.manifest.id === id) ?? (await pluginsApi.list()).find((entry) => entry.manifest.id === id);
			if (!record) {
				toast(t("plugins.unavailable"), "error");
				return;
			}
			pluginId = record.manifest.id;
			name = record.manifest.name;
			author = record.manifest.author;
			description = record.manifest.description;
			permissions = [...record.manifest.permissions];
			source = await pluginsApi.source(id);
			dirty = false;
			renderPreview();
		} catch (error) {
			toast(String(error), "error");
		} finally {
			loading = false;
		}
	}

	async function save() {
		if (!canSave) return;
		saving = true;
		try {
			const record = editingId
				? await plugins.saveSource(editingId, source)
				: await plugins.create({ id: pluginId, name, author, description, permissions, source });
			if (record) {
				dirty = false;
				if (!editingId) await goto(`/plugins/${record.manifest.id}`);
			}
		} finally {
			saving = false;
		}
	}

	onDestroy(() => {
		if (previewTimer) clearTimeout(previewTimer);
		if (listener) window.removeEventListener("message", listener);
	});
</script>

<svelte:window onkeydown={onKeydown} />

<section class="plugin-editor flex flex-col gap-5">
	<header class="flex flex-wrap items-center gap-x-4 gap-y-3">
		<button type="button" class={launcherButton({ variant: "ghost", size: "md", class: "gap-2" })} onclick={() => goto("/plugins")}>
			<ArrowLeft class="h-[18px] w-[18px]" /> {t("plugins.title")}
		</button>
		<div class="min-w-0">
			<h1 class="truncate text-2xl font-semibold tracking-tight text-fg">{editingId ? t("plugins.edit") : t("plugins.create")}</h1>
			<p class="mt-0.5 text-[13px] text-fg-muted">{t("plugins.editorSubtitle")}</p>
		</div>
		<div class="ml-auto flex flex-wrap items-center gap-2.5">
			{#if dirty}<span class="plugin-unsaved"><span class="plugin-unsaved-dot"></span>{t("plugins.unsaved")}</span>{/if}
			<button type="button" class={launcherButton({ variant: "primary", size: "md", class: "gap-2" })} disabled={!canSave} title={!canSave && !saving ? (!idValid ? t("plugins.badId") : t("plugins.required")) : undefined} onclick={() => save()}>
				{#if saving}<Loader2 class="h-[18px] w-[18px] animate-spin" />{:else}<Save class="h-[18px] w-[18px]" />{/if}
				{saving ? t("plugins.saving") : t("plugins.save")}
			</button>
			{#if editingId}
				<button type="button" class={launcherButton({ variant: "secondary", size: "md", class: "gap-2" })} onclick={() => goto(`/plugins/${editingId}`)}>
					<Play class="h-[18px] w-[18px]" /> {t("plugins.runNow")}
				</button>
			{/if}
		</div>
	</header>

	<div class="plugin-editor-grid">
		<div class="plugin-editor-main">
			<div class="plugin-panel">
				<div class="plugin-panel-grid">
					<label class="plugin-field">
						<span>{t("plugins.name")}</span>
						<input class="luxmc-control" bind:value={name} placeholder={t("plugins.namePlaceholder")} oninput={() => { if (!editingId) pluginId = slugifyPluginId(name); dirty = true; }} />
					</label>
					<label class="plugin-field">
						<span>{t("plugins.id")}</span>
						<input class="luxmc-control" bind:value={pluginId} readonly={Boolean(editingId)} placeholder={t("plugins.idPlaceholder")} aria-invalid={!idValid} aria-describedby={!idValid ? "plugin-id-error" : undefined} oninput={() => (dirty = true)} />
						{#if !idValid}<small id="plugin-id-error" class="plugin-error" role="alert">{t("plugins.badId")}</small>{/if}
					</label>
					<label class="plugin-field">
						<span>{t("plugins.author")}</span>
						<input class="luxmc-control" bind:value={author} placeholder={t("plugins.authorPlaceholder")} oninput={() => (dirty = true)} />
					</label>
					<div class="plugin-field">
						<span id="plugin-permissions-label">{t("plugins.permissions")}</span>
						<div class="plugin-permissions" role="group" aria-labelledby="plugin-permissions-label">
							{#each permissionOptions as permission (permission.id)}
								<button type="button" class="plugin-chip" aria-pressed={permissions.includes(permission.id)} onclick={() => { togglePermission(permission.id); dirty = true; }}>
									{#if permissions.includes(permission.id)}<Check class="h-4 w-4" />{/if}{permission.label()}
								</button>
							{/each}
						</div>
					</div>
					<label class="plugin-field plugin-field-wide">
						<span>{t("plugins.description")}</span>
						<input class="luxmc-control" bind:value={description} placeholder={t("plugins.descriptionPlaceholder")} oninput={() => (dirty = true)} />
					</label>
				</div>
				<p class="plugin-hint">{t("plugins.permHint")}</p>
			</div>

			<div class="plugin-panel plugin-code-panel">
				<div class="plugin-panel-head">
					<p class="plugin-panel-title"><Code2 class="h-[18px] w-[18px]" /> main.js</p>
					<div class="plugin-template-row">
						<span class="plugin-template-label"><Sparkles class="h-4 w-4" /> {t("plugins.template")}</span>
						<button type="button" class="plugin-chip" onclick={() => applyTemplate("panel")}>{t("plugins.templatePanel")}</button>
						<button type="button" class="plugin-chip" onclick={() => applyTemplate("html")}>{t("plugins.templateHtml")}</button>
						<button type="button" class="plugin-chip" onclick={() => applyTemplate("blank")}>{t("plugins.templateBlank")}</button>
					</div>
				</div>
				{#if loading}
					<p class="plugin-loading" role="status"><Loader2 class="h-5 w-5 animate-spin text-brand-400" /> {t("plugins.notLoaded")}</p>
				{:else}
					<textarea class="plugin-code" spellcheck="false" bind:value={source} oninput={() => { dirty = true; schedulePreview(); }} aria-label="main.js"></textarea>
				{/if}
			</div>
		</div>

		<div class="plugin-panel plugin-preview-panel">
			<div class="plugin-panel-head">
				<p class="plugin-panel-title"><Eye class="h-[18px] w-[18px]" /> {t("plugins.preview")}</p>
				<button type="button" class={launcherButton({ variant: "ghost", size: "icon" })} title={t("plugins.refreshPreview")} aria-label={t("plugins.refreshPreview")} onclick={() => renderPreview()}>
					<RefreshCw class="h-[18px] w-[18px]" />
				</button>
			</div>
			<iframe bind:this={previewFrame} title={t("plugins.preview")} class="plugin-preview-frame" sandbox="allow-scripts" referrerpolicy="no-referrer"></iframe>
			<p class="plugin-shield-note"><ShieldCheck class="h-[18px] w-[18px]" /> {t("plugins.shieldNote")}</p>
			{#if plugins.blocked.length}
				<p class="plugin-shield-note is-danger"><ShieldX class="h-[18px] w-[18px]" /> {t("plugins.blockedNote")}</p>
			{/if}
		</div>
	</div>
</section>

<style>
	.plugin-editor { container-type: inline-size; }

	.plugin-editor-grid {
		display: grid;
		gap: 16px;
		grid-template-columns: minmax(0, 1.2fr) minmax(0, 1fr);
		align-items: start;
	}

	.plugin-editor-main { display: flex; flex-direction: column; gap: 16px; min-width: 0; }

	.plugin-panel {
		display: flex;
		flex-direction: column;
		gap: 14px;
		padding: 20px;
		border-radius: 18px;
		border: 1px solid rgb(var(--border));
		background: rgb(var(--surface-card));
		min-width: 0;
	}
	.plugin-preview-panel { position: sticky; top: 16px; }

	.plugin-panel-head { display: flex; align-items: center; flex-wrap: wrap; gap: 10px; }
	.plugin-panel-title { display: inline-flex; align-items: center; gap: 8px; margin: 0; font-size: 14px; font-weight: 700; color: rgb(var(--fg)); }

	.plugin-panel-grid { display: grid; gap: 14px; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); }
	.plugin-field { display: flex; flex-direction: column; gap: 6px; font-size: 12.5px; font-weight: 600; color: rgb(var(--fg-muted)); min-width: 0; }
	.plugin-field-wide { grid-column: 1 / -1; }
	.plugin-editor .plugin-field input { height: 42px; border-radius: 11px; padding: 0 14px; font-size: 14px; background: rgb(var(--surface-input)); border: 1px solid rgb(var(--border)); color: rgb(var(--fg)); min-width: 0; }
	.plugin-field input::placeholder { color: rgb(var(--fg-subtle)); }
	.plugin-field input:hover { border-color: rgb(var(--border-strong)); }
	.plugin-field input:focus-visible { outline: 2px solid rgb(var(--brand-400) / 0.75); outline-offset: 1px; border-color: rgb(var(--brand-500) / 0.6); }
	.plugin-editor .plugin-field input[readonly] { background: rgb(var(--surface-raised)); color: rgb(var(--fg-subtle)); cursor: not-allowed; }
	.plugin-field input[aria-invalid="true"] { border-color: rgb(var(--danger) / 0.65); }
	.plugin-error { color: rgb(var(--danger)); font-size: 12px; font-weight: 600; line-height: 1.45; }

	.plugin-permissions { display: flex; flex-wrap: wrap; gap: 8px; }
	.plugin-chip {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		min-height: 34px;
		padding: 0 14px;
		border-radius: 10px;
		border: 1px solid rgb(var(--border));
		background: rgb(var(--surface-raised));
		font-size: 13px;
		font-weight: 600;
		color: rgb(var(--fg-muted));
		cursor: pointer;
	}
	.plugin-chip:hover { color: rgb(var(--fg)); border-color: rgb(var(--border-strong)); background: rgb(var(--surface-hover)); }
	.plugin-chip:active { transform: scale(0.98); }
	.plugin-chip:focus-visible { outline: 2px solid rgb(var(--brand-400) / 0.75); outline-offset: 2px; }
	.plugin-chip[aria-pressed="true"] { border-color: rgb(var(--brand-500) / 0.55); background: rgb(var(--surface-input)); color: rgb(var(--brand-400)); }

	.plugin-template-row { display: flex; align-items: center; gap: 8px; margin-left: auto; flex-wrap: wrap; }
	.plugin-template-label { display: inline-flex; align-items: center; gap: 5px; font-size: 11px; font-weight: 700; text-transform: uppercase; letter-spacing: 0.05em; color: rgb(var(--fg-subtle)); }

	.plugin-code {
		width: 100%;
		min-height: 420px;
		resize: vertical;
		border-radius: 14px;
		border: 1px solid rgb(var(--border));
		background: rgb(var(--bg-canvas));
		padding: 16px;
		font-family: ui-monospace, "SFMono-Regular", Consolas, monospace;
		font-size: 13px;
		line-height: 1.6;
		color: rgb(var(--fg) / 0.92);
		tab-size: 2;
	}
	.plugin-code:hover { border-color: rgb(var(--border-strong)); }
	.plugin-code:focus-visible { outline: 2px solid rgb(var(--brand-400) / 0.75); outline-offset: 1px; border-color: rgb(var(--brand-500) / 0.6); }
	.plugin-loading { display: flex; align-items: center; gap: 10px; margin: 0; min-height: 420px; justify-content: center; border-radius: 14px; border: 1px solid rgb(var(--border)); background: rgb(var(--bg-canvas)); font-size: 13.5px; color: rgb(var(--fg-muted)); }

	.plugin-preview-frame {
		width: 100%;
		min-height: 380px;
		border: 1px solid rgb(var(--border));
		border-radius: 14px;
		background: rgb(var(--bg-canvas));
	}

	.plugin-hint { margin: 0; font-size: 12.5px; line-height: 1.55; color: rgb(var(--fg-subtle)); }
	.plugin-shield-note { display: flex; align-items: flex-start; gap: 8px; margin: 0; font-size: 12.5px; line-height: 1.55; color: rgb(var(--fg-muted)); }
	.plugin-shield-note :global(svg) { flex-shrink: 0; margin-top: 1px; }
	.plugin-shield-note.is-danger { color: rgb(var(--danger)); }
	.plugin-unsaved { display: inline-flex; align-items: center; gap: 7px; min-height: 34px; padding: 0 12px; border-radius: 999px; border: 1px solid rgb(var(--warning) / 0.45); background: rgb(var(--surface-card)); font-size: 12px; font-weight: 700; color: rgb(var(--warning)); }
	.plugin-unsaved-dot { width: 7px; height: 7px; border-radius: 999px; background: rgb(var(--warning)); flex-shrink: 0; }

	:global(html:not(.no-ui-motion):not(.no-anim)) .plugin-panel { animation: plugin-editor-enter var(--motion-base) var(--ease-out) both; }
	:global(html:not(.no-ui-motion):not(.no-anim)) .plugin-chip { transition: background-color var(--motion-fast) var(--ease-out), border-color var(--motion-fast) var(--ease-out), color var(--motion-fast) var(--ease-out), transform var(--motion-fast) var(--ease-out); }
	@keyframes plugin-editor-enter { from { opacity: 0; transform: translateY(6px); } to { opacity: 1; transform: translateY(0); } }
	@media (prefers-reduced-motion: reduce) {
		.plugin-panel, .plugin-chip { animation: none; transition: none; }
	}

	@container (max-width: 960px) {
		.plugin-editor-grid { grid-template-columns: minmax(0, 1fr); }
		.plugin-preview-panel { position: static; }
		.plugin-template-row { margin-left: 0; }
	}
	@container (max-width: 560px) {
		.plugin-panel { padding: 16px; }
		.plugin-code, .plugin-loading { min-height: 320px; }
		.plugin-preview-frame { min-height: 300px; }
	}
</style>
