<script lang="ts">
	import { friendsState } from "$lib/stores/friends.svelte";
	import AccountBadges from "$lib/components/ui/AccountBadges.svelte";
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { lastSeenLabel } from "$lib/utils/lastSeen";
	import {
		Gamepad2,
		ArrowUpRight,
		Star,
		Trash2,
		Clock3,
		Copy,
		Check,
		Radio,
		MoreHorizontal,
		ShieldOff,
		User
	} from "lucide-svelte";
	import MinecraftAvatar from "$lib/components/ui/MinecraftAvatar.svelte";
	import { button } from "$lib/components/ui/button";
	import { toast } from "$lib/stores/toasts.svelte";
	import { publicProfile } from "$lib/stores/publicProfile.svelte";
	import type { Friend } from "$lib/api/social";
	import { friendDisplayName } from "$lib/api/social";
	import { settings } from "$lib/stores/settings.svelte";
	import { isAnimatedImage } from "$lib/utils/animatedImage";
	import { appState } from "$lib/stores/app.svelte";
	import { onMount } from "svelte";

	let {
		friend,
		favourite = false,
		busy = false,
		onJoin,
		onFavourite,
		onRemove,
		onInvite,
		onBlock
	}: {
		friend: Friend;
		favourite?: boolean;
		busy?: boolean;
		onJoin: () => void;
		onFavourite: () => void;
		onRemove: () => void;
		onInvite?: () => void;
		onBlock?: () => void;
	} = $props();

	const playing = $derived(friend.status === "in_game");
	const online = $derived(friend.status === "online");
	const displayName = $derived(friendDisplayName(friend));
	const activity = $derived(
		playing
			? `${friend.activity || "Minecraft"}${friend.mcVersion ? " · " + friend.mcVersion : ""}`
			: friend.profileStatus ||
					(online ? uiText("friendsDesign.onlineLauncher") : lastSeenLabel(friend.lastSeen))
	);
	let copiedIp = $state(false);
	let menu: HTMLDetailsElement | undefined = $state();
	let menuOpen = $state(false);
	let visible = $state(false);
	let foreground = $state(true);
	let reducedMotion = $state(false);

	const animateBackground = $derived(
		foreground &&
			!appState.isGameRunning &&
			!appState.isLaunching &&
			settings.value.animations !== false &&
			!settings.value.performanceMode &&
			(!reducedMotion || settings.value.respectReducedMotion === false)
	);

	const cardBackground = $derived(
		visible &&
			friend.membership?.plan === "pro" &&
			(!friend.membership.expiresAt || friend.membership.expiresAt * 1000 > Date.now()) &&
			friend.profileStyle?.cardBackground === "cover" &&
			friend.cardBackground &&
			(!isAnimatedImage(friend.cardBackground) || animateBackground)
			? friend.cardBackground
			: undefined
	);

	function profileVisibility(value: boolean) {
		visible = value;
		friendsState.profileVisibility(friend.id, value);
	}

	onMount(() => {
		const query = matchMedia("(prefers-reduced-motion: reduce)");
		const motion = () => {
			reducedMotion = query.matches;
		};
		const visibility = () => {
			foreground = !document.hidden;
		};
		motion();
		visibility();
		query.addEventListener("change", motion);
		document.addEventListener("visibilitychange", visibility);
		return () => {
			query.removeEventListener("change", motion);
			document.removeEventListener("visibilitychange", visibility);
		};
	});

	async function copyIp() {
		if (!friend.serverIp) return;
		const addr = `${friend.serverIp}:${friend.serverPort || 25565}`;
		try {
			await navigator.clipboard.writeText(addr);
			copiedIp = true;
			setTimeout(() => {
				copiedIp = false;
			}, 2000);
		} catch (error) {
			toast(String(error), "error");
		}
	}

	function action(callback: () => void) {
		if (menu) menu.open = false;
		callback();
	}
</script>

<article
	class="friend-row group relative isolate flex flex-col justify-between gap-3.5 overflow-visible rounded-2xl border p-4 transition-all {playing
		? 'border-brand-400/40 bg-bg-elevated'
		: online
			? 'border-fg/12 bg-bg-elevated hover:border-brand-400/40'
			: 'border-fg/[0.07] bg-bg-subtle/40 hover:border-fg/18 hover:bg-bg-elevated/80'}"
