<script lang="ts">
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { membershipState } from "$lib/stores/membership.svelte";
	import { onMount } from "svelte";
	import { fade, fly } from "svelte/transition";
	import {
		Users,
		Plus,
		ArrowRight,
		Copy,
		Check,
		LogOut,
		LoaderCircle,
		Lock,
		Unlock,
		RefreshCw,
		Wifi,
		ShieldCheck,
		Gamepad2,
		X,
		Server,
		Radio
	} from "lucide-svelte";
	import {
		hostWorld,
		joinTunnel,
		tunnelStatus,
		stopSession,
		kickTunnelMember,
		setTunnelLocked,
		refreshTunnelInvitation,
		reconnectTunnel,
		canReconnectTunnel,
		saveTunnelServer,
		type TunnelStatus,
		type TunnelMember
	} from "$lib/api/tunnel";
	import { profiles } from "$lib/stores/profiles.svelte";
	import { settings } from "$lib/stores/settings.svelte";
	import { friendsState } from "$lib/stores/friends.svelte";
	import { friendsNavigation } from "$lib/stores/friendsNavigation.svelte";
	import { deepLinks } from "$lib/stores/deepLinks.svelte";
	import { toast } from "$lib/stores/toasts.svelte";
	import { button } from "$lib/components/ui/button";
	import AccountBadges from "$lib/components/ui/AccountBadges.svelte";
	import RoomAvatar from "./RoomAvatar.svelte";
	import { publicProfile } from "$lib/stores/publicProfile.svelte";
	import type { ProfileStyle } from "$lib/utils/profileStyle";

	let status = $state<TunnelStatus | null>(null);
	let {
		serverContext = false,
		connectionPending = false
	}: { serverContext?: boolean; connectionPending?: boolean } = $props();
	let targetProfile = $state("");
	let invitation = $state("");
	let busy = $state(false);
	let error = $state("");
	let ready = $state(false);
	let lost = $state(false);
	let copiedInvite = $state(false);
	let hadSession = false;
	let operation = 0;
	let disposed = false;
	let timer: ReturnType<typeof setTimeout>;

	const duration = $derived(
		settings.value.animations === false ||
			settings.value.performanceMode ||
			(settings.value.respectReducedMotion !== false &&
				typeof window !== "undefined" &&
				matchMedia("(prefers-reduced-motion: reduce)").matches)
			? 0
			: 240
	);

	const roomCapacity = $derived(
		membershipState.current?.plan === "pro" && (membershipState.current.expiresAt ?? 0) > Date.now() / 1000
			? 10
			: membershipState.current?.plan === "plus" && (membershipState.current.expiresAt ?? 0) > Date.now() / 1000
				? 5
				: 3
	);

	const worlds = $derived(status?.worlds ?? []);
	$effect(() => {
		if (deepLinks.lan) {
			invitation = deepLinks.lan;
			deepLinks.lan = null;
		}
	});

	function visible(
		member: TunnelMember
	): TunnelMember & { profileStyle?: ProfileStyle; role?: "owner" | "member"; tags?: string[] } {
		const friend = friendsState.list.find(
			(friend) => friend.username === member.username || friend.displayName === member.username
		);
		const own = friendsState.ownProfile;
		const self = own && (own.username === member.username || own.displayName === member.username);
		return {
			...member,
			profileStyle: self ? own.profileStyle : friend?.profileStyle,
			role: self ? own.role : friend?.role,
			tags: self ? own.tags : friend?.tags,
			displayName: self
				? own.displayName || member.username
				: friend?.displayName || member.displayName || member.username,
			avatarUrl: self ? own.portrait || member.avatarUrl : friend?.avatarUrl || member.avatarUrl
		};
	}

	onMount(() => {
		if (!serverContext) friendsNavigation.tab = "p2p";
		async function refresh() {
			if (busy || connectionPending) {
				if (!disposed) timer = setTimeout(refresh, 1000);
				return;
			}
			const revision = operation;
			try {
				const next = await tunnelStatus();
				if (disposed) return;
				if (revision !== operation || busy) {
					timer = setTimeout(refresh, 1000);
					return;
				}
				lost = hadSession && !next && !(serverContext && status?.mode === "host" && status.hostedServer);
				status = next;
				if (next) error = "";
				hadSession ||= !!next;
				ready = true;
			} catch (failure) {
				if (!disposed && revision === operation && !busy) {
					error = String(failure);
					ready = true;
				}
			}
			if (!disposed) timer = setTimeout(refresh, document.hidden ? 10000 : status ? 2500 : 5000);
		}
		void refresh();
		return () => {
			disposed = true;
			clearTimeout(timer);
		};
	});

	async function run(action: () => Promise<unknown>) {
		if (busy) return;
		operation++;
		busy = true;
		error = "";
		try {
			await action();
			const next = await tunnelStatus();
			if (!disposed) {
				status = next;
				hadSession = !!next;
				lost = false;
			}
		} catch (failure) {
			if (!disposed) error = String(failure);
		} finally {
			if (!disposed) busy = false;
		}
	}

	function formatTransport(raw: string): string {
		if (/relay/i.test(raw)) return uiText("lanRoom.transportRelay");
		if (/diret|direct/i.test(raw)) return uiText("lanRoom.transportDirect");
		if (/quic/i.test(raw)) return uiText("lanRoom.transportQuic");
		return raw;
	}

	async function copyWorldAddress(address: string | null) {
		if (!address || !/^127\.0\.0\.1:\d{1,5}$/.test(address)) return;
		try {
			await navigator.clipboard.writeText(address);
			toast(uiText("lanRoom.addressCopied"), "success");
		} catch (cause) {
			toast(String(cause), "error");
		}
	}

	async function copy() {
		const value = status?.invitation || status?.roomCode;
		if (!value) return;
		try {
			await navigator.clipboard.writeText(value);
			copiedInvite = true;
			toast(uiText("lanRoom.inviteCopied"), "success");
			setTimeout(() => {
				copiedInvite = false;
			}, 2200);
		} catch (failure) {
			error = String(failure);
		}
	}
