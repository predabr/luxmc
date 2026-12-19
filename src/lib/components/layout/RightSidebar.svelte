<script lang="ts">
import { translateUi as uiText, currentUiLocale } from "$lib/i18n/useTranslation.svelte";
    import AccountBadges from "$lib/components/ui/AccountBadges.svelte";
    import { friendDisplayName } from '$lib/api/social';
    import { button as launcherButton } from "$lib/components/ui/button";
	import { 
		Users, 
		UserPlus, 
		Play, 
		Loader2, 
		Trash2, 
		ExternalLink, 
		LogOut,
		Search,
		ChevronDown,
		ChevronUp,
		Mail,
		UserCheck,
		Sliders,
		Check,
		X,
		PhoneCall,
		Gamepad2,
		Circle,
		MailOpen
	} from "lucide-svelte";
	import { onMount } from "svelte";
    import { newsState } from "$lib/stores/news.svelte";
    onMount(() => { void newsState.load(); });
	import { toast } from "$lib/stores/toasts.svelte";
	import { settings } from "$lib/stores/settings.svelte";
	import { profiles } from "$lib/stores/profiles.svelte";
	import { account } from "$lib/stores/account.svelte";
	import { activeSkinStore } from "$lib/stores/skin.svelte";
	import MicrosoftLogo from "$lib/components/ui/MicrosoftLogo.svelte";
	import Modal from "$lib/components/ui/Modal.svelte";
	import { launchGame } from "$lib/api";
	import { openUrl } from "@tauri-apps/plugin-opener";

	let friendSearchQuery = $state("");
	let showAccountMenu = $state(false);

	let onlineExpanded = $state(true);
	let offlineExpanded = $state(false);
	let pendingExpanded = $state(false);

	import MinecraftAvatar from "$lib/components/ui/MinecraftAvatar.svelte";
	import { resolveRole } from "$lib/utils/owner";
	import { friendsState } from "$lib/stores/friends.svelte";
	import { voiceChat } from "$lib/stores/voiceChat.svelte";
	import { publicProfile } from "$lib/stores/publicProfile.svelte";
    import type { Friend } from "$lib/api/social";
	import { goto } from "$app/navigation";
	import { luxAccountLogout } from "$lib/api/luxAccount";
	import { joinWorld } from "$lib/utils/directJoin";
	const friends = $derived(friendsState.list);
	let showPendingDropdown = $state(false);
	let pendingRemoval = $state<Friend | null>(null);
	let collapsed = $state(false);
	onMount(() => { collapsed = window.innerWidth < 1200; });

	function addFriend() { void goto("/friends?tab=add"); }
	async function removeFriend(id: string, _name: string) {
		try { await friendsState.action("remove", id); } catch (error) { toast(String(error), "error"); }
	}
	async function acceptFriend(friend: Friend) {
		try { await friendsState.action("accept", friend.id); } catch (error) { toast(String(error), "error"); }
	}
	function declineFriend(friend: Friend) { return removeFriend(friend.id, friend.username); }
	async function joinFriend(friend: Friend) {
		const target = friend.serverIp?.includes(":") ? friend.serverIp : `${friend.serverIp}:${friend.serverPort || 25565}`;
		try { await joinWorld(target, friend); } catch (error) { toast(String(error), "error"); }
	}
	function getFriendGameName(friend: Friend): string {
		const activity = friend.activity?.trim();
		if (activity) return activity;
		if (friend.mcVersion) {
			return friend.loader ? `${friend.loader} ${friend.mcVersion}` : `Minecraft ${friend.mcVersion}`;
		}
		return "";
	}
	function isFriendPlaying(friend: Friend): boolean {
		return friend.status === "in_game" || Boolean(friend.activity?.trim());
	}
	function playWithFriend(friend: Friend, event?: Event) {
		event?.stopPropagation();
		const gameName = getFriendGameName(friend);
		const friendName = friend.displayName?.trim() || friend.username;
		const needle = gameName.toLowerCase();

		const match = needle
			? (profiles.list.find((p) => {
				const pName = p.name.trim().toLowerCase();
				return pName === needle || pName.includes(needle) || (pName.length >= 3 && needle.includes(pName));
			}) ??
				(friend.mcVersion
					? profiles.list.find(
						(p) =>
							p.mcVersion === friend.mcVersion &&
							(!friend.loader || p.loader.toLowerCase() === friend.loader.toLowerCase())
					)
					: undefined))
			: (profiles.active ?? profiles.list[0]);

		if (match) {
			profiles.activeId = match.id;
			toast(uiText("rightSidebar.launchingWithFriend", { instance: match.name, friend: friendName }), "info");
			void goto(`/instances/${match.id}?autoplay=1`);
			return;
		}

		if (gameName) {
			toast(uiText("rightSidebar.searchingGameCatalog", { game: gameName }), "info");
			void goto(`/mods?q=${encodeURIComponent(gameName)}&search=${encodeURIComponent(gameName)}`);
			return;
		}

		toast(uiText("rightSidebar.searchingModpacksCatalog"), "info");
		void goto("/mods");
	}
	const filteredFriends = $derived(
		friends.filter((f) => {
			if (friendsState.me && f.id === friendsState.me.id) return false;
			if (account.value?.username && f.username.toLowerCase() === account.value.username.toLowerCase()) return false;
			return !friendSearchQuery || f.username.toLowerCase().includes(friendSearchQuery.toLowerCase());
		})
	);

	const onlineFriends = $derived(filteredFriends.filter(f => f.status === "online" || f.status === "in_game").toSorted((a, b) => Number(friendsState.favourites.includes(b.id)) - Number(friendsState.favourites.includes(a.id))));
	const offlineFriends = $derived(filteredFriends.filter(f => f.status === "offline"));
	const pendingFriends = $derived(friends.filter(f => f.status === "pending" && f.incoming));
    $effect(() => { if (pendingFriends.length) pendingExpanded = true; });

	async function handleLogout() {
		const id = account.value?.id;
		showAccountMenu = false;
		if (id?.startsWith("luxmc:")) {
			try { await luxAccountLogout(id); } catch {}
		}
		void voiceChat.leaveCall().catch(() => {});
		friendsState.disconnect();
		account.clear();
	}

	const isMicrosoft = $derived(
		Boolean(
			account.value?.minecraftToken &&
			!account.value?.id.startsWith("offline_") &&
			!account.value?.id.startsWith("offline-")
		)
	);
