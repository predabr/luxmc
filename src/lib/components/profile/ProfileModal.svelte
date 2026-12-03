<script lang="ts">
	import MembershipCard from "./MembershipCard.svelte";
	import AccountBadges from "$lib/components/ui/AccountBadges.svelte";
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { button as launcherButton } from "$lib/components/ui/button";
	import { luxAccountLogout } from "$lib/api/luxAccount";
	import { cloudAccount } from "$lib/stores/cloudAccount.svelte";
	import {
		Copy,
		Check,
		LogOut,
		X,
		ShieldCheck,
		Gamepad2,
		Shirt,
		Clock,
		Layers,
		Pencil
	} from "lucide-svelte";
	import { account, saveCurrentAccount } from "$lib/stores/account.svelte";
	import { friendsState } from "$lib/stores/friends.svelte";
	import { publicProfile } from "$lib/stores/publicProfile.svelte";
	import { activeSkinStore } from "$lib/stores/skin.svelte";
	import MicrosoftLogo from "$lib/components/ui/MicrosoftLogo.svelte";
	import { gamingStats } from "$lib/stores/gamingStats.svelte";
	import { toast } from "$lib/stores/toasts.svelte";
	import { goto } from "$app/navigation";
	import { profiles } from "$lib/stores/profiles.svelte";
	import { authRenameOffline } from "$lib/api/auth";
	import { isOwnerRole, resolveRole } from "$lib/utils/owner";
	import { focusTrap } from "$lib/utils/focusTrap";

	function portal(node: HTMLElement) {
		document.body.appendChild(node);
		return {
			destroy() {
				node.remove();
			}
		};
	}

	let { onClose }: { onClose: () => void } = $props();

	let currentUsername = $derived(account.value?.username || "Gamer");
	let isEditingNick = $state(false);
	let editedNick = $state(account.value?.username || "");
	let copiedId = $state(false);
	let isLuxmc = $derived(Boolean(account.value?.id.startsWith("luxmc:")));
	let isMicrosoft = $derived(
		!isLuxmc && Boolean(account.value?.minecraftToken && account.value.minecraftToken.length > 30)
	);
	let resolvedRole = $derived(resolveRole(friendsState.ownProfile?.role ?? friendsState.me?.role, friendsState.ownProfile ?? friendsState.me ?? account.value));
	let isOwner = $derived(isOwnerRole(friendsState.ownProfile?.role ?? friendsState.me?.role, friendsState.ownProfile ?? friendsState.me ?? account.value));

	async function handleSaveNick() {
		if (account.value?.id.startsWith("luxmc:")) {
			toast(uiText("ui.a33b204315ed7848"), "info");
			return;
		}
		const trimmed = editedNick.trim();
		if (!trimmed) {
			toast(uiText("ui.30ebf8e2f3c1346e"), "error");
			return;
		}
		if (!/^[A-Za-z0-9_]{3,16}$/.test(trimmed)) {
			toast(uiText("profileCard.nicknameRule"), "error");
			return;
		}
		if (account.value) {
			try {
				await authRenameOffline(account.value.id, trimmed);
			} catch (error) {
				toast(String(error), "error");
				return;
			}
			const updated = {
				...account.value,
				username: trimmed
			};
			account.value = updated;
			await saveCurrentAccount(updated);
		}
		isEditingNick = false;
	}

	async function handleCopyId() {
		const idToCopy =
			friendsState.me ? `${friendsState.me.username}#${friendsState.me.id.slice(0, 8)}` : account.value?.uuid;
		if (!idToCopy) return;
		try {
			await navigator.clipboard.writeText(idToCopy);
			copiedId = true;
			toast("Identificação copiada!", "success");
			setTimeout(() => {
				copiedId = false;
			}, 2000);
		} catch (error) {
			toast(String(error), "error");
		}
	}

	async function handleLogout() {
		const id = account.value?.id;
		if (id?.startsWith("luxmc:")) {
			try {
				await luxAccountLogout(id);
			} catch {}
		}
		friendsState.disconnect();
		account.clear();
		onClose();
		goto("/");
	}

	function handleNavigateSkins() {
		onClose();
		goto("/skins");
	}
</script>

