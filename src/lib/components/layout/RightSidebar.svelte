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
	import { isOwnerRole, resolveRole } from "$lib/utils/owner";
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
			toast(`Abrindo ${match.name} para jogar com ${friendName}...`, "info");
			void goto(`/instances/${match.id}?autoplay=1`);
			return;
		}

		if (gameName) {
			toast(`Procurando ${gameName} no catálogo para instalar...`, "info");
			void goto(`/mods?q=${encodeURIComponent(gameName)}&search=${encodeURIComponent(gameName)}`);
			return;
		}

		toast("Procurando modpacks no catálogo para instalar...", "info");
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

<aside style:width={collapsed ? "56px" : `${settings.value.rightSidebarWidth || 308}px`} class="launcher-right-sidebar shrink-0 sticky top-0 self-start flex flex-col select-none h-[calc(100dvh-3.5rem)] min-h-0 mt-11 mb-3 mr-3 rounded-2xl border border-fg/[0.08] bg-bg-elevated/96 shadow-[0_8px_28px_rgb(0_0_0/0.26)] overflow-hidden transition-[width] duration-150 ease-[cubic-bezier(0.2,0,0,1)]">
	<!-- Header -->
	<div class="flex items-center justify-between gap-2 border-b border-fg/[0.07] px-3.5 py-2.5 shrink-0">
		<button
			type="button"
			onclick={() => collapsed = !collapsed}
			aria-label={collapsed ? uiText("ui.7a6bd25d922200a5") : uiText("ui.64ea1d5c74a216b5")}
			aria-expanded={!collapsed}
			class="flex items-center gap-2 min-w-0 cursor-pointer text-left text-fg hover:text-brand-300 transition-colors"
		>
			<Users class="h-4 w-4 text-fg-muted shrink-0" />
			{#if !collapsed}
				<span class="text-[13px] font-bold tracking-tight truncate">{uiText("nav.friends")}</span>
				<span class="inline-flex items-center gap-1 rounded-md bg-success/12 px-1.5 py-0.5 font-mono text-[10px] font-bold text-success">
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
					class="grid h-7 w-7 cursor-pointer place-items-center rounded-lg text-fg-muted transition-colors hover:bg-fg/[0.08] hover:text-fg"
					title={uiText("ui.fcaaf1906cc6c7a6")}
				>
					<UserPlus class="h-3.5 w-3.5" />
				</button>
				<div class="relative">
					<button
						type="button"
						onclick={() => showPendingDropdown = !showPendingDropdown}
						class="grid h-7 w-7 cursor-pointer place-items-center rounded-lg transition-colors {showPendingDropdown ? 'bg-brand-500 text-brand-foreground' : 'text-fg-muted hover:bg-fg/[0.08] hover:text-fg'}"
						title={uiText("ui.431a4a4d99085d78")}
					>
						<Mail class="h-3.5 w-3.5" />
					</button>
					{#if pendingFriends.length > 0}
						<span class="pointer-events-none absolute -right-1 -top-1 grid h-4 min-w-4 place-items-center rounded-full bg-brand-500 px-1 text-[9px] font-bold text-brand-foreground">
							{pendingFriends.length}
						</span>
					{/if}
					{#if showPendingDropdown}
						<div class="absolute right-0 top-full mt-2 w-64 rounded-xl border border-fg/[0.12] bg-bg-elevated p-3 shadow-[0_18px_48px_rgb(0_0_0/0.55)] z-50 space-y-2.5">
							<div class="flex items-center justify-between border-b border-fg/[0.07] pb-2">
								<span class="text-xs font-bold text-fg">{uiText("ui.e6b4ea6a9403d1d2")}{pendingFriends.length})</span>
								<button type="button" onclick={() => showPendingDropdown = false} class="grid h-6 w-6 cursor-pointer place-items-center rounded-md text-fg-muted hover:bg-fg/[0.08] hover:text-fg">
									<X class="h-3.5 w-3.5" />
								</button>
							</div>
							{#if pendingFriends.length === 0}
								<p class="py-3 text-center text-xs text-fg-muted">{uiText("ui.5d5e8132384ed1f0")}</p>
							{:else}
								<div class="max-h-48 space-y-1.5 overflow-y-auto custom-scrollbar pr-0.5">
									{#each pendingFriends as friend (friend.id)}
										<div class="flex items-center justify-between gap-2 rounded-lg bg-fg/[0.04] p-2">
											<div class="flex items-center gap-2 min-w-0">
												<button type="button" class="shrink-0 rounded-full" aria-label={`${uiText('publicProfile.view')}: ${friend.username}`} onclick={() => publicProfile.show(friend)}><MinecraftAvatar onVisibility={visible => friendsState.profileVisibility(friend.id,visible)} username={friend.username} avatarUrl={friend.avatarUrl} profileStyle={friend.profileStyle} status={friend.status} activity={friend.activity} lastSeen={friend.lastSeen} class="h-7 w-7" /></button>
												<span class="truncate text-xs font-semibold text-fg">{friendDisplayName(friend)}</span>
											</div>
											<div class="flex items-center gap-1 shrink-0">
												<button type="button" onclick={() => acceptFriend(friend)} class={launcherButton({ variant: "primary", size: "iconSm" })} title={uiText("ui.3d72d4eb181a7ae6")}><Check class="h-3.5 w-3.5" /></button>
												<button type="button" onclick={() => declineFriend(friend)} class={launcherButton({ variant: "danger", size: "iconSm" })} title={uiText("ui.0a5237265ae1a5f5")}><X class="h-3.5 w-3.5" /></button>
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
		<!-- Clean User Profile Row -->
		{#if account.value}
			<div class="relative border-b border-fg/[0.07] px-3.5 py-3 shrink-0">
				<div
					role="button"
					tabindex="0"
					onclick={() => showAccountMenu = !showAccountMenu}
					onkeydown={(e) => { if (e.key === "Enter" || e.key === " ") showAccountMenu = !showAccountMenu; }}
					class="group flex w-full cursor-pointer items-center gap-2.5 rounded-lg p-1.5 -m-1.5 transition-colors hover:bg-fg/[0.05]"
				>
					<div class="relative h-9 w-9 shrink-0">
						<div class="h-full w-full overflow-hidden rounded-xl border border-fg/[0.08] bg-bg-subtle">
							<img loading="lazy" decoding="async"
								src={friendsState.ownProfile?.portrait || activeSkinStore.current.avatarUrl || account.value.avatarUrl || `https://mc-heads.net/avatar/${account.value.username}/64`}
								alt={uiText("ui.ca8e826d9c2ec401")}
								class="h-full w-full object-cover"
								onerror={(e) => {
									const img = e.currentTarget as HTMLImageElement;
									const fallback = account.value?.username ? `https://mc-heads.net/avatar/${account.value.username}/64` : "/grass_block.png";
									if (img.src !== fallback) img.src = fallback;
									else img.src = "/grass_block.png";
								}}
							/>
						</div>
						<span class="absolute -bottom-0.5 -right-0.5 h-2.5 w-2.5 rounded-full border-2 border-bg-elevated {friendsState.connected ? 'bg-success' : 'bg-fg-subtle'}"></span>
					</div>
					<div class="min-w-0 flex-1 text-left">
						<div class="flex items-center gap-1.5">
							<span class="truncate text-[13px] font-semibold text-fg leading-tight">
								{friendsState.ownProfile?.displayName || account.value.username}
							</span>
							{#if isMicrosoft}
								<MicrosoftLogo size={10} />
							{/if}
						</div>
						<p class="truncate text-[11px] text-fg-muted mt-0.5">
							{friendsState.ownProfile?.status || `@${account.value.username}`}
						</p>
					</div>
					<ChevronDown class="h-3.5 w-3.5 shrink-0 text-fg-subtle transition-transform {showAccountMenu ? 'rotate-180' : ''}" />
				</div>

				<div class="mt-2.5 flex flex-wrap items-center gap-1">
					<AccountBadges role={resolveRole(friendsState.ownProfile?.role ?? friendsState.me?.role, friendsState.ownProfile ?? friendsState.me ?? account.value)} plan={friendsState.ownProfile?.membership?.plan} tags={friendsState.ownProfile?.tags} />
				</div>

				<div class="mt-2.5 grid grid-cols-2 gap-1.5">
					<button
						type="button"
						onclick={() => publicProfile.edit()}
						disabled={!friendsState.me}
						class="inline-flex h-7 cursor-pointer items-center justify-center gap-1.5 rounded-lg bg-fg/[0.06] px-2 text-[11px] font-semibold text-fg-muted transition-colors hover:bg-fg/[0.11] hover:text-fg disabled:opacity-45"
					>
						<Sliders class="h-3 w-3" />
						{uiText('publicProfile.title')}
					</button>
					<button
						type="button"
						onclick={() => goto('/hosting')}
						class="inline-flex h-7 cursor-pointer items-center justify-center gap-1.5 rounded-lg bg-fg/[0.06] px-2 text-[11px] font-semibold text-fg-muted transition-colors hover:bg-fg/[0.11] hover:text-fg"
					>
						<Play class="h-3 w-3 text-success" />
						{uiText('friendsDesign.openRoom')}
					</button>
				</div>

				{#if showAccountMenu}
					<div class="absolute left-3 right-3 top-full mt-1 z-50 rounded-xl border border-fg/[0.12] bg-bg-elevated p-1.5 shadow-[0_16px_42px_rgb(0_0_0/0.55)] space-y-0.5">
						{#if isOwnerRole(friendsState.ownProfile?.role ?? friendsState.me?.role, friendsState.ownProfile ?? friendsState.me ?? account.value)}
							<a href="/owner-tools" class={launcherButton({variant:'ghost',size:'sm',class:'w-full justify-start h-8'})} onclick={() => showAccountMenu = false}><Sliders class="h-3.5 w-3.5" />{uiText('ownerTools.title')}</a>
						{/if}
						<button type="button" disabled={!friendsState.me} onclick={() => { showAccountMenu = false; publicProfile.edit(); }} class={launcherButton({variant:'ghost',size:'sm',class:'w-full justify-start h-8'})}><Sliders class="h-3.5 w-3.5" />{uiText('publicProfile.edit')}</button>
						<button type="button" onclick={handleLogout} class={launcherButton({ variant: "ghostDanger", size: "sm", class: "w-full justify-start h-8" })}><LogOut class="h-3.5 w-3.5" />{uiText("ui.1655b0af148c8929")}</button>
					</div>
				{/if}
			</div>
		{/if}

		<!-- Friends Search & Lists -->
		<div class="px-3.5 py-3 space-y-2.5 shrink-0">
			<div class="relative">
				<Search class="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-fg-subtle" />
				<input
					type="text"
					bind:value={friendSearchQuery}
					placeholder={uiText("ui.d9c5db7620e00677")}
					class="h-8 w-full rounded-lg border border-fg/[0.08] bg-fg/[0.04] pl-8 pr-2.5 text-xs text-fg placeholder:text-fg-subtle outline-none transition-colors focus:border-brand-500/50 focus:bg-fg/[0.06]"
				/>
			</div>

			<div class="space-y-1 text-xs">
				<!-- Online -->
				<div>
					<button
						type="button"
						onclick={() => onlineExpanded = !onlineExpanded}
						class="flex w-full cursor-pointer items-center justify-between rounded-md px-1.5 py-1 text-[11px] font-semibold text-fg-muted transition-colors hover:text-fg"
					>
						<span class="inline-flex items-center gap-1.5">
							<span class="h-1.5 w-1.5 rounded-full bg-success"></span>
							<span>Online ({onlineFriends.length})</span>
						</span>
						<ChevronDown class="h-3.5 w-3.5 text-fg-subtle transition-transform {onlineExpanded ? 'rotate-180' : ''}" />
					</button>

					{#if onlineExpanded}
						<div class="mt-0.5 space-y-0.5">
							{#if onlineFriends.length === 0}
								<p class="px-2 py-2 text-[11px] text-fg-subtle">{uiText("ui.23b0d29e118aeccb")}</p>
							{:else}
								{#each onlineFriends as friend (friend.id)}
									{@const playing = isFriendPlaying(friend)}
									{@const gameLabel = getFriendGameName(friend)}
									<div class="group flex items-center justify-between gap-1.5 rounded-lg px-2 py-1.5 transition-colors hover:bg-fg/[0.055]">
										<div class="flex items-center gap-2.5 min-w-0 flex-1">
											<button type="button" class="relative h-8 w-8 shrink-0 cursor-pointer" aria-label={`${uiText('publicProfile.view')}: ${friend.username}`} onclick={() => publicProfile.show(friend)}>
												<img loading="lazy" decoding="async" src={friend.avatarUrl || `https://mc-heads.net/avatar/${friend.username}/64`} alt={friend.username} class="h-full w-full rounded-xl object-cover bg-bg-subtle border border-fg/[0.08]" />
												<span class="absolute -bottom-0.5 -right-0.5 h-2.5 w-2.5 rounded-full border-2 border-bg-elevated {playing ? 'bg-brand-400' : 'bg-success'}"></span>
											</button>
											<div class="min-w-0 flex-1">
												<button type="button" onclick={() => publicProfile.show(friend)} class="block max-w-full cursor-pointer truncate text-left text-xs font-semibold text-fg hover:text-brand-300">{friendDisplayName(friend)}</button>
												<p class="truncate text-[10.5px] {playing ? 'text-brand-400' : 'text-success'}">
													{playing ? (gameLabel || "Jogando") : "Online"}
												</p>
												{#if friend.serverIp && friend.status === "in_game"}
													<button type="button" onclick={(e) => { e.stopPropagation(); void joinFriend(friend); }} class="mt-1 inline-flex cursor-pointer items-center gap-1 rounded-md bg-brand-500/15 px-2 py-0.5 text-[10px] font-semibold text-brand-300 transition-colors hover:bg-brand-500/25">{uiText("ui.e551687514b0b026")}</button>
												{/if}
											</div>
										</div>
										<div class="flex items-center gap-1 shrink-0">
											{#if playing}
												<button
													type="button"
													onclick={(e) => playWithFriend(friend, e)}
													title={`Jogar ${gameLabel || "junto"} com ${friendDisplayName(friend)}`}
													aria-label={`Jogar com ${friendDisplayName(friend)}`}
													class="inline-flex h-6 cursor-pointer items-center gap-1 rounded-md border border-brand-400/30 bg-brand-500/15 px-2 text-[10.5px] font-semibold text-brand-300 transition-[background-color,border-color,color,transform] duration-150 hover:border-brand-400 hover:bg-brand-500 hover:text-brand-foreground active:scale-95"
												>
													<Play class="h-2.5 w-2.5 fill-current shrink-0" />
													<span>Jogar</span>
												</button>
											{/if}
											<div class="hidden items-center gap-0.5 group-hover:flex group-focus-within:flex">
												<button type="button" class="grid h-6 w-6 cursor-pointer place-items-center rounded-md text-success transition-colors hover:bg-success/15" title={`Chamar ${friend.username} por voz`} aria-label={`Chamar ${friend.username} por voz`} onclick={(e) => { e.stopPropagation(); void voiceChat.inviteFriend(friend); void goto("/friends"); }}>
													<PhoneCall class="h-3.5 w-3.5" />
												</button>
												<button type="button" class="grid h-6 w-6 cursor-pointer place-items-center rounded-md text-danger transition-colors hover:bg-danger/15" title={uiText("mods.remove")} aria-label={`${uiText("mods.remove")} ${friend.username}`} onclick={(e) => { e.stopPropagation(); pendingRemoval = friend; }}>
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
						class="flex w-full cursor-pointer items-center justify-between rounded-md px-1.5 py-1 text-[11px] font-semibold text-fg-muted transition-colors hover:text-fg"
					>
						<span>Offline ({offlineFriends.length})</span>
						<ChevronDown class="h-3.5 w-3.5 text-fg-subtle transition-transform {offlineExpanded ? 'rotate-180' : ''}" />
					</button>

					{#if offlineExpanded}
						<div class="mt-0.5 space-y-0.5">
							{#each offlineFriends as friend (friend.id)}
								<div class="group flex items-center justify-between gap-2 rounded-lg px-2 py-1.5 opacity-65 transition-all hover:bg-fg/[0.045] hover:opacity-100">
									<div class="flex items-center gap-2.5 min-w-0">
										<button type="button" class="relative h-8 w-8 shrink-0 cursor-pointer" aria-label={`${uiText('publicProfile.view')}: ${friend.username}`} onclick={() => publicProfile.show(friend)}>
											<img loading="lazy" decoding="async" src={friend.avatarUrl || `https://mc-heads.net/avatar/${friend.username}/64`} alt={friend.username} class="h-full w-full rounded-xl object-cover bg-bg-subtle border border-fg/[0.08]" />
											<span class="absolute -bottom-0.5 -right-0.5 h-2.5 w-2.5 rounded-full border-2 border-bg-elevated bg-fg-subtle"></span>
										</button>
										<div class="min-w-0">
											<button type="button" onclick={() => publicProfile.show(friend)} class="block max-w-full cursor-pointer truncate text-left text-xs font-medium text-fg">{friendDisplayName(friend)}</button>
											<p class="truncate text-[10px] text-fg-subtle">Offline</p>
										</div>
									</div>
									<button type="button" class="grid h-7 w-7 cursor-pointer place-items-center rounded-md text-danger opacity-0 transition-opacity hover:bg-danger/15 group-hover:opacity-100 focus-visible:opacity-100" title={uiText("mods.remove")} aria-label={`${uiText("mods.remove")} ${friend.username}`} onclick={() => (pendingRemoval = friend)}>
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
							class="flex w-full cursor-pointer items-center justify-between rounded-md px-1.5 py-1 text-[11px] font-semibold text-amber-400 transition-colors hover:text-amber-300"
						>
							<span>{uiText("ui.a014831dc18dac9d")} {pendingFriends.length}</span>
							<ChevronDown class="h-3.5 w-3.5 transition-transform {pendingExpanded ? 'rotate-180' : ''}" />
						</button>
						{#if pendingExpanded}
							<div class="mt-0.5 space-y-1">
								{#each pendingFriends as friend (friend.id)}
									<div class="flex items-center justify-between gap-2 rounded-lg bg-fg/[0.04] px-2 py-1.5">
										<div class="flex items-center gap-2 min-w-0">
											<button type="button" class="shrink-0 rounded-full" aria-label={`${uiText('publicProfile.view')}: ${friend.username}`} onclick={() => publicProfile.show(friend)}>
												<MinecraftAvatar onVisibility={visible => friendsState.profileVisibility(friend.id,visible)} username={friend.username} avatarUrl={friend.avatarUrl} profileStyle={friend.profileStyle} status={friend.status} activity={friend.activity} lastSeen={friend.lastSeen} class="h-7 w-7" />
											</button>
											<span class="truncate text-xs font-semibold text-fg">{friendDisplayName(friend)}</span>
										</div>
										<div class="flex items-center gap-1 shrink-0">
											<button type="button" onclick={() => acceptFriend(friend)} class={launcherButton({ variant: "primary", size: "iconSm" })} title={uiText("ui.3d72d4eb181a7ae6")}><Check class="h-3 w-3" /></button>
											<button type="button" onclick={() => declineFriend(friend)} class={launcherButton({ variant: "danger", size: "iconSm" })} title={uiText("ui.0a5237265ae1a5f5")}><X class="h-3 w-3" /></button>
										</div>
									</div>
								{/each}
							</div>
						{/if}
					</div>
				{/if}
			</div>
		</div>

		<!-- Clean News Section (fills remaining height) -->
		<div class="flex flex-1 flex-col min-h-0 border-t border-fg/[0.07] px-3.5 py-3 gap-2.5">
			<div class="flex items-center justify-between shrink-0">
				<span class="text-[11px] font-semibold text-fg-muted">{uiText("ui.100608abed5cd87f")}</span>
				<a href="/news" class="inline-flex items-center gap-1 text-[11px] font-semibold text-brand-400 transition-colors hover:text-brand-300">
					<span>{uiText("ui.6240cde90c92ce1c")}</span>
					<ExternalLink class="h-3 w-3" />
				</a>
			</div>

			<div class="space-y-2 pb-2">
				{#each newsState.items.slice(0, 12) as item, idx (item.id)}
					{#if idx === 0}
						<a href="/news" class="group block overflow-hidden rounded-xl border border-fg/[0.07] bg-fg/[0.03] transition-[background-color,border-color] duration-150 hover:border-fg/[0.16] hover:bg-fg/[0.06]">
							<div class="relative h-28 w-full overflow-hidden bg-bg">
								<img loading="lazy" decoding="async" src={item.image} alt={item.title} class="h-full w-full rounded-none object-cover transition-transform duration-200 group-hover:scale-[1.03]" />
								<span class="absolute right-2 top-2 rounded-md bg-bg-elevated/85 px-1.5 py-0.5 font-mono text-[9.5px] font-semibold text-fg/85">
									{new Date(`${item.date}T12:00:00Z`).toLocaleDateString(currentUiLocale(), { timeZone: "UTC" })}
								</span>
							</div>
							<div class="p-3 space-y-1">
								<p class="line-clamp-2 text-[12.5px] font-semibold leading-snug text-fg group-hover:text-brand-300 transition-colors">{item.title}</p>
								<p class="line-clamp-2 text-[11px] leading-relaxed text-fg-muted">{item.summary}</p>
							</div>
						</a>
					{:else}
						<a href="/news" class="group flex items-center gap-3 rounded-xl border border-fg/[0.06] bg-fg/[0.025] p-2 transition-[background-color,border-color,transform] duration-150 hover:border-fg/[0.15] hover:bg-fg/[0.06] hover:translate-x-[2px]">
							<div class="h-12 w-[74px] shrink-0 overflow-hidden rounded-lg bg-bg ring-1 ring-fg/[0.06]">
								<img loading="lazy" decoding="async" src={item.image} alt={item.title} class="h-full w-full rounded-none object-cover transition-transform duration-200 group-hover:scale-[1.04]" />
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

<Modal isOpen={!!pendingRemoval} onClose={() => (pendingRemoval = null)} title="Remover amigo">
	{#if pendingRemoval}
		<div class="space-y-4">
			<p class="text-xs leading-relaxed text-fg-muted">
				Tem certeza que deseja remover <strong class="text-fg">{pendingRemoval.username}</strong> da sua lista de amigos?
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
					Remover
				</button>
			</div>
		</div>
	{/if}
</Modal>