</script>

<aside
	style:width={collapsed ? "54px" : `${settings.value.rightSidebarWidth || 320}px`}
	style="background-color: rgb(var(--bg-elevated));"
	class="launcher-right-sidebar sticky top-0 flex h-full max-h-[calc(100dvh-3.75rem)] min-h-0 shrink-0 select-none flex-col overflow-hidden border-l border-border bg-bg-elevated transition-[width] duration-200 ease-out"
>
	<div class="flex min-h-[52px] shrink-0 items-center justify-between gap-2 border-b border-border px-3 py-2">
		<button
			type="button"
			onclick={() => collapsed = !collapsed}
			aria-label={collapsed ? uiText("rightSidebar.expandFriends") : uiText("rightSidebar.collapseFriends")}
			aria-expanded={!collapsed}
			class="flex min-w-0 cursor-pointer items-center gap-2 text-left text-fg-muted transition-colors hover:text-fg"
		>
			<Users class="h-[18px] w-[18px] shrink-0" />
			{#if !collapsed}
				<span class="truncate text-[13px] font-semibold">{uiText("rightSidebar.friends")}</span>
				<span class="inline-flex shrink-0 items-center gap-1.5 rounded-full border border-success/30 bg-success/10 px-2 py-0.5 text-[11px] font-semibold text-success">
					<span class="h-1.5 w-1.5 rounded-full bg-success"></span>
					{onlineFriends.length}
				</span>
			{/if}
		</button>
		{#if !collapsed}
			<div class="flex shrink-0 items-center gap-1">
				<button
					type="button"
					onclick={addFriend}
					class={launcherButton({ variant: "ghost", size: "icon" })}
					title={uiText("rightSidebar.addFriend")}
					aria-label={uiText("rightSidebar.addFriend")}
				>
					<UserPlus class="h-[18px] w-[18px]" />
				</button>
				<div class="relative">
					<button
						type="button"
						onclick={() => showPendingDropdown = !showPendingDropdown}
						class={launcherButton({ variant: showPendingDropdown ? "primary" : "ghost", size: "icon" })}
						title={uiText("rightSidebar.friendRequests")}
						aria-label={uiText("rightSidebar.friendRequests")}
						aria-expanded={showPendingDropdown}
					>
						<Mail class="h-[18px] w-[18px]" />
					</button>
					{#if pendingFriends.length > 0}
						<span class="pointer-events-none absolute -right-1 -top-1 grid h-4 min-w-4 place-items-center rounded-full bg-brand-500 px-1 text-[9px] font-bold text-brand-foreground">
							{pendingFriends.length}
						</span>
					{/if}
					{#if showPendingDropdown}
						<div data-solid-popover class="rail-pop absolute right-0 top-full z-50 mt-2 w-72 space-y-2 rounded-xl border border-border bg-bg-elevated p-3 shadow-elevated" style="background-color: rgb(var(--bg-elevated));">
							<div class="flex items-center justify-between border-b border-border pb-2">
								<span class="text-[13px] font-semibold text-fg">{uiText("rightSidebar.requestsCount", { count: pendingFriends.length })}</span>
								<button type="button" onclick={() => showPendingDropdown = false} class={launcherButton({ variant: "ghost", size: "icon" })}>
									<X class="h-3.5 w-3.5" />
								</button>
							</div>
							{#if pendingFriends.length === 0}
								<p class="py-3 text-center text-xs text-fg-muted">{uiText("rightSidebar.noPendingRequests")}</p>
							{:else}
								<div class="max-h-48 space-y-1 overflow-y-auto custom-scrollbar pr-0.5">
									{#each pendingFriends as friend (friend.id)}
										<div class="rail-lift flex items-center justify-between gap-2 rounded-lg border border-transparent bg-bg-subtle p-2.5 hover:border-border">
											<div class="flex min-w-0 items-center gap-2.5">
												<button type="button" class="shrink-0 rounded-md" aria-label={`${uiText('publicProfile.view')}: ${friend.username}`} onclick={() => publicProfile.show(friend)}><MinecraftAvatar onVisibility={visible => friendsState.profileVisibility(friend.id,visible)} username={friend.username} avatarUrl={friend.avatarUrl} profileStyle={friend.profileStyle} status={friend.status} activity={friend.activity} lastSeen={friend.lastSeen} class="h-9 w-9" /></button>
												<span class="min-w-0"><span class="block truncate text-[13px] font-semibold text-fg">{friendDisplayName(friend)}</span><span class="block truncate text-[11px] text-fg-muted">{uiText("rightSidebar.pendingRequest")}</span></span>
											</div>
											<div class="flex shrink-0 items-center gap-1">
												<button type="button" onclick={() => acceptFriend(friend)} class={launcherButton({ variant: "primary", size: "icon" })} title={uiText("rightSidebar.acceptInvite")} aria-label={uiText("rightSidebar.acceptInvite")}><Check class="h-3.5 w-3.5" /></button>
												<button type="button" onclick={() => declineFriend(friend)} class={launcherButton({ variant: "danger", size: "icon" })} title={uiText("rightSidebar.declineInvite")} aria-label={uiText("rightSidebar.declineInvite")}><X class="h-3.5 w-3.5" /></button>
											</div>
										</div>
									{/each}
								</div>
							{/if}
						</div>
					{/if}
				</div>
			</div>
		{/if}
	</div>

	{#if !collapsed}
		{#if account.value}
			<div class="relative shrink-0 border-b border-border bg-bg-elevated">
				{#if friendsState.ownProfile?.banner}
					<img
						src={friendsState.ownProfile.banner}
						alt=""
						aria-hidden="true"
						loading="lazy"
						decoding="async"
						class="block h-28 w-full object-cover object-center"
					/>
				{:else}
					<div aria-hidden="true" class="h-16 w-full border-b border-brand-500/20 bg-brand-500/10"></div>
				{/if}

				<div class="relative bg-bg-elevated px-4 pb-4">
					<button
						type="button"
						onclick={() => showAccountMenu = !showAccountMenu}
						aria-expanded={showAccountMenu}
						class="group flex w-full cursor-pointer items-end justify-between gap-2.5 rounded-lg text-left focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70"
					>
						<div class="flex min-w-0 flex-1 items-center gap-2.5">
							<div class="relative -mt-9 h-16 w-16 shrink-0">
								<div class="h-full w-full overflow-hidden rounded-xl border-[3px] border-bg-elevated bg-bg-subtle shadow-elevated">
									<img loading="lazy" decoding="async"
										src={friendsState.ownProfile?.portrait || activeSkinStore.current.avatarUrl || account.value.avatarUrl || `https://mc-heads.net/avatar/${account.value.username}/64`}
										alt={uiText("rightSidebar.avatarAlt")}
										class="h-full w-full object-cover"
										onerror={(e) => {
											const img = e.currentTarget as HTMLImageElement;
											const fallback = account.value?.username ? `https://mc-heads.net/avatar/${account.value.username}/64` : "/grass_block.png";
											if (img.src !== fallback) img.src = fallback;
											else img.src = "/grass_block.png";
										}}
									/>
								</div>
								<span aria-hidden="true" class="absolute -bottom-0.5 -right-0.5 h-3.5 w-3.5 rounded-full border-[3px] border-bg-elevated {friendsState.connected ? 'bg-success' : 'bg-bg-elevated ring-2 ring-inset ring-fg-subtle'}"></span>
							</div>
							<div class="min-w-0 flex-1 text-left">
								<div class="flex items-center gap-1.5">
									<span class="truncate text-base font-semibold leading-tight text-fg transition-colors group-hover:text-brand-400">
										{friendsState.ownProfile?.displayName || account.value.username}
									</span>
									{#if isMicrosoft}
										<MicrosoftLogo size={10} />
									{/if}
								</div>
								<p class="mt-1 flex min-w-0 items-center gap-1.5 text-xs leading-tight text-fg-muted">
									{#if friendsState.connected}
										<span aria-hidden="true" class="h-1.5 w-1.5 shrink-0 rounded-full bg-success"></span>
										<span class="shrink-0 font-medium text-success">{uiText("rightSidebar.online")}</span>
									{:else}
										<Circle aria-hidden="true" class="h-2 w-2 shrink-0 text-fg-subtle" />
										<span class="shrink-0 font-medium">{uiText("rightSidebar.offline")}</span>
									{/if}
									<span class="truncate">· {friendsState.ownProfile?.status || `@${account.value.username}`}</span>
								</p>
							</div>
						</div>
						<span class="grid h-10 w-10 shrink-0 place-items-center rounded-lg text-fg-subtle transition-colors group-hover:bg-fg/[0.06] group-hover:text-fg">
							<ChevronDown class="h-[18px] w-[18px] transition-transform {showAccountMenu ? 'rotate-180' : ''}" />
						</span>
					</button>

					<div class="mt-3 flex flex-wrap items-center gap-1.5">
						<AccountBadges role={resolveRole(friendsState.ownProfile?.role ?? friendsState.me?.role, friendsState.ownProfile ?? friendsState.me ?? account.value)} plan={friendsState.ownProfile?.membership?.plan} tags={friendsState.ownProfile?.tags} />
					</div>

					<div class="mt-3 grid grid-cols-2 gap-2">
						<button
							type="button"
							onclick={() => publicProfile.edit()}
							disabled={!friendsState.me}
							title={uiText("rightSidebar.publicProfile")}
							class={launcherButton({ variant: "secondary", size: "lg", class: "min-w-0 px-3" })}
						>
							<Sliders class="h-4 w-4 shrink-0 text-fg-muted" />
							<span class="truncate whitespace-nowrap">{uiText("rightSidebar.publicProfile")}</span>
						</button>
						<button
							type="button"
							onclick={() => goto('/hosting')}
							title={uiText("rightSidebar.openLan")}
							class={launcherButton({ variant: "brandOutline", size: "lg", class: "min-w-0 px-3" })}
						>
							<Play class="h-4 w-4 shrink-0 fill-current" />
							<span class="truncate whitespace-nowrap">{uiText("rightSidebar.openLanShort")}</span>
						</button>
					</div>
				</div>

				{#if showAccountMenu}
					<div data-solid-popover class="rail-pop absolute left-3 right-3 top-full z-50 mt-1 space-y-0.5 rounded-xl border border-border bg-bg-elevated p-1.5 shadow-elevated" style="background-color: rgb(var(--bg-elevated));">
						<button type="button" disabled={!friendsState.me} onclick={() => { showAccountMenu = false; publicProfile.edit(); }} class={launcherButton({variant:'ghost',size:'lg',class:'w-full justify-start px-3'})}><Sliders class="h-3.5 w-3.5" />{uiText('publicProfile.edit')}</button>
						<button type="button" onclick={handleLogout} class={launcherButton({ variant: "ghostDanger", size: "lg", class: "w-full justify-start px-3" })}><LogOut class="h-3.5 w-3.5" />{uiText("rightSidebar.switchAccountSignOut")}</button>
					</div>
				{/if}
			</div>
		{/if}

	<div class="custom-scrollbar flex min-h-0 flex-1 flex-col overflow-y-auto">
		<div class="space-y-3 border-b border-border px-3 py-3">
			<div class="relative">
				<Search class="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-fg-subtle" />
				<input
					type="text"
					bind:value={friendSearchQuery}
					placeholder={uiText("rightSidebar.searchPlaceholder")}
					class="h-10 w-full rounded-lg border border-border bg-bg-subtle pl-9 pr-3 text-[13px] text-fg placeholder:text-fg-subtle outline-none transition-colors focus:border-brand-500"
				/>
			</div>

			<div class="text-xs">
				<div>
					<button
						type="button"
						onclick={() => onlineExpanded = !onlineExpanded}
						class="flex min-h-10 w-full cursor-pointer items-center justify-between rounded-lg px-2 py-2 text-xs font-semibold uppercase tracking-wide text-fg-subtle transition-colors hover:bg-fg/[0.04] hover:text-fg focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70"
					>
						<span class="inline-flex items-center gap-1.5">
							<span class="h-1.5 w-1.5 rounded-full bg-success"></span>
							<span>{uiText("rightSidebar.onlineCount", { count: onlineFriends.length })}</span>
						</span>
						<ChevronDown class="h-3.5 w-3.5 transition-transform {onlineExpanded ? 'rotate-180' : ''}" />
					</button>

					{#if onlineExpanded}
						<div class="space-y-0.5">
							{#if onlineFriends.length === 0}
								<p class="px-2 py-3 text-xs text-fg-muted">{uiText("rightSidebar.noFriendsOnline")}</p>
							{:else}
								{#each onlineFriends as friend, idx (friend.id)}
									{@const playing = isFriendPlaying(friend)}
									{@const gameLabel = getFriendGameName(friend)}
									<div class="rail-item rail-lift group flex items-center justify-between gap-2 rounded-lg border border-transparent px-2 py-2.5 hover:border-border hover:bg-fg/[0.03]" style="--rail-i:{Math.min(idx, 8)}">
										<div class="flex min-w-0 flex-1 items-center gap-2.5">
											<button type="button" class="relative h-10 w-10 shrink-0 cursor-pointer rounded-lg focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70" aria-label={`${uiText('publicProfile.view')}: ${friend.username}`} onclick={() => publicProfile.show(friend)}>
												<img loading="lazy" decoding="async" src={friend.avatarUrl || `https://mc-heads.net/avatar/${friend.username}/64`} alt={friend.username} class="h-full w-full rounded-md border border-border bg-bg-subtle object-cover" />
												<span aria-hidden="true" class="absolute -bottom-0.5 -right-0.5 h-3 w-3 border-2 border-bg-elevated {playing ? 'rotate-45 rounded-[3px] bg-brand-400' : 'rounded-full bg-success'}"></span>
											</button>
											<div class="min-w-0 flex-1">
												<button type="button" onclick={() => publicProfile.show(friend)} class="block max-w-full cursor-pointer truncate text-left text-[13px] font-semibold leading-tight text-fg transition-colors hover:text-brand-400">{friendDisplayName(friend)}</button>
												<p class="mt-1 flex min-w-0 items-center gap-1.5 text-xs leading-tight {playing ? 'font-medium text-brand-400' : 'text-success'}">
													{#if playing}<Gamepad2 aria-hidden="true" class="h-3.5 w-3.5 shrink-0" />{:else}<span aria-hidden="true" class="h-1.5 w-1.5 shrink-0 rounded-full bg-success"></span>{/if}
													<span class="truncate">{playing ? (gameLabel ? uiText("rightSidebar.playingGame", { game: gameLabel }) : uiText("rightSidebar.playing")) : uiText("rightSidebar.online")}</span>
												</p>
												{#if friend.serverIp && friend.status === "in_game"}
													<button type="button" onclick={(e) => { e.stopPropagation(); void joinFriend(friend); }} class="mt-2 inline-flex min-h-8 cursor-pointer items-center gap-1.5 rounded-lg border border-brand-500/40 bg-brand-500/10 px-3 text-xs font-semibold text-brand-400 transition-colors hover:bg-brand-500/20 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70">{uiText("rightSidebar.joinWorld")}</button>
												{/if}
											</div>
										</div>
										<div class="flex shrink-0 items-center gap-1">
											{#if playing}
												<button
													type="button"
													onclick={(e) => playWithFriend(friend, e)}
													title={gameLabel ? uiText("rightSidebar.playGameWithFriend", { game: gameLabel, friend: friendDisplayName(friend) }) : uiText("rightSidebar.playTogetherWithFriend", { friend: friendDisplayName(friend) })}
													aria-label={uiText("rightSidebar.playWithFriendAria", { friend: friendDisplayName(friend) })}
													class={launcherButton({ variant: "brandOutline", size: "icon",  })}
												>
													<Play class="h-4 w-4 shrink-0 fill-current" />
												</button>
											{/if}
											<div class="hidden items-center gap-0.5 group-hover:flex group-focus-within:flex">
												<button type="button" class={launcherButton({ variant: "ghost", size: "icon",  })} title={uiText("rightSidebar.voiceCallFriend", { name: friend.username })} aria-label={uiText("rightSidebar.voiceCallFriend", { name: friend.username })} onclick={(e) => { e.stopPropagation(); void voiceChat.inviteFriend(friend); void goto("/friends"); }}>
													<PhoneCall class="h-[18px] w-[18px]" />
												</button>
												<button type="button" class={launcherButton({ variant: "ghostDanger", size: "icon",  })} title={uiText("mods.remove")} aria-label={`${uiText("mods.remove")} ${friend.username}`} onclick={(e) => { e.stopPropagation(); pendingRemoval = friend; }}>
													<Trash2 class="h-[18px] w-[18px]" />
												</button>
											</div>
										</div>
									</div>
								{/each}
							{/if}
						</div>
					{/if}
				</div>

				<div>
					<button
						type="button"
						onclick={() => offlineExpanded = !offlineExpanded}
						class="flex min-h-10 w-full cursor-pointer items-center justify-between rounded-lg px-2 py-2 text-xs font-semibold uppercase tracking-wide text-fg-subtle transition-colors hover:bg-fg/[0.04] hover:text-fg focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70"
					>
						<span class="inline-flex items-center gap-1.5"><Circle aria-hidden="true" class="h-2.5 w-2.5" /><span>{uiText("rightSidebar.offlineCount", { count: offlineFriends.length })}</span></span>
						<ChevronDown class="h-3.5 w-3.5 transition-transform {offlineExpanded ? 'rotate-180' : ''}" />
					</button>

					{#if offlineExpanded}
						<div class="space-y-0.5">
							{#each offlineFriends as friend, idx (friend.id)}
								<div class="rail-item rail-lift group flex items-center justify-between gap-2 rounded-lg border border-transparent px-2 py-2.5 hover:border-border hover:bg-fg/[0.03]" style="--rail-i:{Math.min(idx, 8)}">
									<div class="flex min-w-0 items-center gap-2.5">
										<button type="button" class="relative h-10 w-10 shrink-0 cursor-pointer rounded-lg focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70" aria-label={`${uiText('publicProfile.view')}: ${friend.username}`} onclick={() => publicProfile.show(friend)}>
											<img loading="lazy" decoding="async" src={friend.avatarUrl || `https://mc-heads.net/avatar/${friend.username}/64`} alt={friend.username} class="h-full w-full rounded-md border border-border bg-bg-subtle object-cover" />
											<span aria-hidden="true" class="absolute -bottom-0.5 -right-0.5 h-3 w-3 rounded-full border-2 border-bg-elevated bg-bg-elevated ring-2 ring-inset ring-fg-subtle"></span>
										</button>
										<div class="min-w-0">
											<button type="button" onclick={() => publicProfile.show(friend)} class="block max-w-full cursor-pointer truncate text-left text-[13px] font-medium text-fg">{friendDisplayName(friend)}</button>
											<p class="mt-1 flex items-center gap-1.5 text-xs text-fg-muted"><Circle aria-hidden="true" class="h-2 w-2 shrink-0" /><span>{uiText("rightSidebar.offline")}</span></p>
										</div>
									</div>
									<button type="button" class={launcherButton({ variant: "ghostDanger", size: "icon", class: "opacity-0 group-hover:opacity-100 focus-visible:opacity-100" })} title={uiText("mods.remove")} aria-label={`${uiText("mods.remove")} ${friend.username}`} onclick={() => (pendingRemoval = friend)}>
										<Trash2 class="h-[18px] w-[18px]" />
									</button>
								</div>
							{/each}
						</div>
					{/if}
				</div>

				{#if pendingFriends.length > 0}
					<div>
						<button
							type="button"
							onclick={() => pendingExpanded = !pendingExpanded}
							class="flex min-h-10 w-full cursor-pointer items-center justify-between rounded-lg px-2 py-2 text-xs font-semibold uppercase tracking-wide text-fg-subtle transition-colors hover:bg-fg/[0.04] hover:text-fg focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70"
						>
							<span class="inline-flex items-center gap-1.5"><MailOpen aria-hidden="true" class="h-3.5 w-3.5 text-brand-400" /><span>{uiText("rightSidebar.requestsHeader", { count: pendingFriends.length })}</span></span>
							<ChevronDown class="h-3.5 w-3.5 transition-transform {pendingExpanded ? 'rotate-180' : ''}" />
						</button>
						{#if pendingExpanded}
							<div class="space-y-0.5">
								{#each pendingFriends as friend, idx (friend.id)}
									<div class="rail-item rail-lift flex items-center justify-between gap-2 rounded-lg border border-transparent px-2 py-2.5 hover:border-border hover:bg-fg/[0.03]" style="--rail-i:{Math.min(idx, 8)}">
										<div class="flex min-w-0 items-center gap-2">
											<button type="button" class="shrink-0 rounded-md" aria-label={`${uiText('publicProfile.view')}: ${friend.username}`} onclick={() => publicProfile.show(friend)}>
												<MinecraftAvatar onVisibility={visible => friendsState.profileVisibility(friend.id,visible)} username={friend.username} avatarUrl={friend.avatarUrl} profileStyle={friend.profileStyle} status={friend.status} activity={friend.activity} lastSeen={friend.lastSeen} class="h-10 w-10" />
											</button>
											<span class="min-w-0"><span class="block truncate text-[13px] font-semibold text-fg">{friendDisplayName(friend)}</span><span class="block truncate text-xs text-fg-muted">{uiText("rightSidebar.pendingRequest")}</span></span>
										</div>
										<div class="flex shrink-0 items-center gap-1">
											<button type="button" onclick={() => acceptFriend(friend)} class={launcherButton({ variant: "primary", size: "icon" })} title={uiText("rightSidebar.acceptInvite")} aria-label={uiText("rightSidebar.acceptInvite")}><Check class="h-[18px] w-[18px]" /></button>
											<button type="button" onclick={() => declineFriend(friend)} class={launcherButton({ variant: "danger", size: "icon" })} title={uiText("rightSidebar.declineInvite")} aria-label={uiText("rightSidebar.declineInvite")}><X class="h-[18px] w-[18px]" /></button>
										</div>
									</div>
								{/each}
							</div>
						{/if}
					</div>
				{/if}
			</div>
		</div>

		<div class="flex min-h-0 flex-1 flex-col gap-3 border-t border-border px-3 py-4">
			<div class="flex shrink-0 items-center justify-between px-0.5">
				<span class="text-[13px] font-semibold text-fg">{uiText("rightSidebar.newsTitle")}</span>
				<a href="/news" class="-mr-2 inline-flex min-h-9 items-center gap-1 rounded-lg px-2 text-xs font-semibold text-fg-muted transition-colors hover:bg-fg/[0.05] hover:text-brand-400 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70">
					<span>{uiText("rightSidebar.viewAll")}</span>
					<ExternalLink class="h-3 w-3" />
				</a>
			</div>

			<div class="space-y-1 pb-2">
				{#if newsState.items.length === 0}
					<p class="px-2 py-3 text-xs leading-relaxed text-fg-muted">{uiText("news.noFeedsError")}</p>
				{/if}
				{#each newsState.items.slice(0, 10) as item, idx (item.id)}
					{#if idx === 0}
						<a href="/news" class="rail-item rail-lift group block overflow-hidden rounded-xl border border-border bg-bg hover:border-brand-500/40" style="--rail-i:0">
							<div class="relative h-36 w-full overflow-hidden border-b border-border bg-bg-subtle">
								<img loading="lazy" decoding="async" src={item.image} alt={item.title} class="rail-news-img h-full w-full object-cover" />
								<span class="absolute right-2 top-2 rounded-full bg-bg-overlay/85 px-2 py-0.5 font-mono text-[10px] font-medium text-fg">
									{new Date(`${item.date}T12:00:00Z`).toLocaleDateString(currentUiLocale(), { timeZone: "UTC" })}
								</span>
							</div>
							<div class="space-y-1.5 px-3.5 pb-3.5 pt-3">
								<p class="line-clamp-2 text-sm font-semibold leading-snug text-fg transition-colors group-hover:text-brand-400">{item.title}</p>
								<p class="line-clamp-2 text-xs leading-relaxed text-fg-muted">{item.summary}</p>
							</div>
						</a>
					{:else}
						<a href="/news" class="rail-item rail-lift group flex items-center gap-3 rounded-xl border border-transparent p-2 hover:border-border hover:bg-fg/[0.03]" style="--rail-i:{Math.min(idx, 8)}">
							<div class="h-14 w-20 shrink-0 overflow-hidden rounded-lg border border-border bg-bg-subtle">
								<img loading="lazy" decoding="async" src={item.image} alt={item.title} class="rail-news-img h-full w-full object-cover" />
							</div>
							<div class="min-w-0 flex-1 space-y-0.5">
								<p class="line-clamp-2 text-[13px] font-medium leading-snug text-fg transition-colors group-hover:text-brand-400">{item.title}</p>
								<span class="block font-mono text-[10px] text-fg-subtle">
									{new Date(`${item.date}T12:00:00Z`).toLocaleDateString(currentUiLocale(), { timeZone: "UTC" })}
								</span>
							</div>
						</a>
					{/if}
				{/each}
			</div>
		</div>
	</div>
	{/if}
</aside>

<Modal isOpen={!!pendingRemoval} onClose={() => (pendingRemoval = null)} title={uiText("rightSidebar.removeFriendTitle")}>
	{#if pendingRemoval}
		<div class="space-y-4">
			<p class="text-[13px] leading-relaxed text-fg-muted">
				{uiText("rightSidebar.removeFriendConfirmBefore")}<strong class="text-fg">{pendingRemoval.username}</strong>{uiText("rightSidebar.removeFriendConfirmAfter")}
			</p>
			<div class="flex justify-end gap-2">
				<button type="button" class={launcherButton({ variant: "secondary", size: "lg" })} onclick={() => (pendingRemoval = null)}>
					{uiText("common.cancel")}
				</button>
				<button
					type="button"
					class={launcherButton({ variant: "danger", size: "lg" })}
					onclick={async () => {
						const target = pendingRemoval;
						pendingRemoval = null;
						if (target) await removeFriend(target.id, target.username);
					}}
				>
					{uiText("rightSidebar.remove")}
				</button>
			</div>
		</div>
	{/if}
</Modal>

<style>
	.rail-item {
		animation: rail-in 260ms cubic-bezier(0.16, 1, 0.3, 1) both;
		animation-delay: calc(var(--rail-i, 0) * 28ms);
	}
	@keyframes rail-in {
		from { opacity: 0; translate: 0 6px; }
		to { opacity: 1; translate: 0 0; }
	}
	.rail-lift {
		transition: background-color 160ms ease, border-color 160ms ease, box-shadow 200ms ease, translate 200ms cubic-bezier(0.16, 1, 0.3, 1);
	}
	.rail-lift:hover {
		translate: 0 -1px;
		box-shadow: 0 10px 24px -14px rgb(0 0 0 / 0.55);
	}
	.rail-news-img { transition: transform 320ms cubic-bezier(0.16, 1, 0.3, 1); }
	:global(.group:hover) .rail-news-img { transform: scale(1.04); }
	.rail-pop { animation: rail-in 180ms cubic-bezier(0.16, 1, 0.3, 1) both; }
	:global(html.no-ui-motion) .rail-item,
	:global(html.no-anim) .rail-item,
	:global(html.no-ui-motion) .rail-pop,
	:global(html.no-anim) .rail-pop { animation: none; }
	:global(html.no-ui-motion) .rail-lift,
	:global(html.no-anim) .rail-lift,
	:global(html.no-ui-motion) .rail-news-img,
	:global(html.no-anim) .rail-news-img { transition: none; translate: none; transform: none; }
	@media (prefers-reduced-motion: reduce) {
		:global(html:not(.force-ui-motion)) .rail-item,
		:global(html:not(.force-ui-motion)) .rail-pop { animation: none; }
		:global(html:not(.force-ui-motion)) .rail-lift,
		:global(html:not(.force-ui-motion)) .rail-news-img { transition: none; translate: none; transform: none; }
	}
</style>
