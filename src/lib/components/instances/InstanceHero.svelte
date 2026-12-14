<script lang="ts">
import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { button as launcherButton } from "$lib/components/ui/button";
	import type { Snippet } from "svelte";
	import { Play, Square, Loader2, Settings2, Share2, ImagePlus, Server, Cpu } from "lucide-svelte";
	import type { Profile } from "$lib/stores/profiles.svelte";
	import { getIconSrc } from "$lib/utils/icons";
	import { resolveProfileBanner } from "$lib/utils/curatedBanners";
	import { scenery } from "$lib/visuals/scenery";
	import { settings } from "$lib/stores/settings.svelte";
	import { appState } from "$lib/stores/app.svelte";

	let { profile, banner, launching = false, running = false, stopping = false, status = "", progress = 0, javaLabel = uiText("ui.b803f24d52edd7bc"), onPlay, onStop, onSettings, onHost, actions }: {
		profile: Profile | null; banner?: string; launching?: boolean; running?: boolean; stopping?: boolean; status?: string; progress?: number;
		javaLabel?: string; onPlay: () => void; onStop?: () => void; onSettings: () => void; onHost: () => void; actions?: Snippet;
	} = $props();

	const icon = $derived(getIconSrc(profile?.icon));
	const bannerUrl = $derived(
		banner && banner !== icon ? banner : (resolveProfileBanner(profile || undefined) || "/cinema/forest.webp")
	);
	const pixelatedIcon = $derived(
		icon === "/grass_block.png" ||
			icon === "/bedrock_block.png" ||
			icon === "/branding/loaders/fabric.png" ||
			icon === "/branding/loaders/neoforge.png"
	);

	function loaderPillStyle(loader?: string): string {
		const l = (loader || "").toLowerCase();
		if (l.includes("fabric")) return "border-amber-400/30 bg-amber-500/14 text-amber-300";
		if (l.includes("forge") || l.includes("neoforge")) return "border-sky-400/30 bg-sky-500/14 text-sky-300";
		if (l.includes("quilt")) return "border-fuchsia-400/30 bg-fuchsia-500/14 text-fuchsia-300";
		return "border-emerald-400/30 bg-emerald-500/14 text-emerald-300";
	}
</script>

<section
	class="instance-hero relative overflow-hidden"
	use:scenery={settings.value.animations !== false && !appState.performanceMode && !running && !launching}