<div
	use:portal
	class="fixed inset-0 z-[1000] flex items-center justify-center bg-bg-overlay/75 p-4 backdrop-blur-md"
		role="dialog"
		use:focusTrap
		aria-modal="true"
		aria-labelledby="profile-modal-heading"
		tabindex="-1"
		onclick={(e) => {
			if (e.target === e.currentTarget) onClose();
		}}
		onkeydown={(e) => {
			if (e.key === "Escape") {
				e.stopPropagation();
				onClose();
			}
		}}
	>
		<div class="profile-sheet relative flex max-h-[92vh] w-full max-w-[476px] flex-col overflow-hidden rounded-lg border border-fg/12 bg-bg-elevated text-fg shadow-elevated select-none">
			<header class="flex items-center justify-between px-6 pt-5 pb-3">
				<h2 id="profile-modal-heading" class="text-lg font-bold tracking-tight text-fg">
					{uiText("profileCard.title")}
				</h2>
				<button
					type="button"
					onclick={onClose}
					aria-label={uiText("common.close")}
					class="grid h-8 w-8 cursor-pointer place-items-center rounded-xs text-fg-muted transition-colors hover:bg-fg/10 hover:text-fg"
				>
					<X class="h-4 w-4" />
				</button>
			</header>

			<div class="custom-scrollbar flex-1 space-y-4 overflow-y-auto px-6 pb-6 pt-1">
				<section class="profile-hero-card relative overflow-hidden rounded-md border border-fg/14 shadow-card">
					{#if friendsState.ownProfile?.banner}
						<img
							src={friendsState.ownProfile.banner}
							alt=""
							class="pointer-events-none absolute inset-0 h-full w-full object-cover opacity-90"
						/>
						<div class="pointer-events-none absolute inset-0 bg-gradient-to-t from-bg-overlay/90 via-bg-overlay/45 to-bg-overlay/25"></div>
					{:else}
						<div class="profile-hero-gradient pointer-events-none absolute inset-0" aria-hidden="true"></div>
					{/if}

					<div class="relative z-10 flex min-h-[184px] flex-col justify-between p-4">
						<div class="flex items-start justify-end">
							<button
								type="button"
								disabled={!friendsState.me}
								onclick={() => {
									onClose();
									publicProfile.edit();
								}}
								class="inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-sm border border-fg/20 bg-bg-overlay/55 px-3 text-[11px] font-semibold text-fg backdrop-blur-md transition-colors hover:border-brand-300/60 hover:bg-bg-overlay/80 disabled:opacity-50"
							>
								<Pencil class="h-3 w-3" />
								{uiText("publicProfile.edit")}
							</button>
						</div>

						<div class="flex items-center gap-4 py-1.5">
							<div class="h-[82px] w-[82px] shrink-0 overflow-hidden rounded-md border-2 border-brand-300/75 bg-bg-subtle p-1 shadow-[0_8px_24px_rgba(0,0,0,0.4)]">
								<img
									src={friendsState.ownProfile?.portrait ||
										activeSkinStore.current.avatarUrl ||
										account.value?.avatarUrl ||
										"/grass_block.png"}
									alt={uiText("ui.ca8e826d9c2ec401")}
									class="h-full w-full rounded-xs object-cover {friendsState.ownProfile?.portrait ? '' : '[image-rendering:pixelated]'}"
									onerror={(e) => {
										const image = e.currentTarget as HTMLImageElement;
										if (!image.src.endsWith("/grass_block.png")) image.src = "/grass_block.png";
									}}
								/>
							</div>
							<div class="min-w-0 flex-1">
								<h3 class="truncate text-xl font-bold leading-tight tracking-tight text-fg">
									{friendsState.ownProfile?.displayName || currentUsername}
								</h3>
								<p class="mt-0.5 truncate text-xs text-fg/80">@{currentUsername}</p>
								{#if resolvedRole === "owner" || (friendsState.ownProfile?.membership?.plan && friendsState.ownProfile.membership.plan !== "free") || friendsState.ownProfile?.tags?.length}
									<div class="mt-2">
										<AccountBadges
											role={resolvedRole}
											plan={friendsState.ownProfile?.membership?.plan}
											tags={friendsState.ownProfile?.tags}
											size="sm"
										/>
									</div>
								{/if}
							</div>
						</div>

						<div class="flex items-center justify-between gap-2 pt-1">
							{#if friendsState.ownProfile?.status}
								<p class="min-w-0 flex-1 truncate text-[11px] text-fg/85">
									{friendsState.ownProfile.status}
								</p>
							{:else}
								<span></span>
							{/if}
							<span class="inline-flex shrink-0 items-center gap-1.5 rounded-xs border border-fg/18 bg-bg-overlay/70 px-2.5 py-1 text-[10px] font-semibold text-fg/95 backdrop-blur-md">
								{#if isMicrosoft}
									<MicrosoftLogo size={11} />
									{uiText("ui.f7d65270bfce73a6")}
								{:else if isLuxmc}
									<ShieldCheck class="h-3 w-3 text-brand-400" />
									{uiText("profileCard.luxmcAccount")}
								{:else}
									<Gamepad2 class="h-3 w-3 text-fg-muted" />
									{uiText("profileCard.offlineAccount")}
								{/if}
							</span>
						</div>
					</div>
				</section>

				<div class="grid grid-cols-3 gap-2.5">
					<div class="profile-stat-card rounded-sm border border-fg/[0.09] px-3 py-3">
						<div class="flex items-center gap-2">
							<span class="grid h-6 w-6 shrink-0 place-items-center rounded-xs bg-brand-500/15 text-brand-400">
								<Clock class="h-3.5 w-3.5" />
							</span>
							<p class="truncate text-[10px] font-bold uppercase tracking-wider text-fg-muted">
								{uiText("ui.342c23f0d2a98044")}
							</p>
						</div>
						<p class="mt-2.5 text-lg font-extrabold leading-none tabular-nums tracking-tight text-fg">
							{gamingStats.formattedTotalTime}
						</p>
					</div>
					<div class="profile-stat-card rounded-sm border border-fg/[0.09] px-3 py-3">
						<div class="flex items-center gap-2">
							<span class="grid h-6 w-6 shrink-0 place-items-center rounded-xs bg-success/15 text-success">
								<Gamepad2 class="h-3.5 w-3.5" />
							</span>
							<p class="truncate text-[10px] font-bold uppercase tracking-wider text-fg-muted">
								{uiText("profileCard.today")}
							</p>
						</div>
						<p class="mt-2.5 text-lg font-extrabold leading-none tabular-nums tracking-tight text-fg">
							{gamingStats.formattedTodayTime}
						</p>
					</div>
					<div class="profile-stat-card rounded-sm border border-fg/[0.09] px-3 py-3">
						<div class="flex items-center gap-2">
							<span class="grid h-6 w-6 shrink-0 place-items-center rounded-xs bg-info/15 text-info">
								<Layers class="h-3.5 w-3.5" />
							</span>
							<p class="truncate text-[10px] font-bold uppercase tracking-wider text-fg-muted">
								{uiText("instances.title")}
							</p>
						</div>
						<p class="mt-2.5 text-lg font-extrabold leading-none tabular-nums tracking-tight text-fg">
							{profiles.list.length}
						</p>
					</div>
				</div>

				{#if isLuxmc}
					<div class="rounded-sm border border-fg/10 bg-bg-subtle/40 px-3.5 py-2.5 text-[11px] text-fg-muted" role="status">
						<p>
							{cloudAccount.busy
								? uiText("profileCard.syncing")
								: cloudAccount.ready
									? uiText("profileCard.synced")
									: uiText("profileCard.syncPending")}
						</p>
						{#if cloudAccount.error}
							<p class="mt-1.5 text-danger">{cloudAccount.error}</p>
							<button
								type="button"
								class={launcherButton({ variant: "secondary", size: "sm", class: "mt-2" })}
								onclick={() => cloudAccount.reload()}
							>
								{uiText("ui.35754d098bca5970")}
							</button>
						{/if}
					</div>
				{/if}

				<MembershipCard />

				<div class="space-y-2">
					<div class="grid grid-cols-2 gap-2.5">
						<button
							type="button"
							class="inline-flex h-10 cursor-pointer items-center justify-center gap-2 rounded-sm bg-brand-500 px-4 text-xs font-semibold text-brand-foreground transition-colors hover:bg-brand-400"
							onclick={handleNavigateSkins}
						>
							<Shirt class="h-4 w-4" />
							{uiText("ui.3eea64827771de1e")}
						</button>
						<button
							type="button"
							class="inline-flex h-10 cursor-pointer items-center justify-center gap-2 rounded-sm border border-fg/14 bg-bg-subtle/80 px-4 text-xs font-semibold text-fg transition-colors hover:border-fg/25 hover:bg-bg-subtle"
							onclick={handleCopyId}
						>
							{#if copiedId}
								<Check class="h-4 w-4 text-success" />
								Copiado
							{:else}
								<Copy class="h-4 w-4 text-fg-muted" />
								{uiText("profileCard.copyId")}
							{/if}
						</button>
					</div>

					{#if isOwner}
						<div class="grid grid-cols-2 gap-2.5">
							<a
								href="/owner"
								class="inline-flex h-9 items-center justify-center gap-1.5 rounded-sm border border-warning/35 bg-warning/10 px-3 text-xs font-semibold text-warning transition-colors hover:bg-warning/18"
								onclick={onClose}
							>
								<ShieldCheck class="h-3.5 w-3.5" />
								Painel Owner
							</a>
							<a
								href="/owner-tools"
								class="inline-flex h-9 items-center justify-center gap-1.5 rounded-sm border border-fg/14 bg-bg-subtle/65 px-3 text-xs font-semibold text-fg transition-colors hover:border-fg/25 hover:bg-bg-subtle"
								onclick={onClose}
							>
								<ShieldCheck class="h-3.5 w-3.5 text-brand-400" />
								{uiText("ownerTools.title")}
							</a>
						</div>
					{/if}
				</div>

				{#if !isMicrosoft && !isLuxmc}
					{#if isEditingNick}
						<div class="flex flex-wrap gap-2">
							<input
								aria-label={uiText("ui.b035e0876e9c5cc3")}
								class="min-w-0 flex-1 rounded-sm border border-border bg-bg/40 px-3 py-2 text-xs text-fg"
								bind:value={editedNick}
								maxlength="16"
								onkeydown={(e) => {
									if (e.key === "Enter") handleSaveNick();
								}}
							/>
							<button type="button" class={launcherButton({ variant: "primary", size: "sm" })} onclick={handleSaveNick}>
								{uiText("common.save")}
							</button>
							<button
								type="button"
								class={launcherButton({ variant: "secondary", size: "icon" })}
								aria-label={uiText("common.cancel")}
								onclick={() => (isEditingNick = false)}
							>
								<X class="h-4 w-4" />
							</button>
						</div>
					{:else}
						<button
							type="button"
							class={launcherButton({ variant: "ghost", size: "sm" })}
							onclick={() => {
								editedNick = currentUsername;
								isEditingNick = true;
							}}
						>
							<Pencil class="h-3.5 w-3.5" />
							{uiText("ui.40407a7585eaae09")}
						</button>
					{/if}
				{/if}

				<p class="px-0.5 text-[11px] leading-relaxed text-fg-muted">
					{isMicrosoft
						? uiText("profileCard.microsoftSkins")
						: isLuxmc
							? uiText("profileCard.luxmcSkins")
							: uiText("profileCard.offlineSkins")}
				</p>

				<div class="border-t border-fg/[0.08] pt-3">
					<button
						type="button"
						class="flex h-10 w-full cursor-pointer items-center justify-center gap-2 rounded-sm border border-danger/30 bg-danger/10 text-xs font-semibold text-danger transition-colors hover:bg-danger/20"
						onclick={handleLogout}
					>
						<LogOut class="h-4 w-4" />
						{uiText("ui.07b09d8a74c4c8f4")}
					</button>
				</div>
			</div>
		</div>
	</div>

<style>
	.profile-sheet {
		background:
			radial-gradient(ellipse 90% 45% at 20% 0%, rgb(var(--info) / 0.14), transparent 65%),
			radial-gradient(ellipse 70% 40% at 90% 95%, rgb(var(--amethyst-500) / 0.1), transparent 65%),
			rgb(var(--bg-elevated) / 0.98);
		animation: profile-sheet-in 220ms cubic-bezier(0.16, 1, 0.3, 1);
	}
	.profile-hero-gradient {
		background:
			radial-gradient(ellipse 85% 95% at 72% 18%, rgb(var(--info) / 0.55), transparent 62%),
			radial-gradient(ellipse 70% 85% at 15% 85%, rgb(var(--teal-500) / 0.35), transparent 60%),
			linear-gradient(135deg, rgb(var(--brand-900) / 0.8), rgb(var(--bg-subtle) / 0.95));
	}
	.profile-stat-card {
		background: linear-gradient(180deg, rgb(var(--bg-subtle) / 0.65), rgb(var(--bg) / 0.52));
		box-shadow: inset 0 1px 0 rgb(var(--fg) / 0.05);
	}
	@keyframes profile-sheet-in {
		from {
			opacity: 0;
			transform: scale(0.96) translateY(8px);
		}
		to {
			opacity: 1;
			transform: none;
		}
	}
</style>
