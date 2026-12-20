<script lang="ts">
import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import LaunchCancelButton from "$lib/components/instances/LaunchCancelButton.svelte";
	import { onMount } from "svelte";
	import { ChevronRight, ExternalLink, PanelLeftClose, PanelLeftOpen, Users } from "lucide-svelte";
	import { toast } from "$lib/stores/toasts.svelte";
	import { openPortal } from "$lib/api/deepLinks";
	import { page } from "$app/state";
	import { goto } from "$app/navigation";
	import {
		Play,
		Square,
		Loader2,
		Compass,
		Shirt,
		Layers,
		Plus,
		Settings as SettingsIcon,
		Github,
		Globe,
		Server as ServerIcon
	} from "lucide-svelte";
	import { openUrl } from "@tauri-apps/plugin-opener";
	import { friendsState } from "$lib/stores/friends.svelte";
	import { voiceChat } from "$lib/stores/voiceChat.svelte";
	import { account } from "$lib/stores/account.svelte";
	import { profiles, type Profile } from "$lib/stores/profiles.svelte";
	import { activeSkinStore } from "$lib/stores/skin.svelte";
	import { settings } from "$lib/stores/settings.svelte";
	import { gamingStats } from "$lib/stores/gamingStats.svelte";
	import { useTranslation } from "$lib/i18n/useTranslation.svelte";
	import { isOwnerRole } from "$lib/utils/owner";
	import { appState } from "$lib/stores/app.svelte";
	import { getIconSrc } from "$lib/utils/icons";
	import { getFullCapeDataUrl } from "$lib/utils/capeTextures";
	import { launchGame, stopGame } from "$lib/api/launch";
	import { authDevLogin, discordSetActivity } from "$lib/api";
	import { handlePostLaunchActions } from "$lib/utils/launcherLifecycle";
	import { prefetchInstanceContent } from '$lib/utils/contentPrefetch';
	import { preloadRoute } from '$lib/utils/preloadRoute';
	import { downloadActivity } from '$lib/stores/downloadActivity.svelte';
	import { modpackInstallation } from '$lib/stores/modpackInstallation.svelte';
	import { formatSpeed } from '$lib/utils/downloadFormat';

	let { notificationCount = 0 }: { notificationCount?: number } = $props();
	const { t } = useTranslation();
	let expanded = $state(true);

	onMount(() => {
		downloadActivity.start();
		void modpackInstallation.initialize().then(() => modpackInstallation.continueQueue()).catch(() => {});
		try { const stored = localStorage.getItem("luxmc_sidebar_expanded"); expanded = stored === null ? true : stored === "true"; } catch {}
		const media = matchMedia("(max-width: 700px)");
		const adapt = () => { if (media.matches) expanded = false; };
		adapt();
		media.addEventListener("change", adapt);
		return () => media.removeEventListener("change", adapt);
	});

	function toggleSidebar() {
		expanded = !expanded;
		try { localStorage.setItem("luxmc_sidebar_expanded", String(expanded)); } catch {}
	}

	type Item = { href: string; labelKey: string; icon: typeof import("lucide-svelte").Circle; title: string };

	const items: Item[] = $derived([
		{ href: "/hosting/server", labelKey: "nav.serverManager", title: uiText("nav.serverManager"), icon: ServerIcon },
		{ href: "/mods", labelKey: "nav.mods", title: uiText("home.browseMods"), icon: Compass },
		{ href: "/skins", labelKey: "nav.skins", title: uiText("ui.786fa4f02a1a0dfc"), icon: Shirt },
		{ href: "/friends", labelKey: "nav.friends", title: uiText("ui.30b21c1ed5a0967b"), icon: Users },
		{ href: "/instances", labelKey: "nav.instances", title: uiText("library.title"), icon: Layers },
	]);

	const isHomeActive = $derived(page.url.pathname === "/" && !appState.showSettingsModal);
	const settingsActive = $derived(appState.showSettingsModal || page.url.pathname.startsWith("/settings"));
	const incomingFriendCount = $derived(friendsState.list.filter((f) => f.status === "pending" && f.incoming).length);
	const isOwner = $derived(
		isOwnerRole(friendsState.ownProfile?.role ?? friendsState.me?.role, friendsState.ownProfile ?? friendsState.me ?? account.value)
	);

	function navItemClass(active: boolean): string {
		const state = active
			? "border-fg/[0.07] bg-surface-active font-semibold text-fg"
			: "border-transparent font-medium text-fg-muted hover:bg-fg/[0.05] hover:text-fg";
		if (expanded) {
			return `launcher-nav-link relative flex h-10 w-full cursor-pointer items-center justify-start gap-2.5 rounded-[10px] border px-2.5 text-left text-sm transition-[background-color,color] duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 ${state}`;
		}
		return `launcher-nav-link relative flex h-11 w-11 shrink-0 cursor-pointer items-center justify-center rounded-[10px] border transition-[background-color,color] duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 ${state}`;
	}

	function navIconClass(active: boolean): string {
		return `h-[18px] w-[18px] shrink-0 ${active ? "text-brand-500" : ""}`;
	}

	function getAccountStatus(acc: typeof account.value) {
		if (!acc) return { type: "none", label: uiText("ui.879b012449c1fd87"), dotColor: "bg-zinc-500" };
		if (!acc.minecraftToken || acc.id.startsWith("offline_") || acc.id.startsWith("offline-")) {
			return { type: "local", label: uiText(acc.id.startsWith('luxmc:') ? 'socialPresence.luxmcAccount' : 'socialPresence.localAccount'), dotColor: "bg-sky-400" };
		}
		return { type: "microsoft", label: uiText("ui.7142cc12e4218a5a"), dotColor: "bg-brand-500" };
	}

	const accountStatus = $derived(getAccountStatus(account.value));
	const sortedProfiles = $derived([...profiles.list].sort((a, b) => Number(Boolean(b.favorite)) - Number(Boolean(a.favorite)) || (b.lastPlayed || 0) - (a.lastPlayed || 0)));

	async function quickLaunchProfile(e: MouseEvent, prof: Profile) {
		e.preventDefault();
		e.stopPropagation();
		if (appState.isLaunching || appState.isGameRunning) return;
		appState.isLaunching = true;
		appState.launchingProfileId = prof.id;
		appState.launchStatusText = uiText("sidebarQuick.launching");
		profiles.activeId = prof.id;
		try {
			let accountId = account.value?.uuid;
			if (!accountId) {
				const dev = await authDevLogin();
				accountId = dev.uuid;
			}
			const verId = prof.mcVersion || "1.21.4";
			const globalVulkan = typeof window !== "undefined" && localStorage.getItem("luxmc_enable_vulkan") === "true";
			const isVulkan = globalVulkan || prof.useVulkan === true;
			const skinToPass = activeSkinStore.current.skinUrl || account.value?.skinUrl || null;
			const effectiveCape = activeSkinStore.current.hasCape
				? (activeSkinStore.current.customCapeUrl || (activeSkinStore.current.capeType && activeSkinStore.current.capeType !== "none" ? getFullCapeDataUrl(activeSkinStore.current.capeType) : null))
				: (account.value?.capeUrl || null);
			const res = await launchGame({
				versionId: verId,
				accountId: accountId || "",
				profileId: prof.id,
				enableVulkan: isVulkan,
				skinUrl: skinToPass,
				skinVariant: activeSkinStore.current.type === "alex" ? "slim" : "classic",
				capeUrl: effectiveCape
			});
			gamingStats.onGameStart(prof.id);
			appState.activeGameDetails = { profileId: prof.id, name: prof.name, version: verId, loader: prof.loader };
			appState.isGameRunning = true;
			profiles.setLastPlayed(prof.id);
			profiles.update(prof.id, { launchCount: (prof.launchCount || 0) + 1 });
			if (settings.value.discordRpc !== false) {
				const privateMode = Boolean(settings.value.hideDiscordDetails || settings.value.streamerMode);
				discordSetActivity({
					inGame: true,
					details: privateMode ? "Jogando Minecraft" : prof.name,
					state: privateMode ? "Luxmc Launcher" : `Minecraft ${verId} · ${(prof.loader || "Vanilla").toUpperCase()}`,
					largeText: privateMode ? "Minecraft via Luxmc" : prof.name,
					largeImage: "https://luxmc-official-3.sldz.shop/assets/logo.png?v=4.1.8",
					smallImage: "grass",
					smallText: `Luxmc · ${prof.loader || "Vanilla"}`,
					startTime: Math.floor(Date.now() / 1000)
				}).catch(() => {});
			}
			void handlePostLaunchActions(res.pid);
		} catch (err) {
			toast(String(err), "error");
		} finally {
			appState.isLaunching = false;
			appState.launchingProfileId = null;
		}
	}

	async function quickStopProfile(e: MouseEvent) {
		e.preventDefault();
		e.stopPropagation();
		if (appState.isStopping) return;
		appState.isStopping = true;
		appState.wasManuallyTerminated = true;
		try {
			await stopGame();
		} catch (err) {
			toast(String(err), "error");
		} finally {
			appState.isStopping = false;
		}
	}
