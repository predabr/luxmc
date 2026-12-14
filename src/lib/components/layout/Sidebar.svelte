<script lang="ts">
import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import LaunchCancelButton from "$lib/components/instances/LaunchCancelButton.svelte";
	import { onMount } from "svelte";
	import { PanelLeftClose, PanelLeftOpen, Users } from "lucide-svelte";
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
		Server as ServerIcon,
		ChevronRight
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
	import { catalogTypes } from '$lib/utils/catalogTypes';
	import { catalogTypeState, setCatalogType, catalogTypeQuery } from '$lib/stores/catalogType.svelte';
	import { downloadActivity } from '$lib/stores/downloadActivity.svelte';
	import { modpackInstallation } from '$lib/stores/modpackInstallation.svelte';
	import { formatSpeed } from '$lib/utils/downloadFormat';

	let { notificationCount = 0 }: { notificationCount?: number } = $props();
	const { t } = useTranslation();
	let expanded = $state(false);

	onMount(() => {
		downloadActivity.start();
		void modpackInstallation.initialize().then(() => modpackInstallation.continueQueue()).catch(() => {});
		try { expanded = localStorage.getItem("luxmc_sidebar_expanded") === "true"; } catch {}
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

	type Item = { href: string; labelKey: string; icon: typeof import("lucide-svelte").Circle; title: string; fx: string };

	const items: Item[] = $derived([
		{ href: "/hosting/server", labelKey: "nav.serverManager", title: uiText("nav.serverManager"), icon: ServerIcon, fx: "nav-fx-server" },
		{ href: "/mods", labelKey: "nav.mods", title: uiText("home.browseMods"), icon: Compass, fx: "nav-fx-mods" },
		{ href: "/skins", labelKey: "nav.skins", title: uiText("ui.786fa4f02a1a0dfc"), icon: Shirt, fx: "nav-fx-skins" },
		{ href: "/friends", labelKey: "nav.friends", title: uiText("ui.30b21c1ed5a0967b"), icon: Users, fx: "nav-fx-friends" },
		{ href: "/instances", labelKey: "nav.instances", title: uiText("library.title"), icon: Layers, fx: "nav-fx-instances" },
	]);

	const isHomeActive = $derived(page.url.pathname === "/" && !appState.showSettingsModal);
	const settingsActive = $derived(appState.showSettingsModal || page.url.pathname.startsWith("/settings"));
	const incomingFriendCount = $derived(friendsState.list.filter((f) => f.status === "pending" && f.incoming).length);
	const isOwner = $derived(
		isOwnerRole(friendsState.ownProfile?.role ?? friendsState.me?.role, friendsState.ownProfile ?? friendsState.me ?? account.value)
	);

	function getAccountStatus(acc: typeof account.value) {
		if (!acc) return { type: "none", label: uiText("ui.879b012449c1fd87"), dotColor: "bg-zinc-500" };
		if (!acc.minecraftToken || acc.id.startsWith("offline_") || acc.id.startsWith("offline-")) {
			return { type: "local", label: uiText(acc.id.startsWith('luxmc:') ? 'socialPresence.luxmcAccount' : 'socialPresence.localAccount'), dotColor: "bg-sky-400" };
		}
		return { type: "microsoft", label: uiText("ui.7142cc12e4218a5a"), dotColor: "bg-brand-500" };
	}

	const accountStatus = $derived(getAccountStatus(account.value));

	function loaderAccent(loader?: string): string {
		const l = (loader || "").toLowerCase();
		if (l.includes("fabric")) return "text-amber-300/90 bg-amber-400/[0.1] border-amber-400/[0.18]";
		if (l.includes("forge") || l.includes("neoforge")) return "text-sky-300/90 bg-sky-400/[0.1] border-sky-400/[0.18]";
		if (l.includes("quilt")) return "text-fuchsia-300/90 bg-fuchsia-400/[0.1] border-fuchsia-400/[0.18]";
		return "text-emerald-300/90 bg-emerald-400/[0.1] border-emerald-400/[0.18]";
	}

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
	class="launcher-sidebar relative z-40 flex h-full min-h-0 shrink-0 select-none flex-col bg-[rgb(var(--bg-frame))] pb-2.5 pt-1.5 transition-[width] duration-150 ease-[cubic-bezier(0.2,0,0,1)] {expanded ? 'w-[240px]' : 'w-[64px]'}"
>
	<!-- Compact Header / Collapse Row -->
	<div class="mb-1.5 flex items-center {expanded ? 'justify-between px-3.5' : 'justify-center px-2'}">
		{#if expanded}
			<span class="text-[11px] font-semibold tracking-[-0.01em] text-fg-subtle">
				{t("nav.home") || uiText("nav.home")}
			</span>
		{/if}
		<button
			type="button"
			class="sb-icon-toggle grid h-7 w-7 shrink-0 cursor-pointer place-items-center rounded-[8px] text-fg-muted transition-[background-color,color] duration-150 hover:bg-fg/[0.08] hover:text-fg"
			aria-label={uiText(expanded ? "design.collapseMenu" : "design.expandMenu")}
			aria-expanded={expanded}
			title={uiText(expanded ? "design.collapseMenu" : "design.expandMenu")}
			onclick={toggleSidebar}
		>
			{#if expanded}<PanelLeftClose class="h-3.5 w-3.5" />{:else}<PanelLeftOpen class="h-3.5 w-3.5" />{/if}
		</button>
	</div>

	<!-- Primary Navigation -->
	<nav class="custom-scrollbar flex min-h-0 flex-1 w-full flex-col overflow-y-auto overflow-x-hidden">
		<div class="flex flex-col gap-0.5 {expanded ? 'px-2.5' : 'items-center px-2'}">
			<!-- Home -->
			<div class="group relative flex w-full justify-center">
				<button
					type="button"
					onclick={() => { appState.closeSettings(); goto("/"); }}
					class="lux-nav-btn nav-fx-home relative flex cursor-pointer items-center {expanded ? 'h-9 w-full justify-start gap-2.5 px-2.5' : 'h-10 w-10 justify-center'}"
					class:is-active={isHomeActive}
					aria-current={isHomeActive ? "page" : undefined}
					title={t("nav.home") || uiText("nav.home")}
				>
					<span class="lux-active-rail" aria-hidden="true"></span>
					<span class="lux-icon-well grid h-6 w-6 shrink-0 place-items-center rounded-[7px]">
						<Play class="lux-nav-icon ml-0.5 h-3.5 w-3.5 fill-current" />
					</span>
					{#if expanded}
						<span class="truncate text-[13px] font-medium tracking-[-0.01em]">{t("nav.home") || uiText("nav.home")}</span>
					{/if}
				</button>
				<div class="{expanded ? 'hidden' : ''} sb-tooltip">
					{t("nav.home") || uiText("nav.home")}
				</div>
			</div>

			{#each items as item}
				{@const active = !appState.showSettingsModal && (page.url.pathname.startsWith(item.href) || (item.href === "/friends" && page.url.pathname === "/hosting"))}
				<div class="group relative flex w-full justify-center">
					<a
						href={item.href}
						onpointerenter={() => preloadRoute(item.href)}
						onfocus={() => preloadRoute(item.href)}
						onpointerdown={() => preloadRoute(item.href, true)}
						onclick={(e) => {
							e.preventDefault();
							appState.closeSettings();
							goto(item.href);
						}}
						aria-label={t(item.labelKey) || item.title}
						aria-current={active ? "page" : undefined}
						class="lux-nav-btn {item.fx} relative flex cursor-pointer items-center {expanded ? 'h-9 w-full justify-start gap-2.5 px-2.5' : 'h-10 w-10 justify-center'}"
						class:is-active={active}
					>
						<span class="lux-active-rail" aria-hidden="true"></span>
						<span class="lux-icon-well grid h-6 w-6 shrink-0 place-items-center rounded-[7px]">
							<item.icon class="lux-nav-icon h-[16px] w-[16px]" strokeWidth={active ? 2.15 : 1.85} />
						</span>
						{#if expanded}
							<span class="min-w-0 flex-1 truncate text-[13px] font-medium tracking-[-0.01em]">{t(item.labelKey) || item.title}</span>
						{/if}
						{#if item.href === "/downloads" && downloadActivity.active}
							{#if expanded}
								<span class="ml-auto rounded-md border border-brand-400/30 bg-brand-500/15 px-1.5 py-0.5 font-mono text-[9px] font-bold text-brand-300 tabular-nums">{formatSpeed(downloadActivity.speedBps)}</span>
							{:else}
								<span class="absolute -right-0.5 -top-0.5 h-2.5 w-2.5 rounded-full border-2 border-[rgb(var(--bg-frame))] bg-brand-400 animate-pulse"></span>
							{/if}
						{/if}
						{#if item.href === "/friends"}
							{#if incomingFriendCount > 0}
								{#if expanded}
									<span class="ml-auto grid h-[18px] min-w-[18px] place-items-center rounded-md bg-warning/90 px-1 font-mono text-[10px] font-bold text-bg">
										{incomingFriendCount}
									</span>
								{:else}
									<span class="absolute -right-0.5 -top-0.5 grid h-4 min-w-4 place-items-center rounded-full bg-warning px-1 font-mono text-[9px] font-bold text-bg shadow-sm">
										{incomingFriendCount}
									</span>
								{/if}
							{:else if voiceChat.active}
								{#if expanded}
									<span class="ml-auto flex items-center gap-1 rounded-md bg-success/15 px-1.5 py-0.5 text-[10px] font-semibold text-success">
										<span class="h-1.5 w-1.5 rounded-full bg-success"></span>
										Live
									</span>
								{:else}
									<span class="absolute -right-0.5 -top-0.5 h-2.5 w-2.5 rounded-full border-2 border-[rgb(var(--bg-frame))] bg-success"></span>
								{/if}
							{/if}
						{/if}
					</a>

					<div class="{expanded ? 'hidden' : ''} sb-tooltip">
						{t(item.labelKey) || item.title}
					</div>
				</div>

				{#if item.href === "/mods" && expanded && page.url.pathname.startsWith("/mods")}
					<div class="catalog-subnav">
						{#each catalogTypes as type (type.id)}
							<button
								type="button"
								class="catalog-subnav-item"
								aria-current={catalogTypeState.value === type.id ? "page" : undefined}
								onclick={() => { setCatalogType(type.id); void goto(`/mods?type=${catalogTypeQuery(type.id)}`); }}
							>
								<type.icon class="h-3.5 w-3.5 shrink-0" aria-hidden="true" />
								<span>{uiText(type.labelKey)}</span>
							</button>
						{/each}
					</div>
				{/if}
			{/each}
		</div>

		<!-- Hairline Section Divider -->
		<div class="my-2.5 {expanded ? 'mx-3.5' : 'mx-auto w-7'} h-px bg-fg/[0.08]"></div>

		<!-- Instances Dock (Hero Section) -->
		{#if expanded}
			<div class="mb-1.5 flex items-center justify-between px-3.5">
				<div class="flex items-center gap-1.5">
					<span class="text-[11px] font-semibold tracking-[-0.01em] text-fg-subtle">
						{t("nav.instances") || uiText("library.title")}
					</span>
					{#if profiles.list.length > 0}
						<span class="rounded-md bg-fg/[0.06] px-1.5 py-0.5 font-mono text-[9.5px] font-semibold text-fg-muted tabular-nums">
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
					class="grid h-6 w-6 cursor-pointer place-items-center rounded-[7px] text-fg-muted transition-[background-color,color,transform] duration-150 hover:bg-brand-500/18 hover:text-brand-300 active:scale-95"
					title={uiText("instances.newInstance")}
					aria-label={uiText("instances.newInstance")}
				>
					<Plus class="h-3.5 w-3.5" strokeWidth={2.4} />
				</a>
			</div>
		{/if}

		{#if profiles.list.length > 0}
			<div class="custom-scrollbar flex max-h-[38vh] w-full flex-col gap-1 overflow-y-auto overflow-x-hidden {expanded ? 'px-2.5' : 'items-center px-2'} py-0.5">
				{#each profiles.list as prof (prof.id)}
					{@const active = page.url.pathname === `/instances/${prof.id}` || (page.url.pathname === "/instances" && profiles.activeId === prof.id)}
					{@const isRunningThis = appState.isGameRunning && appState.activeGameDetails?.profileId === prof.id}
					{@const iconSrc = getIconSrc(prof.icon)}
					<div class="group relative flex w-full justify-center">
						<a
							href={`/instances/${prof.id}`}
							onpointerenter={() => void prefetchInstanceContent(prof.id)}
							onfocus={() => void prefetchInstanceContent(prof.id)}
							onclick={(e) => {
								e.preventDefault();
								goto(`/instances/${prof.id}`);
							}}
							class="sb-instance-row relative flex cursor-pointer items-center overflow-hidden {expanded ? 'h-[48px] w-full justify-start gap-2.5 rounded-[11px] px-2' : 'h-10 w-10 justify-center rounded-[11px] p-0'}"
							class:is-active={active}
							class:is-running={isRunningThis}
							aria-current={active ? "page" : undefined}
							aria-label={prof.name}
						>
							{#if isRunningThis || active}
								<span
									class="pointer-events-none absolute left-0 top-1/2 h-5 w-[3px] -translate-y-1/2 rounded-r-full {isRunningThis ? 'bg-success' : 'bg-brand-400'}"
									aria-hidden="true"
								></span>
							{/if}

							<div class="relative shrink-0 overflow-hidden bg-bg-subtle/90 transition-transform duration-150 group-hover:scale-[1.04] {expanded ? 'h-[34px] w-[34px] rounded-[9px] ring-1 ring-fg/[0.1]' : 'h-full w-full flex items-center justify-center'}">
								{#if iconSrc !== "/grass_block.png"}
									<img
										loading="lazy"
										decoding="async"
										src={iconSrc}
										alt={prof.name}
										class="h-full w-full object-cover"
										onerror={(e) => {
											(e.currentTarget as HTMLImageElement).src = '/grass_block.png';
											(e.currentTarget as HTMLImageElement).className = 'h-6 w-6 object-contain';
										}}
									/>
								{:else}
									<div class="grid h-full w-full place-items-center">
										<img loading="eager" decoding="async" src="/grass_block.png" alt={prof.name} class="h-6 w-6 object-contain" />
									</div>
								{/if}
								{#if !expanded && isRunningThis}
									<span class="absolute bottom-0.5 right-0.5 h-2.5 w-2.5 rounded-full border-2 border-[rgb(var(--bg-frame))] bg-success"></span>
								{/if}
							</div>

							{#if expanded}
								<div class="min-w-0 flex-1 text-left">
									<div class="truncate text-[12.5px] font-semibold leading-tight text-fg transition-colors group-hover:text-brand-200">
										{prof.name}
									</div>
									<div class="mt-0.5 flex items-center gap-1.5">
										<span class="font-mono text-[10px] text-fg-muted">{prof.mcVersion}</span>
										<span class="rounded-[4px] border px-1 py-[0.5px] text-[9px] font-semibold capitalize leading-tight {loaderAccent(prof.loader)}">
											{prof.loader}
										</span>
									</div>
								</div>

								{#if isRunningThis}
									<button
										type="button"
										onclick={quickStopProfile}
										disabled={appState.isStopping}
										title={uiText("sidebarQuick.stopNow")}
										aria-label={`${uiText("sidebarQuick.stopNow")} ${prof.name}`}
										class="grid h-6 w-6 shrink-0 cursor-pointer place-items-center rounded-[7px] bg-danger/18 text-danger transition-colors hover:bg-danger/30 disabled:opacity-50"
									>
										{#if appState.isStopping}
											<Loader2 class="h-3 w-3 animate-spin" />
										{:else}
											<Square class="h-2.5 w-2.5 fill-current" />
										{/if}
									</button>
								{:else if appState.isLaunching && appState.launchingProfileId === prof.id}
									<span class="grid h-6 w-6 shrink-0 place-items-center rounded-[7px] bg-brand-500/18 text-brand-300" title={uiText("sidebarQuick.launching")}>
										<Loader2 class="h-3 w-3 animate-spin" />
									</span>
								{:else}
									<button
										type="button"
										onclick={(e) => void quickLaunchProfile(e, prof)}
										disabled={appState.isLaunching || appState.isGameRunning}
										title={uiText("sidebarQuick.playNow")}
										aria-label={`${uiText("sidebarQuick.playNow")} ${prof.name}`}
										class="grid h-6 w-6 shrink-0 cursor-pointer place-items-center rounded-[7px] bg-brand-500/18 text-brand-300 opacity-0 transition-[opacity,background-color,transform] duration-150 hover:bg-brand-500 hover:text-brand-foreground active:scale-95 group-hover:opacity-100 disabled:pointer-events-none disabled:opacity-0"
									>
										<Play class="ml-0.5 h-3 w-3 fill-current" />
									</button>
								{/if}
							{/if}
						</a>

						<div class="{expanded ? 'hidden' : ''} sb-tooltip flex flex-col gap-0.5 py-2">
							<span class="font-bold text-fg">{prof.name}</span>
							<span class="font-mono text-[10px] font-normal text-fg-muted">{prof.mcVersion} · {prof.loader}</span>
						</div>
					</div>
				{/each}
			</div>
		{/if}

		<!-- New Instance Action -->
		<div class="group relative mt-1.5 flex w-full justify-center {expanded ? 'px-2.5' : 'px-2'}">
			<a
				href="/instances?new=true"
				onclick={(e) => {
					e.preventDefault();
					goto("/instances?new=true");
				}}
				class="lux-new-instance-btn group/new relative inline-flex cursor-pointer items-center overflow-hidden rounded-[10px] text-[12px] font-semibold {expanded ? 'h-9 w-full justify-start gap-2.5 px-2.5' : 'h-10 w-10 justify-center'}"
				title={uiText("instances.newInstance")}
			>
				<span class="lux-new-instance-badge grid shrink-0 place-items-center {expanded ? 'h-5 w-5 rounded-[6px]' : 'h-full w-full'}">
					<Plus class="{expanded ? 'h-3.5 w-3.5' : 'h-4 w-4'} transition-transform duration-200 ease-[cubic-bezier(0.22,1,0.36,1)] group-hover/new:rotate-90" strokeWidth={2.4} />
				</span>
				{#if expanded}
					<span class="flex-1 truncate text-left tracking-[-0.01em]">{uiText("instances.newInstance")}</span>
					<ChevronRight class="h-3.5 w-3.5 shrink-0 -translate-x-0.5 opacity-45 transition-[opacity,transform] duration-200 group-hover/new:translate-x-0.5 group-hover/new:opacity-90" strokeWidth={2.2} />
				{/if}
			</a>
			<div class="{expanded ? 'hidden' : ''} sb-tooltip">
				{t("home.createInstance") || uiText("instances.newInstance")}
			</div>
		</div>
	</nav>

	<!-- Bottom Utility & Profile Dock -->
	<div class="mt-auto flex w-full shrink-0 flex-col gap-1.5 border-t border-fg/[0.08] pt-2 {expanded ? 'px-2.5' : 'items-center px-2'}">
		<LaunchCancelButton {expanded} />

		<!-- Settings Primary Row -->
		<div class="group relative flex w-full justify-center">
			<button
				type="button"
				onclick={() => {
					if (appState.showSettingsModal) appState.closeSettings();
					else appState.openSettings();
				}}
				class="lux-nav-btn nav-fx-settings relative flex cursor-pointer items-center {expanded ? 'h-9 w-full justify-start gap-2.5 px-2.5' : 'h-10 w-10 justify-center'}"
				class:is-active={settingsActive}
				aria-pressed={settingsActive}
				aria-label={t("nav.settings") || uiText("ui.76b0fb6ad18939ac")}
			>
				<span class="lux-active-rail" aria-hidden="true"></span>
				<span class="lux-icon-well grid h-6 w-6 shrink-0 place-items-center rounded-[7px]">
					<SettingsIcon class="lux-nav-icon h-[16px] w-[16px]" strokeWidth={settingsActive ? 2.15 : 1.85} />
				</span>
				{#if expanded}
					<span class="truncate text-[13px] font-medium tracking-[-0.01em]">{t("nav.settings") || uiText("ui.76b0fb6ad18939ac")}</span>
				{/if}
			</button>
			<div class="{expanded ? 'hidden' : ''} sb-tooltip">
				{t("nav.settings") || uiText("ui.76b0fb6ad18939ac")}
			</div>
		</div>

		<!-- Compact External Links Strip (Side-by-side when expanded, stacked icons when collapsed) -->
		<div class="flex w-full {expanded ? 'grid grid-cols-2 gap-1.5' : 'flex-col items-center gap-1'}">
			<div class="group relative flex w-full justify-center">
				<button
					type="button"
					onclick={() => { void openPortal().catch(error => toast(String(error), "error")); }}
					class="sb-util-pill flex cursor-pointer items-center justify-center gap-1.5 rounded-[9px] text-[11.5px] font-medium text-fg-muted {expanded ? 'h-8 w-full px-2' : 'h-9 w-9'}"
					aria-label={uiText("ui.bccbcc41cb5cb8a9")}
				>
					<Globe class="h-3.5 w-3.5 shrink-0" strokeWidth={1.85} />
					{#if expanded}<span class="truncate">{uiText("design.webPortal")}</span>{/if}
				</button>
				<div class="{expanded ? 'hidden' : ''} sb-tooltip flex items-center gap-1.5">
					<span>{uiText("ui.bccbcc41cb5cb8a9")}</span>
					<span class="font-mono text-[10px] text-brand-400">{uiText("ui.2c47c5da0bb95417")}</span>
				</div>
			</div>

			<div class="group relative flex w-full justify-center">
				<button
					type="button"
					onclick={() => openUrl("https://github.com/predabr/luxmc")}
					class="sb-util-pill flex cursor-pointer items-center justify-center gap-1.5 rounded-[9px] text-[11.5px] font-medium text-fg-muted {expanded ? 'h-8 w-full px-2' : 'h-9 w-9'}"
					aria-label={uiText("ui.a1db67212cb86502")}
				>
					<Github class="h-3.5 w-3.5 shrink-0" strokeWidth={1.85} />
					{#if expanded}<span class="truncate">GitHub</span>{/if}
				</button>
				<div class="{expanded ? 'hidden' : ''} sb-tooltip">
					<span>{uiText("ui.9f7dd2ab68dc081b")}</span>
				</div>
			</div>
		</div>

		<!-- Sculpted Profile Dock Card -->
		<button
			type="button"
			title={`${uiText("ui.93e27c44e7cbee87")}${accountStatus.label})`}
			class="sb-profile-dock group relative mt-0.5 flex cursor-pointer items-center {expanded ? 'w-full justify-start gap-2.5 rounded-[12px] p-2' : 'h-11 w-11 justify-center rounded-[12px] p-1'}"
			onclick={() => (appState.showProfileModal = true)}
		>
			<div class="relative h-8 w-8 shrink-0">
				<div class="h-full w-full overflow-hidden rounded-[9px] border border-fg/[0.12] bg-fg/[0.05] transition-colors group-hover:border-brand-400/40">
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
					class="absolute -bottom-0.5 -right-0.5 h-2.5 w-2.5 rounded-full border-2 border-[rgb(var(--bg-frame))] {friendsState.connected ? 'bg-success' : friendsState.error || friendsState.busy ? 'bg-warning' : 'bg-fg-subtle'}"
					title={uiText(`socialPresence.${friendsState.connectionStatus}`)}
				></span>
			</div>

			{#if expanded}
				<div class="min-w-0 flex-1 text-left">
					<div class="truncate text-[12.5px] font-semibold leading-tight text-fg">
						{friendsState.ownProfile?.displayName || account.value?.username || uiText("ui.bab0dd5d766ccc9a")}
					</div>
					<div class="mt-0.5 flex items-center gap-1.5">
						<span class="truncate text-[10px] font-medium {isOwner ? 'text-warning' : 'text-fg-muted'}">
							{isOwner ? uiText("ownerTools.badge") : accountStatus.label}
						</span>
					</div>
				</div>
				<ChevronRight class="h-3.5 w-3.5 shrink-0 text-fg-subtle transition-transform duration-150 group-hover:translate-x-0.5 group-hover:text-fg" />
			{/if}

			<div class="{expanded ? 'hidden' : ''} sb-tooltip flex items-center gap-2">
				<span>{friendsState.ownProfile?.displayName || account.value?.username || uiText("ui.bab0dd5d766ccc9a")}</span>
				<span class="text-[10px] font-normal text-fg-muted">({accountStatus.label})</span>
			</div>
		</button>
	</div>
</aside>

<style>
.lux-nav-btn {
	position: relative;
	border-radius: 10px;
	border: 1px solid transparent;
	background: transparent;
	color: rgb(var(--fg) / 0.66);
	transition:
		background-color 140ms cubic-bezier(0.2, 0, 0, 1),
		border-color 140ms cubic-bezier(0.2, 0, 0, 1),
		color 140ms cubic-bezier(0.2, 0, 0, 1),
		transform 100ms cubic-bezier(0.2, 0, 0, 1);
}

.lux-nav-btn:hover {
	color: rgb(var(--fg));
	background: rgb(var(--fg) / 0.055);
}

.lux-nav-btn:active {
	transform: scale(0.985);
}

.lux-nav-btn.is-active {
	color: rgb(var(--fg));
	background: rgb(var(--brand-500) / 0.14);
	border-color: rgb(var(--brand-400) / 0.24);
	font-weight: 600;
}

.lux-nav-btn.is-active:hover {
	background: rgb(var(--brand-500) / 0.2);
}

.lux-active-rail {
	position: absolute;
	left: 0;
	top: 50%;
	width: 3px;
	height: 0;
	border-radius: 0 999px 999px 0;
	background: rgb(var(--brand-400));
	transform: translateY(-50%);
	opacity: 0;
	transition: height 160ms cubic-bezier(0.22, 1, 0.36, 1), opacity 140ms ease;
}

.lux-nav-btn.is-active .lux-active-rail {
	height: 18px;
	opacity: 1;
}

.lux-nav-btn.is-active .lux-icon-well {
	background: rgb(var(--brand-500) / 0.18);
	color: rgb(var(--brand-300));
}

.lux-nav-btn:hover :global(.lux-nav-icon) {
	color: rgb(var(--fg));
}

.lux-nav-btn.is-active :global(.lux-nav-icon) {
	color: rgb(var(--brand-300));
}

.lux-nav-btn :global(.lux-nav-icon) {
	transition: transform 170ms cubic-bezier(0.2, 0, 0, 1), color 140ms ease;
}

.nav-fx-home:hover :global(.lux-nav-icon) { transform: translateX(1.5px); }
.nav-fx-mods:hover :global(.lux-nav-icon) { transform: rotate(35deg); }
.nav-fx-skins:hover :global(.lux-nav-icon) { transform: translateY(-1px); }
.nav-fx-friends:hover :global(.lux-nav-icon) { transform: scale(1.07); }
.nav-fx-instances:hover :global(.lux-nav-icon) { transform: translateY(-1.5px); }
.nav-fx-settings:hover :global(.lux-nav-icon),
.nav-fx-settings.is-active :global(.lux-nav-icon) { transform: rotate(90deg); }

.sb-instance-row {
	border: 1px solid transparent;
	background: rgb(var(--fg) / 0.025);
	transition:
		background-color 140ms cubic-bezier(0.2, 0, 0, 1),
		border-color 140ms cubic-bezier(0.2, 0, 0, 1),
		transform 120ms cubic-bezier(0.2, 0, 0, 1);
}

.sb-instance-row:hover {
	background: rgb(var(--fg) / 0.065);
	border-color: rgb(var(--fg) / 0.1);
}

.sb-instance-row:active {
	transform: scale(0.985);
}

.sb-instance-row.is-active {
	background: rgb(var(--brand-500) / 0.13);
	border-color: rgb(var(--brand-400) / 0.34);
}

.sb-instance-row.is-running {
	background: rgb(var(--success) / 0.12);
	border-color: rgb(var(--success) / 0.38);
}

.lux-new-instance-btn {
	border: 1px dashed rgb(var(--fg) / 0.14);
	background: rgb(var(--fg) / 0.02);
	color: rgb(var(--fg-muted));
	transition:
		background-color 150ms cubic-bezier(0.22, 1, 0.36, 1),
		border-color 150ms cubic-bezier(0.22, 1, 0.36, 1),
		transform 130ms cubic-bezier(0.22, 1, 0.36, 1),
		color 140ms ease;
}

.lux-new-instance-btn:hover {
	border-style: solid;
	border-color: rgb(var(--brand-400) / 0.5);
	background: rgb(var(--brand-500) / 0.16);
	color: rgb(var(--fg));
}

.lux-new-instance-btn:active {
	transform: scale(0.98);
}

.lux-new-instance-badge {
	color: rgb(var(--brand-300));
}

.sb-util-pill {
	border: 1px solid rgb(var(--fg) / 0.07);
	background: rgb(var(--fg) / 0.025);
	transition: background-color 140ms ease, border-color 140ms ease, color 140ms ease;
}

.sb-util-pill:hover {
	border-color: rgb(var(--fg) / 0.14);
	background: rgb(var(--fg) / 0.07);
	color: rgb(var(--fg));
}

.sb-profile-dock {
	border: 1px solid rgb(var(--fg) / 0.08);
	background: rgb(var(--fg) / 0.035);
	transition: background-color 140ms ease, border-color 140ms ease, transform 120ms ease;
}

.sb-profile-dock:hover {
	border-color: rgb(var(--brand-400) / 0.36);
	background: rgb(var(--fg) / 0.065);
}

.sb-profile-dock:active {
	transform: scale(0.985);
}

.sb-tooltip {
	pointer-events: none;
	position: absolute;
	left: 62px;
	top: 50%;
	transform: translate(-6px, -50%);
	opacity: 0;
	z-index: 9999;
	white-space: nowrap;
	border-radius: 10px;
	border: 1px solid rgb(var(--fg) / 0.12);
	background: rgb(var(--bg-elevated));
	padding: 6px 11px;
	font-size: 12px;
	font-weight: 600;
	color: rgb(var(--fg));
	box-shadow: 0 12px 28px -8px rgb(0 0 0 / 0.55);
	transition: opacity 110ms ease, transform 110ms ease;
}

.group:hover > .sb-tooltip {
	opacity: 1;
	transform: translate(0, -50%);
}

.catalog-subnav {
	display: flex;
	flex-direction: column;
	gap: 2px;
	width: 100%;
	margin: 2px 0 4px;
	padding-left: 30px;
}

.catalog-subnav-item {
	display: flex;
	align-items: center;
	gap: 8px;
	min-height: 26px;
	padding: 0 8px;
	border: 1px solid transparent;
	border-radius: 7px;
	background: transparent;
	color: rgb(var(--fg) / 0.55);
	font-size: 11.5px;
	font-weight: 600;
	text-align: left;
	cursor: pointer;
	transition: color 140ms ease, background-color 140ms ease, border-color 140ms ease;
}

.catalog-subnav-item:hover {
	color: rgb(var(--fg));
	background: rgb(var(--fg) / 0.06);
}

.catalog-subnav-item[aria-current="page"] {
	color: rgb(var(--brand-action));
	background: rgb(var(--brand-500) / 0.14);
	border-color: rgb(var(--brand-500) / 0.28);
}

.catalog-subnav-item:focus-visible,
.lux-nav-btn:focus-visible,
.sb-instance-row:focus-visible,
.sb-util-pill:focus-visible,
.sb-profile-dock:focus-visible {
	outline: 2px solid rgb(var(--brand-400));
	outline-offset: 2px;
}

@media (prefers-reduced-motion: reduce) {
	.lux-nav-btn,
	.lux-active-rail,
	.sb-instance-row,
	.lux-new-instance-btn,
	.sb-util-pill,
	.sb-profile-dock,
	.sb-tooltip,
	.catalog-subnav-item {
		transition: none;
	}
}
</style>
