<script lang="ts">
import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
    import LaunchCancelButton from "$lib/components/instances/LaunchCancelButton.svelte";
    import { button as launcherButton } from "$lib/components/ui/button";
    import { onMount } from "svelte";
    import { navigationMotion } from '$lib/actions/navigationMotion';
    import { PanelLeftClose, PanelLeftOpen, Users } from "lucide-svelte";
    import { toast } from "$lib/stores/toasts.svelte";
    import { openPortal } from "$lib/api/deepLinks";
	import { page } from "$app/state";
	import { goto } from "$app/navigation";
	import {
		Play,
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
	import { profiles } from "$lib/stores/profiles.svelte";
	import { activeSkinStore } from "$lib/stores/skin.svelte";
	import { useTranslation } from "$lib/i18n/useTranslation.svelte";
	import { isOwnerRole } from "$lib/utils/owner";
	import { appState } from "$lib/stores/app.svelte";
	import { getIconSrc } from "$lib/utils/icons";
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
        const media=matchMedia("(max-width: 700px)");const adapt=()=>{if(media.matches)expanded=false;};adapt();media.addEventListener("change",adapt);return()=>media.removeEventListener("change",adapt);
    });
    function toggleSidebar() { expanded = !expanded; try { localStorage.setItem("luxmc_sidebar_expanded", String(expanded)); } catch {} }

	type Item = { href: string; labelKey: string; icon: typeof import("lucide-svelte").Circle; title: string; fx: string };

	const items: Item[] = $derived([
		{ href: "/hosting/server", labelKey: "", title: "Gerenciador de servidor", icon: ServerIcon, fx: "nav-fx-server" },
		{ href: "/mods", labelKey: "nav.mods", title: uiText("home.browseMods"), icon: Compass, fx: "nav-fx-mods" },
		{ href: "/skins", labelKey: "nav.skins", title: uiText("ui.786fa4f02a1a0dfc"), icon: Shirt, fx: "nav-fx-skins" },
		{ href: "/friends", labelKey: "nav.friends", title: uiText("ui.30b21c1ed5a0967b"), icon: Users, fx: "nav-fx-friends" },
		{ href: "/instances", labelKey: "nav.instances", title: uiText("library.title"), icon: Layers, fx: "nav-fx-instances" },
	]);

	const isHomeActive = $derived(page.url.pathname === "/" && !appState.showSettingsModal);
	const settingsActive = $derived(appState.showSettingsModal || page.url.pathname.startsWith("/settings"));
	const incomingFriendCount = $derived(friendsState.list.filter((f) => f.status === "pending" && f.incoming).length);

	function getAccountStatus(acc: typeof account.value) {
		if (!acc) return { type: "none", label: uiText("ui.879b012449c1fd87"), dotColor: "bg-zinc-500" };
		if (!acc.minecraftToken || acc.id.startsWith("offline_") || acc.id.startsWith("offline-")) {
			return { type: "local", label: uiText(acc.id.startsWith('luxmc:') ? 'socialPresence.luxmcAccount' : 'socialPresence.localAccount'), dotColor: "bg-sky-400" };
		}
		return { type: "microsoft", label: uiText("ui.7142cc12e4218a5a"), dotColor: "bg-brand-500" };
	}

	const accountStatus = $derived(getAccountStatus(account.value));
</script>