</script>

<section class="room-panel space-y-5">
	{#if !serverContext}
		<div class="lan-surface flex flex-wrap items-center justify-between gap-4 rounded-md border border-fg/12 px-5 py-4">
			<div class="flex items-center gap-3.5">
				<span class="grid h-10 w-10 shrink-0 place-items-center rounded-sm border border-brand-400/30 bg-brand-500/12 text-brand-300">
					<Radio class="h-5 w-5" />
				</span>
				<div>
					<div class="flex flex-wrap items-center gap-2">
						<h2 class="text-base font-bold tracking-tight text-fg sm:text-lg">{uiText("lanRoom.heroTitle")}</h2>
						<span class="inline-flex items-center gap-1.5 rounded-xs border border-success/30 bg-success/10 px-2 py-0.5 text-[11px] font-semibold text-success">
							<ShieldCheck class="h-3.5 w-3.5" />
							{uiText("lanRoom.encryptedBadge")}
						</span>
					</div>
					<p class="mt-0.5 text-xs leading-relaxed text-fg-muted">
						{uiText("lanRoom.heroSubtitle")}
					</p>
				</div>
			</div>

			<a
				href="/hosting/server"
				class="inline-flex h-9 items-center gap-2 rounded-sm border border-fg/14 bg-bg/70 px-3.5 text-xs font-semibold text-fg transition-colors hover:border-brand-400/50 hover:bg-bg-subtle"
			>
				<Server class="h-4 w-4 text-brand-300" />
				{uiText("localServer.manage")}
				<ArrowRight class="h-3.5 w-3.5" />
			</a>
		</div>
	{/if}

	{#if error}
		<p role="alert" in:fade class="rounded-md border border-danger/30 bg-danger/10 p-4 text-sm text-danger">
			{error}
		</p>
	{/if}

	{#if !ready || (busy && !status)}
		<div role="status" class="lan-surface flex items-center gap-4 rounded-md border border-fg/12 p-6">
			<LoaderCircle class="h-6 w-6 animate-spin text-brand-400" />
			<div>
				<p class="font-bold text-fg">{busy ? uiText("lanRoom.connectingRoom") : uiText("lanRoom.checkingConnection")}</p>
				<p class="mt-0.5 text-xs text-fg-muted">{uiText("lanRoom.preparingTunnel")}</p>
			</div>
		</div>
	{:else if !status}
		{#if serverContext}
			<div class="rounded-md border border-dashed border-fg/15 bg-bg/35 p-5 text-sm leading-6 text-fg-muted">
				{uiText("localServer.shareHint")}
				<a href="/hosting" class="font-semibold text-brand-400 underline underline-offset-4">
					{uiText("localServer.joinInvite")}
				</a>
			</div>
		{:else}
			{#if lost}
				<div role="status" class="rounded-md border border-warning/30 bg-warning/10 p-4 text-sm text-fg">
					{uiText("lanRoom.connectionLost")}
					{#if canReconnectTunnel()}
						<button class={button({ variant: "secondary", size: "sm", class: "ml-2" })} onclick={() => run(reconnectTunnel)}>
							{uiText("lanRoom.reconnect")}
						</button>
					{/if}
				</div>
			{/if}

			<div class="grid gap-4 md:grid-cols-2" in:fly={{ y: 12, duration }}>
				<article class="lan-surface group relative flex flex-col justify-between gap-5 overflow-hidden rounded-md border border-brand-400/25 p-5 transition-colors hover:border-brand-400/50">
					<div class="space-y-4">
						<div class="flex items-center justify-between">
							<div class="grid h-10 w-10 place-items-center rounded-sm border border-brand-400/30 bg-brand-500/12 text-brand-300">
								<Plus class="h-5 w-5" />
							</div>
							<span class="rounded-xs border border-brand-400/25 bg-brand-500/10 px-2.5 py-1 text-[10px] font-bold uppercase tracking-wider text-brand-300">
								{uiText("lanRoom.upToPlayers", { count: roomCapacity })}
							</span>
						</div>
						<div>
							<h3 class="text-lg font-bold tracking-tight text-fg sm:text-xl">{uiText("lanRoom.createRoomTitle")}</h3>
							<p class="mt-1.5 text-xs leading-relaxed text-fg-muted">
								{uiText("membershipPanel.roomCapacity", { count: roomCapacity })}
							</p>
						</div>
					</div>
					<button
						type="button"
						class="lan-cta-btn inline-flex h-10 w-full cursor-pointer items-center justify-center gap-2 rounded-sm px-4 text-xs font-bold text-brand-foreground transition-opacity hover:opacity-95"
						onclick={() => run(async () => {
							if (status) {
								try { await stopSession(); } catch {}
							}
							await hostWorld();
						})}
					>
						<Plus class="h-4 w-4 stroke-[2.5]" />
						{uiText("lanRoom.createMyRoom")}
					</button>
				</article>

				<article class="lan-surface flex flex-col justify-between gap-5 rounded-md border border-fg/12 p-5 transition-colors hover:border-fg/25">
					<div class="space-y-4">
						<div class="flex items-center justify-between">
							<div class="grid h-10 w-10 place-items-center rounded-sm border border-fg/12 bg-bg-subtle/80 text-fg">
								<ArrowRight class="h-5 w-5" />
							</div>
							<span class="rounded-xs border border-fg/12 bg-bg-subtle/80 px-2.5 py-1 text-[10px] font-bold uppercase tracking-wider text-fg-muted">
								{uiText("lanRoom.quickJoinBadge")}
							</span>
						</div>
						<div>
							<h3 class="text-lg font-bold tracking-tight text-fg sm:text-xl">{uiText("lanRoom.joinRoomTitle")}</h3>
							<p class="mt-1.5 text-xs leading-relaxed text-fg-muted">
								{uiText("lanRoom.joinRoomDesc")}
							</p>
						</div>
						<label class="block">
							<span class="sr-only">{uiText("lanRoom.inviteInputLabel")}</span>
							<input
								bind:value={invitation}
								placeholder={uiText("lanRoom.inviteInputPlaceholder")}
								onkeydown={(e) => {
									if (e.key === "Enter" && invitation.trim() && !busy) {
										void run(async () => {
											if (status) {
												try { await stopSession(); } catch {}
											}
											await joinTunnel(invitation.trim());
										});
									}
								}}
								class="h-10 w-full rounded-sm border border-fg/12 bg-bg/75 px-3.5 text-xs text-fg outline-none placeholder:text-fg-subtle transition-colors focus:border-brand-400/65 focus:bg-bg"
							/>
						</label>
					</div>
					<button
						type="button"
						class="inline-flex h-10 w-full cursor-pointer items-center justify-center gap-2 rounded-sm border border-fg/14 bg-bg-subtle/80 px-4 text-xs font-semibold text-fg transition-colors hover:border-brand-400/50 hover:bg-bg-subtle disabled:cursor-not-allowed disabled:opacity-45"
						disabled={!invitation.trim()}
						onclick={() => run(async () => {
							if (status) {
								try { await stopSession(); } catch {}
							}
							await joinTunnel(invitation.trim());
						})}
					>
						{uiText("lanRoom.joinRoomButton")}
						<ArrowRight class="h-4 w-4" />
					</button>
				</article>
			</div>
		{/if}
	{:else}
		<div class="grid items-start gap-5 lg:grid-cols-[minmax(0,1fr)_20rem]" in:fly={{ y: 12, duration }}>
			<div class="space-y-5">
				<section class="lan-surface overflow-hidden rounded-md border border-fg/12">
					<div class="flex flex-wrap items-center justify-between gap-3 border-b border-fg/[0.08] bg-bg-subtle/40 p-4 sm:p-5">
						<div>
							<h2 class="text-sm font-bold tracking-tight text-fg">{uiText("lanRoom.roomConnected")}</h2>
							<p class="mt-1 flex flex-wrap items-center gap-2 text-xs text-fg-muted">
								<span class="h-2 w-2 animate-pulse rounded-full bg-success"></span>
								<span>{uiText("lanRoom.participantsCount", { current: status.members.length, max: status.maxPlayers })}</span>
								{#if status.transport}
									<span class="rounded-xs border border-brand-400/25 bg-brand-500/10 px-1.5 py-0.5 font-mono text-[10px] font-semibold uppercase text-brand-300">{formatTransport(status.transport)}</span>
								{/if}
								{#if status.pingMs !== null}
									<span class="font-mono font-semibold {status.pingMs < 60 ? 'text-success' : status.pingMs < 140 ? 'text-warning' : 'text-danger'}">{status.pingMs} ms</span>
								{/if}
							</p>
						</div>
						<button class={button({ variant: "secondary", size: "sm" })} onclick={() => run(stopSession)}>
							<LogOut class="h-4 w-4" />
							{status.hostedServer && status.mode === "host" ? uiText("dedicatedP2P.leave") : uiText("lanRoom.leave")}
						</button>
					</div>

					<div class="grid gap-3 p-4 sm:grid-cols-2 sm:p-5">
						{#each status.members as member (member.id)}
							{@const person = visible(member)}
							{@const matchedFriend = friendsState.list.find((f) => f.username === member.username || f.displayName === member.username)}
							<article
								class="flex items-center gap-3 rounded-sm border border-fg/10 bg-bg/55 p-3 transition-colors hover:border-brand-400/35"
								in:fly={{ y: 8, duration: duration ? 200 : 0 }}
							>
								<button
									type="button"
									class="flex min-w-0 flex-1 cursor-pointer items-center gap-3 text-left"
									onclick={() => {
										if (matchedFriend) {
											publicProfile.show(matchedFriend);
										} else if (friendsState.me && (friendsState.me.username === member.username || friendsState.ownProfile?.displayName === member.username)) {
											publicProfile.show(friendsState.me);
										} else {
											publicProfile.show({ id: member.id, username: member.username, avatarUrl: person.avatarUrl || undefined });
										}
									}}
								>
									<RoomAvatar member={person} />
									<div class="min-w-0 flex-1">
										<p class="truncate text-sm font-bold text-fg">{person.displayName || person.username}</p>
										<AccountBadges role={person.role} tags={person.tags} />
										<p class="mt-0.5 text-[11px] text-fg-muted">{member.isHost ? uiText("lanRoom.roomCreator") : uiText("lanRoom.connected")}</p>
									</div>
								</button>
								{#if status.mode === "host" && !member.isHost}
									<button
										aria-label={uiText("lanRoom.removeMember", { name: person.username })}
										class={button({ variant: "ghostDanger", size: "iconSm" })}
										onclick={() => run(() => kickTunnelMember(member.id))}
									>
										<X class="h-4 w-4" />
									</button>
								{/if}
							</article>
						{/each}
					</div>
					{#if status.members.length < 2}
						<p class="px-5 pb-4 text-xs text-fg-muted">{uiText("lanRoom.inviteFirstFriend")}</p>
					{/if}
				</section>

				{#if status.hostedServer}
					<section class="lan-surface space-y-4 rounded-md border border-fg/12 p-5" data-shared-server>
						<div class="flex items-center gap-3">
							<Gamepad2 class="h-5 w-5 text-brand-400" />
							<h2 class="text-base font-bold text-fg">{status.hostedServer.name}</h2>
						</div>
						<p class="text-xs text-fg-muted">
							Minecraft Java · {status.hostedServer.mcVersion} · {formatTransport(status.transport)}
						</p>
						<p class="text-xs leading-6 text-fg-muted">
							{uiText(
								status.worldReady
									? status.mode === "host"
										? "dedicatedP2P.hostHelp"
										: "dedicatedP2P.gameHelp"
									: "localServer.unavailable"
							)}
						</p>
						{#if status.localAddress && status.worldReady}
							<button
								type="button"
								class={button({ variant: "secondary", size: "sm" })}
								onclick={() => copyWorldAddress(status!.localAddress)}
							>
								<Copy class="h-4 w-4" />
								{status.localAddress}
							</button>
						{/if}
						{#if status.mode === "client"}
							<label class="block space-y-2 text-xs">
								<span class="block text-fg-muted">{uiText("localServer.minecraftInstance")}</span>
								<select
									aria-label={uiText("localServer.minecraftInstance")}
									class="h-10 w-full rounded-sm border border-fg/12 bg-bg/75 px-3 text-xs text-fg outline-none focus:border-brand-400/65"
									bind:value={targetProfile}
								>
									<option value="">{uiText("localServer.selectInstance")}</option>
									{#each profiles.list as profile}
										<option value={profile.id}>{profile.name} · {profile.mcVersion} · {profile.loader}</option>
									{/each}
								</select>
							</label>
							<button
								type="button"
								class={button({ variant: "secondary", size: "md" })}
								disabled={busy || !targetProfile || !status.worldReady}
								onclick={() =>
									run(async () => {
										await saveTunnelServer(targetProfile);
									})}
							>
								{uiText("localServer.addToMinecraft")}
							</button>
						{:else}
							<p class="text-xs leading-6 text-fg-muted">{uiText("dedicatedP2P.leaveHelp")}</p>
							<a class={button({ variant: "ghost", size: "sm" })} href="/hosting/server">
								{uiText("localServer.manage")}
							</a>
						{/if}
					</section>
				{:else}
					<section class="lan-surface rounded-md border border-fg/12 p-5">
						<div class="mb-4 flex items-center gap-3">
							<Gamepad2 class="h-5 w-5 text-brand-400" />
							<h2 class="text-sm font-bold tracking-tight text-fg">{uiText("lanRoom.squadWorlds")}</h2>
						</div>
						{#if worlds.length}
							{#each worlds as world (world.ownerId)}
								<div class="mt-3 flex flex-wrap items-center gap-3 rounded-sm border border-success/25 bg-success/[0.06] p-4">
									<Wifi class="h-5 w-5 text-success" />
									<div>
										<p class="font-bold text-fg">{world.ownerUsername}</p>
										<p class="mt-0.5 text-xs text-fg-muted">
											{world.motd} · {world.compatibility?.mcVersion || "Minecraft Java"}
										</p>
									</div>
									<span class="ml-auto rounded-xs border border-success/25 bg-success/15 px-2.5 py-0.5 text-[11px] font-semibold text-success">
										{uiText("roomConnection.shared")}
									</span>
									{#if world.localAddress}
										<button
											type="button"
											class={button({ variant: "secondary", size: "sm" })}
											onclick={() => copyWorldAddress(world.localAddress)}
										>
											<Copy class="h-4 w-4" />
											{uiText("roomConnection.copyAddress")}
										</button>
									{/if}
								</div>
							{/each}
							<p class="mt-4 text-xs leading-6 text-fg-muted">{uiText("roomConnection.directHelp")}</p>
						{:else}
							<div class="rounded-sm border border-dashed border-fg/12 bg-bg/35 p-6 text-center">
								<Wifi class="mx-auto mb-3 h-7 w-7 text-brand-400" />
								<p class="text-sm font-bold text-fg">{uiText("lanRoom.waitingWorldTitle")}</p>
								<p class="mx-auto mt-1.5 max-w-lg text-xs leading-relaxed text-fg-muted">
									{uiText("lanRoom.waitingWorldBefore")}<strong class="text-fg">{uiText("lanRoom.openToLan")}</strong>{uiText("lanRoom.waitingWorldAfter")}
								</p>
							</div>
						{/if}
					</section>
				{/if}
			</div>

			<aside class="space-y-4">
				<section class="lan-surface space-y-3.5 rounded-md border border-fg/12 p-5">
					<h2 class="text-sm font-bold text-fg">{uiText("lanRoom.inviteSquadTitle")}</h2>
					<p class="text-xs leading-relaxed text-fg-muted">
						{uiText("lanRoom.inviteSquadBefore")}<strong>{uiText("lanRoom.joinRoomTitle")}</strong>{uiText("lanRoom.inviteSquadAfter")}
					</p>
					{#if status.invitation || status.roomCode}
						<button
							type="button"
							class="lan-cta-btn inline-flex h-10 w-full cursor-pointer items-center justify-center gap-2 rounded-sm px-4 text-xs font-bold text-brand-foreground transition-opacity hover:opacity-95"
							onclick={copy}
						>
							{#if copiedInvite}
								<Check class="h-4 w-4" />
								{uiText("lanRoom.inviteCopiedShort")}
							{:else}
								<Copy class="h-4 w-4" />
								{uiText("lanRoom.copyInvite")}
							{/if}
						</button>
					{/if}
					{#if status.mode === "host"}
						<button
							class={button({ variant: "ghost", size: "sm", class: "w-full" })}
							disabled={busy}
							onclick={() => run(refreshTunnelInvitation)}
						>
							<RefreshCw class="h-4 w-4" />
							{uiText("lanRoom.refreshInvite")}
						</button>
						<p class="text-[11px] text-fg-subtle">
							{uiText("lanRoom.inviteExpiryHint")}
						</p>
						<button
							class={button({ variant: "secondary", size: "md", class: "w-full" })}
							onclick={() => run(() => setTunnelLocked(!status!.roomLocked))}
						>
							{#if status.roomLocked}
								<Unlock class="h-4 w-4" />
								{uiText("lanRoom.unlockRoom")}
							{:else}
								<Lock class="h-4 w-4" />
								{uiText("lanRoom.lockRoom")}
							{/if}
						</button>
					{/if}
				</section>

				<section class="lan-surface rounded-md border border-fg/12 p-5">
					<h2 class="text-sm font-bold text-fg">
						{status.hostedServer ? uiText("localServer.joinTitle") : uiText("lanRoom.readyIn3Steps")}
					</h2>
					{#if status.hostedServer}
						<p class="mt-3 text-xs leading-relaxed text-fg-muted">{uiText("localServer.roomHelp")}</p>
					{:else}
						<ol class="mt-3.5 space-y-3 text-xs leading-relaxed text-fg-muted">
							<li class="flex gap-2.5">
								<span class="grid h-5 w-5 shrink-0 place-items-center rounded-xs bg-brand-500/15 font-mono text-[11px] font-bold text-brand-300">1</span>
								<span>{uiText("lanRoom.step1")}</span>
							</li>
							<li class="flex gap-2.5">
								<span class="grid h-5 w-5 shrink-0 place-items-center rounded-xs bg-brand-500/15 font-mono text-[11px] font-bold text-brand-300">2</span>
								<span>{uiText("lanRoom.step2")}</span>
							</li>
							<li class="flex gap-2.5">
								<span class="grid h-5 w-5 shrink-0 place-items-center rounded-xs bg-brand-500/15 font-mono text-[11px] font-bold text-brand-300">3</span>
								<span>{uiText("lanRoom.step3")}</span>
							</li>
						</ol>
					{/if}
					<p class="mt-4 border-t border-fg/10 pt-3.5 text-[11px] leading-relaxed text-fg-subtle">
						{uiText("lanRoom.javaNotice")}
					</p>
				</section>
			</aside>
		</div>
	{/if}
</section>

<style>
	.lan-surface {
		background: linear-gradient(180deg, rgb(var(--bg-elevated) / 0.94), rgb(var(--bg-elevated) / 0.84));
		box-shadow:
			inset 0 1px 0 rgb(var(--fg) / 0.045),
			0 8px 28px rgb(0 0 0 / 0.22);
		contain: layout style;
	}
	.lan-cta-btn {
		background: linear-gradient(90deg, rgb(var(--info)), rgb(var(--brand-500)) 48%, rgb(var(--amethyst-500)));
		box-shadow: 0 4px 16px rgb(var(--brand-500) / 0.22);
	}
</style>
