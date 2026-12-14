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
		PhoneCall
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
	style:width={collapsed ? "54px" : `${settings.value.rightSidebarWidth || 312}px`}
	style="background-color: rgb(var(--bg-elevated));"
	class="launcher-right-sidebar shrink-0 sticky top-0 self-start flex flex-col select-none h-[calc(100dvh-3.75rem)] min-h-0 mt-3 mb-3 mr-3 rounded-[14px] border border-fg/[0.08] bg-bg-elevated shadow-[0_12px_36px_rgb(0_0_0/0.42)] overflow-hidden transition-[width] duration-150 ease-[cubic-bezier(0.2,0,0,1)]"
>
	<!-- Dock Header -->
	<div class="flex items-center justify-between gap-2 border-b border-fg/[0.07] px-3.5 py-2.5 shrink-0">
		<button
			type="button"
			onclick={() => collapsed = !collapsed}
			aria-label={collapsed ? uiText("rightSidebar.expandFriends") : uiText("rightSidebar.collapseFriends")}
			aria-expanded={!collapsed}
			class="flex items-center gap-2 min-w-0 cursor-pointer text-left text-fg hover:text-brand-300 transition-colors"
		>
			<span class="grid h-6 w-6 shrink-0 place-items-center rounded-[7px] bg-fg/[0.06] text-fg-muted">
				<Users class="h-3.5 w-3.5" />
			</span>
			{#if !collapsed}
				<span class="text-[13px] font-bold tracking-[-0.01em] truncate">{uiText("rightSidebar.friends")}</span>
				<span class="inline-flex items-center gap-1 rounded-[6px] bg-success/15 px-1.5 py-0.5 font-mono text-[10px] font-bold text-success">
					<span class="h-1.5 w-1.5 rounded-full bg-success"></span>
					{onlineFriends.length}
				</span>
			{/if}
		</button>
		{#if !collapsed}
			<div class="flex items-center gap-1 shrink-0">
				<button
					type="button"
					onclick={addFriend}
					class="grid h-7 w-7 cursor-pointer place-items-center rounded-[8px] bg-fg/[0.04] text-fg-muted transition-colors hover:bg-fg/10 hover:text-fg"
					title={uiText("rightSidebar.addFriend")}
				>
					<UserPlus class="h-3.5 w-3.5" />
				</button>
				<div class="relative">
					<button
						type="button"
						onclick={() => showPendingDropdown = !showPendingDropdown}
						class="grid h-7 w-7 cursor-pointer place-items-center rounded-[8px] transition-colors {showPendingDropdown ? 'bg-brand-500 text-brand-foreground' : 'bg-fg/[0.04] text-fg-muted hover:bg-fg/10 hover:text-fg'}"
						title={uiText("rightSidebar.friendRequests")}
					>
						<Mail class="h-3.5 w-3.5" />
					</button>
					{#if pendingFriends.length > 0}
						<span class="pointer-events-none absolute -right-1 -top-1 grid h-4 min-w-4 place-items-center rounded-full bg-brand-500 px-1 text-[9px] font-bold text-brand-foreground">
							{pendingFriends.length}
						</span>
					{/if}
					{#if showPendingDropdown}
						<div data-solid-popover class="absolute right-0 top-full mt-2 w-64 rounded-[12px] border border-fg/15 bg-bg-elevated p-3 shadow-[0_18px_48px_rgb(0_0_0/0.75)] z-50 space-y-2.5" style="background-color: rgb(var(--bg-elevated));">
							<div class="flex items-center justify-between border-b border-fg/[0.07] pb-2">
								<span class="text-xs font-bold text-fg">{uiText("rightSidebar.requestsCount", { count: pendingFriends.length })}</span>
								<button type="button" onclick={() => showPendingDropdown = false} class="grid h-6 w-6 cursor-pointer place-items-center rounded-[6px] text-fg-muted hover:bg-fg/10 hover:text-fg">
									<X class="h-3.5 w-3.5" />
								</button>
							</div>
							{#if pendingFriends.length === 0}
								<p class="py-3 text-center text-xs text-fg-muted">{uiText("rightSidebar.noPendingRequests")}</p>
							{:else}
								<div class="max-h-48 space-y-1.5 overflow-y-auto custom-scrollbar pr-0.5">
									{#each pendingFriends as friend (friend.id)}
										<div class="flex items-center justify-between gap-2 rounded-[9px] bg-bg p-2">
											<div class="flex items-center gap-2 min-w-0">
												<button type="button" class="shrink-0 rounded-[7px]" aria-label={`${uiText('publicProfile.view')}: ${friend.username}`} onclick={() => publicProfile.show(friend)}><MinecraftAvatar onVisibility={visible => friendsState.profileVisibility(friend.id,visible)} username={friend.username} avatarUrl={friend.avatarUrl} profileStyle={friend.profileStyle} status={friend.status} activity={friend.activity} lastSeen={friend.lastSeen} class="h-7 w-7" /></button>
												<span class="truncate text-xs font-semibold text-fg">{friendDisplayName(friend)}</span>
											</div>
											<div class="flex items-center gap-1 shrink-0">
												<button type="button" onclick={() => acceptFriend(friend)} class={launcherButton({ variant: "primary", size: "iconSm" })} title={uiText("rightSidebar.acceptInvite")}><Check class="h-3.5 w-3.5" /></button>
												<button type="button" onclick={() => declineFriend(friend)} class={launcherButton({ variant: "danger", size: "iconSm" })} title={uiText("rightSidebar.declineInvite")}><X class="h-3.5 w-3.5" /></button>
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
	<div class="flex flex-1 min-h-0 flex-col overflow-y-auto custom-scrollbar">
		<!-- Signature Mini-Profile Card -->
		{#if account.value}
			<div class="relative border-b border-fg/[0.07] p-3 shrink-0">
				<div class="relative isolate overflow-hidden rounded-[11px] border border-fg/[0.08] bg-bg p-3">
					<!-- Full-Bleed Card Banner -->
					{#if friendsState.ownProfile?.banner}
						<img
							src={friendsState.ownProfile.banner}
							alt=""
							aria-hidden="true"
							class="pointer-events-none absolute inset-0 -z-10 h-full w-full object-cover object-center opacity-55"
						/>
						<div class="pointer-events-none absolute inset-0 -z-10 bg-gradient-to-b from-bg/45 via-bg/75 to-bg/95"></div>
					{:else}
						<div class="pointer-events-none absolute inset-0 -z-10 bg-gradient-to-br from-brand-500/15 via-bg-subtle/40 to-bg"></div>
					{/if}

					<div class="relative z-10">
						<div
							role="button"
							tabindex="0"
							onclick={() => showAccountMenu = !showAccountMenu}
							onkeydown={(e) => { if (e.key === "Enter" || e.key === " ") showAccountMenu = !showAccountMenu; }}
							class="group flex w-full cursor-pointer items-center justify-between gap-2.5"
						>
							<div class="flex items-center gap-2.5 min-w-0 flex-1">
								<div class="relative h-10 w-10 shrink-0">
									<div class="h-full w-full overflow-hidden rounded-[9px] border-2 border-bg/80 bg-bg-subtle shadow-sm">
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
									<span class="absolute -bottom-0.5 -right-0.5 h-2.5 w-2.5 rounded-full border-2 border-bg {friendsState.connected ? 'bg-success' : 'bg-fg-subtle'}"></span>
								</div>
								<div class="min-w-0 flex-1 text-left">
									<div class="flex items-center gap-1.5">
										<span class="truncate text-[13px] font-bold tracking-[-0.01em] text-fg leading-tight group-hover:text-brand-300 transition-colors">
											{friendsState.ownProfile?.displayName || account.value.username}
										</span>
										{#if isMicrosoft}
											<MicrosoftLogo size={10} />
										{/if}
									</div>
									<p class="truncate text-[11px] text-fg-muted leading-tight mt-0.5">
										{friendsState.ownProfile?.status || `@${account.value.username}`}
									</p>
								</div>
							</div>
							<span class="grid h-6 w-6 shrink-0 place-items-center rounded-[6px] text-fg-subtle transition-colors group-hover:bg-fg/10 group-hover:text-fg">
								<ChevronDown class="h-3.5 w-3.5 transition-transform {showAccountMenu ? 'rotate-180' : ''}" />
							</span>
						</div>

						<div class="mt-2.5 flex flex-wrap items-center gap-1">
							<AccountBadges role={resolveRole(friendsState.ownProfile?.role ?? friendsState.me?.role, friendsState.ownProfile ?? friendsState.me ?? account.value)} plan={friendsState.ownProfile?.membership?.plan} tags={friendsState.ownProfile?.tags} />
						</div>

						<div class="mt-2.5 grid grid-cols-2 gap-1.5">
							<button
								type="button"
								onclick={() => publicProfile.edit()}
								disabled={!friendsState.me}
								title={uiText("rightSidebar.publicProfile")}
								class="inline-flex h-[30px] min-w-0 cursor-pointer items-center justify-center gap-1.5 rounded-[8px] bg-bg-elevated/80 px-2 text-[11px] font-semibold text-fg transition-colors hover:bg-bg-elevated disabled:opacity-45"
							>
								<Sliders class="h-3 w-3 shrink-0 text-fg-muted" />
								<span class="truncate whitespace-nowrap">{uiText("rightSidebar.publicProfile")}</span>
							</button>
							<button
								type="button"
								onclick={() => goto('/hosting')}
								title={uiText("rightSidebar.openLan")}
								class="inline-flex h-[30px] min-w-0 cursor-pointer items-center justify-center gap-1.5 rounded-[8px] border border-brand-400/30 bg-brand-500/20 px-2 text-[11px] font-semibold text-brand-300 transition-colors hover:bg-brand-500/30 hover:text-fg"
							>
								<Play class="h-2.5 w-2.5 fill-current shrink-0" />
								<span class="truncate whitespace-nowrap">{uiText("rightSidebar.openLanShort")}</span>
							</button>
						</div>
					</div>
				</div>

				{#if showAccountMenu}
					<div data-solid-popover class="absolute left-3 right-3 top-full mt-1 z-50 rounded-[11px] border border-fg/15 bg-bg-elevated p-1.5 shadow-[0_16px_42px_rgb(0_0_0/0.75)] space-y-0.5" style="background-color: rgb(var(--bg-elevated));">
						<button type="button" disabled={!friendsState.me} onclick={() => { showAccountMenu = false; publicProfile.edit(); }} class={launcherButton({variant:'ghost',size:'sm',class:'w-full justify-start h-8'})}><Sliders class="h-3.5 w-3.5" />{uiText('publicProfile.edit')}</button>
						<button type="button" onclick={handleLogout} class={launcherButton({ variant: "ghostDanger", size: "sm", class: "w-full justify-start h-8" })}><LogOut class="h-3.5 w-3.5" />{uiText("rightSidebar.switchAccountSignOut")}</button>
					</div>
				{/if}
			</div>
		{/if}

		<!-- Friends Search & Roster -->
		<div class="px-3 py-3 space-y-2.5 shrink-0">
			<div class="relative">
				<Search class="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-fg-subtle" />
				<input
					type="text"
					bind:value={friendSearchQuery}
					placeholder={uiText("rightSidebar.searchPlaceholder")}
					class="h-8 w-full rounded-[9px] border border-fg/[0.08] bg-bg pl-8 pr-2.5 text-xs text-fg placeholder:text-fg-subtle outline-none transition-colors focus:border-brand-400/60"
				/>
			</div>

			<div class="space-y-1.5 text-xs">
				<!-- Online -->
				<div>
					<button
						type="button"
						onclick={() => onlineExpanded = !onlineExpanded}
						class="flex w-full cursor-pointer items-center justify-between rounded-[7px] px-1.5 py-1 text-[11px] font-semibold text-fg-muted transition-colors hover:text-fg"
					>
						<span class="inline-flex items-center gap-1.5">
							<span class="h-1.5 w-1.5 rounded-full bg-success"></span>
							<span>{uiText("rightSidebar.onlineCount", { count: onlineFriends.length })}</span>
						</span>
						<ChevronDown class="h-3.5 w-3.5 text-fg-subtle transition-transform {onlineExpanded ? 'rotate-180' : ''}" />
					</button>

					{#if onlineExpanded}
						<div class="mt-1 space-y-1">
							{#if onlineFriends.length === 0}
								<p class="px-2 py-2 text-[11px] text-fg-subtle">{uiText("rightSidebar.noFriendsOnline")}</p>
							{:else}
								{#each onlineFriends as friend (friend.id)}
									{@const playing = isFriendPlaying(friend)}
									{@const gameLabel = getFriendGameName(friend)}
									<div class="group flex items-center justify-between gap-2 rounded-[10px] border border-transparent bg-fg/[0.025] px-2 py-1.5 transition-colors hover:border-fg/[0.08] hover:bg-fg/[0.06]">
										<div class="flex items-center gap-2.5 min-w-0 flex-1">
											<button type="button" class="relative h-8 w-8 shrink-0 cursor-pointer" aria-label={`${uiText('publicProfile.view')}: ${friend.username}`} onclick={() => publicProfile.show(friend)}>
												<img loading="lazy" decoding="async" src={friend.avatarUrl || `https://mc-heads.net/avatar/${friend.username}/64`} alt={friend.username} class="h-full w-full rounded-[8px] object-cover bg-bg-subtle border border-fg/10" />
												<span class="absolute -bottom-0.5 -right-0.5 h-2.5 w-2.5 rounded-full border-2 border-bg-elevated {playing ? 'bg-brand-400' : 'bg-success'}"></span>
											</button>
											<div class="min-w-0 flex-1">
												<button type="button" onclick={() => publicProfile.show(friend)} class="block max-w-full cursor-pointer truncate text-left text-[12px] font-semibold text-fg hover:text-brand-300 leading-tight">{friendDisplayName(friend)}</button>
												<p class="truncate text-[10.5px] leading-tight mt-0.5 {playing ? 'text-brand-400' : 'text-success'}">
													{playing ? (gameLabel ? uiText("rightSidebar.playingGame", { game: gameLabel }) : uiText("rightSidebar.playing")) : uiText("rightSidebar.online")}
												</p>
												{#if friend.serverIp && friend.status === "in_game"}
													<button type="button" onclick={(e) => { e.stopPropagation(); void joinFriend(friend); }} class="mt-1 inline-flex cursor-pointer items-center gap-1 rounded-[6px] bg-brand-500/15 px-2 py-0.5 text-[10px] font-semibold text-brand-300 transition-colors hover:bg-brand-500/25">{uiText("rightSidebar.joinWorld")}</button>
												{/if}
											</div>
										</div>
										<div class="flex items-center gap-1 shrink-0">
											{#if playing}
												<button
													type="button"
													onclick={(e) => playWithFriend(friend, e)}
													title={gameLabel ? uiText("rightSidebar.playGameWithFriend", { game: gameLabel, friend: friendDisplayName(friend) }) : uiText("rightSidebar.playTogetherWithFriend", { friend: friendDisplayName(friend) })}
													aria-label={uiText("rightSidebar.playWithFriendAria", { friend: friendDisplayName(friend) })}
													class="inline-flex h-[26px] cursor-pointer items-center gap-1 rounded-[7px] border border-brand-400/30 bg-brand-500/15 px-2 text-[10.5px] font-semibold text-brand-300 transition-colors hover:border-brand-400 hover:bg-brand-500 hover:text-brand-foreground"
												>
													<Play class="h-2.5 w-2.5 fill-current shrink-0" />
													<span>{uiText("rightSidebar.play")}</span>
												</button>
											{/if}
											<div class="hidden items-center gap-0.5 group-hover:flex group-focus-within:flex">
												<button type="button" class="grid h-6 w-6 cursor-pointer place-items-center rounded-[6px] text-success transition-colors hover:bg-success/15" title={uiText("rightSidebar.voiceCallFriend", { name: friend.username })} aria-label={uiText("rightSidebar.voiceCallFriend", { name: friend.username })} onclick={(e) => { e.stopPropagation(); void voiceChat.inviteFriend(friend); void goto("/friends"); }}>
													<PhoneCall class="h-3.5 w-3.5" />
												</button>
												<button type="button" class="grid h-6 w-6 cursor-pointer place-items-center rounded-[6px] text-danger transition-colors hover:bg-danger/15" title={uiText("mods.remove")} aria-label={`${uiText("mods.remove")} ${friend.username}`} onclick={(e) => { e.stopPropagation(); pendingRemoval = friend; }}>
													<Trash2 class="h-3.5 w-3.5" />
												</button>
											</div>
										</div>
									</div>
								{/each}
							{/if}
						</div>
					{/if}
				</div>

				<!-- Offline -->
				<div>
					<button
						type="button"
						onclick={() => offlineExpanded = !offlineExpanded}
						class="flex w-full cursor-pointer items-center justify-between rounded-[7px] px-1.5 py-1 text-[11px] font-semibold text-fg-muted transition-colors hover:text-fg"
					>
						<span>{uiText("rightSidebar.offlineCount", { count: offlineFriends.length })}</span>
						<ChevronDown class="h-3.5 w-3.5 text-fg-subtle transition-transform {offlineExpanded ? 'rotate-180' : ''}" />
					</button>

					{#if offlineExpanded}
						<div class="mt-1 space-y-0.5">
							{#each offlineFriends as friend (friend.id)}
								<div class="group flex items-center justify-between gap-2 rounded-[9px] px-2 py-1.5 opacity-65 transition-opacity hover:bg-fg/[0.05] hover:opacity-100">
									<div class="flex items-center gap-2.5 min-w-0">
										<button type="button" class="relative h-8 w-8 shrink-0 cursor-pointer" aria-label={`${uiText('publicProfile.view')}: ${friend.username}`} onclick={() => publicProfile.show(friend)}>
											<img loading="lazy" decoding="async" src={friend.avatarUrl || `https://mc-heads.net/avatar/${friend.username}/64`} alt={friend.username} class="h-full w-full rounded-[8px] object-cover bg-bg-subtle border border-fg/[0.08]" />
											<span class="absolute -bottom-0.5 -right-0.5 h-2.5 w-2.5 rounded-full border-2 border-bg-elevated bg-fg-subtle"></span>
										</button>
										<div class="min-w-0">
											<button type="button" onclick={() => publicProfile.show(friend)} class="block max-w-full cursor-pointer truncate text-left text-xs font-medium text-fg">{friendDisplayName(friend)}</button>
											<p class="truncate text-[10px] text-fg-subtle">{uiText("rightSidebar.offline")}</p>
										</div>
									</div>
									<button type="button" class="grid h-7 w-7 cursor-pointer place-items-center rounded-[7px] text-danger opacity-0 transition-opacity hover:bg-danger/15 group-hover:opacity-100 focus-visible:opacity-100" title={uiText("mods.remove")} aria-label={`${uiText("mods.remove")} ${friend.username}`} onclick={() => (pendingRemoval = friend)}>
										<Trash2 class="h-3.5 w-3.5" />
									</button>
								</div>
							{/each}
						</div>
					{/if}
				</div>

				<!-- Pending -->
				{#if pendingFriends.length > 0}
					<div>
						<button
							type="button"
							onclick={() => pendingExpanded = !pendingExpanded}
							class="flex w-full cursor-pointer items-center justify-between rounded-[7px] px-1.5 py-1 text-[11px] font-semibold text-amber-400 transition-colors hover:text-amber-300"
						>
							<span>{uiText("rightSidebar.requestsHeader", { count: pendingFriends.length })}</span>
							<ChevronDown class="h-3.5 w-3.5 transition-transform {pendingExpanded ? 'rotate-180' : ''}" />
						</button>
						{#if pendingExpanded}
							<div class="mt-1 space-y-1">
								{#each pendingFriends as friend (friend.id)}
									<div class="flex items-center justify-between gap-2 rounded-[9px] bg-bg px-2 py-1.5 border border-fg/[0.07]">
										<div class="flex items-center gap-2 min-w-0">
											<button type="button" class="shrink-0 rounded-[7px]" aria-label={`${uiText('publicProfile.view')}: ${friend.username}`} onclick={() => publicProfile.show(friend)}>
												<MinecraftAvatar onVisibility={visible => friendsState.profileVisibility(friend.id,visible)} username={friend.username} avatarUrl={friend.avatarUrl} profileStyle={friend.profileStyle} status={friend.status} activity={friend.activity} lastSeen={friend.lastSeen} class="h-7 w-7" />
											</button>
											<span class="truncate text-xs font-semibold text-fg">{friendDisplayName(friend)}</span>
										</div>
										<div class="flex items-center gap-1 shrink-0">
											<button type="button" onclick={() => acceptFriend(friend)} class={launcherButton({ variant: "primary", size: "iconSm" })} title={uiText("rightSidebar.acceptInvite")}><Check class="h-3 w-3" /></button>
											<button type="button" onclick={() => declineFriend(friend)} class={launcherButton({ variant: "danger", size: "iconSm" })} title={uiText("rightSidebar.declineInvite")}><X class="h-3 w-3" /></button>
										</div>
									</div>
								{/each}
							</div>
						{/if}
					</div>
				{/if}
			</div>
		</div>

		<!-- Editorial News & Updates Feed -->
		<div class="flex flex-1 flex-col min-h-0 border-t border-fg/[0.07] px-3 py-3 gap-2.5">
			<div class="flex items-center justify-between shrink-0 px-0.5">
				<span class="text-[12px] font-bold tracking-[-0.01em] text-fg">{uiText("rightSidebar.newsTitle")}</span>
				<a href="/news" class="inline-flex items-center gap-1 text-[11px] font-semibold text-brand-400 transition-colors hover:text-brand-300">
					<span>{uiText("rightSidebar.viewAll")}</span>
					<ExternalLink class="h-3 w-3" />
				</a>
			</div>

			<div class="space-y-2 pb-2">
				{#each newsState.items.slice(0, 10) as item, idx (item.id)}
					{#if idx === 0}
						<a href="/news" class="group block overflow-hidden rounded-[11px] border border-fg/[0.08] bg-bg transition-colors hover:border-brand-400/40">
							<div class="relative h-32 w-full overflow-hidden bg-bg-subtle">
								<img loading="lazy" decoding="async" src={item.image} alt={item.title} class="h-full w-full object-cover transition-transform duration-200 group-hover:scale-[1.03]" />
								<div class="pointer-events-none absolute inset-x-0 bottom-0 h-14 bg-gradient-to-t from-bg via-bg/50 to-transparent"></div>
								<span class="absolute right-2 top-2 rounded-[6px] bg-black/75 px-1.5 py-0.5 font-mono text-[9.5px] font-semibold text-white/90">
									{new Date(`${item.date}T12:00:00Z`).toLocaleDateString(currentUiLocale(), { timeZone: "UTC" })}
								</span>
							</div>
							<div class="px-3 pb-3 pt-1.5 space-y-1">
								<p class="line-clamp-2 text-[12.5px] font-bold leading-snug text-fg group-hover:text-brand-300 transition-colors">{item.title}</p>
								<p class="line-clamp-2 text-[11px] leading-relaxed text-fg-muted">{item.summary}</p>
							</div>
						</a>
					{:else}
						<a href="/news" class="group flex items-center gap-2.5 rounded-[10px] p-1.5 transition-colors hover:bg-fg/[0.06]">
							<div class="h-12 w-[74px] shrink-0 overflow-hidden rounded-[7px] bg-bg ring-1 ring-fg/[0.08]">
								<img loading="lazy" decoding="async" src={item.image} alt={item.title} class="h-full w-full object-cover transition-transform duration-200 group-hover:scale-[1.04]" />
							</div>
							<div class="min-w-0 flex-1 space-y-0.5">
								<p class="line-clamp-2 text-[11.5px] font-semibold leading-snug text-fg group-hover:text-brand-300 transition-colors">{item.title}</p>
								<span class="block font-mono text-[9.5px] text-fg-subtle">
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
			<p class="text-xs leading-relaxed text-fg-muted">
				{uiText("rightSidebar.removeFriendConfirmBefore")}<strong class="text-fg">{pendingRemoval.username}</strong>{uiText("rightSidebar.removeFriendConfirmAfter")}
			</p>
			<div class="flex justify-end gap-2">
				<button type="button" class={launcherButton({ variant: "secondary", size: "sm" })} onclick={() => (pendingRemoval = null)}>
					{uiText("common.cancel")}
				</button>
				<button
					type="button"
					class={launcherButton({ variant: "danger", size: "sm" })}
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
