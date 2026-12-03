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

<aside style:width={collapsed ? "64px" : `${settings.value.rightSidebarWidth || 320}px`} class="launcher-right-sidebar shrink-0 sticky top-0 self-start flex flex-col gap-3 select-none h-[calc(100dvh-3.25rem)] min-h-0 mt-10 mb-3 mr-3 rounded-2xl overflow-y-auto custom-scrollbar border border-fg/10 bg-bg-elevated shadow-elevated transition-[width,padding] duration-150 {collapsed ? 'w-16 px-2 py-3' : 'p-3.5'}">
	<div class="flex items-center justify-between gap-2">
		<button type="button" class="flex-1 inline-flex h-9 cursor-pointer items-center justify-between rounded-xl border border-fg/[0.08] bg-fg/[0.035] px-3 text-xs font-bold tracking-tight text-fg transition-colors hover:border-brand-400/35 hover:bg-fg/[0.06]" onclick={() => collapsed = !collapsed} aria-label={collapsed ? uiText("ui.7a6bd25d922200a5") : uiText("ui.64ea1d5c74a216b5")} aria-expanded={!collapsed}>
			<span class="inline-flex items-center gap-2">
				<Users class="h-4 w-4 text-brand-400 shrink-0" />
				{#if !collapsed}
					<span>{uiText("nav.friends")}</span>
				{/if}
			</span>
			{#if !collapsed}
				<span class="inline-flex items-center gap-1 rounded-full border border-success/30 bg-success/10 px-2 py-0.5 font-mono text-[10px] font-bold text-success">
					<span class="h-1.5 w-1.5 rounded-full bg-success"></span>
					{onlineFriends.length}
				</span>
			{/if}
		</button>
	</div>
	{#if !collapsed}

	{#if account.value}
		<div class="space-y-1.5 shrink-0 relative">
			<div
				role="button"
				tabindex="0"
				onclick={() => showAccountMenu = !showAccountMenu}
				onkeydown={(e) => { if (e.key === "Enter" || e.key === " ") showAccountMenu = !showAccountMenu; }}
				class="relative w-full overflow-hidden rounded-2xl border border-fg/[0.12] bg-bg-subtle/65 p-3 transition-colors hover:border-brand-400/40 cursor-pointer group"
			>
				{#if friendsState.ownProfile?.banner}
					<img src={friendsState.ownProfile.banner} alt="" aria-hidden="true" class="pointer-events-none absolute inset-0 h-full w-full object-cover opacity-35" />
					<div class="pointer-events-none absolute inset-0 bg-gradient-to-t from-bg-elevated via-bg-elevated/80 to-bg-elevated/45"></div>
				{:else}
					<div class="pointer-events-none absolute inset-0 bg-gradient-to-br from-brand-500/[0.12] via-transparent to-info/[0.08]"></div>
				{/if}
				<div class="relative z-10 flex items-center justify-between gap-2.5">
					<div class="flex items-center gap-2.5 min-w-0">
						<div class="relative w-11 h-11 rounded-xl overflow-hidden bg-bg-elevated border border-brand-400/35 shrink-0 shadow-sm">
							<img loading="lazy" decoding="async"
								src={friendsState.ownProfile?.portrait || activeSkinStore.current.avatarUrl || account.value.avatarUrl || `https://mc-heads.net/avatar/${account.value.username}/64`}
								alt={uiText("ui.ca8e826d9c2ec401")}
								class="w-full h-full object-cover"
								onerror={(e) => {
									const img = e.currentTarget as HTMLImageElement;
									const fallback = account.value?.username ? `https://mc-heads.net/avatar/${account.value.username}/64` : "/grass_block.png";
									if (img.src !== fallback) img.src = fallback;
									else img.src = "/grass_block.png";
								}}
							/>
							<span class="absolute bottom-0.5 right-0.5 h-2.5 w-2.5 rounded-full border-2 border-bg-elevated {friendsState.connected ? 'bg-success' : 'bg-fg-subtle'}"></span>
						</div>
						<div class="min-w-0 text-left">
							<div class="text-[13.5px] font-bold text-fg truncate leading-tight group-hover:text-brand-300 transition-colors">
								{friendsState.ownProfile?.displayName || account.value.username}
							</div>
							<div class="text-[10.5px] text-fg-muted truncate flex items-center gap-1.5 mt-0.5">
								{#if isMicrosoft}
									<MicrosoftLogo size={10} />
									<span class="text-success font-semibold">{uiText("ui.7142cc12e4218a5a")}</span>
								{:else}
									<span>{uiText(account.value.id.startsWith('luxmc:') ? 'socialPresence.luxmcAccount' : 'socialPresence.localAccount')}</span>
								{/if}
							</div>
						</div>
					</div>
					<ChevronDown class="w-4 h-4 shrink-0 text-fg-subtle group-hover:text-fg transition-transform {showAccountMenu ? 'rotate-180' : ''}" />
				</div>
				{#if friendsState.ownProfile?.status}
					<p class="relative z-10 mt-2 truncate rounded-lg border border-fg/[0.08] bg-bg/55 px-2.5 py-1 text-[10.5px] text-fg/85">
						{friendsState.ownProfile.status}
					</p>
				{/if}
				<div class="relative z-10 mt-2.5 flex flex-wrap items-center justify-between gap-1.5 border-t border-fg/[0.08] pt-2">
					<div class="flex flex-wrap gap-1 min-w-0">
						<AccountBadges role={resolveRole(friendsState.ownProfile?.role ?? friendsState.me?.role, friendsState.ownProfile ?? friendsState.me ?? account.value)} plan={friendsState.ownProfile?.membership?.plan} tags={friendsState.ownProfile?.tags} />
					</div>
					<span class="text-[10px] font-semibold text-brand-300/85">@{account.value.username}</span>
				</div>
			</div>

			{#if showAccountMenu}
				<div
					class="absolute top-full left-0 right-0 mt-1.5 bg-bg-elevated border border-fg/15 rounded-xl shadow-elevated p-1.5 z-50 space-y-1"
				>
                    {#if isOwnerRole(friendsState.ownProfile?.role ?? friendsState.me?.role, friendsState.ownProfile ?? friendsState.me ?? account.value)}<a href="/owner-tools" class={launcherButton({variant:'ghost',size:'sm',class:'w-full justify-start'})} onclick={() => showAccountMenu = false}><Sliders class="h-3.5 w-3.5" />{uiText('ownerTools.title')}</a>{/if}
                    <button type="button" disabled={!friendsState.me} onclick={() => { showAccountMenu = false; publicProfile.edit(); }} class={launcherButton({variant:'ghost',size:'sm',class:'w-full justify-start'})}><Sliders class="h-3.5 w-3.5" />{uiText('publicProfile.edit')}</button>
					<button
						type="button"
						onclick={handleLogout}
						class={launcherButton({ variant: "danger", size: "sm", class: "w-full text-left flex items-center gap-2" })}
					>
						<LogOut class="w-3.5 h-3.5" /> {uiText("ui.1655b0af148c8929")}
					</button>
				</div>
			{/if}
		</div>
	{/if}

	<div class="space-y-2.5 shrink-0">
		<div class="flex items-center gap-1.5">
			<button
				type="button"
				onclick={addFriend}
				class={launcherButton({ variant: "secondary", size: "icon", class: "shrink-0 rounded-xl" })}
				title={uiText("ui.fcaaf1906cc6c7a6")}
			>
				<UserPlus class="w-3.5 h-3.5" />
			</button>

			<div class="relative flex-1">
				<Search class="w-3 h-3 absolute left-2.5 top-1/2 -translate-y-1/2 text-fg/35" />
				<input
					type="text"
					bind:value={friendSearchQuery}
					placeholder={uiText("ui.d9c5db7620e00677")}
					class="w-full bg-bg-subtle/70 border border-fg/[0.08] rounded-xl pl-7 pr-2.5 py-1.5 text-xs text-fg placeholder:text-fg-subtle outline-none focus:border-brand-400/50 transition-colors"
				/>
			</div>

			<div class="relative">
				<button
					type="button"
					onclick={() => showPendingDropdown = !showPendingDropdown}
					class="p-2 rounded-xl {showPendingDropdown ? 'bg-brand-500 text-brand-foreground shadow-sm' : 'bg-bg-subtle/70 hover:bg-bg-subtle text-fg-muted hover:text-fg'} border border-fg/[0.08] transition-colors cursor-pointer"
					title={uiText("ui.431a4a4d99085d78")}
				>
					<Mail class="w-3.5 h-3.5" />
				</button>
				{#if pendingFriends.length > 0}
					<span class="absolute -top-1 -right-1 w-4 h-4 rounded-full bg-brand-500 text-brand-foreground text-[9px] font-black flex items-center justify-center pointer-events-none">
						{pendingFriends.length}
					</span>
				{/if}

				{#if showPendingDropdown}
					<div
						class="absolute right-0 top-full mt-2 w-64 bg-bg-elevated border border-fg/15 rounded-2xl shadow-2xl p-3 z-50 space-y-2.5"
					>
						<div class="flex items-center justify-between border-b border-fg/[0.08] pb-2">
							<span class="text-xs font-bold text-fg">{uiText("ui.e6b4ea6a9403d1d2")}{pendingFriends.length})</span>
							<button
								type="button"
								onclick={() => showPendingDropdown = false}
								class={launcherButton({ variant: "ghost", size: "sm", class: "" })}
							>
								✕
							</button>
						</div>

						{#if pendingFriends.length === 0}
							<div class="text-center py-4 text-fg-muted text-xs">
								{uiText("ui.5d5e8132384ed1f0")}
							</div>
						{:else}
							<div class="space-y-2 max-h-48 overflow-y-auto custom-scrollbar pr-1">
								{#each pendingFriends as friend (friend.id)}
									<div class="flex items-center justify-between gap-2 p-2 rounded-xl bg-bg-subtle/60 border border-fg/[0.08]">
										<div class="flex items-center gap-2 min-w-0">
											<button type="button" class="shrink-0 rounded-full focus-visible:ring-2 focus-visible:ring-brand-400" aria-label={`${uiText('publicProfile.view')}: ${friend.username}`} onclick={() => publicProfile.show(friend)}><MinecraftAvatar onVisibility={visible => friendsState.profileVisibility(friend.id,visible)} username={friend.username} avatarUrl={friend.avatarUrl} profileStyle={friend.profileStyle} status={friend.status} activity={friend.activity} lastSeen={friend.lastSeen} class="h-7 w-7" /></button>
											<span class="text-xs font-bold text-fg truncate max-w-[90px]">{friendDisplayName(friend)}</span><AccountBadges plan={friend.membership?.plan} role={friend.role} tags={friend.tags} />
										</div>

										<div class="flex items-center gap-1 shrink-0">
											<button
												type="button"
												onclick={() => acceptFriend(friend)}
												class={launcherButton({ variant: "primary", size: "icon", class: "" })}
												title={uiText("ui.3d72d4eb181a7ae6")}
											>
												<Check class="w-3 h-3 stroke-[3]" />
											</button>
											<button
												type="button"
												onclick={() => declineFriend(friend)}
												class={launcherButton({ variant: "danger", size: "icon", class: "" })}
												title={uiText("ui.0a5237265ae1a5f5")}
											>
												<X class="w-3 h-3 stroke-[3]" />
											</button>
										</div>
									</div>
								{/each}
							</div>
						{/if}
					</div>
				{/if}
			</div>
		</div>

		<div class="grid grid-cols-2 gap-1.5 rounded-xl border border-fg/[0.08] bg-bg-subtle/45 p-1">
			<button type="button" class="inline-flex h-8 cursor-pointer items-center justify-center gap-1.5 rounded-lg text-[11px] font-semibold text-fg-muted transition-colors hover:bg-fg/[0.06] hover:text-fg disabled:opacity-45" onclick={() => publicProfile.edit()} disabled={!friendsState.me}>
				<Sliders class="h-3.5 w-3.5 text-brand-400" />
				{uiText('publicProfile.title')}
			</button>
			<button type="button" class="inline-flex h-8 cursor-pointer items-center justify-center gap-1.5 rounded-lg text-[11px] font-semibold text-fg-muted transition-colors hover:bg-fg/[0.06] hover:text-fg" onclick={() => goto('/hosting')}>
				<Play class="h-3.5 w-3.5 text-success" />
				{uiText('friendsDesign.openRoom')}
			</button>
		</div>

		<div class="space-y-1.5 text-xs">
			<div>
				<button
					type="button"
					onclick={() => onlineExpanded = !onlineExpanded}
					class="w-full flex items-center justify-between rounded-lg px-2 py-1.5 text-[11px] font-bold uppercase tracking-wider text-fg-muted transition-colors hover:bg-fg/[0.04] hover:text-fg cursor-pointer"
				>
					<span class="inline-flex items-center gap-1.5">
						<span class="h-1.5 w-1.5 rounded-full bg-success"></span>
						{uiText("ui.1ab2263ab504e587")} {onlineFriends.length}
					</span>
					<ChevronDown class="w-3.5 h-3.5 text-fg-subtle transition-transform {onlineExpanded ? 'rotate-180' : ''}" />
				</button>

				{#if onlineExpanded}
					<div class="space-y-1.5 pt-1 pb-1">
						{#if onlineFriends.length === 0}
							<p class="rounded-xl border border-dashed border-fg/[0.08] bg-bg/30 px-3 py-2.5 text-center text-[11px] text-fg-subtle">{uiText("ui.23b0d29e118aeccb")}</p>
						{:else}
							{#each onlineFriends as friend (friend.id)}
								<div class="flex items-center justify-between gap-2 rounded-xl border border-fg/[0.06] bg-bg-subtle/40 px-2.5 py-2 transition-colors hover:border-brand-400/35 hover:bg-bg-subtle/75 group">
									<div class="flex items-center gap-2.5 min-w-0">
										<button type="button" class="shrink-0 cursor-pointer rounded-full focus-visible:ring-2 focus-visible:ring-brand-400" aria-label={`${uiText('publicProfile.view')}: ${friend.username}`} onclick={() => publicProfile.show(friend)}><MinecraftAvatar onVisibility={visible => friendsState.profileVisibility(friend.id,visible)} username={friend.username} avatarUrl={friend.avatarUrl} profileStyle={friend.profileStyle} status={friend.status} activity={friend.activity} lastSeen={friend.lastSeen} class="h-8 w-8" /></button>
										<div class="min-w-0">
											<button type="button" onclick={() => publicProfile.show(friend)} class="block max-w-full cursor-pointer truncate text-left text-xs font-semibold text-fg transition-colors hover:text-brand-300" title={uiText("publicProfile.view")}>{friendDisplayName(friend)}</button>
											<p class="truncate text-[10.5px] {friend.status === 'in_game' ? 'text-brand-300 font-medium' : 'text-success'}">
												{friend.status === "in_game" ? (friend.activity || "Jogando") : "Online"}
											</p>
											{#if friend.serverIp && friend.status === "in_game"}<button type="button" onclick={() => joinFriend(friend)} class="mt-1 inline-flex cursor-pointer items-center gap-1 rounded-md border border-brand-400/35 bg-brand-500/12 px-2 py-0.5 text-[10px] font-semibold text-brand-300 hover:bg-brand-500/20">{uiText("ui.e551687514b0b026")}</button>{/if}
										</div>
									</div>

									<div class="flex items-center gap-1 shrink-0 opacity-0 group-hover:opacity-100 focus-within:opacity-100 transition-opacity">
										<button
											type="button"
											class={launcherButton({ variant: "ghost", size: "iconSm", class: "text-success hover:bg-success/15" })}
											title={`Chamar ${friend.username} por voz`}
											aria-label={`Chamar ${friend.username} por voz`}
											onclick={() => { void voiceChat.inviteFriend(friend); void goto("/friends"); }}
										>
											<PhoneCall class="w-3.5 h-3.5" />
										</button>
										<button
											type="button"
											class={launcherButton({ variant: "danger", size: "iconSm" })}
											title={uiText("mods.remove")}
											aria-label={`${uiText("mods.remove")} ${friend.username}`}
											onclick={() => (pendingRemoval = friend)}
										>
											<Trash2 class="w-3.5 h-3.5" />
										</button>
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
					class="w-full flex items-center justify-between rounded-lg px-2 py-1.5 text-[11px] font-bold uppercase tracking-wider text-fg-muted transition-colors hover:bg-fg/[0.04] hover:text-fg cursor-pointer"
				>
					<span>{uiText("ui.fd13abb10d3f7ea7")} {offlineFriends.length}</span>
					<ChevronDown class="w-3.5 h-3.5 text-fg-subtle transition-transform {offlineExpanded ? 'rotate-180' : ''}" />
				</button>

				{#if offlineExpanded}
					<div class="space-y-1 pt-1 pb-1">
						{#each offlineFriends as friend (friend.id)}
							<div class="flex items-center justify-between gap-2 rounded-xl border border-transparent px-2.5 py-2 transition-colors hover:border-fg/10 hover:bg-fg/[0.04] group opacity-65 hover:opacity-100">
								<div class="flex items-center gap-2.5 min-w-0">
									<button type="button" class="shrink-0 cursor-pointer rounded-full focus-visible:ring-2 focus-visible:ring-brand-400" aria-label={`${uiText('publicProfile.view')}: ${friend.username}`} onclick={() => publicProfile.show(friend)}><MinecraftAvatar onVisibility={visible => friendsState.profileVisibility(friend.id,visible)} username={friend.username} avatarUrl={friend.avatarUrl} profileStyle={friend.profileStyle} status={friend.status} activity={friend.activity} lastSeen={friend.lastSeen} class="h-8 w-8" /></button>
									<div class="min-w-0">
										<button type="button" onclick={() => publicProfile.show(friend)} class="block max-w-full cursor-pointer truncate text-left text-xs font-semibold text-fg transition-colors hover:text-brand-300" title={uiText("publicProfile.view")}>{friendDisplayName(friend)}</button>
										<p class="truncate text-[10px] text-fg-subtle">Offline</p>
									</div>
								</div>

								<button
									type="button"
									class={launcherButton({ variant: "danger", size: "iconSm", class: "opacity-0 group-hover:opacity-100 focus-visible:opacity-100" })}
									title={uiText("mods.remove")}
									aria-label={`${uiText("mods.remove")} ${friend.username}`}
									onclick={() => (pendingRemoval = friend)}
								>
									<Trash2 class="w-3.5 h-3.5" />
								</button>
							</div>
						{/each}
					</div>
				{/if}
			</div>

			<div>
				<button
					type="button"
					onclick={() => pendingExpanded = !pendingExpanded}
					class="w-full flex items-center justify-between rounded-lg px-2 py-1.5 text-[11px] font-bold uppercase tracking-wider text-fg-muted transition-colors hover:bg-fg/[0.04] hover:text-fg cursor-pointer"
				>
					<span>{uiText("ui.a014831dc18dac9d")} {pendingFriends.length}</span>
					<ChevronDown class="w-3.5 h-3.5 text-fg-subtle transition-transform {pendingExpanded ? 'rotate-180' : ''}" />
				</button>

				{#if pendingExpanded}
					<div class="space-y-1.5 pt-1 pb-1">
						{#if pendingFriends.length === 0}
							<p class="text-[11px] text-fg-subtle px-2 py-1">{uiText("ui.b734de335f008912")}</p>
						{:else}
							{#each pendingFriends as friend (friend.id)}
								<div class="flex items-center justify-between p-2 rounded-xl bg-fg/[0.04] border border-fg/10 hover:border-fg/20 transition-colors">
									<div class="flex items-center gap-2 min-w-0">
										<button type="button" class="shrink-0 rounded-full focus-visible:ring-2 focus-visible:ring-brand-400" aria-label={`${uiText('publicProfile.view')}: ${friend.username}`} onclick={() => publicProfile.show(friend)}><MinecraftAvatar onVisibility={visible => friendsState.profileVisibility(friend.id,visible)} username={friend.username} avatarUrl={friend.avatarUrl} profileStyle={friend.profileStyle} status={friend.status} activity={friend.activity} lastSeen={friend.lastSeen} class="h-7 w-7" /></button>
										<div class="min-w-0">
											<span class="text-xs font-bold text-fg truncate block">{friendDisplayName(friend)}</span><AccountBadges plan={friend.membership?.plan} role={friend.role} tags={friend.tags} />
											<span class="text-[10px] text-amber-400 font-medium block">{uiText("ui.0b52c68ee6ed1831")}</span>
										</div>
									</div>

									<div class="flex items-center gap-1.5 shrink-0">
										<button
											type="button"
											onclick={() => acceptFriend(friend)}
											class={launcherButton({ variant: "secondary", size: "icon", class: "" })}
											title={uiText("ui.3d72d4eb181a7ae6")}
										>
											<Check class="w-3 h-3" />
										</button>
										<button
											type="button"
											onclick={() => declineFriend(friend)}
											class={launcherButton({ variant: "danger", size: "icon", class: "" })}
											title={uiText("ui.0a5237265ae1a5f5")}
										>
											<X class="w-3 h-3" />
										</button>
									</div>
								</div>
							{/each}
						{/if}
					</div>
				{/if}
			</div>
		</div>
	</div>

	<div class="flex flex-col gap-2.5 flex-1 min-h-0 border-t border-fg/[0.08] pt-3">
		<div class="flex items-center justify-between shrink-0 px-0.5">
			<span class="text-[11px] font-bold uppercase tracking-wider text-fg-muted">{uiText("ui.100608abed5cd87f")}</span>
			<a href="/news" class="inline-flex items-center gap-1 text-[11px] font-semibold text-brand-400 transition-colors hover:text-brand-300">
				<span>{uiText("ui.6240cde90c92ce1c")}</span>
				<ExternalLink class="h-3 w-3" />
			</a>
		</div>

		<div class="space-y-2 flex-1 min-h-0 overflow-y-auto custom-scrollbar pr-0.5 pb-1">
			{#each newsState.items.slice(0, 6) as item, idx (item.id)}
				{#if idx === 0}
					<a
						href="/news"
						class="group block overflow-hidden rounded-xl border border-fg/[0.1] bg-bg-subtle/50 transition-colors hover:border-brand-400/45 hover:bg-bg-subtle/80 cursor-pointer"
					>
						<div class="relative h-24 w-full overflow-hidden bg-bg">
							<img loading="lazy" decoding="async" src={item.image} alt={item.title} class="h-full w-full object-cover transition-transform duration-300 group-hover:scale-105" />
							<div class="absolute inset-0 bg-gradient-to-t from-bg-elevated via-bg-elevated/35 to-transparent"></div>
							<span class="absolute left-2.5 top-2 rounded-md border border-brand-400/35 bg-bg-elevated/90 px-2 py-0.5 text-[9.5px] font-bold uppercase tracking-wider text-brand-300">
								{item.category}
							</span>
							<span class="absolute right-2.5 top-2 font-mono text-[9.5px] text-fg/80 bg-bg-elevated/85 px-1.5 py-0.5 rounded-md">
								{new Date(`${item.date}T12:00:00Z`).toLocaleDateString(currentUiLocale(), { timeZone: "UTC" })}
							</span>
						</div>
						<div class="p-2.5 space-y-1">
							<p class="line-clamp-2 text-xs font-bold leading-snug text-fg transition-colors group-hover:text-brand-300">{item.title}</p>
							<p class="line-clamp-2 text-[10.5px] leading-relaxed text-fg-muted">{item.summary}</p>
						</div>
					</a>
				{:else}
					<a
						href="/news"
						class="group flex items-center gap-2.5 rounded-xl border border-fg/[0.07] bg-bg-subtle/35 p-2 transition-colors hover:border-brand-400/40 hover:bg-bg-subtle/65 cursor-pointer"
					>
						<div class="h-11 w-14 shrink-0 overflow-hidden rounded-lg border border-fg/10 bg-bg">
							<img loading="lazy" decoding="async" src={item.image} alt={item.title} class="h-full w-full object-cover" />
						</div>
						<div class="min-w-0 flex-1 space-y-0.5">
							<div class="flex items-center justify-between gap-2">
								<span class="truncate text-[9px] font-bold uppercase tracking-wider text-brand-400">{item.category}</span>
								<span class="shrink-0 font-mono text-[9px] text-fg-subtle">{new Date(`${item.date}T12:00:00Z`).toLocaleDateString(currentUiLocale(), { timeZone: "UTC" })}</span>
							</div>
							<p class="truncate text-[11.5px] font-bold text-fg transition-colors group-hover:text-brand-300">{item.title}</p>
							<p class="truncate text-[10px] text-fg-muted">{item.summary}</p>
						</div>
					</a>
				{/if}
			{/each}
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
