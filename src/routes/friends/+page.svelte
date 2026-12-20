<script lang="ts">
	import AccountBadges from "$lib/components/ui/AccountBadges.svelte";
	import { pageMotion } from "$lib/actions/pageMotion";
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import MeshPanel from "$lib/components/friends/MeshPanel.svelte";
	import Character3DAvatar from "$lib/components/friends/Character3DAvatar.svelte";
	import ProfileBanner from "$lib/components/friends/ProfileBanner.svelte";
	import VoiceRoomPanel from "$lib/components/friends/VoiceRoomPanel.svelte";
	import { publicProfile } from "$lib/stores/publicProfile.svelte";
	import { voiceChat } from "$lib/stores/voiceChat.svelte";
	import { button } from "$lib/components/ui/button";
	import { onMount, tick } from "svelte";
	import { page } from "$app/state";
	import {
		UserPlus,
		UserCheck,
		Check,
		X,
		Search,
		Copy,
		CloudOff,
		ShieldCheck,
		ArrowRight,
		RefreshCw,
		LoaderCircle,
		Gamepad2,
		Pencil,
		Server,
		Clock,
		Mic,
		Link2,
		Globe,
		Plus,
		Star,
		Trash2,
		ShieldOff,
		MoreHorizontal,
		User,
		Ban,
		PhoneCall
	} from "lucide-svelte";
	import { toast } from "$lib/stores/toasts.svelte";
	import { account } from "$lib/stores/account.svelte";
	import { activeSkinStore } from "$lib/stores/skin.svelte";
	import { friendsState } from "$lib/stores/friends.svelte";
	import { friendsNavigation } from "$lib/stores/friendsNavigation.svelte";
	import type { CommunityMember, Friend, SocialIdentity } from "$lib/api/social";
	import { friendDisplayName, socialCommunity, socialSaveProfile } from "$lib/api/social";
	import { activeProfileImage, defaultProfileStyle } from "$lib/utils/profileStyle";
	import { p2pScanLanWorlds } from "$lib/api/p2p";
	import { joinWorld } from "$lib/utils/directJoin";
	import { lastSeenLabel } from "$lib/utils/lastSeen";
	import { isOwnerRole, resolveRole } from "$lib/utils/owner";
	import { flipWormIndicator, type IndicatorRect } from "$lib/utils/wormIndicator";

	const friends = $derived(friendsState.list);
	let localContacts = $state<string[]>([]);
	let lanWorldCount = $state(0);
	let copiedCode = $state(false);
	let inviteInputEl = $state<HTMLInputElement | null>(null);
	let blockedIds = $state<Array<{ id: string; username: string }>>([]);

	onMount(() => {
		const closeOpenMenus = (event: PointerEvent) => {
			const target = event.target as HTMLElement | null;
			const openMenus = document.querySelectorAll<HTMLDetailsElement>("details[data-friend-menu][open]");
			for (const menu of openMenus) {
				if (!target || !menu.contains(target)) {
					menu.removeAttribute("open");
				}
			}
		};
		const onEscape = (event: KeyboardEvent) => {
			if (event.key !== "Escape") return;
			const openMenus = document.querySelectorAll<HTMLDetailsElement>("details[data-friend-menu][open]");
			for (const menu of openMenus) menu.removeAttribute("open");
		};
		window.addEventListener("pointerdown", closeOpenMenus);
		window.addEventListener("keydown", onEscape);
		return () => {
			window.removeEventListener("pointerdown", closeOpenMenus);
			window.removeEventListener("keydown", onEscape);
		};
	});

	onMount(() => {
		try {
			const saved: unknown = JSON.parse(localStorage.getItem("luxmc_custom_friends_v4") || "[]");
			if (Array.isArray(saved)) {
				localContacts = saved.flatMap((item: unknown) =>
					item && typeof item === "object" && "username" in item && typeof item.username === "string"
						? [item.username]
						: []
				);
			}
		} catch {
			localContacts = [];
		}
		try {
			const savedBlocked: unknown = JSON.parse(localStorage.getItem("luxmc_blocked_users_v1") || "[]");
			if (Array.isArray(savedBlocked)) {
				blockedIds = savedBlocked.filter(
					(entry): entry is { id: string; username: string } =>
						Boolean(entry && typeof entry === "object" && typeof entry.id === "string" && typeof entry.username === "string")
				);
			}
		} catch {
			blockedIds = [];
		}

		let disposed = false;
		const tabParam = page.url.searchParams.get("tab");
		if (tabParam === "add") {
			activeTab = "all";
			setTimeout(() => inviteInputEl?.focus(), 60);
		} else if (tabParam === "pending" || tabParam === "p2p" || tabParam === "blocked" || tabParam === "community" || tabParam === "online") {
			activeTab = tabParam;
		}
		let scanTimer: ReturnType<typeof setTimeout>;
		const scanLan = async () => {
			if (activeTab === "p2p" && !document.hidden) {
				try {
					const worlds = await p2pScanLanWorlds();
					if (!disposed) lanWorldCount = worlds.length;
				} catch {
					if (!disposed) lanWorldCount = 0;
				}
			}
			if (!disposed) scanTimer = setTimeout(scanLan, 15000);
		};
		if (friendsState.me) void friendsState.refresh();
		void p2pScanLanWorlds().then((w) => { if (!disposed) lanWorldCount = w.length; }).catch(() => {});
		scanTimer = setTimeout(scanLan, 15000);
		return () => {
			disposed = true;
			clearTimeout(scanTimer);
		};
	});

	let activeTab = $state(friendsNavigation.tab);

	let tabsEl = $state<HTMLDivElement | undefined>(undefined);
	let wormEl = $state<HTMLSpanElement | undefined>(undefined);
	let worm = $state({ x: 0, y: 0, width: 0, height: 0, visible: false });
	let wormReady = $state(false);
	let wormPrevRect: IndicatorRect | null = null;
	let wormPrevTab: string | undefined = undefined;
	let wormAnimation: Animation | null = null;

	function measureTabs() {
		if (!tabsEl) return;
		const active = tabsEl.querySelector<HTMLButtonElement>(`[data-friends-tab="${CSS.escape(activeTab)}"]`);
		if (!active) {
			if (worm.visible) worm = { ...worm, visible: false };
			wormPrevRect = null;
			wormPrevTab = activeTab;
			return;
		}
		const next = { x: active.offsetLeft, y: active.offsetTop, width: active.offsetWidth, height: active.offsetHeight };
		const tabChanged = wormPrevTab !== undefined && wormPrevTab !== activeTab;
		worm = { ...next, visible: true };
		if (wormReady && tabChanged) {
			wormAnimation = flipWormIndicator(wormEl, wormPrevRect, next, wormAnimation);
		} else {
			wormAnimation?.cancel();
			wormAnimation = null;
		}
		wormPrevRect = next;
		wormPrevTab = activeTab;
	}

	$effect(() => {
		activeTab;
		totalFriends;
		onlineCount;
		pendingCount;
		communityMembers.length;
		lanWorldCount;
		void tick().then(() => {
			measureTabs();
			if (!wormReady) requestAnimationFrame(() => (wormReady = true));
		});
	});

	onMount(() => {
		measureTabs();
		const observer = new ResizeObserver(() => measureTabs());
		if (tabsEl) observer.observe(tabsEl);
		void document.fonts?.ready.then(() => measureTabs());
		return () => {
			observer.disconnect();
			wormAnimation?.cancel();
		};
	});

	function onTabsKeydown(event: KeyboardEvent) {
		if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
		const tabs = Array.from(tabsEl?.querySelectorAll<HTMLButtonElement>("[data-friends-tab]") ?? []);
		const index = tabs.findIndex((tab) => tab.dataset.friendsTab === activeTab);
		if (index < 0 || tabs.length === 0) return;
		event.preventDefault();
		const next = tabs[(index + (event.key === "ArrowRight" ? 1 : -1) + tabs.length) % tabs.length];
		next.click();
		next.focus();
	}
	$effect(() => {
		friendsNavigation.tab = activeTab;
	});
	$effect(() => {
		const tab = page.url.searchParams.get("tab");
		if (tab === "add") {
			activeTab = "all";
			setTimeout(() => inviteInputEl?.focus(), 60);
		} else if (tab === "pending" || tab === "p2p" || tab === "blocked" || tab === "community" || tab === "online") {
			activeTab = tab;
		}
	});

	let searchQuery = $state("");
	let newFriendUsername = $state("");
	let working = $state(false);
	let suggestions = $state<SocialIdentity[]>([]);
	let selectedFriend = $state<SocialIdentity | null>(null);
	let searchError = $state("");
	let searchingUsers = $state(false);
	let communityMembers = $state<CommunityMember[]>([]);
	let communityQuery = $state("");
	let loadingCommunity = $state(false);
	let communityError = $state("");

	async function loadCommunity(queryText = communityQuery) {
		const accountId = friendsState.accountId;
		if (!accountId || !friendsState.me) return;
		loadingCommunity = true;
		communityError = "";
		try {
			communityMembers = await socialCommunity(accountId, queryText);
		} catch (error) {
			const msg = String(error);
			communityError = msg.includes("Unknown action")
				? uiText("socialUi.communityOutdatedServer")
				: msg;
		} finally {
			loadingCommunity = false;
		}
	}

	$effect(() => {
		if (activeTab !== "community" || !friendsState.me) return;
		const q = communityQuery;
		const timer = setTimeout(() => {
			void loadCommunity(q);
		}, q.trim() ? 240 : 0);
		return () => clearTimeout(timer);
	});

	async function inviteCommunityMember(member: CommunityMember) {
		if (working) return;
		working = true;
		try {
			await friendsState.action("invite", member.id);
			communityMembers = communityMembers.map((m) =>
				m.id === member.id ? { ...m, relationship: "pending_out" } : m
			);
			toast(uiText("socialUi.inviteSentTo", { name: member.username }), "success");
		} catch (error) {
			toast(String(error), "error");
		} finally {
			working = false;
		}
	}

	async function acceptCommunityMember(member: CommunityMember) {
		if (working) return;
		working = true;
		try {
			await friendsState.action("accept", member.id);
			communityMembers = communityMembers.map((m) =>
				m.id === member.id ? { ...m, relationship: "friend" } : m
			);
			toast(uiText("socialUi.nowYourFriend", { name: member.username }), "success");
		} catch (error) {
			toast(String(error), "error");
		} finally {
			working = false;
		}
	}

	const cloudOffline = $derived(Boolean(friendsState.error));

	const sortedCommunityMembers = $derived.by(() => {
		const tierRank = (m: CommunityMember) => {
			if (m.role === "owner" || isOwnerRole(m.role)) return 0;
			if (m.relationship === "friend") return 1;
			if (m.plan === "pro") return 2;
			if (m.plan === "plus") return 3;
			return 4;
		};
		const statusRank = (s: CommunityMember["status"]) => (s === "in_game" ? 0 : s === "online" ? 1 : 2);
		return [...communityMembers].sort(
			(a, b) =>
				tierRank(a) - tierRank(b) ||
				statusRank(a.status) - statusRank(b.status) ||
				a.username.localeCompare(b.username)
		);
	});

	$effect(() => {
		const query = newFriendUsername.trim();
		let current = true;
		selectedFriend = null;
		suggestions = [];
		searchError = "";
		if (query.length < 3 || !friendsState.me) {
			searchingUsers = false;
			return;
		}
		searchingUsers = true;
		const timer = setTimeout(async () => {
			try {
				const users = await friendsState.search(query);
				if (current) suggestions = users;
			} catch (error) {
				if (current) searchError = String(error);
			} finally {
				if (current) searchingUsers = false;
			}
		}, 280);
		return () => {
			current = false;
			clearTimeout(timer);
		};
	});

	const onlineCount = $derived(friends.filter((f) => f.status === "online" || f.status === "in_game").length);
	const pendingFriends = $derived(friends.filter((f) => f.status === "pending"));
	const incomingRequests = $derived(pendingFriends.filter((f) => f.incoming));
	const outgoingRequests = $derived(pendingFriends.filter((f) => !f.incoming));
	const pendingCount = $derived(pendingFriends.length);
	const totalFriends = $derived(friends.filter((f) => f.status !== "pending").length);

	const filteredFriends = $derived(
		friends.filter((f) => {
			if (friendsState.me && f.id === friendsState.me.id) return false;
			if (f.username.toLowerCase() === selfUsername.toLowerCase()) return false;
			const matchesSearch =
				!searchQuery ||
				`${f.username} ${friendDisplayName(f)}`.toLowerCase().includes(searchQuery.trim().toLowerCase());
			if (!matchesSearch) return false;
			if (activeTab === "online") return f.status === "online" || f.status === "in_game";
			if (activeTab === "pending") return f.status === "pending";
			return f.status !== "pending";
		})
	);

	const sortedFriends = $derived(
		[...filteredFriends].sort((a, b) => {
			const rank = (friend: Friend) =>
				(friendsState.favourites.includes(friend.id) ? 0 : 10) +
				(friend.status === "in_game" ? 0 : friend.status === "online" ? 1 : 2);
			return rank(a) - rank(b) || a.username.localeCompare(b.username);
		})
	);

	const selfUsername = $derived(friendsState.me?.username || account.value?.username || "Steve");
	const selfDisplayName = $derived(
		friendsState.ownProfile?.displayName ||
			friendsState.me?.username ||
			account.value?.username ||
			uiText("friendsDesign.profileUnavailable")
	);
	const selfSkinUrl = $derived(activeSkinStore.current.skinUrl || account.value?.skinUrl || null);
	const selfRole = $derived(resolveRole(friendsState.ownProfile?.role ?? friendsState.me?.role));
	const isOwner = $derived(isOwnerRole(friendsState.ownProfile?.role ?? friendsState.me?.role));
	const selfPortraitUrl = $derived(
		activeProfileImage(
			friendsState.ownProfile?.portrait || "",
			isOwner ? "pro" : (friendsState.ownProfile?.membership?.plan || friendsState.me?.membership?.plan || "free")
		)
	);
	const selfAvatarUrl = $derived(
		selfPortraitUrl ||
			friendsState.me?.avatarUrl ||
			activeSkinStore.current.avatarUrl ||
			account.value?.avatarUrl ||
			null
	);
	const selfSlim = $derived(
		activeSkinStore.current.type === "alex" || account.value?.skinVariant?.toLowerCase() === "slim"
	);
	const selfBanner = $derived(friendsState.ownProfile?.banner || "");
	const friendCode = $derived(
		friendsState.me ? `${friendsState.me.username}#${friendsState.me.id.slice(0, 8)}` : ""
	);

	const partyEmptySlots = $derived(
		voiceChat.participants.length + 1 >= 10
			? 0
			: voiceChat.participants.length < 4
				? 4 - voiceChat.participants.length
				: 1
	);

	let editingStatus = $state(false);
	let statusDraft = $state("");
	let savingStatus = $state(false);
	let statusInputEl = $state<HTMLInputElement | null>(null);

	function startEditStatus() {
		if (!friendsState.me) return;
		statusDraft = friendsState.ownProfile?.status || "";
		editingStatus = true;
		void tick().then(() => statusInputEl?.focus());
	}

	async function commitStatus() {
		if (!friendsState.me || savingStatus) {
			editingStatus = false;
			return;
		}
		const trimmed = statusDraft.trim().slice(0, 80);
		const current = friendsState.ownProfile?.status || "";
		if (trimmed === current) {
			editingStatus = false;
			return;
		}
		savingStatus = true;
		try {
			const own = friendsState.ownProfile;
			await socialSaveProfile(friendsState.accountId, {
				displayName: own?.displayName || friendsState.me.username,
				status: trimmed,
				description: own?.description || "",
				banner: own?.banner || "",
				portrait: own?.portrait || "",
				packs: own?.packs ? [...own.packs] : [],
				packArtwork: own?.packArtwork ? own.packArtwork.map((item) => ({ ...item })) : [],
				collections: own?.collections
					? own.collections.map((c) => ({ ...c, entries: c.entries.map((e) => ({ ...e })) }))
					: [],
				profileStyle: own?.profileStyle ? { ...own.profileStyle } : { ...defaultProfileStyle }
			});
			await Promise.allSettled([friendsState.refreshProfile(), friendsState.refresh()]);
			toast(uiText("socialUi.statusUpdated"), "success");
		} catch (error) {
			toast(String(error), "error");
		} finally {
			savingStatus = false;
			editingStatus = false;
		}
	}

	async function perform(action: () => Promise<void>) {
		if (working) return;
		working = true;
		try {
			await action();
		} catch (error) {
			toast(String(error), "error");
		} finally {
			working = false;
		}
	}

	function handleAddFriend(explicitTarget?: SocialIdentity) {
		return perform(async () => {
			let target = explicitTarget ?? selectedFriend;
			const query = newFriendUsername.trim();
			if (!target) {
				if (!query) throw new Error(uiText("friendsDesign.enterNickname"));
				const [name, code] = query.split("#");
				if (friendsState.me) {
					const found = await friendsState.search(query);
					const exact = found.filter(
						(user) =>
							user.username.toLowerCase() === name.toLowerCase() &&
							(!code || user.id.startsWith(code.toLowerCase()))
					);
					if (exact.length > 1) throw new Error(uiText("ui.e2d8bd7afe1dc542"));
					target = exact[0] || null;
				}
			}

			if (target) {
				await friendsState.action("invite", target.id);
				toast(uiText("socialUi.inviteSentTo", { name: target.username }), "success");
			} else {
				throw new Error(uiText("ui.d7433f454fe54e8a"));
			}

			newFriendUsername = "";
			selectedFriend = null;
			suggestions = [];
		});
	}

	function acceptFriend(friend: Friend) {
		return perform(() => friendsState.action("accept", friend.id));
	}
	function declineFriend(friend: Friend) {
		return perform(() => friendsState.action("remove", friend.id));
	}
	function removeFriend(id: string) {
		return perform(() => friendsState.action("remove", id));
	}
	function blockFriend(friend: Friend) {
		return perform(async () => {
			await friendsState.action("block", friend.id);
			if (!blockedIds.some((entry) => entry.id === friend.id)) {
				blockedIds = [...blockedIds, { id: friend.id, username: friend.username }];
				try {
					localStorage.setItem("luxmc_blocked_users_v1", JSON.stringify(blockedIds));
				} catch {}
			}
			toast(uiText("socialUi.userBlocked", { name: friend.username }), "info");
		});
	}
	function unblockUser(entry: { id: string; username: string }) {
		return perform(async () => {
			await friendsState.action("unblock", entry.id);
			blockedIds = blockedIds.filter((item) => item.id !== entry.id);
			try {
				localStorage.setItem("luxmc_blocked_users_v1", JSON.stringify(blockedIds));
			} catch {}
			toast(uiText("socialUi.userUnblocked", { name: entry.username }), "success");
		});
	}
	function joinFriend(friend: Friend) {
		const target = friend.serverIp?.includes(":") ? friend.serverIp : `${friend.serverIp}:${friend.serverPort || 25565}`;
		return perform(() => joinWorld(target, friend));
	}

	let showPartyInviteModal = $state(false);
	let partyInviteSearch = $state("");
	let invitingFriendId = $state<string | null>(null);
	const invitableFriends = $derived.by(() => {
		const q = partyInviteSearch.trim().toLowerCase();
		return friendsState.list
			.filter((f) => f.status !== "pending")
			.filter((f) => !q || friendDisplayName(f).toLowerCase().includes(q) || f.username.toLowerCase().includes(q))
			.sort((a, b) => {
				const score = (s: string) => (s === "in_game" ? 2 : s === "online" ? 1 : 0);
				return score(b.status) - score(a.status);
			});
	});

	async function inviteFriendToParty(friend: (typeof friendsState.list)[number]) {
		if (invitingFriendId) return;
		invitingFriendId = friend.id;
		try {
			await voiceChat.inviteFriend(friend);
		} finally {
			invitingFriendId = null;
		}
	}

	function focusInviteBar() {
		showPartyInviteModal = false;
		if (activeTab !== "all" && activeTab !== "online") activeTab = "all";
		setTimeout(() => inviteInputEl?.focus(), 40);
	}

	async function copyCode() {
		if (!friendCode) return;
		try {
			await navigator.clipboard.writeText(friendCode);
			copiedCode = true;
			toast(uiText("ui.31b0fc0e4eaf096e"), "success");
			setTimeout(() => {
				copiedCode = false;
			}, 2200);
		} catch (error) {
			toast(String(error), "error");
		}
	}

	function labelOr(key: string, fallback: string): string {
		const translated = uiText(key);
		return translated === key ? fallback : translated;
	}

	function friendStatusText(friend: Friend): string {
		if (friend.status === "in_game") {
			const detail = friend.activity || "Minecraft";
			return friend.serverIp
				? `${labelOr("socialUi.playingLan", "Jogando em LAN")} · ${detail}`
				: `${labelOr("socialUi.playing", uiText("ui.476e526adee711e8"))} · ${detail}`;
		}
		if (friend.status === "online") {
			return friend.profileStatus || uiText("friendsDesign.onlineLauncher");
		}
		return friend.profileStatus || lastSeenLabel(friend.lastSeen);
	}