</script>

<aside
	class="launcher-sidebar relative z-40 flex h-full min-h-0 shrink-0 select-none flex-col bg-surface-sidebar pb-2 pt-1.5 transition-[width] duration-[280ms] ease-[cubic-bezier(0.22,1,0.36,1)] {expanded ? 'w-[248px]' : 'w-[64px]'}"
>
	<div class="mb-1 flex h-9 shrink-0 items-center {expanded ? 'justify-end px-2.5' : 'justify-center'}">
		<button
			type="button"
			class="lux-press grid h-8 w-8 shrink-0 cursor-pointer place-items-center rounded-lg text-fg-muted transition-colors duration-[120ms] hover:bg-fg/[0.08] hover:text-fg"
			aria-label={uiText(expanded ? "design.collapseMenu" : "design.expandMenu")}
			aria-expanded={expanded}
			title={uiText(expanded ? "design.collapseMenu" : "design.expandMenu")}
			onclick={toggleSidebar}
		>
			{#if expanded}<PanelLeftClose class="h-[18px] w-[18px]" />{:else}<PanelLeftOpen class="h-[18px] w-[18px]" />{/if}
		</button>
	</div>

	<nav class="custom-scrollbar flex min-h-0 w-full flex-1 flex-col overflow-y-auto overflow-x-hidden">
		<div class="flex flex-col gap-0.5 {expanded ? 'px-2.5' : 'items-center px-2'}">
			<div class="relative flex w-full {expanded ? 'justify-start' : 'justify-center'}">
				<button
					type="button"
					onclick={() => { void goto("/").then(() => appState.closeSettings()); }}
					class={navItemClass(isHomeActive)}
					aria-current={isHomeActive ? "page" : undefined}
					title={t("nav.home") || uiText("nav.home")}
				>
					<Play class="ml-0.5 {navIconClass(isHomeActive)} fill-current" />
					{#if expanded}
						<span class="min-w-0 flex-1 truncate text-left">{t("nav.home") || uiText("nav.home")}</span>
					{/if}
				</button>
			</div>

			{#each items as item}
				{@const active = !appState.showSettingsModal && (page.url.pathname.startsWith(item.href) || (item.href === "/friends" && page.url.pathname === "/hosting"))}
				<div class="relative flex w-full {expanded ? 'justify-start' : 'justify-center'}">
					<a
						href={item.href}
						onpointerenter={() => preloadRoute(item.href)}
						onfocus={() => preloadRoute(item.href)}
						onpointerdown={() => preloadRoute(item.href, true)}
						onclick={(e) => {
							e.preventDefault();
							void goto(item.href).then(() => appState.closeSettings());
						}}
						aria-label={t(item.labelKey) || item.title}
						aria-current={active ? "page" : undefined}
						title={t(item.labelKey) || item.title}
						class={navItemClass(active)}
					>
						<item.icon class={navIconClass(active)} strokeWidth={active ? 2.1 : 1.85} />
						{#if expanded}
							<span class="min-w-0 flex-1 truncate text-left">{t(item.labelKey) || item.title}</span>
						{/if}
						{#if item.href === "/downloads" && downloadActivity.active}
							{#if expanded}
								<span class="ml-auto shrink-0 font-mono text-[10px] font-semibold text-fg-muted tabular-nums">{formatSpeed(downloadActivity.speedBps)}</span>
							{:else}
								<span class="absolute -right-2 -top-1 h-2 w-2 rounded-full bg-brand-400 ring-2 ring-[rgb(var(--surface-sidebar))]"></span>
							{/if}
						{/if}
						{#if item.href === "/friends"}
							{#if incomingFriendCount > 0}
								{#if expanded}
									<span class="ml-auto grid h-5 min-w-5 shrink-0 place-items-center rounded-full bg-brand-500 px-1.5 text-[10px] font-bold leading-none text-brand-foreground tabular-nums">
										{incomingFriendCount}
									</span>
								{:else}
									<span class="absolute -right-2 -top-1 h-2 w-2 rounded-full bg-brand-400 ring-2 ring-[rgb(var(--surface-sidebar))]"></span>
								{/if}
							{:else if voiceChat.active}
								{#if expanded}
									<span class="ml-auto inline-flex shrink-0 items-center gap-1 rounded-full border border-border bg-surface-card px-2 py-0.5 text-[10px] font-medium text-fg-muted">
										<span class="h-1.5 w-1.5 rounded-full bg-success"></span>
										Live
									</span>
								{:else}
									<span class="absolute -right-2 -top-1 h-2 w-2 rounded-full bg-success ring-2 ring-[rgb(var(--surface-sidebar))]"></span>
								{/if}
							{/if}
						{/if}
					</a>
				</div>

			{/each}
		</div>

		<div class="mt-3 h-px shrink-0 bg-border {expanded ? 'mx-3.5' : 'mx-auto w-6'}"></div>

		{#if expanded}
			<div class="mb-1 mt-3 flex shrink-0 items-center justify-between gap-2 px-3.5">
				<div class="flex min-w-0 items-center gap-1.5">
					<span class="truncate text-[11px] font-semibold uppercase tracking-[0.08em] text-fg-subtle">
						{t("nav.instances") || uiText("library.title")}
					</span>
					{#if profiles.list.length > 0}
						<span class="shrink-0 rounded-full bg-fg/[0.06] px-1.5 py-px font-mono text-[10px] font-medium text-fg-muted tabular-nums">
							{profiles.list.length}
						</span>
					{/if}
				</div>
				<a
					href="/instances?new=true"
					onclick={(e) => {
						e.preventDefault();
						goto("/instances?new=true");
					}}
					class="-mr-1.5 grid h-7 w-7 shrink-0 cursor-pointer place-items-center rounded-lg text-fg-muted transition-colors duration-[120ms] hover:bg-fg/[0.08] hover:text-fg focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70"
					title={uiText("instances.newInstance")}
					aria-label={uiText("instances.newInstance")}
				>
					<Plus class="h-[18px] w-[18px]" strokeWidth={2.2} />
				</a>
			</div>
		{/if}

		{#if profiles.list.length > 0}
			<div class="flex w-full flex-col gap-0.5 {expanded ? 'px-2.5' : 'items-center px-2'} py-0.5">
				{#each sortedProfiles as prof (prof.id)}
					{@const active = page.url.pathname === `/instances/${prof.id}` || (page.url.pathname === "/instances" && profiles.activeId === prof.id)}
					{@const isRunningThis = appState.isGameRunning && appState.activeGameDetails?.profileId === prof.id}
					{@const iconSrc = getIconSrc(prof.icon)}
					<a
						href={`/instances/${prof.id}`}
						onpointerenter={() => void prefetchInstanceContent(prof.id)}
						onfocus={() => void prefetchInstanceContent(prof.id)}
						onclick={(e) => {
							e.preventDefault();
							goto(`/instances/${prof.id}`);
						}}
						class="group relative flex cursor-pointer items-center overflow-hidden text-left transition-[background-color,color] duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 {expanded ? 'h-[52px] w-full justify-start gap-2.5 rounded-[10px] border px-2.5' : 'h-11 w-11 shrink-0 justify-center rounded-[10px] border p-0'} {active ? 'border-fg/[0.07] bg-surface-active text-fg' : 'border-transparent text-fg-muted hover:bg-fg/[0.05] hover:text-fg'}"
						aria-current={active ? "page" : undefined}
						aria-label={prof.name}
						title={`${prof.name} · ${prof.mcVersion} · ${prof.loader}`}
					>
						<div
							class="relative grid shrink-0 place-items-center overflow-hidden bg-surface-card p-[3px] {expanded ? 'h-9 w-9 rounded-[9px] border border-border' : 'h-[38px] w-[38px] rounded-[9px] border border-border'}"
						>
							{#if iconSrc !== "/grass_block.png"}
								<img
									loading="lazy"
									decoding="async"
									src={iconSrc}
									alt={prof.name}
									class="h-full w-full rounded-[6px] object-cover"
									onload={(e) => {
										const image = e.currentTarget as HTMLImageElement;
										if (image.naturalWidth > 0 && image.naturalWidth <= 128 && image.naturalHeight <= 128) image.classList.add("instance-icon-pixel");
									}}
									onerror={(e) => {
										const image = e.currentTarget as HTMLImageElement;
										image.src = '/grass_block.png';
										image.classList.add("instance-icon-pixel");
									}}
								/>
							{:else}
								<div class="grid h-full w-full place-items-center">
									<img loading="eager" decoding="async" src="/grass_block.png" alt={prof.name} class="instance-icon-pixel h-6 w-6 rounded-[6px] object-contain" />
								</div>
							{/if}
							{#if !expanded && isRunningThis}
								<span class="absolute bottom-0 right-0 h-2 w-2 rounded-full bg-success ring-2 ring-[rgb(var(--surface-sidebar))]"></span>
							{/if}
						</div>

						{#if expanded}
							<div class="min-w-0 flex-1 text-left">
								<div class="truncate text-[13px] font-semibold leading-tight text-fg">
									{prof.name}
								</div>
								<div class="mt-0.5 truncate text-[11px] capitalize text-fg-muted">
									{prof.mcVersion} · {prof.loader}
								</div>
							</div>

							{#if isRunningThis}
								<button
									type="button"
									onclick={quickStopProfile}
									disabled={appState.isStopping}
									title={uiText("sidebarQuick.stopNow")}
									aria-label={`${uiText("sidebarQuick.stopNow")} ${prof.name}`}
									class="grid h-8 w-8 shrink-0 cursor-pointer place-items-center rounded-lg text-danger transition-colors duration-150 hover:bg-danger/10 disabled:opacity-50"
								>
									{#if appState.isStopping}
										<Loader2 class="h-3 w-3 animate-spin" />
									{:else}
										<Square class="h-2.5 w-2.5 fill-current" />
									{/if}
								</button>
							{:else if appState.isLaunching && appState.launchingProfileId === prof.id}
								<span class="grid h-6 w-6 shrink-0 place-items-center text-fg-muted" title={uiText("sidebarQuick.launching")}>
									<Loader2 class="h-3 w-3 animate-spin" />
								</span>
							{:else}
								<button
									type="button"
									onclick={(e) => void quickLaunchProfile(e, prof)}
									disabled={appState.isLaunching || appState.isGameRunning}
									title={uiText("sidebarQuick.playNow")}
									aria-label={`${uiText("sidebarQuick.playNow")} ${prof.name}`}
									class="grid h-8 w-8 shrink-0 cursor-pointer place-items-center rounded-lg text-fg-subtle opacity-0 transition-[opacity,background-color,color] duration-150 hover:bg-brand-500/[0.14] hover:text-brand-400 focus-visible:opacity-100 group-hover:opacity-100 group-focus-within:opacity-100 disabled:pointer-events-none"
								>
									<Play class="ml-0.5 h-3.5 w-3.5 fill-current" />
								</button>
							{/if}
						{/if}
					</a>
				{/each}
			</div>
		{/if}

		<div class="mt-1.5 flex w-full shrink-0 {expanded ? 'justify-start px-2.5' : 'justify-center px-2'}">
			<a
				href="/instances?new=true"
				onclick={(e) => {
					e.preventDefault();
					goto("/instances?new=true");
				}}
				class="flex cursor-pointer items-center transition-[background-color,border-color,color] duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 {expanded ? 'h-10 w-full justify-start gap-2.5 rounded-[10px] border border-dashed border-border-strong/70 px-2.5 text-left text-sm font-medium text-fg-muted hover:border-brand-500/50 hover:bg-brand-500/[0.06] hover:text-fg' : 'h-11 w-11 justify-center rounded-[10px] border border-dashed border-border-strong/70 text-fg-muted hover:border-brand-500/50 hover:bg-brand-500/[0.06] hover:text-fg'}"
				title={expanded ? uiText("instances.newInstance") : (t("home.createInstance") || uiText("instances.newInstance"))}
				aria-label={uiText("instances.newInstance")}
			>
				<Plus class="h-[18px] w-[18px] shrink-0 text-brand-500" strokeWidth={2} />
				{#if expanded}
					<span class="min-w-0 flex-1 truncate text-left">{uiText("instances.newInstance")}</span>
				{/if}
			</a>
		</div>
	</nav>

	<div class="mt-auto flex w-full shrink-0 flex-col gap-0.5 border-t border-border pb-0.5 pt-2.5 {expanded ? 'px-2.5' : 'items-center px-2'}">
		<LaunchCancelButton {expanded} />

		<div class="relative flex w-full justify-center">
			<button
				type="button"
				onclick={() => {
					if (appState.showSettingsModal) appState.closeSettings();
					else appState.openSettings();
				}}
				class={navItemClass(settingsActive)}
				aria-pressed={settingsActive}
				aria-label={t("nav.settings") || uiText("ui.76b0fb6ad18939ac")}
				title={t("nav.settings") || uiText("ui.76b0fb6ad18939ac")}
			>
				<SettingsIcon class={navIconClass(settingsActive)} strokeWidth={settingsActive ? 2.1 : 1.85} />
				{#if expanded}
					<span class="min-w-0 flex-1 truncate text-left">{t("nav.settings") || uiText("ui.76b0fb6ad18939ac")}</span>
				{/if}
			</button>
		</div>

		<div class="flex w-full flex-col gap-0.5 {expanded ? '' : 'items-center'}">
			<button
				type="button"
				onclick={() => { void openPortal().catch(error => toast(String(error), "error")); }}
				class={navItemClass(false)}
				aria-label={uiText("ui.bccbcc41cb5cb8a9")}
				title={expanded ? uiText("ui.bccbcc41cb5cb8a9") : `${uiText("ui.bccbcc41cb5cb8a9")} · ${uiText("ui.2c47c5da0bb95417")}`}
			>
				<Globe class={navIconClass(false)} strokeWidth={1.85} />
				{#if expanded}<span class="min-w-0 flex-1 truncate text-left">{uiText("design.webPortal")}</span><ExternalLink aria-hidden="true" class="h-3.5 w-3.5 shrink-0 text-fg-subtle" />{/if}
			</button>

			<button
				type="button"
				onclick={() => openUrl("https://github.com/predabr/luxmc")}
				class={navItemClass(false)}
				aria-label={uiText("ui.a1db67212cb86502")}
				title={expanded ? "GitHub" : uiText("ui.9f7dd2ab68dc081b")}
			>
				<Github class={navIconClass(false)} strokeWidth={1.85} />
				{#if expanded}<span class="min-w-0 flex-1 truncate text-left">GitHub</span><ExternalLink aria-hidden="true" class="h-3.5 w-3.5 shrink-0 text-fg-subtle" />{/if}
			</button>
		</div>

		<button
			type="button"
			title={`${uiText("ui.93e27c44e7cbee87")}${accountStatus.label})`}
			class="mt-2 flex cursor-pointer items-center text-left transition-[background-color,border-color] duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 {expanded ? 'h-[52px] w-full justify-start gap-2.5 rounded-[11px] border border-fg/[0.06] bg-fg/[0.04] px-2 hover:bg-fg/[0.07]' : 'h-11 w-11 justify-center rounded-[11px] border border-fg/[0.06] bg-fg/[0.04] hover:bg-fg/[0.07]'}"
			onclick={() => (appState.showProfileModal = true)}
		>
			<div class="relative shrink-0 {expanded ? 'h-9 w-9' : 'h-[38px] w-[38px]'}">
				<div class="h-full w-full overflow-hidden rounded-[9px] border border-border bg-surface-card">
					<img
						loading="lazy"
						decoding="async"
						src={friendsState.ownProfile?.portrait || activeSkinStore.current.avatarUrl || account.value?.avatarUrl || (account.value ? "https://mc-heads.net/avatar/" + (account.value.username || account.value.uuid) + "/100" : "/logo.png")}
						alt={uiText("ui.ca8e826d9c2ec401")}
						class="h-full w-full object-cover"
						onerror={(e) => {
							const img = e.currentTarget as HTMLImageElement;
							const fallback = account.value?.username ? `https://mc-heads.net/avatar/${account.value.username}/100` : "/logo.png";
							if (img.src !== fallback) img.src = fallback;
							else img.src = "/logo.png";
						}}
					/>
				</div>
				<span
					class="absolute -bottom-0.5 -right-0.5 h-2.5 w-2.5 rounded-full border-2 border-[rgb(var(--surface-sidebar))] {friendsState.connected ? 'bg-success' : friendsState.error || friendsState.busy ? 'bg-warning' : 'bg-fg-subtle'}"
					title={uiText(`socialPresence.${friendsState.connectionStatus}`)}
				></span>
			</div>

			{#if expanded}
				<div class="min-w-0 flex-1 text-left">
					<div class="truncate text-[13px] font-semibold leading-tight text-fg">
						{friendsState.ownProfile?.displayName || account.value?.username || uiText("ui.bab0dd5d766ccc9a")}
					</div>
					<div class="mt-0.5 truncate text-[11px] font-medium text-fg-muted">
						{isOwner ? uiText("ownerTools.badge") : accountStatus.label}
					</div>
				</div>
				<ChevronRight aria-hidden="true" class="h-4 w-4 shrink-0 text-fg-subtle" />
			{/if}
		</button>
	</div>
</aside>
