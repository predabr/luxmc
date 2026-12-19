<script lang="ts">
	import { onDestroy, onMount } from "svelte";
	import { page } from "$app/state";
	import { goto } from "$app/navigation";
	import { ArrowLeft, Loader2, RefreshCw, ShieldCheck, ShieldX } from "lucide-svelte";
	import { button as launcherButton } from "$lib/components/ui/button";
	import { pluginsApi, type PluginManifest } from "$lib/api/plugins";
	import { plugins } from "$lib/stores/plugins.svelte";
	import { buildSandboxDocument } from "$lib/utils/pluginSandbox";
	import { toast } from "$lib/stores/toasts.svelte";
	import { useTranslation } from "$lib/i18n/useTranslation.svelte";

	const { t } = useTranslation();
	const pluginId = $derived(page.params.id ?? "");

	let frame = $state<HTMLIFrameElement | null>(null);
	let documentHtml = $state<string | null>(null);
	let manifest = $state<PluginManifest | null>(null);
	let error = $state<string | null>(null);
	let loading = $state(true);

	const STORAGE_PREFIX = "luxmc.plugin.";
	const STORAGE_LIMIT = 64 * 1024;

	function storageKey(plugin: string, key: string) {
		return `${STORAGE_PREFIX}${plugin}.${key}`;
	}

	function readStorage(plugin: string, key: string) {
		try {
			return localStorage.getItem(storageKey(plugin, key));
		} catch {
			return null;
		}
	}

	function writeStorage(plugin: string, key: string, value: string) {
		if (key.length > 120 || value.length > STORAGE_LIMIT) return false;
		try {
			localStorage.setItem(storageKey(plugin, key), value);
			return true;
		} catch {
			return false;
		}
	}

	async function boot() {
		if (!pluginId) return;
		loading = true;
		error = null;
		try {
			const bundle = await pluginsApi.script(pluginId);
			manifest = bundle.manifest;
			documentHtml = buildSandboxDocument(bundle.manifest, bundle.script);
			if (frame) frame.srcdoc = documentHtml;
		} catch (cause) {
			error = String(cause);
		} finally {
			loading = false;
		}
	}

	$effect(() => {
		if (frame && documentHtml) frame.srcdoc = documentHtml;
	});

	let listener: ((event: MessageEvent) => void) | null = null;

	onMount(() => {
		listener = (event: MessageEvent) => {
			const data = event.data;
			if (!data || data.source !== "luxmc-plugin") return;
			if (event.source !== frame?.contentWindow) return;
			switch (data.type) {
				case "toast":
					toast(`${manifest?.name ?? "Plugin"}: ${data.payload}`, "info");
					break;
				case "error":
					toast(`${manifest?.name ?? "Plugin"}: ${data.payload}`, "error");
					break;
				case "storage:get":
					frame?.contentWindow?.postMessage({ source: "luxmc-host", type: "storage:value", payload: { key: data.payload, value: readStorage(pluginId, data.payload) } }, "*");
					break;
				case "storage:set":
					writeStorage(pluginId, data.payload.key, data.payload.value);
					break;
				case "navigate": {
					const route = data.payload;
					if (typeof route === "string" && /^\/[a-zA-Z0-9/_-]*$/.test(route) && !route.startsWith("//")) void goto(route);
					break;
				}
				case "resize":
					break;
			}
		};
		window.addEventListener("message", listener);
		void boot();
	});

	onDestroy(() => {
		if (listener) window.removeEventListener("message", listener);
	});
</script>

<section class="plugin-host mx-auto flex w-full max-w-6xl flex-col gap-5 pb-16">
	<header class="flex flex-wrap items-center gap-x-4 gap-y-3">
		<button type="button" class={launcherButton({ variant: "ghost", size: "md", class: "gap-2" })} onclick={() => goto("/plugins")}>
			<ArrowLeft class="h-[18px] w-[18px]" /> {t("plugins.title")}
		</button>
		<div class="min-w-0">
			<h1 class="truncate text-2xl font-semibold tracking-tight text-fg">{manifest?.name ?? pluginId}</h1>
			{#if manifest}
				<p class="mt-0.5 text-[13px] text-fg-muted">{t("plugins.author")} {manifest.author || "—"} · v{manifest.version || "1.0.0"}</p>
			{/if}
		</div>
		{#if manifest}
			<span class="plugin-sandbox-pill"><ShieldCheck class="h-[18px] w-[18px]" /> {t("plugins.sandbox")}</span>
		{/if}
		<button type="button" class={launcherButton({ variant: "secondary", size: "md", class: "ml-auto gap-2" })} onclick={() => void plugins.rescan(pluginId)}>
			<RefreshCw class="h-[18px] w-[18px]" /> {t("plugins.rescan")}
		</button>
	</header>

	{#if loading}
		<div class="plugin-host-body flex items-center justify-center gap-2.5 text-sm text-fg-muted" role="status"><Loader2 class="h-5 w-5 animate-spin text-brand-400" /> {t("plugins.notLoaded")}</div>
	{:else if error}
		<div class="plugin-host-body plugin-host-error" role="alert">
			<span class="plugin-host-error-icon"><ShieldX class="h-6 w-6" /></span>
			<p>{error}</p>
			<button type="button" class={launcherButton({ variant: "secondary", size: "md" })} onclick={() => boot()}>{t("plugins.rescan")}</button>
		</div>
	{:else}
		<iframe
			bind:this={frame}
			title={manifest?.name ?? pluginId}
			class="plugin-host-frame"
			sandbox="allow-scripts"
			referrerpolicy="no-referrer"
		></iframe>
	{/if}
</section>

<style>
	.plugin-host { container-type: inline-size; }

	.plugin-sandbox-pill {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		min-height: 34px;
		padding: 0 12px;
		border-radius: 999px;
		border: 1px solid rgb(var(--brand-500) / 0.4);
		background: rgb(var(--surface-card));
		font-size: 11px;
		font-weight: 700;
		letter-spacing: 0.04em;
		text-transform: uppercase;
		color: rgb(var(--brand-400));
		flex-shrink: 0;
	}

	.plugin-host-body {
		min-height: 260px;
		padding: 24px;
		border-radius: 18px;
		border: 1px solid rgb(var(--border));
		background: rgb(var(--surface-card));
	}

	.plugin-host-error { display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 14px; text-align: center; color: rgb(var(--danger)); }
	.plugin-host-error-icon { display: inline-flex; align-items: center; justify-content: center; width: 52px; height: 52px; border-radius: 16px; border: 1px solid rgb(var(--danger) / 0.4); background: rgb(var(--surface-raised)); }
	.plugin-host-error p { margin: 0; max-width: 560px; font-size: 13.5px; line-height: 1.55; overflow-wrap: anywhere; }

	.plugin-host-frame {
		width: 100%;
		min-height: 65vh;
		border: 1px solid rgb(var(--border));
		border-radius: 18px;
		background: rgb(var(--bg-canvas));
	}

	:global(html:not(.no-ui-motion):not(.no-anim)) .plugin-host-body,
	:global(html:not(.no-ui-motion):not(.no-anim)) .plugin-host-frame { animation: plugin-host-enter var(--motion-base) var(--ease-out) both; }
	@keyframes plugin-host-enter { from { opacity: 0; transform: translateY(6px); } to { opacity: 1; transform: translateY(0); } }
	@media (prefers-reduced-motion: reduce) {
		.plugin-host-body, .plugin-host-frame { animation: none; }
	}
</style>