>
	<!-- Status Left Rail Accent -->
	<span
		aria-hidden="true"
		class="pointer-events-none absolute bottom-3 left-0 top-3 w-[3px] rounded-r-full {playing
			? 'bg-brand-400'
			: online
				? 'bg-success shadow-[0_0_8px_rgba(34,197,94,0.55)]'
				: 'bg-fg/10'}"
	></span>

	{#if cardBackground}
		<div aria-hidden="true" class="pointer-events-none absolute inset-0 -z-10 overflow-hidden rounded-[inherit]">
			<img src={cardBackground} alt="" decoding="async" class="h-full w-full object-cover opacity-40" />
			<div class="absolute inset-0 bg-gradient-to-r from-bg-elevated/95 via-bg-elevated/85 to-bg-elevated/45"></div>
		</div>
	{/if}

	<!-- Main Info Row -->
	<div class="flex items-start gap-3.5 pl-1">
		<button
			type="button"
			onclick={() => publicProfile.show(friend)}
			class="friend-avatar-btn shrink-0 cursor-pointer rounded-2xl focus-visible:ring-2 focus-visible:ring-brand-400"
			aria-label={`${uiText("publicProfile.view")}: ${friend.username}`}
		>
			<MinecraftAvatar
				onVisibility={profileVisibility}
				username={friend.username}
				avatarUrl={friend.avatarUrl}
				profileStyle={friend.profileStyle}
				status={friend.status}
				{activity}
				lastSeen={friend.lastSeen}
				class="h-12 w-12"
			/>
		</button>

		<div class="min-w-0 flex-1">
			<div class="flex flex-wrap items-center gap-1.5">
				<h3 class="truncate text-sm font-bold tracking-tight text-fg">
					<button
						type="button"
						class="cursor-pointer transition-colors hover:text-brand-300"
						onclick={() => publicProfile.show(friend)}
					>
						{displayName}
					</button>
				</h3>
				{#if playing}
					<span class="inline-flex items-center gap-1 rounded-full border border-brand-400/40 bg-brand-500/12 px-2 py-0.5 text-[10px] font-bold text-brand-300">
						<span class="h-1.5 w-1.5 animate-pulse rounded-full bg-brand-400"></span>
						{uiText("ui.982d4bbcc310b45d")}
					</span>
				{:else if online}
					<span class="inline-flex items-center gap-1 rounded-full border border-success/25 bg-success/10 px-2 py-0.5 text-[10px] font-semibold text-success">
						<span aria-hidden="true" class="h-1.5 w-1.5 rounded-full bg-success"></span>
						{uiText("rightSidebar.online")}
					</span>
				{:else}
					<span class="inline-flex items-center gap-1 rounded-full border border-fg/15 bg-fg/[0.05] px-2 py-0.5 text-[10px] font-semibold text-fg-muted">
						<span aria-hidden="true" class="h-1.5 w-1.5 rounded-full border border-fg-subtle"></span>
						{uiText("rightSidebar.offline")}
					</span>
				{/if}
			</div>

			{#if displayName !== friend.username}
				<p class="mt-0.5 truncate font-mono text-[11px] text-fg-subtle">@{friend.username}</p>
			{/if}

			{#if friend.role === "owner" || (friend.membership?.plan !== undefined && friend.membership.plan !== "free") || friend.tags?.length}
				<div class="mt-1.5">
					<AccountBadges plan={friend.membership?.plan} role={friend.role} tags={friend.tags} />
				</div>
			{/if}

			<p class="mt-2 flex min-w-0 items-center gap-1.5 text-xs {playing ? 'font-medium text-brand-300' : 'text-fg-muted'}">
				{#if playing}
					<Gamepad2 class="h-3.5 w-3.5 shrink-0 text-brand-400" />
				{:else if friend.status === "offline"}
					<Clock3 class="h-3.5 w-3.5 shrink-0 text-fg-subtle" />
				{/if}
				<span class="truncate">{activity}</span>
			</p>
			{#if friend.status === "offline" && friend.profileStatus}
				<p class="mt-0.5 text-[10px] text-fg-subtle">{lastSeenLabel(friend.lastSeen)}</p>
			{/if}
		</div>

		<!-- Quick Star + More Menu in top-right -->
		<div class="flex shrink-0 items-center gap-0.5">
			<button
				type="button"
				class="grid h-10 w-10 cursor-pointer place-items-center rounded-lg text-fg-subtle transition-colors hover:bg-fg/10 hover:text-warning"
				aria-label={uiText("friendsDesign.favourite", { name: friend.username })}
				aria-pressed={favourite}
				title={uiText("friendsDesign.favourite", { name: friend.username })}
				onclick={onFavourite}
				disabled={busy}
			>
				<Star class="h-3.5 w-3.5 {favourite ? 'fill-warning text-warning' : ''}" />
			</button>

			<details bind:this={menu} class="relative" ontoggle={(event) => (menuOpen = event.currentTarget.open)}>
				<summary
					aria-expanded={menuOpen}
					onkeydown={(event) => {
						if (event.key === "Escape" && menu) menu.open = false;
					}}
					aria-label={uiText("friendsDesign.more", { name: friend.username })}
					class="grid h-8 w-8 cursor-pointer list-none place-items-center rounded-lg text-fg-subtle transition-colors hover:bg-fg/10 hover:text-fg focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400"
				>
					<MoreHorizontal class="h-4 w-4" />
				</summary>
				<div class="friend-menu absolute right-0 top-full z-30 mt-1.5 flex w-52 flex-col gap-1 rounded-xl border border-fg/15 bg-bg-elevated p-1.5 shadow-xl">
					<button
						type="button"
						class={button({ variant: "ghost", size: "lg", block: true, class: "justify-start" })}
						onclick={() => action(() => publicProfile.show(friend))}
					>
						<User class="h-3.5 w-3.5" />
						{uiText("publicProfile.view")}
					</button>
					{#if friend.serverIp}
						<button
							type="button"
							class={button({ variant: "ghost", size: "lg", block: true, class: "justify-start" })}
							onclick={() => {
								if (menu) menu.open = false;
								void copyIp();
							}}
						>
							{#if copiedIp}
								<Check class="h-3.5 w-3.5 text-success" />
							{:else}
								<Copy class="h-3.5 w-3.5" />
							{/if}
							{uiText("ui.0fdea38f1bf25778")}
						</button>
					{/if}
					<button
						type="button"
						class={button({ variant: "ghostDanger", size: "lg", block: true, class: "justify-start" })}
						aria-label={uiText("ui.dbcc6acb9e61a47c", { arg0: friend.username })}
						onclick={() => action(onRemove)}
						disabled={busy}
					>
						<Trash2 class="h-3.5 w-3.5" />
						{uiText("friendsDesign.remove")}
					</button>
					{#if onBlock}
						<button
							type="button"
							class={button({ variant: "ghostDanger", size: "lg", block: true, class: "justify-start" })}
							onclick={() => onBlock && action(onBlock)}
							disabled={busy}
						>
							<ShieldOff class="h-3.5 w-3.5" />
							{uiText("ui.096dc9d4b0204272")}
						</button>
					{/if}
				</div>
			</details>
		</div>
	</div>

	<!-- Context-Aware Action Footer (only shown when relevant action exists) -->
	{#if (playing && friend.serverIp) || (online && onInvite)}
		<div class="flex items-center justify-end gap-2 border-t border-fg/[0.08] pt-3 pl-1">
			{#if playing && friend.serverIp}
				<button
					type="button"
					class="inline-flex h-10 flex-1 cursor-pointer items-center justify-center gap-1.5 rounded-xl bg-brand-500 px-3 text-xs font-bold text-brand-foreground shadow-sm transition-colors hover:bg-brand-400"
					onclick={onJoin}
					disabled={busy}
				>
					{uiText("ui.e551687514b0b026")}
					<ArrowUpRight class="h-3.5 w-3.5" />
				</button>
			{:else if online && onInvite}
				<button
					type="button"
					class="inline-flex h-10 flex-1 cursor-pointer items-center justify-center gap-1.5 rounded-xl border border-brand-400/35 bg-brand-500/10 px-3 text-xs font-semibold text-brand-300 transition-colors hover:border-brand-400/60 hover:bg-brand-500/18"
					onclick={onInvite}
					disabled={busy}
				>
					<Radio class="h-3.5 w-3.5" />
					{uiText("ui.4152017c72674d9d")}
				</button>
			{/if}
		</div>
	{/if}
</article>

<style>
	.friend-row {
		transition:
			border-color 200ms ease,
			box-shadow 240ms ease,
			background-color 200ms ease,
			translate 240ms cubic-bezier(0.16, 1, 0.3, 1);
	}
	.friend-row:hover {
		translate: 0 -2px;
		box-shadow: 0 14px 30px -12px rgb(0 0 0 / 0.45);
	}
	.friend-avatar-btn {
		transition: transform 240ms cubic-bezier(0.16, 1, 0.3, 1);
	}
	.friend-row:hover .friend-avatar-btn {
		transform: scale(1.05);
	}
	summary::-webkit-details-marker {
		display: none;
	}
	:global(html.has-custom-wallpaper) .friend-menu {
		background-color: rgb(var(--bg-elevated) / 0.96) !important;
	}
	:global(html.no-ui-motion) .friend-row,
	:global(html.no-anim) .friend-row,
	:global(html.no-ui-motion) .friend-avatar-btn,
	:global(html.no-anim) .friend-avatar-btn {
		transition: none;
		translate: none;
		transform: none;
	}
	@media (prefers-reduced-motion: reduce) {
		:global(html:not(.force-ui-motion)) .friend-row,
		:global(html:not(.force-ui-motion)) .friend-avatar-btn {
			transition: none;
			translate: none;
			transform: none;
		}
	}
</style>