</script>

<div class="friends-page mx-auto flex w-full max-w-[1380px] flex-1 flex-col gap-4 select-none">
	<header class="flex flex-wrap items-center justify-between gap-4">
		<div>
			<div class="flex flex-wrap items-center gap-3">
				<h1 class="text-2xl font-bold tracking-tight text-fg sm:text-[28px]">{uiText("nav.friends")}</h1>
				<span
					role="status"
					class="inline-flex items-center gap-2 rounded-lg border border-fg/[0.1] bg-bg-elevated/95 px-2.5 py-1 text-xs font-medium {cloudOffline
						? 'border-warning/30 text-warning'
						: 'text-fg-muted'}"
				>
					{#if cloudOffline}
						<CloudOff class="h-3.5 w-3.5 shrink-0" />
						{uiText(friendsState.me ? "socialPresence.reconnecting" : "ui.c81bb1c4da9eb81e")}
					{:else}
						<span class="h-2 w-2 shrink-0 rounded-full {friendsState.me ? 'bg-success' : 'bg-fg-subtle'}"></span>
						{friendsState.me ? uiText("socialUi.connected") : uiText("ui.098304fee8dd79fc")}
					{/if}
				</span>
			</div>
		</div>

		<div class="relative w-full sm:w-72">
			<Search class="pointer-events-none absolute left-3 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-fg-subtle" />
			<input
				type="text"
				bind:value={searchQuery}
				aria-label={uiText("friendsDesign.search")}
				placeholder={uiText("socialUi.searchPlaceholder")}
				class="h-10 w-full rounded-xl border border-fg/[0.1] bg-bg-elevated/95 pl-9 pr-10 text-[13px] text-fg outline-none placeholder:text-fg-subtle transition-[border-color,background-color] duration-150 focus:border-brand-500/70 focus:bg-bg-elevated"
			/>
			{#if searchQuery}
				<button
					type="button"
					onclick={() => (searchQuery = "")}
					aria-label={uiText("socialUi.clearSearch")}
					class="absolute right-1.5 top-1/2 grid h-8 w-8 -translate-y-1/2 cursor-pointer place-items-center rounded-lg text-fg-subtle transition-colors hover:bg-fg/[0.08] hover:text-fg"
				>
					<X class="h-3 w-3" />
				</button>
			{/if}
		</div>
	</header>

	<nav class="flex flex-wrap items-center justify-between gap-3" aria-label={uiText("socialUi.friendFilters")}>
		<div bind:this={tabsEl} class="relative flex flex-wrap items-center gap-1 rounded-[14px] border border-fg/[0.08] bg-bg-elevated/70 p-1" role="tablist">
			<span
				bind:this={wormEl}
				aria-hidden="true"
				class="friends-worm pointer-events-none absolute left-0 top-0 z-0 rounded-[10px] border border-brand-400/40 bg-brand-500/[0.18] {wormReady ? 'is-ready' : ''}"
				style:width="{worm.width}px"
				style:height="{worm.height}px"
				style:transform="translate3d({worm.x}px, {worm.y}px, 0)"
				style:opacity={worm.visible ? 1 : 0}
			></span>
			<button
				type="button"
				role="tab"
				aria-selected={activeTab === "all"}
				data-friends-tab="all"
				onclick={() => (activeTab = "all")}
				onkeydown={onTabsKeydown}
				class="friends-tab {activeTab === 'all' ? 'is-active' : ''}"
			>
				<span>{uiText("socialUi.tabAll")}</span>
				<span class="font-mono text-[11px] {activeTab === 'all' ? 'text-brand-300' : 'text-fg-subtle'}">{totalFriends}</span>
			</button>

			<button
				type="button"
				role="tab"
				aria-selected={activeTab === "online"}
				data-friends-tab="online"
				onclick={() => (activeTab = "online")}
				onkeydown={onTabsKeydown}
				class="friends-tab {activeTab === 'online' ? 'is-active' : ''}"
			>
				<span>{uiText("socialUi.tabOnline")}</span>
				<span class="inline-flex items-center gap-1 font-mono text-[11px] {onlineCount > 0 ? 'text-success' : 'text-fg-subtle'}"><span aria-hidden="true" class="h-1.5 w-1.5 rounded-full {onlineCount > 0 ? 'bg-success' : 'bg-fg-subtle'}"></span>{onlineCount}</span>
			</button>

			<button
				type="button"
				role="tab"
				aria-selected={activeTab === "pending"}
				data-friends-tab="pending"
				onclick={() => (activeTab = "pending")}
				onkeydown={onTabsKeydown}
				class="friends-tab {activeTab === 'pending' ? 'is-active' : ''}"
			>
				<span>{uiText("socialUi.tabPending")}</span>
				{#if incomingRequests.length > 0}
					<span class="rounded-xs bg-warning px-1.5 py-0.5 font-mono text-[10px] font-bold text-bg">{incomingRequests.length}</span>
				{:else if pendingCount > 0}
					<span class="font-mono text-[11px] text-fg-subtle">{pendingCount}</span>
				{/if}
			</button>

			<button
				type="button"
				role="tab"
				aria-selected={activeTab === "community"}
				data-friends-tab="community"
				onclick={() => (activeTab = "community")}
				onkeydown={onTabsKeydown}
				class="friends-tab {activeTab === 'community' ? 'is-active' : ''}"
			>
				<Globe class="h-3.5 w-3.5 {activeTab === 'community' ? 'text-brand-300' : 'text-fg-subtle'}" />
				<span>{uiText("socialUi.tabCommunity")}</span>
				{#if communityMembers.length > 0}
					<span class="font-mono text-[11px] text-fg-subtle">{communityMembers.length}</span>
				{/if}
			</button>

			<button
				type="button"
				role="tab"
				aria-selected={activeTab === "p2p"}
				data-friends-tab="p2p"
				onclick={() => (activeTab = "p2p")}
				onkeydown={onTabsKeydown}
				class="friends-tab {activeTab === 'p2p' ? 'is-active' : ''}"
			>
				<span>{uiText("socialUi.tabLan")}</span>
				{#if lanWorldCount > 0}
					<span class="font-mono text-[11px] text-fg-subtle">{lanWorldCount}</span>
				{/if}
			</button>

			<button
				type="button"
				role="tab"
				aria-selected={activeTab === "blocked"}
				data-friends-tab="blocked"
				onclick={() => (activeTab = "blocked")}
				onkeydown={onTabsKeydown}
				class="friends-tab {activeTab === 'blocked' ? 'is-active' : ''}"
			>
				<span>{uiText("socialUi.tabBlocked")}</span>
			</button>
		</div>

		<button
			type="button"
			onclick={focusInviteBar}
			disabled={cloudOffline}
			class="inline-flex h-10 cursor-pointer items-center gap-2 rounded-xl bg-brand-500 px-4 text-[13px] font-bold text-brand-foreground transition-[background-color,transform] duration-150 hover:-translate-y-0.5 hover:bg-brand-400 active:scale-[0.98] disabled:opacity-45 motion-reduce:transition-none motion-reduce:hover:translate-y-0"
		>
			<UserPlus class="h-4 w-4" />
			{uiText("socialUi.addFriend")}
		</button>
	</nav>

	{#if activeTab === "p2p"}
		<div use:pageMotion={"p2p"} class="flex-1 space-y-4">
			<MeshPanel />
		</div>
	{:else}
		<div class="friends-grid grid flex-1 items-stretch gap-5">
			<div class="min-w-0 space-y-5" use:pageMotion={activeTab}>
				{#if activeTab === "community"}
					<section class="friends-surface space-y-3.5 rounded-2xl border border-fg/[0.08] p-4">
						<div class="flex flex-wrap items-center justify-between gap-3">
							<div>
								<h2 class="text-sm font-bold text-fg">{uiText("socialUi.communityTitle")}</h2>
							</div>
							<button
								type="button"
								onclick={() => void loadCommunity(communityQuery)}
								disabled={loadingCommunity}
								class="inline-flex h-10 cursor-pointer items-center gap-1.5 rounded-xl border border-fg/[0.1] bg-bg-subtle/80 px-3 text-xs font-semibold text-fg-muted transition-colors hover:border-fg/[0.2] hover:text-fg disabled:opacity-45"
							>
								<RefreshCw class="h-3.5 w-3.5 {loadingCommunity ? 'animate-spin' : ''}" />
							</button>
						</div>

						<div class="relative">
							<Search class="pointer-events-none absolute left-3 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-fg-subtle" />
							<input
								type="text"
								bind:value={communityQuery}
								placeholder={uiText("socialUi.communitySearch")}
								class="h-10 w-full rounded-xl border border-fg/[0.1] bg-bg-subtle/70 pl-9 pr-3 text-[13px] text-fg outline-none placeholder:text-fg-subtle transition-colors focus:border-brand-500/70"
							/>
						</div>

						{#if communityError}
							<p class="rounded-xl border border-danger/30 bg-danger/10 px-3 py-2 text-xs text-danger">{communityError}</p>
						{:else if loadingCommunity && communityMembers.length === 0}
							<div class="flex items-center justify-center gap-2 py-10 text-xs text-fg-muted">
								<LoaderCircle class="h-4 w-4 animate-spin text-brand-400" />
								{uiText("socialUi.communityLoading")}
							</div>
						{:else if communityMembers.length === 0}
							<div class="rounded-xl border border-dashed border-fg/[0.12] bg-bg-subtle/35 py-10 text-center text-xs text-fg-muted">
								{uiText("socialUi.communityEmpty")}
							</div>
						{:else}
							<div class="space-y-2">
								{#each sortedCommunityMembers as member (member.id)}
									<article class="friends-surface relative isolate flex items-center justify-between gap-3 overflow-hidden rounded-2xl border {member.role === 'owner' ? 'border-brand-400/40' : 'border-fg/[0.08]'} px-4 py-3 transition-colors duration-150 hover:border-brand-400/35">
										{#if member.cardBackground}
											<ProfileBanner src={member.cardBackground} variant="card" />
										{/if}
										<div class="relative z-10 flex min-w-0 flex-1 items-center gap-3.5">
											<button
												type="button"
												onclick={() => member.relationship === "self" ? publicProfile.edit() : publicProfile.show({ id: member.id, username: member.username, avatarUrl: member.avatarUrl })}
												class="shrink-0 cursor-pointer rounded-sm focus-visible:ring-2 focus-visible:ring-brand-400 {member.cardBackground ? 'profile-banner-avatar' : ''}"
											>
												<Character3DAvatar
													username={member.username}
													skinUrl={member.relationship === "self" ? selfSkinUrl : null}
													slim={member.relationship === "self" ? selfSlim : undefined}
													avatarUrl={member.relationship === "self" ? (selfAvatarUrl || member.avatarUrl) : member.avatarUrl}
													status={member.status}
													liveMini={false}
													headSizeClass="h-11 w-11"
													miniSizeClass="h-14 w-10"
												/>
											</button>
											<div class="min-w-0 flex-1 {member.cardBackground ? 'profile-banner-copy' : ''}">
												<div class="flex flex-wrap items-center gap-2">
													<button
														type="button"
														onclick={() => member.relationship === "self" ? publicProfile.edit() : publicProfile.show({ id: member.id, username: member.username, avatarUrl: member.avatarUrl })}
														class="cursor-pointer truncate text-sm font-semibold text-fg hover:text-brand-300 {member.cardBackground ? 'profile-banner-text' : ''}"
													>
														{member.displayName || member.username}
													</button>
													<AccountBadges plan={member.plan} role={member.role} tags={member.tags} />
												</div>
												<p class="mt-1 flex items-center gap-2 text-[12px] {member.cardBackground ? 'text-fg/85' : 'text-fg-muted'}">
													<span aria-hidden="true" class="h-2 w-2 shrink-0 {member.status === 'in_game' ? 'rotate-45 rounded-[2px] bg-brand-400' : member.status === 'online' ? 'rounded-full bg-success' : 'rounded-full border-2 border-fg-subtle'}"></span>
													<span class="truncate">{member.status === "in_game" ? labelOr("socialUi.playing", uiText("ui.476e526adee711e8")) : member.status === "online" ? uiText("friendsDesign.onlineLauncher") : lastSeenLabel(member.lastSeen)}</span>
												</p>
											</div>
										</div>
										<div class="relative z-10 shrink-0">
											{#if member.relationship === "self"}
												<span class="inline-flex h-9 items-center gap-1.5 rounded-lg border border-brand-400/35 bg-bg-elevated px-3 text-xs font-semibold text-brand-300">
													<User class="h-3.5 w-3.5" />
													{uiText("socialUi.you")}
												</span>
											{:else if member.relationship === "friend"}
												<span class="inline-flex h-9 items-center gap-1.5 rounded-lg border border-fg/[0.12] bg-bg-elevated px-3 text-xs font-semibold text-fg-muted">
													<UserCheck class="h-3.5 w-3.5" />
													{uiText("socialUi.friend")}
												</span>
											{:else if member.relationship === "pending_out"}
												<span class="inline-flex h-9 items-center gap-1.5 rounded-lg border border-fg/15 bg-bg-elevated px-3 text-xs font-semibold text-fg-muted">
													<Clock class="h-3.5 w-3.5" />
													{uiText("socialUi.pendingSent")}
												</span>
											{:else if member.relationship === "pending_in"}
												<button
													type="button"
													disabled={working}
													onclick={() => void acceptCommunityMember(member)}
													class="inline-flex h-10 cursor-pointer items-center gap-1.5 rounded-xl bg-brand-500 px-4 text-[13px] font-bold text-brand-foreground hover:bg-brand-400 disabled:opacity-45"
												>
													<Check class="h-3.5 w-3.5" />
													{uiText("socialUi.accept")}
												</button>
											{:else}
												<button
													type="button"
													disabled={working}
													onclick={() => void inviteCommunityMember(member)}
													class="inline-flex h-10 cursor-pointer items-center gap-1.5 rounded-xl bg-brand-500 px-3.5 text-xs font-bold text-brand-foreground hover:bg-brand-400 disabled:opacity-45"
												>
													<UserPlus class="h-3.5 w-3.5" />
													{uiText("socialUi.add")}
												</button>
											{/if}
										</div>
									</article>
								{/each}
							</div>
						{/if}
					</section>
				{:else if activeTab === "pending"}
					<section class="friends-surface space-y-3.5 rounded-2xl border border-fg/[0.08] p-4">
						<h2 class="text-sm font-bold text-fg">{uiText("socialUi.friendRequestsTitle")}</h2>
						{#if pendingFriends.length === 0}
							<div class="flex flex-col items-center justify-center rounded-xl border border-dashed border-fg/[0.12] bg-bg-subtle/35 py-8 text-center">
								<UserCheck class="h-7 w-7 text-fg-muted" />
								<p class="mt-3 text-sm font-semibold text-fg">{uiText("ui.5d5e8132384ed1f0")}</p>
								<p class="mt-1 text-xs text-fg-muted">{uiText("ui.2c4bc5f81729898d")}</p>
							</div>
						{:else}
							{#if incomingRequests.length > 0}
								<div class="space-y-2.5">
									<p class="text-[11px] font-bold uppercase tracking-wider text-fg-muted">{uiText("socialUi.receivedCount", { count: incomingRequests.length })}</p>
									{#each incomingRequests as req (req.id)}
										<article class="friends-surface relative isolate flex items-center gap-3 overflow-hidden rounded-2xl border border-fg/[0.08] p-3.5">
											{#if req.cardBackground}
												<ProfileBanner src={req.cardBackground} variant="card" />
											{/if}
											<div class="relative z-10 shrink-0 {req.cardBackground ? 'profile-banner-avatar' : ''}">
												<Character3DAvatar username={req.username} avatarUrl={req.avatarUrl} status="pending" headSizeClass="h-10 w-10" miniSizeClass="h-11 w-7" />
											</div>
											<div class="min-w-0 flex-1 {req.cardBackground ? 'profile-banner-copy' : ''}">
												<p class="truncate text-sm font-semibold text-fg {req.cardBackground ? 'profile-banner-text' : ''}">{req.username}</p>
												<p class="text-[11px] {req.cardBackground ? 'text-fg/85' : 'text-fg-muted'}">{uiText("ui.f20243fb0d307b75")}</p>
											</div>
											<div class="relative z-10 flex items-center gap-1.5">
												<button
													type="button"
													onclick={() => acceptFriend(req)}
													disabled={working}
													class="inline-flex h-10 cursor-pointer items-center gap-1 rounded-xl bg-brand-500 px-4 text-[13px] font-bold text-brand-foreground hover:bg-brand-400"
												>
													<Check class="h-3.5 w-3.5" />
													{uiText("socialUi.accept")}
												</button>
												<button
													type="button"
													onclick={() => declineFriend(req)}
													disabled={working}
													class="grid h-10 w-10 cursor-pointer place-items-center rounded-xl border border-danger/30 bg-bg-elevated text-danger transition-colors hover:border-danger/50"
													aria-label={uiText("socialUi.decline")}
												>
													<X class="h-3.5 w-3.5" />
												</button>
											</div>
										</article>
									{/each}
								</div>
							{/if}

							{#if outgoingRequests.length > 0}
								<div class="space-y-2.5">
									<p class="text-[11px] font-bold uppercase tracking-wider text-fg-muted">{uiText("socialUi.sentCount", { count: outgoingRequests.length })}</p>
									{#each outgoingRequests as req (req.id)}
										<article class="friends-surface relative isolate flex items-center gap-3 overflow-hidden rounded-2xl border border-fg/[0.08] p-3.5">
											{#if req.cardBackground}
												<ProfileBanner src={req.cardBackground} variant="card" />
											{/if}
											<div class="relative z-10 shrink-0 {req.cardBackground ? 'profile-banner-avatar' : ''}">
												<Character3DAvatar username={req.username} avatarUrl={req.avatarUrl} status="pending" headSizeClass="h-10 w-10" miniSizeClass="h-11 w-7" />
											</div>
											<div class="min-w-0 flex-1 {req.cardBackground ? 'profile-banner-copy' : ''}">
												<p class="truncate text-sm font-semibold text-fg {req.cardBackground ? 'profile-banner-text' : ''}">{req.username}</p>
												<p class="flex items-center gap-1 text-[11px] {req.cardBackground ? 'text-fg/85' : 'text-fg-muted'}">
													<Clock class="h-3 w-3" />
													{uiText("friendsDesign.awaiting")}
												</p>
											</div>
											<button
												type="button"
												onclick={() => declineFriend(req)}
												disabled={working}
												class="relative z-10 inline-flex h-10 cursor-pointer items-center gap-1 rounded-xl border border-fg/[0.1] bg-bg-elevated px-3.5 text-xs font-semibold text-fg-muted transition-colors hover:border-danger/35 hover:text-danger"
											>
												{uiText("socialUi.screenCancel")}
											</button>
										</article>
									{/each}
								</div>
							{/if}
						{/if}
					</section>
				{:else if activeTab === "blocked"}
					<section class="friends-surface space-y-3.5 rounded-2xl border border-fg/[0.08] p-4">
						<h2 class="text-sm font-bold text-fg">{uiText("socialUi.blockedPlayersTitle")}</h2>
						{#if blockedIds.length === 0}
							<div class="flex flex-col items-center justify-center rounded-xl border border-dashed border-fg/[0.12] bg-bg-subtle/35 py-8 text-center">
								<Ban class="h-7 w-7 text-fg-muted" />
								<p class="mt-3 text-sm font-semibold text-fg">{uiText("socialUi.noBlockedPlayers")}</p>
								<p class="mt-1 text-xs text-fg-muted">{uiText("socialUi.blockedPlayersHint")}</p>
							</div>
						{:else}
							<div class="space-y-2">
								{#each blockedIds as item (item.id)}
									<div class="flex items-center justify-between gap-3 rounded-2xl border border-fg/[0.08] bg-bg-subtle/50 px-4 py-3">
								<span class="flex min-w-0 items-center gap-3">
									<span aria-hidden="true" class="grid h-10 w-10 shrink-0 place-items-center rounded-xl border border-fg/[0.08] bg-bg-elevated text-fg-subtle"><Ban class="h-4 w-4" /></span>
									<span class="truncate text-sm font-semibold text-fg">{item.username}</span>
								</span>
										<button
											type="button"
											onclick={() => unblockUser(item)}
											disabled={working}
											class="inline-flex h-10 cursor-pointer items-center gap-1.5 rounded-xl border border-fg/[0.1] px-3 text-xs font-semibold text-fg transition-colors hover:border-brand-400/50"
										>
											{uiText("socialUi.unblock")}
										</button>
									</div>
								{/each}
							</div>
						{/if}
					</section>
				{:else}
					<section class="space-y-3">
						<div class="flex items-center justify-between gap-2">
							<h2 class="text-sm font-bold tracking-tight text-fg">{uiText("socialUi.yourParty")}</h2>
							<span class="rounded-lg border border-fg/[0.08] bg-bg-elevated/95 px-2 py-0.5 font-mono text-[10px] font-semibold text-fg-muted">
								{Math.min(10, voiceChat.participants.length + 1)}/10
							</span>
						</div>
						<div class="friends-surface space-y-3.5 rounded-2xl border border-fg/[0.08] p-4">
							<div class="grid grid-cols-2 gap-2.5 sm:grid-cols-3 lg:grid-cols-5">
								<button
									type="button"
									onclick={() => publicProfile.edit()}
									class="party-slot group relative flex cursor-pointer flex-col items-center overflow-hidden rounded-2xl border border-brand-400/40 bg-bg-elevated text-center transition-colors duration-150 hover:border-brand-400/70"
								>
									<ProfileBanner src={selfBanner} variant="tile" />
									<div class="relative z-10 flex w-full flex-1 flex-col items-center justify-end gap-1.5 px-2.5 pb-3 pt-10">
										<Character3DAvatar
											username={selfUsername}
											skinUrl={selfSkinUrl}
											avatarUrl={selfAvatarUrl}
											cape={activeSkinStore.current.capeType ?? "none"}
											customCapeUrl={activeSkinStore.current.customCapeUrl ?? ""}
											slim={selfSlim}
											showMini={false}
										liveMini={true}
											interactiveMini={false}
											speaking={voiceChat.localSpeaking}
											status={friendsState.me ? "online" : "offline"}
											headSizeClass="h-12 w-12"
											miniSizeClass="h-16 w-11"
										/>
										<div class="min-w-0 w-full">
											<p class="profile-banner-text truncate text-xs font-semibold text-fg">{selfDisplayName}</p>
											<p class="text-[10px] font-medium {voiceChat.active && voiceChat.muted ? 'text-danger' : voiceChat.localSpeaking ? 'text-success' : 'text-brand-300'}">
												{voiceChat.active ? (voiceChat.deafened ? uiText("socialUi.audioOff") : voiceChat.muted ? uiText("socialUi.muted") : voiceChat.localSpeaking ? uiText("socialUi.speaking") : uiText("socialUi.leaderTag")) : uiText("socialUi.leaderTag")}
											</p>
										</div>
										{#if voiceChat.active}
											<div class="h-1 w-full overflow-hidden rounded-xs bg-fg/10">
												<div
													class="h-full w-full origin-left rounded-xs bg-success transition-transform duration-75"
													style:transform={`scaleX(${(voiceChat.muted ? 0 : voiceChat.localAudioLevel) / 100})`}
												></div>
											</div>
										{/if}
									</div>
								</button>

								{#each voiceChat.participants.slice(0, 9) as peer, peerIdx (peer.id)}
									{@const peerCardBanner = peer.banner || friendsState.list.find((f) => f.id === peer.id)?.cardBackground || ""}
									<button
										type="button"
										onclick={() => publicProfile.show({ id: peer.id, username: peer.username, avatarUrl: peer.avatarUrl })}
										title={uiText("socialUi.viewProfileOf", { name: peer.displayName || peer.username })}
										class="party-slot relative flex cursor-pointer flex-col items-center overflow-hidden rounded-2xl border {peer.speaking ? 'border-success/55' : 'border-fg/[0.08]'} bg-bg-elevated text-center transition-colors duration-150 hover:border-brand-400/45"
									>
										<ProfileBanner src={peerCardBanner} variant="tile" />
										<div class="relative z-10 flex w-full flex-1 flex-col items-center justify-end gap-1.5 px-2.5 pb-3 pt-10">
											<Character3DAvatar
												username={peer.username}
												avatarUrl={peer.avatarUrl}
												showMini={false}
											liveMini={false}
												interactiveMini={false}
												speaking={peer.speaking}
												status={peer.status === "connected" ? "online" : "pending"}
												headSizeClass="h-12 w-12"
												miniSizeClass="h-16 w-11"
											/>
											<div class="min-w-0 w-full">
												<p class="profile-banner-text truncate text-xs font-semibold text-fg">{peer.displayName || peer.username}</p>
												<p class="text-[10px] {peer.speaking ? 'text-success' : 'text-fg-muted'}">
													{peer.status === "calling" ? uiText("socialUi.calling") : peer.screenSharing ? uiText("socialUi.liveScreen") : uiText("socialUi.inCall")}
												</p>
											</div>
										</div>
									</button>
								{/each}

								{#each Array(partyEmptySlots) as _, idx (idx)}
									<button
										type="button"
										onclick={() => {
											partyInviteSearch = "";
											showPartyInviteModal = true;
										}}
										class="party-slot flex cursor-pointer flex-col items-center justify-center gap-2 rounded-2xl border border-dashed border-fg/[0.14] px-2.5 py-3 text-fg-muted transition-colors duration-150 hover:border-brand-400/50 hover:text-brand-300"
									>
										<span aria-hidden="true" class="grid h-9 w-9 place-items-center rounded-full border border-fg/[0.12] bg-bg-elevated"><Plus class="h-4 w-4" /></span>
									<span class="text-[11px] font-semibold">{uiText("socialUi.invite")}</span>
									</button>
								{/each}
							</div>

							<div class="grid grid-cols-1 gap-2.5 sm:grid-cols-3">
								<button
									type="button"
									onclick={() => {
										if (voiceChat.active) voiceChat.panelOpen = !voiceChat.panelOpen;
										else void voiceChat.joinOrCreateRoom();
									}}
									class="action-tile {voiceChat.active ? 'is-voice-active' : ''}"
								>
									<span class="action-tile-icon {voiceChat.active ? 'bg-success/15 text-success' : 'bg-fg/[0.06] text-fg-muted'}">
										<Mic class="h-4 w-4" />
									</span>
									<span>{voiceChat.active ? uiText("socialUi.inCall") : uiText("socialUi.voiceChat")}</span>
								</button>

								<a
									href="/hosting"
									class="action-tile"
								>
									<span class="action-tile-icon bg-fg/[0.06] text-fg-muted">
										<Gamepad2 class="h-4 w-4" />
									</span>
									<span>{uiText("socialUi.playTogether")}</span>
								</a>

								<button
									type="button"
									onclick={() => (activeTab = "p2p")}
									class="action-tile"
								>
									<span class="action-tile-icon bg-fg/[0.06] text-fg-muted">
										<Link2 class="h-4 w-4" />
									</span>
									<span>{uiText("socialUi.createLanRoom")}</span>
								</button>
							</div>

							<form
								class="space-y-2"
								onsubmit={(event) => {
									event.preventDefault();
									void handleAddFriend();
								}}
							>
								<div class="flex flex-col gap-2 sm:flex-row">
									<div class="relative flex-1">
										<User class="pointer-events-none absolute left-3.5 top-1/2 h-4 w-4 -translate-y-1/2 text-fg-subtle" />
										<input
											bind:this={inviteInputEl}
											type="text"
											bind:value={newFriendUsername}
											disabled={working || cloudOffline}
											placeholder={uiText("socialUi.invitePlaceholder")}
											aria-label={uiText("socialUi.invitePlaceholder")}
											class="h-11 w-full rounded-xl border border-fg/[0.1] bg-bg-subtle/75 pl-10 pr-9 text-[13px] text-fg outline-none placeholder:text-fg-subtle transition-[border-color,background-color] duration-150 focus:border-brand-500/70 focus:bg-bg-subtle"
										/>
										{#if searchingUsers}
											<LoaderCircle class="absolute right-3 top-1/2 h-4 w-4 -translate-y-1/2 animate-spin text-brand-400" />
										{/if}
									</div>
									<button
										type="submit"
										disabled={working || cloudOffline || !newFriendUsername.trim() || !friendsState.me}
										class="inline-flex h-11 shrink-0 cursor-pointer items-center justify-center gap-2 rounded-xl bg-brand-500 px-5 text-[13px] font-bold text-brand-foreground transition-[background-color,border-color,color,transform] duration-150 hover:bg-brand-400 active:scale-[0.98] disabled:cursor-not-allowed disabled:border disabled:border-fg/[0.12] disabled:bg-bg-subtle/90 disabled:text-fg-muted"
									>
										{#if working}
											<LoaderCircle class="h-3.5 w-3.5 animate-spin" />
										{/if}
										<span>{uiText("socialUi.invite")}</span>
										<ArrowRight class="h-3.5 w-3.5" />
									</button>
								</div>

								{#if suggestions.length > 0}
									<div class="grid gap-2 pt-1 sm:grid-cols-2">
										{#each suggestions.slice(0, 4) as suggestion (suggestion.id)}
											<div class="flex items-center justify-between gap-2.5 rounded-sm border border-fg/10 bg-transparent p-2">
												<div class="flex min-w-0 items-center gap-2.5">
													<Character3DAvatar username={suggestion.username} avatarUrl={suggestion.avatarUrl} headSizeClass="h-9 w-9" miniSizeClass="h-10 w-6" />
													<div class="min-w-0">
														<p class="truncate text-xs font-semibold text-fg">{suggestion.username}</p>
														<p class="font-mono text-[10px] text-fg-subtle">#{suggestion.id.slice(0, 8)}</p>
													</div>
												</div>
												<button
													type="button"
													disabled={working}
													onclick={() => handleAddFriend(suggestion)}
													class="inline-flex h-10 shrink-0 cursor-pointer items-center gap-1 rounded-xs bg-brand-500 px-2.5 text-[11px] font-semibold text-brand-foreground hover:bg-brand-400"
												>
													<UserPlus class="h-3 w-3" />
													{uiText("socialUi.add")}
												</button>
											</div>
										{/each}
									</div>
								{:else if searchError}
									<p class="text-xs text-danger">{searchError}</p>
								{/if}
							</form>

							{#if !voiceChat.active && (voiceChat.micError || voiceChat.screenError)}
								<div role="alert" class="flex flex-wrap items-center justify-between gap-3 rounded-sm border border-warning/35 bg-warning/10 px-3.5 py-2.5 text-xs text-warning">
									<p class="min-w-0 flex-1 font-medium">{voiceChat.micError || voiceChat.screenError}</p>
									<div class="flex shrink-0 items-center gap-2">
										<button
											type="button"
											onclick={() => void voiceChat.retryPermissions()}
											class="cursor-pointer rounded-xs border border-warning/45 bg-warning/20 px-2.5 py-1 text-[11px] font-bold text-warning hover:bg-warning/30"
										>
											{uiText("socialUi.retryPermissions")}
										</button>
										<button
											type="button"
											onclick={() => voiceChat.clearPermissionErrors()}
											class="cursor-pointer rounded-xs border border-warning/25 px-2 py-1 text-[11px] font-medium text-warning/80 hover:text-warning"
										>
											{uiText("socialUi.screenClose")}
										</button>
									</div>
								</div>
							{/if}

							{#if voiceChat.active}
								<VoiceRoomPanel embedded={true} onRequestInvite={focusInviteBar} />
							{/if}
						</div>
					</section>

					{#if incomingRequests.length > 0}
						<section class="friends-surface space-y-2.5 rounded-2xl border border-brand-400/30 p-4">
							<div class="flex items-center justify-between gap-2">
								<h2 class="text-sm font-bold tracking-tight text-fg">{uiText("socialUi.incomingRequestsCount", { count: incomingRequests.length })}</h2>
								<button
									type="button"
									onclick={() => (activeTab = "pending")}
									class="cursor-pointer text-[11px] font-semibold text-fg-muted hover:text-fg"
								>
									{uiText("socialUi.viewAll")}
								</button>
							</div>
							<div class="space-y-2">
								{#each incomingRequests as req (req.id)}
									<article class="relative isolate flex items-center gap-3 overflow-hidden rounded-xl border border-fg/[0.08] bg-bg-elevated p-3">
										{#if req.cardBackground}
											<ProfileBanner src={req.cardBackground} variant="card" />
										{/if}
										<div class="relative z-10 shrink-0 {req.cardBackground ? 'profile-banner-avatar' : ''}">
											<Character3DAvatar username={req.username} avatarUrl={req.avatarUrl} status="pending" headSizeClass="h-10 w-10" miniSizeClass="h-11 w-7" />
										</div>
										<div class="min-w-0 flex-1 {req.cardBackground ? 'profile-banner-copy' : ''}">
											<p class="truncate text-sm font-semibold text-fg {req.cardBackground ? 'profile-banner-text' : ''}">{req.username}</p>
											<p class="font-mono text-[11px] {req.cardBackground ? 'text-fg/85' : 'text-fg-muted'}">#{req.id.slice(0, 8)} · {uiText("socialUi.wantsToBeFriend")}</p>
										</div>
										<div class="relative z-10 flex shrink-0 items-center gap-1.5">
											<button
												type="button"
												onclick={() => acceptFriend(req)}
												disabled={working}
												class="inline-flex h-10 cursor-pointer items-center gap-1 rounded-xl bg-brand-500 px-4 text-[13px] font-bold text-brand-foreground hover:bg-brand-400 disabled:opacity-45"
											>
												<Check class="h-3.5 w-3.5" />
												{uiText("socialUi.accept")}
											</button>
											<button
												type="button"
												onclick={() => declineFriend(req)}
												disabled={working}
												class="grid h-10 w-10 cursor-pointer place-items-center rounded-xl border border-danger/30 bg-bg-elevated text-danger hover:border-danger/50 disabled:opacity-45"
												aria-label={uiText("socialUi.decline")}
											>
												<X class="h-3.5 w-3.5" />
											</button>
										</div>
									</article>
								{/each}
							</div>
						</section>
					{/if}

					<section class="space-y-2.5">
						<div class="flex items-center justify-between">
							<h2 class="text-sm font-bold tracking-tight text-fg">{uiText("socialUi.activeAndFriends")}</h2>
							{#if sortedFriends.length > 0}
								<span class="font-mono text-[11px] text-fg-subtle">{sortedFriends.length}</span>
							{/if}
						</div>

						<div class="space-y-2">
							{#each sortedFriends as friend, idx (friend.id)}
								{@const playing = friend.status === "in_game"}
								{@const online = friend.status === "online"}
								{@const isFavourite = friendsState.favourites.includes(friend.id)}
								<article class="friends-surface friends-row-item group relative isolate flex items-center justify-between gap-3 rounded-2xl border border-fg/[0.08] px-4 py-3 transition-colors duration-150 hover:border-brand-400/35 has-[details[open]]:z-30" style="--row-i:{Math.min(idx, 8)}">
									{#if friend.cardBackground}
										<ProfileBanner src={friend.cardBackground} variant="card" />
									{/if}
									<div class="relative z-10 flex min-w-0 flex-1 items-center gap-3.5">
										<button
											type="button"
											onclick={() => publicProfile.show(friend)}
											class="shrink-0 cursor-pointer rounded-sm focus-visible:ring-2 focus-visible:ring-brand-400 {friend.cardBackground ? 'profile-banner-avatar' : ''}"
											aria-label={uiText("socialUi.viewProfileOf", { name: friend.username })}
										>
											<Character3DAvatar
												username={friend.username}
												avatarUrl={friend.avatarUrl}
												status={friend.status}
												liveMini={false}
												headSizeClass="h-11 w-11"
												miniSizeClass="h-14 w-10"
											/>
										</button>

										<div class="min-w-0 flex-1 {friend.cardBackground ? 'profile-banner-copy' : ''}">
											<div class="flex flex-wrap items-center gap-2">
												<button
													type="button"
													onclick={() => publicProfile.show(friend)}
													class="cursor-pointer truncate text-sm font-semibold text-fg transition-colors hover:text-brand-300 {friend.cardBackground ? 'profile-banner-text' : ''}"
												>
													{friendDisplayName(friend)}
												</button>
											{#if isFavourite}
												<Star aria-hidden="true" class="h-3.5 w-3.5 shrink-0 fill-warning text-warning {friend.cardBackground ? 'profile-banner-avatar' : ''}" />
											{/if}
												{#if friend.role === "owner" || (friend.membership?.plan && friend.membership.plan !== "free") || friend.tags?.length}
													<AccountBadges plan={friend.membership?.plan} role={friend.role} tags={friend.tags} />
												{/if}
											</div>
											{#if friendDisplayName(friend) !== friend.username}
											<p class="mt-0.5 truncate font-mono text-[11px] {friend.cardBackground ? 'text-fg/80' : 'text-fg-subtle'}">@{friend.username}</p>
										{/if}
										<p class="mt-1 flex items-center gap-2 text-[13px] {playing ? 'font-medium text-brand-300' : friend.cardBackground ? 'text-fg/85' : 'text-fg-muted'}">
												<span
													aria-hidden="true" class="h-2 w-2 shrink-0 {playing ? 'rotate-45 rounded-[2px] bg-brand-400' : online ? 'rounded-full bg-success' : 'rounded-full border-2 border-fg-subtle'}"
												></span>
												<span class="truncate">{friendStatusText(friend)}</span>
											</p>
										</div>
									</div>

									<div class="relative z-10 flex shrink-0 items-center gap-2">
										{#if playing && friend.serverIp}
											<button
												type="button"
												onclick={() => joinFriend(friend)}
												disabled={working}
												class="inline-flex h-10 cursor-pointer items-center gap-1.5 rounded-xl bg-brand-500 px-3.5 text-xs font-bold text-brand-foreground transition-colors hover:bg-brand-400"
											>
												<span>{uiText("socialUi.join")}</span>
												<ArrowRight class="h-3.5 w-3.5" />
											</button>
										{/if}

										{#if online || playing}
											<button
											type="button"
											onclick={() => void voiceChat.inviteFriend(friend)}
											class="inline-flex h-10 cursor-pointer items-center gap-1.5 rounded-xl border border-fg/[0.1] bg-bg-elevated px-3.5 text-xs font-semibold text-fg transition-colors hover:border-brand-400/50 hover:text-brand-300"
											title={`${uiText("socialUi.callVoice")} · ${friend.username}`}
										>
											<PhoneCall class="h-3.5 w-3.5" />
											<span>{uiText("socialUi.callVoice")}</span>
										</button>
											{/if}

										<details class="relative" data-friend-menu>
											<summary
												class="grid h-10 w-10 cursor-pointer list-none place-items-center rounded-xl border border-fg/[0.1] bg-bg-elevated text-fg-muted transition-colors hover:border-fg/[0.2] hover:text-fg"
												aria-label={uiText("socialUi.moreOptionsFor", { name: friend.username })}
											>
												<MoreHorizontal class="h-4 w-4" />
											</summary>
											<div class="absolute right-0 top-full z-30 mt-1.5 flex w-48 flex-col gap-1 rounded-2xl border border-fg/[0.1] bg-bg-elevated p-1.5 shadow-elevated">
												<button
													type="button"
													class={button({ variant: "ghost", size: "lg", block: true, class: "justify-start" })}
													onclick={(e) => {
														e.currentTarget.closest("details")?.removeAttribute("open");
														publicProfile.show(friend);
													}}
												>
													<User class="h-3.5 w-3.5" />
													{uiText("publicProfile.view")}
												</button>
												<button
													type="button"
													class={button({ variant: "ghost", size: "lg", block: true, class: "justify-start" })}
													onclick={(e) => {
														e.currentTarget.closest("details")?.removeAttribute("open");
														friendsState.toggleFavourite(friend.id);
													}}
												>
													<Star class="h-3.5 w-3.5 {isFavourite ? 'fill-warning text-warning' : ''}" />
													{isFavourite ? uiText("socialUi.removeFavorite") : uiText("socialUi.addFavorite")}
												</button>
												<button
													type="button"
													class={button({ variant: "ghost", size: "lg", block: true, class: "justify-start" })}
													onclick={(e) => {
														e.currentTarget.closest("details")?.removeAttribute("open");
														activeTab = "p2p";
													}}
												>
													<Globe class="h-3.5 w-3.5" />
													{uiText("socialUi.inviteToLan")}
												</button>
												<button
													type="button"
													class={button({ variant: "ghostDanger", size: "lg", block: true, class: "justify-start" })}
													onclick={(e) => {
														e.currentTarget.closest("details")?.removeAttribute("open");
														void removeFriend(friend.id);
													}}
												>
													<Trash2 class="h-3.5 w-3.5" />
													{uiText("friendsDesign.remove")}
												</button>
												<button
													type="button"
													class={button({ variant: "ghostDanger", size: "lg", block: true, class: "justify-start" })}
													onclick={(e) => {
														e.currentTarget.closest("details")?.removeAttribute("open");
														void blockFriend(friend);
													}}
												>
													<ShieldOff class="h-3.5 w-3.5" />
													{uiText("socialUi.block")}
												</button>
											</div>
										</details>
									</div>
								</article>
							{/each}

							{#if sortedFriends.length === 0}
								<div class="rounded-2xl border border-dashed border-fg/[0.1] bg-bg-elevated/60 px-5 py-7 text-center text-xs text-fg-muted">
									{searchQuery
										? uiText("socialUi.noFriendsForSearch", { query: searchQuery })
										: activeTab === "online"
											? uiText("socialUi.noFriendsOnline")
											: uiText("socialUi.friendsListEmpty")}
								</div>
							{/if}
						</div>
					</section>
				{/if}
			</div>

			<aside class="friends-sidebar flex min-w-0 flex-col gap-4 self-start">
				<section class="friends-surface flex flex-col overflow-hidden rounded-2xl border border-fg/[0.08]">
					<div class="relative overflow-hidden">
					<ProfileBanner src={selfBanner} variant="panel" />
					<div class="relative z-10 flex flex-col items-start px-5 pb-5 pt-20 text-left">
						<div class="flex w-full items-center justify-start gap-2">
							<Character3DAvatar
								username={selfUsername}
								skinUrl={selfSkinUrl}
								avatarUrl={selfAvatarUrl}
								cape={activeSkinStore.current.capeType ?? "none"}
								customCapeUrl={activeSkinStore.current.customCapeUrl ?? ""}
								slim={selfSlim}
								liveMini={true}
								interactiveMini={true}
								speaking={voiceChat.localSpeaking}
								status={friendsState.me ? "online" : "offline"}
								headShape="circle"
								headSizeClass="h-16 w-16"
								miniSizeClass="h-20 w-14"
								class=""
							/>
						<div class="ml-auto flex shrink-0 items-center gap-1.5">
							<button
								type="button"
								disabled={!friendsState.me}
								onclick={() => publicProfile.edit()}
								class="grid h-9 w-9 cursor-pointer place-items-center rounded-[10px] border border-white/15 bg-black/40 text-white/85 backdrop-blur-md transition-colors hover:border-brand-400/60 hover:text-white disabled:opacity-40"
								title={uiText("socialUi.editProfile")}
								aria-label={uiText("socialUi.editProfile")}
							>
								<Pencil class="h-3.5 w-3.5" />
							</button>
							<button
								type="button"
								onclick={() => (friendsState.me && !friendsState.error ? void friendsState.refresh() : void friendsState.connect())}
								disabled={friendsState.busy || !account.value}
								class="grid h-9 w-9 cursor-pointer place-items-center rounded-[10px] border border-white/15 bg-black/40 text-white/85 backdrop-blur-md transition-colors hover:border-white/30 hover:text-white disabled:opacity-40"
								title={uiText("socialUi.refreshConnection")}
								aria-label={uiText("socialUi.refreshConnection")}
							>
								{#if friendsState.busy}
									<LoaderCircle class="h-3.5 w-3.5 animate-spin" />
								{:else}
									<RefreshCw class="h-3.5 w-3.5" />
								{/if}
							</button>
						</div>
						</div>

						<h2 class="mt-3 max-w-full truncate text-lg font-bold tracking-tight text-white [text-shadow:0_1px_8px_rgb(0_0_0/0.65)]">{selfDisplayName}</h2>
						{#if selfRole === "owner" || (friendsState.ownProfile?.membership?.plan && friendsState.ownProfile.membership.plan !== "free") || friendsState.ownProfile?.tags?.length}
							<div class="relative z-10 mt-2 flex flex-wrap justify-start">
								<AccountBadges
									plan={friendsState.ownProfile?.membership?.plan}
									role={selfRole}
									tags={friendsState.ownProfile?.tags}
								/>
							</div>
						{/if}
						{#if editingStatus}
							<div class="relative z-10 mt-2 flex w-full items-center gap-1.5">
								<input
									bind:this={statusInputEl}
									type="text"
									maxlength="80"
									bind:value={statusDraft}
									disabled={savingStatus}
									placeholder={uiText("socialUi.statusPlaceholder")}
									onkeydown={(e) => {
										if (e.key === "Enter") void commitStatus();
										else if (e.key === "Escape") editingStatus = false;
									}}
									onblur={() => void commitStatus()}
									class="h-10 min-w-0 flex-1 rounded-lg border border-brand-400/55 bg-black/50 px-3 text-[13px] text-white outline-none backdrop-blur-md placeholder:text-white/50"
								/>
							</div>
						{:else if friendsState.me}
							<button
								type="button"
								onclick={startEditStatus}
								title={uiText("socialUi.statusTooltip")}
								class="group/status relative z-10 mt-2 inline-flex min-h-9 max-w-full cursor-pointer items-center justify-start gap-2 rounded-lg border border-white/10 bg-black/35 px-3 py-1 text-[13px] text-white/90 backdrop-blur-md transition-colors hover:bg-black/50 hover:text-white focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70"
							>
								<span class="h-1.5 w-1.5 shrink-0 rounded-full bg-success"></span>
								<span class="truncate">{friendsState.ownProfile?.status || uiText("socialUi.setCustomStatus")}</span>
								<Pencil class="h-3 w-3 shrink-0 opacity-0 transition-opacity group-hover/status:opacity-75" />
							</button>
						{:else}
							<p class="relative z-10 mt-2 flex items-center justify-start gap-2 text-[13px] text-white/85 [text-shadow:0_1px_6px_rgb(0_0_0/0.6)]">
								<span class="h-1.5 w-1.5 rounded-full bg-fg-subtle"></span>
								<span>{uiText("socialUi.connectSocialPrompt")}</span>
							</p>
						{/if}

						{#if isOwner}
							<a
								href="/owner"
								class="relative z-10 mt-3 inline-flex h-10 items-center gap-2 rounded-lg border border-warning/50 bg-black/40 px-4 text-xs font-bold text-warning shadow-sm backdrop-blur-md transition-colors hover:bg-black/55"
							>
								<ShieldCheck class="h-3.5 w-3.5" />
								{uiText("socialUi.ownerPanel")}
							</a>
						{/if}
					</div>
					</div>

					<div class="grid grid-cols-3 divide-x divide-fg/[0.08] border-y border-fg/[0.08] py-2.5 text-center">
						<div>
							<span class="block font-mono text-base font-bold text-fg">{totalFriends}</span>
							<span class="block text-[10px] text-fg-muted">{uiText("nav.friends")}</span>
						</div>
						<div>
							<span class="block font-mono text-base font-bold text-success">{onlineCount}</span>
							<span class="block text-[10px] text-fg-muted">{uiText("socialUi.tabOnline")}</span>
						</div>
						<div>
							<span class="block font-mono text-base font-bold text-fg">{lanWorldCount}</span>
							<span class="block text-[10px] text-fg-muted">LAN</span>
						</div>
					</div>

					<div class="space-y-4 p-5 pt-4">
						{#if friendCode}
							<div class="space-y-2">
								<span class="block text-[10px] font-bold uppercase tracking-[0.12em] text-fg-subtle">
									{uiText("friendsDesign.yourCode")}
								</span>
								<button
									type="button"
									onclick={copyCode}
									class="group flex min-h-11 w-full cursor-pointer items-center justify-between gap-2 rounded-xl border border-fg/[0.1] bg-bg-subtle/75 px-3.5 py-2.5 text-left transition-colors hover:border-brand-400/50"
								>
									<code class="min-w-0 flex-1 truncate font-mono text-xs text-fg">{friendCode}</code>
									{#if copiedCode}
										<Check class="h-3.5 w-3.5 shrink-0 text-success" />
									{:else}
										<Copy class="h-3.5 w-3.5 shrink-0 text-fg-muted group-hover:text-brand-300" />
									{/if}
								</button>
							</div>
						{:else}
							<button
								type="button"
								onclick={() => friendsState.connect()}
								disabled={friendsState.busy || !account.value}
								class={button({ variant: "primary", size: "lg", block: true })}
							>
								{#if friendsState.busy}
									<LoaderCircle class="h-3.5 w-3.5 animate-spin" />
								{:else}
									<RefreshCw class="h-3.5 w-3.5" />
								{/if}
								{uiText("socialUi.connectSocialBtn")}
							</button>
						{/if}

						<div class="space-y-3 border-t border-fg/[0.08] pt-4">
							<div class="flex items-center justify-between gap-2">
								<span class="text-[11px] font-bold uppercase tracking-[0.12em] text-fg">
									{labelOr("socialUi.coopTitle", "CO-OP & SERVIDORES")}
								</span>
							</div>

							<div class="space-y-2">
								<button
									type="button"
									onclick={() => (activeTab = "p2p")}
									class="flex h-11 w-full cursor-pointer items-center justify-between rounded-xl bg-brand-500 px-4 text-[13px] font-semibold text-brand-foreground transition-colors duration-150 hover:bg-brand-400 active:scale-[0.98]"
								>
									<span class="inline-flex items-center gap-2">
										<Globe class="h-4 w-4" />
										{uiText("friendsDesign.openRoom")}
									</span>
									<ArrowRight class="h-4 w-4" />
								</button>

								<a
									href="/hosting/server"
									class="flex h-11 w-full items-center justify-between rounded-xl border border-fg/[0.1] bg-bg-subtle/80 px-4 text-[13px] font-semibold text-fg transition-colors duration-150 hover:border-fg/[0.2] hover:bg-bg-subtle"
								>
									<span class="inline-flex items-center gap-2">
										<Server class="h-4 w-4 text-fg-muted" />
										{uiText("localServer.manage")}
									</span>
									<ArrowRight class="h-4 w-4 text-fg-muted" />
								</a>
							</div>
						</div>
					</div>
				</section>

				{#if localContacts.length}
					<details class="friends-surface rounded-2xl border border-fg/10 p-4 text-xs text-fg-muted">
						<summary class="cursor-pointer font-semibold text-fg">
							{uiText("ui.0258395a2887b1f4")}{localContacts.length})
						</summary>
						<p class="my-2.5 leading-relaxed">{uiText("ui.408b9eb2fb314ad0")}</p>
						<div class="flex flex-wrap gap-1.5">
							{#each localContacts as name}
								<button
									type="button"
									class={button({ variant: "ghostBrand", size: "lg" })}
									onclick={() => {
										newFriendUsername = name;
										focusInviteBar();
									}}
								>
									{name}
								</button>
							{/each}
						</div>
					</details>
				{/if}
			</aside>
		</div>
	{/if}
</div>

{#if showPartyInviteModal}
	<div
		class="fixed inset-0 z-[220] flex items-center justify-center bg-bg-overlay/80 p-4"
		role="dialog"
		aria-modal="true"
		aria-label={uiText("socialUi.inviteToPartyTitle")}
		tabindex="-1"
		onclick={(e) => { if (e.target === e.currentTarget) showPartyInviteModal = false; }}
		onkeydown={(e) => { if (e.key === "Escape") showPartyInviteModal = false; }}
	>
		<div class="w-full max-w-md overflow-hidden rounded-2xl border border-fg/[0.1] bg-bg-elevated shadow-2xl">
			<div class="flex items-center justify-between border-b border-fg/[0.08] px-5 py-4">
				<div>
					<h3 class="text-sm font-bold text-fg">{uiText("socialUi.inviteToPartyTitle")}</h3>
					<p class="mt-0.5 text-[11px] text-fg-muted">
						{uiText("socialUi.inviteToPartyDesc")}
					</p>
				</div>
				<button
					type="button"
					onclick={() => (showPartyInviteModal = false)}
					class="grid h-10 w-10 cursor-pointer place-items-center rounded-xl text-fg-muted transition-colors hover:bg-fg/[0.08] hover:text-fg"
					aria-label={uiText("socialUi.screenClose")}
				>
					<X class="h-4 w-4" />
				</button>
			</div>

			<div class="space-y-3 p-4">
				<div class="relative">
					<Search class="pointer-events-none absolute left-3 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-fg-subtle" />
					<input
						type="text"
						bind:value={partyInviteSearch}
						placeholder={uiText("socialUi.filterFriends")}
						class="h-9 w-full rounded-xl border border-fg/[0.1] bg-bg-subtle/75 pl-9 pr-3 text-xs text-fg outline-none placeholder:text-fg-subtle focus:border-brand-500/70"
					/>
				</div>

				<div class="max-h-72 space-y-2 overflow-y-auto custom-scrollbar pr-1">
					{#if invitableFriends.length === 0}
						<div class="rounded-xl border border-fg/[0.08] bg-bg-subtle/50 p-6 text-center">
							<p class="text-xs font-semibold text-fg">{uiText("socialUi.noFriendsFound")}</p>
							<p class="mt-1 text-[11px] text-fg-muted">{uiText("socialUi.addFriendsFirst")}</p>
							<button
								type="button"
								onclick={focusInviteBar}
								class="mt-3 inline-flex h-10 cursor-pointer items-center gap-1.5 rounded-xl bg-brand-500 px-3 text-xs font-bold text-brand-foreground hover:bg-brand-400"
							>
								<UserPlus class="h-3.5 w-3.5" />
								{uiText("socialUi.addFriend")}
							</button>
						</div>
					{:else}
						{#each invitableFriends as friend (friend.id)}
							{@const inParty = voiceChat.participants.some((p) => p.id === friend.id)}
							<div class="flex items-center justify-between gap-3 rounded-xl border border-fg/[0.08] bg-transparent px-3 py-2.5">
								<div class="flex min-w-0 items-center gap-2.5">
									<Character3DAvatar
										username={friend.username}
										avatarUrl={friend.avatarUrl}
										status={friend.status}
										liveMini={false}
										headSizeClass="h-9 w-9"
										miniSizeClass="h-11 w-7"
									/>
									<div class="min-w-0">
										<p class="truncate text-xs font-semibold text-fg">{friendDisplayName(friend)}</p>
										<p class="flex items-center gap-1.5 text-[10px] text-fg-muted">
											<span class="h-1.5 w-1.5 rounded-full {friend.status === 'online' || friend.status === 'in_game' ? 'bg-success' : 'bg-fg-subtle'}"></span>
											<span class="truncate">{friendStatusText(friend)}</span>
										</p>
									</div>
								</div>
								{#if inParty}
									<span class="inline-flex h-10 shrink-0 items-center gap-1 rounded-sm border border-success/35 bg-success/15 px-2.5 text-[11px] font-bold text-success">
										<Check class="h-3.5 w-3.5" />
										{uiText("socialUi.inParty")}
									</span>
								{:else}
									<button
										type="button"
										disabled={invitingFriendId !== null}
										onclick={() => void inviteFriendToParty(friend)}
										class="inline-flex h-10 shrink-0 cursor-pointer items-center gap-1.5 rounded-sm bg-brand-500 px-3 text-[11px] font-bold text-brand-foreground transition-opacity hover:opacity-95 disabled:opacity-50"
									>
										{#if invitingFriendId === friend.id}
											<LoaderCircle class="h-3.5 w-3.5 animate-spin" />
											{uiText("socialUi.sending")}
										{:else}
											<PhoneCall class="h-3.5 w-3.5" />
											{uiText("socialUi.invite")}
										{/if}
									</button>
								{/if}
							</div>
						{/each}
					{/if}
				</div>
			</div>
		</div>
	</div>
{/if}

<style>
	.friends-surface {
		background: rgb(var(--bg-elevated));
		box-shadow: 0 8px 24px -16px rgb(0 0 0 / 0.55);
	}
	.friends-worm {
		transform-origin: 0 0;
		will-change: transform;
	}
	.friends-worm.is-ready {
		transition: opacity 150ms ease;
	}
	@media (prefers-reduced-motion: reduce) {
		:global(html:not(.force-ui-motion)) .friends-worm.is-ready {
			transition: none;
		}
	}
	.friends-tab {
		position: relative;
		z-index: 1;
		display: inline-flex;
		align-items: center;
		gap: 6px;
		min-height: 36px;
		padding: 7px 12px;
		font-size: 13.5px;
		font-weight: 500;
		color: rgb(var(--fg-muted));
		cursor: pointer;
		border-radius: 10px;
		border: 1px solid transparent;
		background: transparent;
		transition: color 140ms ease, background-color 140ms ease;
	}
	.friends-tab:focus-visible { outline: none; box-shadow: 0 0 0 2px rgb(var(--brand-400) / 0.7); }
	.friends-row-item { animation: friends-row-in 280ms cubic-bezier(0.16, 1, 0.3, 1) both; animation-delay: calc(var(--row-i, 0) * 30ms); }
	@keyframes friends-row-in { from { opacity: 0; translate: 0 7px; } to { opacity: 1; translate: 0 0; } }
	:global(html.no-ui-motion) .friends-row-item, :global(html.no-anim) .friends-row-item { animation: none; }
	@media (prefers-reduced-motion: reduce) { :global(html:not(.force-ui-motion)) .friends-row-item { animation: none; } }
	.friends-tab:hover {
		color: rgb(var(--fg));
		background: rgb(var(--fg) / 0.06);
	}
	.friends-tab.is-active {
		color: rgb(var(--fg));
		font-weight: 600;
	}
	.friends-grid {
		grid-template-columns: minmax(0, 1fr) 320px;
	}
	.friends-sidebar {
		min-height: 0;
	}
	.action-tile {
		display: flex;
		flex-direction: row;
		align-items: center;
		justify-content: center;
		gap: 8px;
		min-height: 44px;
		padding: 8px 12px;
		border-radius: 12px;
		border: 1px solid rgb(var(--fg) / 0.09);
		background: rgb(var(--bg-subtle) / 0.65);
		color: rgb(var(--fg));
		font-size: 12px;
		font-weight: 600;
		cursor: pointer;
		transition: border-color 150ms ease, background-color 150ms ease, transform 150ms ease;
	}
	.action-tile:hover {
		border-color: rgb(var(--brand-400) / 0.45);
		background: rgb(var(--bg-subtle) / 0.92);
	}
	.action-tile.is-voice-active {
		border-color: rgb(var(--success) / 0.45);
		background: rgb(var(--success) / 0.12);
		color: rgb(var(--success));
	}
	.action-tile-icon {
		display: grid;
		place-items: center;
		width: 30px;
		height: 30px;
		border-radius: 10px;
	}
	.lux-invite-btn {
		background: rgb(var(--brand-500));
	}
	.lux-invite-btn:hover {
		background: rgb(var(--brand-400));
	}
	.character-showcase {
		background: transparent;
		box-shadow: none;
	}
	summary::-webkit-details-marker {
		display: none;
	}
	@media (max-width: 1040px) {
		.friends-grid {
			grid-template-columns: minmax(0, 1fr);
		}
	}
</style>