<aside use:navigationMotion={page.url.pathname} class="launcher-sidebar flex h-full min-h-0 {expanded ? 'w-[236px]' : 'w-[68px]'} shrink-0 flex-col items-center py-3 bg-bg-elevated border-r border-fg/[0.07] transition-[width] duration-150 ease-[cubic-bezier(0.2,0,0,1)] z-40 relative select-none">
	
	<div class="mb-3 flex items-center {expanded ? 'w-full justify-between px-4' : 'justify-center'}">
		{#if expanded}
			<div class="flex items-center gap-2.5 min-w-0">
				<img src="/logo.png" alt="Luxmc" class="h-6 w-6 shrink-0 rounded-lg object-contain" />
				<span class="text-[13px] font-bold tracking-tight text-fg truncate">Luxmc</span>
			</div>
		{/if}
		<button
			type="button"
			class="grid h-8 w-8 shrink-0 cursor-pointer place-items-center rounded-xl text-fg-muted transition-colors hover:bg-fg/[0.08] hover:text-fg"
			aria-label={uiText(expanded ? "design.collapseMenu" : "design.expandMenu")}
			aria-expanded={expanded}
			onclick={toggleSidebar}
		>
			{#if expanded}<PanelLeftClose class="h-4 w-4" />{:else}<PanelLeftOpen class="h-4 w-4" />{/if}
		</button>
	</div>
	<div class="relative group w-full flex justify-center mb-1.5">
		<button
			type="button"
			onclick={() => { appState.closeSettings(); goto("/"); }}
			class="lux-nav-btn nav-fx-home relative h-10 {expanded ? 'w-full mx-3 gap-3 px-3 justify-start' : 'w-10 justify-center'} rounded-xl flex items-center cursor-pointer"
			class:is-active={isHomeActive}
			aria-current={isHomeActive ? "page" : undefined}
			title={t("nav.home") || uiText("nav.home")}
		>
			<Play class="lux-nav-icon h-4 w-4 fill-current ml-0.5 shrink-0" />
			{#if expanded}<span class="text-[13px] font-semibold tracking-[-0.01em]">{t("nav.home") || uiText("nav.home")}</span>{/if}
		</button>
		<div class="{expanded ? 'hidden' : ''} pointer-events-none absolute left-[70px] top-1/2 -translate-y-1/2 opacity-0 -translate-x-2 group-hover:opacity-100 group-hover:translate-x-0 transition-[opacity,transform] duration-100 z-[9999] whitespace-nowrap bg-bg-elevated text-fg text-xs font-bold px-3 py-1.5 rounded-xl border border-fg/10 shadow-2xl">
			{t("nav.home") || uiText("nav.home")}
		</div>
	</div>

	<nav class="min-h-0 overflow-y-auto custom-scrollbar flex-1 w-full flex flex-col items-center gap-1.5">
		{#each items as item}
			{@const active = !appState.showSettingsModal && (page.url.pathname.startsWith(item.href) || (item.href === "/friends" && page.url.pathname === "/hosting"))}
			<div class="relative group w-full flex justify-center">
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
                    class="lux-nav-btn {item.fx} relative h-10 {expanded ? 'w-full mx-3 gap-3 px-3 justify-start' : 'w-10 justify-center'} rounded-xl flex items-center cursor-pointer"
                    class:is-active={active}
				>
					<item.icon class="lux-nav-icon h-[18px] w-[18px] shrink-0" strokeWidth={active ? 2.15 : 1.85} />
                    {#if expanded}<span class="text-[13px] font-semibold tracking-[-0.01em]">{t(item.labelKey) || item.title}</span>{/if}
                    {#if item.href === "/downloads" && downloadActivity.active}
                        {#if expanded}
                            <span class="ml-auto rounded-md border border-brand-400/30 bg-brand-500/12 px-1.5 py-0.5 font-mono text-[9px] font-bold text-brand-300 tabular-nums">{formatSpeed(downloadActivity.speedBps)}</span>
                        {:else}
                            <span class="absolute -right-0.5 -top-0.5 h-2.5 w-2.5 rounded-full border-2 border-bg bg-brand-400 animate-pulse"></span>
                        {/if}
                    {/if}
					{#if item.href === "/friends"}
						{#if incomingFriendCount > 0}
							<span class="absolute -right-1 -top-1 grid h-4 min-w-4 place-items-center rounded-full bg-warning px-1 font-mono text-[9px] font-bold text-bg shadow-sm">
								{incomingFriendCount}
							</span>
						{:else if voiceChat.active}
							<span class="absolute -right-0.5 -top-0.5 h-2.5 w-2.5 rounded-full border-2 border-bg bg-success"></span>
						{/if}
					{/if}
				</a>

				<div class="{expanded ? 'hidden' : ''} pointer-events-none absolute left-[70px] top-1/2 -translate-y-1/2 opacity-0 -translate-x-2 group-hover:opacity-100 group-hover:translate-x-0 transition-[opacity,transform] duration-100 z-[9999] whitespace-nowrap bg-bg-elevated text-fg text-xs font-bold px-3 py-1.5 rounded-xl border border-fg/10 shadow-2xl">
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
		
		<div class="w-7 h-[1px] bg-fg/10 my-1"></div>
		
		{#if profiles.list.length > 0}
			<div class="w-full flex flex-col items-center gap-1.5 overflow-y-auto overflow-x-hidden max-h-[36vh] custom-scrollbar px-3 py-1">
				{#each profiles.list as prof (prof.id)}
					{@const active = page.url.pathname === `/instances/${prof.id}` || (page.url.pathname === "/instances" && profiles.activeId === prof.id)}
					{@const isRunningThis = appState.isGameRunning && appState.activeGameDetails?.profileId === prof.id}
					{@const iconSrc = getIconSrc(prof.icon)}
					<div class="relative group w-full flex justify-center">
						<a
							href={`/instances/${prof.id}`}
                            onpointerenter={() => void prefetchInstanceContent(prof.id)}
                            onfocus={() => void prefetchInstanceContent(prof.id)}
							onclick={(e) => {
								e.preventDefault();
								goto(`/instances/${prof.id}`);
							}}
							class="launcher-nav-link relative {expanded ? 'h-[54px] w-full px-2.5 gap-3 justify-start' : 'h-11 w-11 justify-center'} rounded-xl overflow-hidden flex items-center border transition-[background-color,border-color,transform] duration-150 ease-[cubic-bezier(0.2,0,0,1)] cursor-pointer hover:translate-x-[2px] active:scale-[0.985] {isRunningThis ? 'border-success/45 bg-success/12' : active ? 'border-brand-400/45 bg-brand-500/[0.14]' : 'border-fg/[0.07] bg-fg/[0.03] hover:bg-fg/[0.08] hover:border-brand-400/35'}"
							aria-current={active ? "page" : undefined}
							aria-label={prof.name}
						>
							<div class="relative h-10 w-10 shrink-0 rounded-xl overflow-hidden flex items-center justify-center bg-fg/[0.06] ring-1 ring-fg/[0.08] transition-transform duration-150 group-hover:scale-[1.04]">
							{#if iconSrc !== "/grass_block.png"}
								<img loading="lazy" decoding="async" src={iconSrc} alt={prof.name} class="w-full h-full object-cover" onerror={(e) => { (e.currentTarget as HTMLImageElement).src = '/grass_block.png'; }} />
							{:else}
								<img loading="eager" decoding="async" src="/grass_block.png" alt={prof.name} class="w-7 h-7 object-contain" />
							{/if}
							</div>
							{#if expanded}
								<span class="min-w-0 flex-1 text-left">
									<span class="block truncate text-[13px] font-semibold text-fg leading-tight group-hover:text-brand-300 transition-colors">{prof.name}</span>
									<span class="mt-0.5 block truncate text-[10.5px] text-fg-muted">{prof.mcVersion} · {prof.loader}</span>
								</span>
								{#if isRunningThis}
									<span class="h-2 w-2 shrink-0 rounded-full bg-success"></span>
								{:else}
									<span class="grid h-6 w-6 shrink-0 place-items-center rounded-lg bg-brand-500/15 text-brand-300 opacity-0 transition-opacity duration-150 group-hover:opacity-100">
										<Play class="h-3 w-3 fill-current ml-0.5" />
									</span>
								{/if}
							{/if}
						</a>

						<div class="{expanded ? 'hidden' : ''} pointer-events-none absolute left-[70px] top-1/2 -translate-y-1/2 opacity-0 -translate-x-2 group-hover:opacity-100 group-hover:translate-x-0 transition-[opacity,transform] duration-100 z-[9999] whitespace-nowrap bg-bg-elevated text-fg text-xs font-bold px-3 py-2 rounded-xl border border-fg/10 shadow-2xl flex flex-col gap-0.5">
							<span class="text-fg font-extrabold">{prof.name}</span>
							<span class="text-[10px] text-fg/50">{prof.mcVersion} • {prof.loader}</span>
						</div>
					</div>
				{/each}
			</div>
			<div class="w-7 h-[1px] bg-fg/[0.08] my-1"></div>
		{/if}

		<div class="relative group w-full flex justify-center mt-1">
			<a
				href="/instances?new=true"
				onclick={(e) => {
					e.preventDefault();
					goto("/instances?new=true");
				}}
				class="lux-new-instance-btn group/new relative overflow-hidden inline-flex items-center {expanded ? 'h-10 w-[calc(100%_-_1.5rem)] justify-start gap-2.5 px-2.5' : 'h-10 w-10 justify-center'} rounded-xl text-[12.5px] font-semibold"
				title={uiText("instances.newInstance")}
			>
				<span class="lux-new-instance-badge grid h-6 w-6 shrink-0 place-items-center rounded-lg">
					<Plus class="h-3.5 w-3.5 transition-transform duration-200 ease-[cubic-bezier(0.22,1,0.36,1)] group-hover/new:rotate-90" strokeWidth={2.4} />
				</span>
				{#if expanded}
					<span class="truncate flex-1 text-left tracking-[-0.01em]">{uiText("instances.newInstance")}</span>
					<ChevronRight class="h-3.5 w-3.5 shrink-0 opacity-45 -translate-x-0.5 transition-[opacity,transform] duration-200 ease-[cubic-bezier(0.22,1,0.36,1)] group-hover/new:opacity-100 group-hover/new:translate-x-0.5" strokeWidth={2.2} />
				{/if}
			</a>
			<div class="{expanded ? 'hidden' : ''} pointer-events-none absolute left-[70px] top-1/2 -translate-y-1/2 opacity-0 -translate-x-2 group-hover:opacity-100 group-hover:translate-x-0 transition-[opacity,transform] duration-100 z-[9999] whitespace-nowrap bg-bg-elevated text-fg text-xs font-bold px-3 py-1.5 rounded-xl border border-fg/10 shadow-2xl">
				{t("home.createInstance") || uiText("instances.newInstance")}
			</div>
		</div>
	</nav>

	<div class="mt-auto shrink-0 pb-1 w-full flex flex-col items-center gap-2 pt-2 border-t border-fg/10">
        <LaunchCancelButton {expanded} />
		<div class="relative group w-full flex justify-center">
			<button
				type="button"
				onclick={() => { void openPortal().catch(error => toast(String(error), "error")); }}
				class={launcherButton({ variant: "ghost", size: expanded ? "md" : "icon", class: expanded ? "w-[calc(100%_-_1.5rem)] justify-start" : "" })}
				aria-label={uiText("ui.bccbcc41cb5cb8a9")}
			>
				<Globe class="h-4 w-4" strokeWidth={1.8} />
				{#if expanded}<span class="truncate">{uiText("design.webPortal")}</span>{/if}
			</button>
			<div class="{expanded ? 'hidden' : ''} pointer-events-none absolute left-[70px] top-1/2 -translate-y-1/2 opacity-0 -translate-x-2 group-hover:opacity-100 group-hover:translate-x-0 transition-[opacity,transform] duration-100 z-[9999] whitespace-nowrap bg-bg-elevated text-fg text-xs font-bold px-3 py-1.5 rounded-xl border border-fg/10 shadow-2xl flex items-center gap-1.5">
				<span>{uiText("ui.bccbcc41cb5cb8a9")}</span>
				<span class="text-[10px] text-brand-400 font-mono">{uiText("ui.2c47c5da0bb95417")}</span>
			</div>
		</div>

		<div class="relative group w-full flex justify-center">
			<button
				type="button"
				onclick={() => openUrl("https://github.com/predabr/luxmc")}
				class={launcherButton({ variant: "ghost", size: expanded ? "md" : "icon", class: expanded ? "w-[calc(100%_-_1.5rem)] justify-start" : "" })}
				aria-label={uiText("ui.a1db67212cb86502")}
			>
				<Github class="h-4 w-4" strokeWidth={1.8} />
				{#if expanded}<span class="truncate">GitHub</span>{/if}
			</button>
			<div class="{expanded ? 'hidden' : ''} pointer-events-none absolute left-[70px] top-1/2 -translate-y-1/2 opacity-0 -translate-x-2 group-hover:opacity-100 group-hover:translate-x-0 transition-[opacity,transform] duration-100 z-[9999] whitespace-nowrap bg-bg-elevated text-fg text-xs font-bold px-3 py-1.5 rounded-xl border border-fg/10 shadow-2xl flex items-center gap-1.5">
				<span>{uiText("ui.9f7dd2ab68dc081b")}</span>
			</div>
		</div>

		<div class="relative group w-full flex justify-center">
			<button
				type="button"
				onclick={() => {
					if (appState.showSettingsModal) appState.closeSettings();
					else appState.openSettings();
				}}
				class="lux-nav-btn nav-fx-settings relative h-10 {expanded ? 'w-full mx-3 gap-3 px-3 justify-start' : 'w-10 justify-center'} rounded-xl flex items-center cursor-pointer"
				class:is-active={settingsActive}
				aria-pressed={settingsActive}
				aria-label={t("nav.settings") || uiText("ui.76b0fb6ad18939ac")}
			>
				<SettingsIcon class="lux-nav-icon h-[18px] w-[18px] shrink-0" strokeWidth={settingsActive ? 2.15 : 1.85} />
				{#if expanded}<span class="text-[13px] font-semibold tracking-[-0.01em]">{t("nav.settings") || uiText("ui.76b0fb6ad18939ac")}</span>{/if}
			</button>
			<div class="{expanded ? 'hidden' : ''} pointer-events-none absolute left-[70px] top-1/2 -translate-y-1/2 opacity-0 -translate-x-2 group-hover:opacity-100 group-hover:translate-x-0 transition-[opacity,transform] duration-100 z-[9999] whitespace-nowrap bg-bg-elevated text-fg text-xs font-bold px-3 py-1.5 rounded-xl border border-fg/10 shadow-2xl">
				{t("nav.settings") || uiText("ui.76b0fb6ad18939ac")}
			</div>
		</div>

		<div class="w-7 h-[1px] bg-fg/10 my-0.5"></div>

		<button 
			type="button" 
			title={`${uiText("ui.93e27c44e7cbee87")}${accountStatus.label})`}
			class="relative group flex cursor-pointer items-center gap-2.5 rounded-xl py-1.5 transition-colors hover:bg-fg/[0.07] {expanded ? 'w-[calc(100%_-_1.5rem)] justify-start px-2' : 'w-11 justify-center px-0'}"
			onclick={() => (appState.showProfileModal = true)}
		>
			<div class="relative h-9 w-9 shrink-0">
				<div class="h-full w-full rounded-xl overflow-hidden bg-fg/[0.05] border border-fg/[0.08] group-hover:border-fg/20 transition-colors">
					<img loading="lazy" decoding="async" 
						src={friendsState.ownProfile?.portrait || activeSkinStore.current.avatarUrl || account.value?.avatarUrl || (account.value ? "https://mc-heads.net/avatar/" + (account.value.username || account.value.uuid) + "/100" : "/logo.png")}
						alt={uiText("ui.ca8e826d9c2ec401")} 
						class="w-full h-full object-cover" 
						onerror={(e) => {
							const img = e.currentTarget as HTMLImageElement;
							const fallback = account.value?.username ? `https://mc-heads.net/avatar/${account.value.username}/100` : "/logo.png";
							if (img.src !== fallback) img.src = fallback;
							else img.src = "/logo.png";
						}}
					/>
				</div>
				<span 
					class="absolute -bottom-0.5 -right-0.5 w-2.5 h-2.5 rounded-full border-2 border-bg-elevated {friendsState.connected ? 'bg-success' : friendsState.error || friendsState.busy ? 'bg-warning' : 'bg-fg-subtle'}"
					title={uiText(`socialPresence.${friendsState.connectionStatus}`)}
				></span>
			</div>
			{#if expanded}<span class="min-w-0 text-left"><span class="block truncate text-xs font-semibold text-fg leading-tight">{friendsState.ownProfile?.displayName || account.value?.username || uiText("ui.bab0dd5d766ccc9a")}</span><span class="mt-0.5 block text-[10px] text-fg-muted">{isOwnerRole(friendsState.ownProfile?.role ?? friendsState.me?.role, friendsState.ownProfile ?? friendsState.me ?? account.value) ? uiText("ownerTools.badge") : accountStatus.label}</span></span>{/if}

			<div class="{expanded ? 'hidden' : ''} pointer-events-none absolute left-[70px] top-1/2 -translate-y-1/2 opacity-0 -translate-x-2 group-hover:opacity-100 group-hover:translate-x-0 transition-[opacity,transform] duration-100 z-[9999] whitespace-nowrap bg-bg-elevated text-fg text-xs font-bold px-3 py-1.5 rounded-xl border border-fg/10 shadow-2xl flex items-center gap-2">
				<span>{friendsState.ownProfile?.displayName || account.value?.username || uiText("ui.bab0dd5d766ccc9a")}</span>
				<span class="text-[10px] font-normal text-fg/50">({accountStatus.label})</span>
			</div>
		</button>
	</div>
</aside>

<style>
.lux-nav-btn {
  position: relative;
  border-radius: 12px;
  border: 1px solid transparent;
  background: transparent;
  color: rgb(var(--fg) / 0.62);
  transition: background-color 140ms cubic-bezier(0.2, 0, 0, 1),
              color 140ms cubic-bezier(0.2, 0, 0, 1),
              transform 110ms cubic-bezier(0.2, 0, 0, 1);
}

.lux-nav-btn:hover {
  color: rgb(var(--fg));
  background: rgb(var(--fg) / 0.065);
}

.lux-nav-btn:active {
  transform: scale(0.98);
}

.lux-nav-btn.is-active {
  color: rgb(var(--fg));
  background: rgb(var(--brand-500) / 0.16);
  font-weight: 600;
}

.lux-nav-btn.is-active:hover {
  background: rgb(var(--brand-500) / 0.22);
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
.nav-fx-downloads:hover :global(.lux-nav-icon) { transform: translateY(1.5px); }
.nav-fx-settings:hover :global(.lux-nav-icon),
.nav-fx-settings.is-active :global(.lux-nav-icon) { transform: rotate(90deg); }

.lux-new-instance-btn {
  border: 1px solid rgb(var(--brand-400) / 0.28);
  background: linear-gradient(135deg, rgb(var(--brand-500) / 0.16) 0%, rgb(var(--brand-400) / 0.08) 100%);
  color: rgb(var(--fg));
  box-shadow: inset 0 1px 0 rgb(255 255 255 / 0.08);
  transition:
    background-color 160ms cubic-bezier(0.22, 1, 0.36, 1),
    border-color 160ms cubic-bezier(0.22, 1, 0.36, 1),
    transform 140ms cubic-bezier(0.22, 1, 0.36, 1),
    color 140ms ease;
}

.lux-new-instance-btn::after {
  content: "";
  position: absolute;
  inset: 0;
  pointer-events: none;
  background: linear-gradient(110deg, transparent 22%, rgb(var(--brand-300) / 0.22) 50%, transparent 78%);
  transform: translate3d(-115%, 0, 0);
  transition: transform 420ms cubic-bezier(0.22, 1, 0.36, 1);
}

.lux-new-instance-btn:hover {
  border-color: rgb(var(--brand-400) / 0.55);
  background: linear-gradient(135deg, rgb(var(--brand-500) / 0.26) 0%, rgb(var(--brand-400) / 0.13) 100%);
  transform: translate3d(0, -1px, 0);
}

.lux-new-instance-btn:hover::after {
  transform: translate3d(115%, 0, 0);
}

.lux-new-instance-btn:active {
  transform: scale(0.972);
}

.lux-new-instance-badge {
  background: rgb(var(--brand-500) / 0.26);
  border: 1px solid rgb(var(--brand-400) / 0.35);
  color: rgb(var(--brand-200));
  transition: background-color 160ms ease, border-color 160ms ease, color 160ms ease;
}

.lux-new-instance-btn:hover .lux-new-instance-badge {
  background: rgb(var(--brand-500));
  border-color: rgb(var(--brand-300) / 0.7);
  color: rgb(var(--brand-foreground));
}

:global(html.no-anim) .lux-new-instance-btn::after,
:global(html.no-ui-motion) .lux-new-instance-btn::after {
  display: none;
}

.catalog-subnav {
  display: flex;
  flex-direction: column;
  gap: 2px;
  width: calc(100% - 1.5rem);
  margin: 2px 0 6px;
  padding-left: 26px;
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

.catalog-subnav-item:focus-visible {
  outline: 2px solid rgb(var(--brand-400));
  outline-offset: 2px;
}

@media (prefers-reduced-motion: reduce) {
  .catalog-subnav-item { transition: none; }
}
</style>