>
	<!-- Atmospheric Cover Banner with Strong Legibility Scrim -->
	<div class="instance-photo relative h-40 overflow-hidden sm:h-44" class:logo-cover={bannerUrl === icon}>
		<img
			loading="eager"
			decoding="async"
			src={bannerUrl}
			alt=""
			class="h-full w-full {bannerUrl === icon ? 'bg-bg-subtle/80 object-contain p-4' : 'object-cover object-center'}"
			style:opacity={1}
			onerror={(e) => {
				const image = e.currentTarget as HTMLImageElement;
				if (!image.src.endsWith('/cinema/forest.webp')) image.src = '/cinema/forest.webp';
			}}
		/>
		<!-- Protective gradient so busy modpack banners never fight overlay controls -->
		<div
			aria-hidden="true"
			class="pointer-events-none absolute inset-0 bg-gradient-to-t from-[rgb(var(--bg-elevated))] via-[rgb(var(--bg-elevated)/0.68)] to-[rgb(var(--bg-elevated)/0.38)]"
		></div>

		<div class="absolute inset-x-5 top-4 z-10 flex items-center justify-between gap-2 sm:inset-x-6">
			<div class="flex flex-wrap items-center gap-1.5">
				<span class="inline-flex items-center gap-1.5 rounded-[8px] border border-fg/[0.14] bg-[rgb(var(--bg-elevated)/0.82)] px-2.5 py-1 font-mono text-[11px] font-semibold text-fg shadow-sm">
					Minecraft {profile?.mcVersion || '—'}
				</span>
				{#if profile?.loader}
					<span class="inline-flex items-center rounded-[8px] border px-2 py-1 text-[11px] font-semibold capitalize {loaderPillStyle(profile.loader)} bg-[rgb(var(--bg-elevated)/0.82)]">
						{profile.loader}
					</span>
				{/if}
			</div>

			<button
				type="button"
				onclick={onSettings}
				class="inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-[9px] border border-fg/[0.14] bg-[rgb(var(--bg-elevated)/0.82)] px-3 text-[11.5px] font-semibold text-fg transition-[background-color,border-color] duration-150 hover:border-fg/[0.26] hover:bg-[rgb(var(--bg-elevated)/0.96)]"
			>
				<ImagePlus class="h-3.5 w-3.5 text-fg-muted" />
				<span>{uiText("ui.af283098bccceacd")}</span>
			</button>
		</div>
	</div>

	<!-- Sculpted Identity & Action Bar -->
	<div class="relative z-10 -mt-12 px-5 pb-5 sm:px-6">
		<div class="flex flex-wrap items-end justify-between gap-4">
			<div class="flex min-w-0 items-end gap-4">
				<div class="relative h-[84px] w-[84px] shrink-0 overflow-hidden rounded-[18px] border border-fg/[0.16] bg-bg-elevated shadow-[0_12px_28px_-8px_rgb(0_0_0/0.6)]">
					<img
						loading="eager"
						decoding="async"
						src={icon}
						alt={profile?.name || uiText("ui.e76907efa549eca8")}
						class="h-full w-full {pixelatedIcon ? 'p-2 object-contain [image-rendering:pixelated]' : 'object-cover'}"
						onerror={(e) => { (e.currentTarget as HTMLImageElement).src = '/grass_block.png'; }}
					/>
					{#if running}
						<span class="absolute bottom-1.5 right-1.5 h-3 w-3 rounded-full border-2 border-bg-elevated bg-success"></span>
					{/if}
				</div>

				<div class="min-w-0 pb-0.5">
					<h1 class="truncate text-2xl font-bold tracking-[-0.025em] text-fg sm:text-[30px]">
						{profile?.name || 'Minecraft'}
					</h1>
					<div class="mt-1.5 flex flex-wrap items-center gap-2 text-[11.5px] text-fg-muted">
						<span class="inline-flex items-center gap-1.5 rounded-[6px] bg-fg/[0.05] px-2 py-0.5 font-mono text-[11px] text-fg-muted">
							<Cpu class="h-3 w-3 text-fg-subtle" />
							{javaLabel}
						</span>
						{#if launching && status}
							<span class="inline-flex items-center gap-1.5 text-brand-300">
								<Loader2 class="h-3 w-3 animate-spin" />
								<span class="truncate">{status}{#if progress > 0} ({Math.round(progress)}%){/if}</span>
							</span>
						{:else if running}
							<span class="inline-flex items-center gap-1.5 font-medium text-success">
								<span class="h-1.5 w-1.5 rounded-full bg-success"></span>
								{uiText("sidebarQuick.running")}
							</span>
						{/if}
					</div>
				</div>
			</div>

			<!-- Clear Single Primary Action Hierarchy -->
			<div class="flex flex-wrap items-center gap-2">
				<button
					type="button"
					onclick={onSettings}
					aria-label={uiText("ui.6c5b8d86c6726795")}
					title={uiText("ui.6c5b8d86c6726795")}
					class="grid h-10 w-10 cursor-pointer place-items-center rounded-[10px] border border-fg/[0.11] bg-fg/[0.045] text-fg-muted transition-[background-color,border-color,color] duration-140 hover:border-fg/[0.22] hover:bg-fg/[0.09] hover:text-fg"
				>
					<Settings2 class="h-4 w-4" />
				</button>

				<button
					type="button"
					onclick={onHost}
					class="inline-flex h-10 cursor-pointer items-center gap-2 rounded-[10px] border border-fg/[0.11] bg-fg/[0.045] px-3.5 text-[12.5px] font-semibold text-fg transition-[background-color,border-color] duration-140 hover:border-fg/[0.22] hover:bg-fg/[0.09]"
				>
					<Share2 class="h-3.5 w-3.5 text-fg-muted" />
					<span>{uiText('serverPanel.lan')}</span>
				</button>

				<a
					href={`/hosting/server?profile=${encodeURIComponent(profile?.id || '')}`}
					class="inline-flex h-10 items-center gap-2 rounded-[10px] border border-fg/[0.11] bg-fg/[0.045] px-3.5 text-[12.5px] font-semibold text-fg transition-[background-color,border-color] duration-140 hover:border-brand-400/40 hover:bg-brand-500/12 hover:text-brand-200"
				>
					<Server class="h-3.5 w-3.5 text-brand-300" />
					<span>{uiText('localServer.open')}</span>
				</a>

				{#if running}
					<button
						type="button"
						disabled={stopping}
						class={launcherButton({ variant: "danger", size: "md", class: "h-10 rounded-[10px] px-5 text-[12.5px] font-bold tracking-[0.02em] disabled:opacity-50" })}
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
						class="inline-flex h-10 cursor-pointer items-center justify-center gap-2 rounded-[10px] bg-brand-500 px-5 text-[13px] font-bold tracking-[-0.01em] text-brand-foreground shadow-[0_8px_20px_-8px_rgb(var(--brand-500)/0.6)] transition-[background-color,transform,opacity] duration-140 hover:bg-brand-400 active:scale-[0.98] disabled:cursor-wait disabled:opacity-65"
					>
						{#if launching}
							<Loader2 class="h-4 w-4 animate-spin" />
							<span>{uiText("ui.c3ddc7f44e9a8267")}</span>
						{:else}
							<Play class="h-4 w-4 fill-current" />
							<span>{uiText("ui.d49c33d021ecb149")}</span>
						{/if}
					</button>
				{/if}
			</div>
		</div>

		{#if actions}
			<div class="mt-4 flex flex-wrap items-center gap-1.5 border-t border-fg/[0.07] pt-3.5">
				{@render actions()}
			</div>
		{/if}
	</div>
</section>

<style>
	.instance-hero {
		border-radius: 18px;
		border: 1px solid rgb(var(--fg) / 0.1);
		background: rgb(var(--bg-elevated) / 0.94);
		box-shadow: 0 18px 42px -18px rgb(0 0 0 / 0.55);
	}
	.instance-hero h1 {
		line-height: 1.1;
		text-wrap: balance;
	}
	.instance-photo {
		border-bottom: 1px solid rgb(var(--fg) / 0.06);
	}
	.instance-photo > img {
		transform: scale(1.05) translate3d(calc(var(--scene-x, 0) * -12px), calc(var(--scene-y, 0) * -8px), 0);
		transition: transform 650ms cubic-bezier(.2, .7, .2, 1);
	}
	.instance-photo.logo-cover > img {
		transform: none;
		transition: none;
	}
	@media (prefers-reduced-motion: reduce) {
		.instance-photo > img {
			transform: none;
			transition: none;
		}
	}
</style>
