<script lang="ts">
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { button as launcherButton } from "$lib/components/ui/button";
	import type { Snippet } from "svelte";
	import { Play, Square, Loader2, Settings, Clock } from "lucide-svelte";
	import type { Profile } from "$lib/stores/profiles.svelte";
	import { getIconSrc } from "$lib/utils/icons";

	type Props = {
		profile: Profile | null; banner?: string; launching?: boolean; running?: boolean; stopping?: boolean; status?: string; progress?: number;
		javaLabel?: string; onPlay: () => void; onStop?: () => void; onSettings: () => void; actions?: Snippet;
	};

	let { profile, launching = false, running = false, stopping = false, status = "", progress = 0, onPlay, onStop, onSettings, actions }: Props = $props();

	const icon = $derived(getIconSrc(profile?.icon));
	const pixelatedIcon = $derived(
		icon === "/grass_block.png" ||
			icon === "/branding/loaders/fabric.png" ||
			icon === "/branding/loaders/neoforge.png"
	);
	const loaderLabel = $derived.by(() => {
		const loader = (profile?.loader || "vanilla").toLowerCase();
		if (loader === "neoforge") return "NeoForge";
		if (loader === "legacyfabric") return "Legacy Fabric";
		return loader.charAt(0).toUpperCase() + loader.slice(1);
	});
	const lastPlayedLabel = $derived.by(() => {
		const timestamp = profile?.lastPlayed;
		if (!timestamp) return uiText("ui.307a3b6fb9276530");
		const minutes = Math.floor((Date.now() - timestamp) / 60000);
		if (minutes < 1) return uiText("instances.justNow");
		if (minutes < 60) return uiText("ui.203ff49e070cca53", { arg0: minutes });
		const hours = Math.floor(minutes / 60);
		if (hours < 24) return uiText("ui.aea1c7314c6793d9", { arg0: hours });
		return uiText("ui.48a43c7197b246ae", { arg0: Math.floor(hours / 24) });
	});
</script>

<header class="lux-hero flex flex-wrap items-center justify-between gap-4 border-b border-border pb-5">
	<div class="flex min-w-0 items-center gap-4">
		<div class="relative h-16 w-16 shrink-0 overflow-hidden rounded-2xl shadow-elevated border border-border bg-bg-subtle">
			<img
				loading="eager"
				decoding="async"
				src={icon}
				alt={profile?.name || uiText("ui.e76907efa549eca8")}
				class="h-full w-full {pixelatedIcon ? 'p-1.5 object-contain [image-rendering:pixelated]' : 'object-cover'}"
				onerror={(e) => { (e.currentTarget as HTMLImageElement).src = '/grass_block.png'; }}
			/>
			{#if running}
				<span class="absolute bottom-1 right-1 h-2.5 w-2.5 rounded-full border-2 border-bg-elevated bg-success"></span>
			{/if}
		</div>

		<div class="min-w-0">
			<h1 class="truncate text-2xl font-bold tracking-tight text-fg">{profile?.name || 'Minecraft'}</h1>
			<div class="mt-1 flex flex-wrap items-center gap-x-2 gap-y-1.5 text-[13px] text-fg-muted">
				<span class="font-medium text-fg">{loaderLabel} {profile?.mcVersion || '—'}</span>
				<span aria-hidden="true" class="text-fg-subtle">·</span>
				<span class="inline-flex items-center gap-1.5"><Clock class="h-3.5 w-3.5 shrink-0" />{lastPlayedLabel}</span>
				{#if launching && status}
					<span class="inline-flex min-w-0 items-center gap-1.5 text-[11px] font-medium text-brand-400">
						<Loader2 class="h-3 w-3 shrink-0 animate-spin" />
						<span class="truncate">{status}{#if progress > 0} ({Math.round(progress)}%){/if}</span>
					</span>
				{:else if running}
					<span class="inline-flex items-center gap-1.5 text-[11px] font-medium text-success">
						<span class="h-1.5 w-1.5 rounded-full bg-success"></span>
						{uiText("sidebarQuick.running")}
					</span>
				{/if}
			</div>
		</div>
	</div>

	<div class="flex shrink-0 flex-wrap items-center justify-end gap-2">
		{#if running}
			<button
				type="button"
				disabled={stopping}
				class={launcherButton({ variant: "danger", size: "xl", class: "h-12 rounded-xl px-7 text-[15px] transition-transform duration-200 hover:-translate-y-px active:translate-y-0 active:scale-[0.97] motion-reduce:transition-none motion-reduce:hover:translate-y-0" })}
				onclick={onStop}
			>
				{#if stopping}
					<Loader2 class="h-4 w-4 animate-spin" />
					{uiText("ui.504e804c01b6e701")}
				{:else}
					<Square class="h-3.5 w-3.5 fill-current" />
					{uiText("ui.2a9c2c7bf7ba2c24")}
				{/if}
			</button>
		{:else}
			<button
				type="button"
				data-solid-cta
				onclick={onPlay}
				disabled={launching}
				aria-busy={launching}
				class={launcherButton({ variant: "primary", size: "xl", class: "h-12 rounded-xl px-7 text-[15px] transition-transform duration-200 hover:-translate-y-px active:translate-y-0 active:scale-[0.97] motion-reduce:transition-none motion-reduce:hover:translate-y-0" })}
			>
				{#if launching}
					<Loader2 class="h-4 w-4 animate-spin" />
					<span>{uiText("ui.c3ddc7f44e9a8267")}</span>
				{:else}
					<Play class="h-5 w-5 fill-current" />
					<span>{uiText("instances.play")}</span>
				{/if}
			</button>
		{/if}

		<button
			type="button"
			onclick={onSettings}
			aria-label={uiText("ui.6c5b8d86c6726795")}
			title={uiText("ui.6c5b8d86c6726795")}
			class={launcherButton({ variant: "secondary", size: "icon", class: "h-12 w-12 rounded-full transition-transform duration-300 hover:rotate-45 active:scale-95 motion-reduce:transition-none motion-reduce:hover:rotate-0" })}
		>
			<Settings class="h-5 w-5" />
		</button>

		{#if actions}
			{@render actions()}
		{/if}
	</div>
</header>
