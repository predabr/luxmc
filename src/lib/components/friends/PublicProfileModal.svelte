<script lang="ts">
	import { fade, scale } from "svelte/transition";
	import { quintOut } from "svelte/easing";
	import AccountBadges from "$lib/components/ui/AccountBadges.svelte";
	import Character3DAvatar from "$lib/components/friends/Character3DAvatar.svelte";
	import ProfileBanner from "$lib/components/friends/ProfileBanner.svelte";
	import { publicProfile } from "$lib/stores/publicProfile.svelte";
	import { friendsState } from "$lib/stores/friends.svelte";
	import { socialPublicProfile, socialSaveProfile, type PublicProfile, type PublicProfileDraft } from "$lib/api/social";
	import { translateUi as t } from "$lib/i18n/useTranslation.svelte";
	import { focusTrap } from "$lib/utils/focusTrap";
	import { X, Pencil, Save, LoaderCircle, Check, Undo2, AlertTriangle, Sparkles, PhoneCall, ArrowRight, Star } from "lucide-svelte";
	import { voiceChat } from "$lib/stores/voiceChat.svelte";
	import { joinWorld } from "$lib/utils/directJoin";
	import { lastSeenLabel } from "$lib/utils/lastSeen";
	import { goto } from "$app/navigation";
	import PackCollections from "./PackCollections.svelte";
	import ProfileFavourites from "./ProfileFavourites.svelte";
	import ProfileEditor from "./ProfileEditor.svelte";
	import ProfileSignature from "$lib/components/ui/ProfileSignature.svelte";
	import { defaultProfileStyle } from "$lib/utils/profileStyle";
	import { isOwnerRole, resolveRole } from "$lib/utils/owner";
	import { activeSkinStore } from "$lib/stores/skin.svelte";
	import { account } from "$lib/stores/account.svelte";

	const emptyDraft = (): PublicProfileDraft => ({
		displayName: "",
		status: "",
		description: "",
		banner: "",
		portrait: "",
		packs: [],
		packArtwork: [],
		collections: [],
		profileStyle: { ...defaultProfileStyle }
	});

	function draftOf(value: PublicProfile): PublicProfileDraft {
		return {
			profileStyle: { ...value.profileStyle },
			displayName: value.displayName,
			status: value.status,
			description: value.description,
			banner: value.banner,
			portrait: value.portrait,
			packs: [...value.packs],
			packArtwork: value.packArtwork.map((item) => ({ ...item })),
			collections: value.collections.map((collection) => ({
				...collection,
				entries: collection.entries.map((entry) => ({ ...entry }))
			}))
		};
	}

	let profile = $state<PublicProfile | null>(null);
	let draft = $state<PublicProfileDraft>(emptyDraft());
	let editing = $state(false);
	let preview = $state(false);
	let busy = $state(false);
	let processingImage = $state(false);
	let pendingImage = $state(false);
	let section = $state<"identity" | "appearance" | "showcase">("identity");
	let error = $state("");
	let saved = $state(false);
	let confirmClose = $state(false);
	let destination = $state("");
	let generation = 0;

	const dirty = $derived(
		Boolean(
			profile &&
				(draft.displayName.trim() !== profile.displayName ||
					draft.status.trim() !== profile.status ||
					draft.description.trim() !== profile.description ||
					draft.banner !== profile.banner ||
					draft.portrait !== profile.portrait ||
					JSON.stringify(draft.packs) !== JSON.stringify(profile.packs) ||
					JSON.stringify(draft.packArtwork) !== JSON.stringify(profile.packArtwork) ||
					JSON.stringify(draft.collections) !== JSON.stringify(profile.collections) ||
					JSON.stringify(draft.profileStyle) !== JSON.stringify(profile.profileStyle))
		)
	);
	const fullEditor = $derived(editing && !preview);
	const locked = $derived(busy || processingImage);
	const ownSkinUrl = $derived(
		publicProfile.own ? activeSkinStore.current.skinUrl || account.value?.skinUrl || null : null
	);
	const ownSlim = $derived(
		publicProfile.own
			? account.value?.skinVariant ? account.value.skinVariant.toLowerCase() === "slim" : activeSkinStore.current.type === "alex"
			: undefined
	);
	const ownCapeType = $derived(publicProfile.own ? (activeSkinStore.current.capeType ?? "none") : "none");
	const ownCustomCapeUrl = $derived(publicProfile.own ? (activeSkinStore.current.customCapeUrl ?? "") : "");
	const friendEntry = $derived.by(() => {
		const current = profile;
		if (!current || publicProfile.own) return null;
		return friendsState.list.find((f) => f.id === current.id) ?? null;
	});
	const friendReachable = $derived(friendEntry?.status === "online" || friendEntry?.status === "in_game");
	const friendFavourite = $derived(Boolean(profile && friendsState.favourites.includes(profile.id)));
	const hasProfileTags = $derived(
		Boolean(profile && (resolveRole(profile.role, profile) === "owner" || (profile.membership?.plan && profile.membership.plan !== "free") || profile.tags?.some((tag) => tag.trim())))
	);

	$effect(() => {
		const open = publicProfile.open;
		const id = publicProfile.target?.id;
		const own = publicProfile.own;
		const accountId = friendsState.accountId;
		const run = ++generation;
		confirmClose = false;
		destination = "";
		processingImage = false;
		pendingImage = false;
		saved = false;
		if (!open || !accountId) {
			profile = null;
			draft = emptyDraft();
			busy = false;
			return;
		}
		preview = false;
		profile = null;
		draft = emptyDraft();
		error = "";
		busy = true;
		editing = own;
		section = "identity";
		void socialPublicProfile(accountId, id)
			.then((value) => {
				if (run !== generation) return;
				const normalized = { ...value, role: resolveRole(value.role, value) };
				profile = normalized;
				draft = draftOf(normalized);
			})
			.catch((cause) => {
				if (run === generation) error = String(cause);
			})
			.finally(() => {
				if (run === generation) busy = false;
			});
	});

	function close() {
		const next = destination;
		publicProfile.close();
		if (next) void goto(next);
	}

	function requestClose(next = "") {
		if (busy && profile) return;
		destination = next;
		if (editing && (dirty || pendingImage || processingImage)) {
			confirmClose = true;
			return;
		}
		close();
	}

	function discard() {
		if (!profile || locked) return;
		draft = draftOf(profile);
		preview = false;
		editing = false;
		pendingImage = false;
		error = "";
		saved = false;
	}

	async function save() {
		if (locked || pendingImage || !profile || !dirty) return;
		busy = true;
		error = "";
		const run = generation;
		const value = $state.snapshot(draft);
		value.displayName = value.displayName.trim();
		value.status = value.status.trim();
		value.description = value.description.trim();
		try {
			await socialSaveProfile(friendsState.accountId, value);
			if (run !== generation) return;
			profile = { ...profile, ...value };
			draft = draftOf(profile);
			editing = false;
			preview = false;
			saved = true;
			await Promise.allSettled([friendsState.refreshProfile(), friendsState.refresh()]);
		} catch (cause) {
			if (run === generation) error = String(cause);
		} finally {
			if (run === generation) busy = false;
		}
	}

	function keyboard(event: KeyboardEvent) {
		if (!publicProfile.open || !editing || confirmClose) return;
		if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "s") {
			event.preventDefault();
			void save();
		}
	}
</script>

<svelte:window onkeydown={keyboard} />

{#if publicProfile.open}
	<div
		transition:fade={{ duration: 140 }}
		class="fixed inset-0 z-[180] grid place-items-center bg-black/75 p-2.5 sm:p-4"
		role="presentation"
		onclick={(event) => {
			if (event.target === event.currentTarget) requestClose();
		}}
		onkeydown={(event) => {
			if (event.key === "Escape") {
				event.stopPropagation();
				if (confirmClose) confirmClose = false;
				else requestClose();
			}
		}}
	>
		<ProfileSignature signature={draft.profileStyle} class="contents">
			<div
				transition:scale={{ start: 0.98, duration: 160, easing: quintOut }}
				use:focusTrap
				role="dialog"
				aria-modal="true"
				aria-labelledby="public-profile-title"
				tabindex="-1"
				class="profile-dialog public-player-profile relative flex max-h-[92dvh] w-full flex-col overflow-hidden rounded-[16px] border border-fg/10 bg-bg-elevated text-fg shadow-[0_24px_80px_rgb(0_0_0/0.72)] {fullEditor
					? 'max-w-[1140px]'
					: 'max-w-2xl'}"
			>
				{#if fullEditor}
					<header class="flex shrink-0 items-center justify-between gap-3 border-b border-fg/[0.07] bg-bg/30 px-5 py-3.5 sm:px-6">
						<div class="flex min-w-0 items-center gap-3">
							<span class="grid h-10 w-10 shrink-0 place-items-center rounded-[10px] bg-brand-500/15 text-brand-400">
								<Sparkles class="h-4 w-4" />
							</span>
							<div class="flex min-w-0 flex-wrap items-center gap-2.5">
								<h2 id="public-profile-title" class="truncate text-[16px] font-semibold tracking-tight text-fg">
									{t("profileStudio.title")}
								</h2>
								{#if profile}
									<span
										class="inline-flex items-center gap-1.5 rounded-[8px] px-2 py-0.5 text-[11px] font-medium {dirty || pendingImage
											? 'bg-warning/15 text-warning'
											: 'bg-success/10 text-success'}"
									>
										<span class="h-1.5 w-1.5 rounded-full {dirty || pendingImage ? 'bg-warning' : 'bg-success'}"></span>
										{pendingImage ? t("profileStudio.pendingCrop") : dirty ? t("profileStudio.unsaved") : t("profileStudio.upToDate")}
									</span>
								{/if}
							</div>
						</div>

						<button
							type="button"
							disabled={busy && !!profile}
							onclick={() => requestClose()}
							class="grid h-10 w-10 shrink-0 cursor-pointer place-items-center rounded-[10px] bg-fg/[0.05] text-fg-muted transition-colors hover:bg-fg/10 hover:text-fg disabled:opacity-45"
							aria-label={t("common.close")}
						>
							<X class="h-4 w-4" />
						</button>
					</header>
				{:else}
					<button
						type="button"
						disabled={busy && !!profile}
						onclick={() => requestClose()}
						class="absolute right-3.5 top-3.5 z-30 grid h-10 w-10 cursor-pointer place-items-center !rounded-full border border-fg/[0.12] bg-bg-elevated text-fg-muted shadow-elevated transition-colors hover:text-fg disabled:opacity-45"
						aria-label={t("common.close")}
					>
						<X class="h-4 w-4" />
					</button>
				{/if}

				<div class="custom-scrollbar min-h-0 flex-1 overflow-y-auto {fullEditor ? 'px-5 py-5 sm:px-6' : ''}">
					{#if fullEditor}
						{#if error}
							<p role="alert" class="mb-4 rounded-[10px] border border-danger/25 bg-danger/10 p-3 text-xs font-medium text-danger">{error}</p>
						{/if}
						{#if busy && !profile}
							<p role="status" class="flex min-h-56 items-center justify-center gap-2 text-sm text-fg-muted">
								<LoaderCircle class="h-4 w-4 animate-spin text-brand-400" />
								{t("common.loading")}
							</p>
						{/if}
						{#if profile}
							<ProfileEditor
								bind:draft
								{profile}
								{busy}
								canManageTags={publicProfile.own && isOwnerRole(friendsState.ownProfile?.role ?? profile?.role, friendsState.ownProfile ?? profile ?? account.value)}
								bind:processingImage
								bind:pendingImage
								bind:section
								onpreview={() => (preview = true)}
								onmanageTags={() => {
									if (isOwnerRole(friendsState.ownProfile?.role ?? profile?.role, friendsState.ownProfile ?? profile ?? account.value)) requestClose("/owner");
								}}
							/>
						{/if}
					{:else}
						<div class="profile-banner-scope relative isolate">
							<div
								data-profile-banner
								aria-hidden="true"
								class="profile-banner-frame border-b border-fg/[0.07] {profile && hasProfileTags ? 'profile-banner-frame--to-tags' : ''}"
							>
								<ProfileBanner src={draft.banner} variant="header" />
								{#if draft.banner}
									<div aria-hidden="true" class="profile-accent-line absolute inset-x-0 bottom-0 z-10 h-px"></div>
								{/if}
							</div>

							<div class="profile-body relative z-10 space-y-4 px-5 pb-6 sm:px-6">
								{#if error}
									<p role="alert" class="rounded-[10px] border border-danger/25 bg-danger/10 p-3 text-xs font-medium text-danger">{error}</p>
								{/if}
								{#if busy && !profile}
									<p role="status" class="flex min-h-56 items-center justify-center gap-2 text-sm text-fg-muted">
										<LoaderCircle class="h-4 w-4 animate-spin text-brand-400" />
										{t("common.loading")}
									</p>
								{/if}
								{#if profile}
									<div data-profile-heading class="relative -mt-14 flex flex-wrap items-end justify-between gap-4">
										<div class="flex min-w-0 items-end gap-4">
											{#if draft.portrait}
												<div data-profile-avatar class="h-24 w-24 shrink-0 overflow-hidden rounded-[14px] border-4 border-bg-elevated bg-bg-subtle shadow-elevated">
													<img src={draft.portrait} alt="" class="h-full w-full rounded-[inherit] object-cover" />
												</div>
											{:else}
												<div data-profile-avatar class="shrink-0 {draft.banner ? 'profile-banner-avatar' : ''}">
													<Character3DAvatar
														username={profile.username}
														skinUrl={ownSkinUrl}
														avatarUrl={profile.avatarUrl}
														cape={ownCapeType}
														customCapeUrl={ownCustomCapeUrl}
														slim={ownSlim}
														liveMini={true}
														interactiveMini={true}
														status={friendEntry?.status ?? "online"}
														headSizeClass="h-16 w-16"
														miniSizeClass="h-24 w-16"
													/>
												</div>
											{/if}
											<div class="min-w-0 pb-1 {draft.banner ? 'profile-banner-copy' : ''}">
												<h2 id="public-profile-title" data-profile-name class="break-words text-2xl font-semibold tracking-tight text-fg {draft.banner ? 'profile-banner-text' : ''}">
													{draft.displayName || profile.username}
												</h2>
												<p class="mt-0.5 truncate font-mono text-xs {draft.banner ? 'text-fg/80' : 'text-fg-muted'}">
													@{profile.username} · #{profile.id.slice(0, 8)}
												</p>
											{#if friendEntry}
												<p class="mt-1.5 flex items-center gap-2 text-[12px] {friendEntry.status === 'in_game' ? 'font-medium text-brand-300' : draft.banner ? 'text-fg/85' : 'text-fg-muted'}">
													<span aria-hidden="true" class="h-2 w-2 shrink-0 {friendEntry.status === 'in_game' ? 'rotate-45 rounded-[2px] bg-brand-400' : friendEntry.status === 'online' ? 'rounded-full bg-success' : 'rounded-full border-2 border-fg-subtle'}"></span>
													<span class="truncate">{friendEntry.status === "in_game" ? `${t("socialUi.playing")} · ${friendEntry.activity || "Minecraft"}` : friendEntry.status === "online" ? t("friendsDesign.onlineLauncher") : lastSeenLabel(friendEntry.lastSeen)}</span>
												</p>
											{/if}
											</div>
										</div>

										{#if draft.portrait}
											<div class="shrink-0 {draft.banner ? 'profile-banner-avatar' : ''}">
												<Character3DAvatar
													username={profile.username}
													skinUrl={ownSkinUrl}
													avatarUrl={profile.avatarUrl}
													cape={ownCapeType}
													customCapeUrl={ownCustomCapeUrl}
													slim={ownSlim}
													liveMini={true}
													interactiveMini={true}
													showMini={true}
													status={friendEntry?.status ?? "online"}
													headSizeClass="h-11 w-11"
													miniSizeClass="h-16 w-11"
												/>
											</div>
										{/if}
									</div>

									{#if hasProfileTags}
										<div data-profile-tags class={draft.banner ? "profile-tags-on-banner" : ""}>
											<AccountBadges role={resolveRole(profile.role, profile)} plan={profile.membership?.plan} tags={profile.tags} size="md" />
										</div>
									{/if}

									{#if saved}
										<p role="status" class="flex items-center gap-2 rounded-[10px] border border-success/25 bg-success/10 px-3.5 py-2.5 text-xs font-medium text-success">
											<Check class="h-4 w-4 shrink-0" />
											{t("profileStudio.saved")}
										</p>
									{/if}

									{#if draft.status}
										<p data-profile-status class="inline-flex max-w-full items-center gap-2 rounded-full border px-3.5 py-1.5 text-[13px] font-medium text-fg">
									<span aria-hidden="true" class="profile-status-dot h-1.5 w-1.5 shrink-0 rounded-full"></span>
									<span class="truncate">{draft.status}</span>
								</p>
									{/if}

									{#if draft.description}
										<section class="rounded-2xl border border-fg/[0.07] bg-bg-subtle/50 p-4">
											<h3 class="text-[11px] font-bold uppercase tracking-[0.12em] text-fg-subtle">{t("publicProfile.about")}</h3>
											<p class="mt-2 whitespace-pre-wrap break-words text-sm leading-relaxed text-fg">{draft.description}</p>
										</section>
									{/if}

									{#if draft.packs.length}
										<section class="rounded-2xl border border-fg/[0.07] bg-bg-subtle/50 p-4">
											<h3 class="text-[11px] font-bold uppercase tracking-[0.12em] text-fg-subtle">{t("publicProfile.packs")}</h3>
											<div class="mt-3">
												<ProfileFavourites
													names={draft.packs}
													artwork={draft.packArtwork}
													layout={draft.profileStyle.showcaseLayout || "grid"}
													disabled={editing}
													onselect={(name, kind) => {
														publicProfile.close();
														void goto(`/mods?type=${kind}&search=${encodeURIComponent(name)}`);
													}}
												/>
											</div>
										</section>
									{/if}

									{#if draft.collections.length}
										<PackCollections value={draft.collections} disabled={editing} />
									{/if}

									{#if friendEntry}
									<div class="flex flex-wrap items-center gap-2 pt-1">
										{#if friendEntry.status === "in_game" && friendEntry.serverIp}
											<button
												type="button"
												onclick={() => {
													const target = friendEntry.serverIp?.includes(":") ? friendEntry.serverIp : `${friendEntry.serverIp}:${friendEntry.serverPort || 25565}`;
													publicProfile.close();
													void joinWorld(target, friendEntry).catch((error) => console.error(String(error)));
												}}
												class="inline-flex h-11 cursor-pointer items-center gap-2 rounded-xl bg-brand-500 px-4 text-[13px] font-bold text-brand-foreground transition-colors hover:bg-brand-400"
											>
												{t("socialUi.join")}
												<ArrowRight class="h-4 w-4" />
											</button>
										{/if}
										{#if friendReachable}
											<button
												type="button"
												onclick={() => {
													publicProfile.close();
													void voiceChat.inviteFriend(friendEntry);
												}}
												class="inline-flex h-11 cursor-pointer items-center gap-2 rounded-xl border border-fg/[0.1] bg-bg-subtle px-4 text-[13px] font-semibold text-fg transition-colors hover:border-brand-400/50 hover:text-brand-300"
											>
												<PhoneCall class="h-4 w-4" />
												{t("socialUi.callVoice")}
											</button>
										{/if}
										<button
											type="button"
											aria-pressed={friendFavourite}
											onclick={() => friendsState.toggleFavourite(friendEntry.id)}
											class="inline-flex h-11 cursor-pointer items-center gap-2 rounded-xl border border-fg/[0.1] bg-bg-subtle px-4 text-[13px] font-semibold text-fg transition-colors hover:border-warning/50"
										>
											<Star class="h-4 w-4 {friendFavourite ? 'fill-warning text-warning' : 'text-fg-muted'}" />
											{friendFavourite ? t("socialUi.removeFavorite") : t("socialUi.addFavorite")}
										</button>
									</div>
								{/if}

								{#if publicProfile.own && !editing}
										<button
											type="button"
											class="inline-flex h-11 w-full cursor-pointer items-center justify-center gap-2 rounded-[10px] border border-brand-400/40 bg-brand-500/15 px-4 text-sm font-semibold text-fg transition-[background-color,translate] hover:-translate-y-px hover:bg-brand-500/25 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 motion-reduce:transition-none motion-reduce:hover:translate-y-0 disabled:opacity-45"
											disabled={busy}
											onclick={() => {
												editing = true;
												preview = false;
												saved = false;
												section = "identity";
											}}
										>
											<Pencil class="h-3.5 w-3.5 text-brand-400" />
											{t("publicProfile.edit")}
										</button>
									{/if}
								{/if}
							</div>
						</div>
					{/if}
				</div>

				{#if editing && profile}
					<footer class="flex shrink-0 flex-wrap items-center justify-between gap-3 border-t border-fg/[0.07] bg-bg/30 px-5 py-3.5 sm:px-6">
						<div class="flex min-w-0 items-center gap-3 text-xs text-fg-muted">
							<span class="inline-flex items-center gap-2 font-medium text-fg">
								<span class="h-1.5 w-1.5 rounded-full {dirty || pendingImage ? 'bg-warning' : 'bg-success'}"></span>
								{pendingImage ? t("profileStudio.pendingCrop") : dirty ? t("profileStudio.unsaved") : t("profileStudio.upToDate")}
							</span>
							<span class="hidden text-[11px] text-fg-subtle sm:inline">{t("profileStudio.shortcut")}</span>
						</div>
						<div class="flex flex-wrap items-center gap-2">
							{#if preview}
								<button
									type="button"
									disabled={locked || pendingImage}
									class="inline-flex h-10 cursor-pointer items-center gap-2 rounded-[10px] bg-fg/[0.06] px-3.5 text-xs font-medium text-fg transition-colors hover:bg-fg/10 disabled:opacity-45"
									onclick={() => (preview = false)}
								>
									<Pencil class="h-3.5 w-3.5 text-brand-400" />
									{t("profileStudio.continueEditing")}
								</button>
							{/if}
							<button
								type="button"
								class="inline-flex h-10 cursor-pointer items-center gap-2 rounded-[10px] px-3 text-xs font-medium text-fg-muted transition-colors hover:bg-fg/[0.06] hover:text-fg disabled:opacity-40"
								disabled={locked || (!dirty && !pendingImage)}
								onclick={discard}
							>
								<Undo2 class="h-3.5 w-3.5" />
								{t("profileStudio.discard")}
							</button>
							<button
								type="button"
								disabled={locked || pendingImage || !dirty}
								class="inline-flex h-10 cursor-pointer items-center gap-2 rounded-[10px] bg-brand-500 px-4 text-xs font-semibold text-brand-foreground transition-colors hover:bg-brand-400 disabled:opacity-45"
								onclick={() => void save()}
							>
								{#if busy}
									<LoaderCircle class="h-3.5 w-3.5 animate-spin" />
								{:else}
									<Save class="h-3.5 w-3.5" />
								{/if}
								{t("profileStudio.save")}
							</button>
						</div>
					</footer>
				{/if}

				{#if confirmClose}
					<div class="absolute inset-0 z-20 grid place-items-center bg-black/70 p-5">
						<div
							use:focusTrap
							role="alertdialog"
							aria-modal="true"
							aria-labelledby="profile-discard-title"
							aria-describedby="profile-discard-description"
							tabindex="-1"
							class="w-full max-w-sm rounded-[14px] border border-fg/10 bg-bg-elevated p-5 shadow-[0_20px_60px_rgb(0_0_0/0.65)]"
						>
							<AlertTriangle class="h-5 w-5 text-warning" />
							<h3 id="profile-discard-title" class="mt-3 text-sm font-semibold text-fg">{t("profileStudio.closeTitle")}</h3>
							<p id="profile-discard-description" class="mt-1.5 text-xs leading-relaxed text-fg-muted">{t("profileStudio.closeHelp")}</p>
							<div class="mt-5 flex flex-wrap justify-end gap-2">
								<button
									type="button"
									class="inline-flex h-10 cursor-pointer items-center rounded-[10px] bg-fg/[0.06] px-3.5 text-xs font-medium text-fg transition-colors hover:bg-fg/10"
									onclick={() => (confirmClose = false)}
								>
									{t("profileStudio.continueEditing")}
								</button>
								<button
									type="button"
									class="inline-flex h-10 cursor-pointer items-center rounded-[10px] bg-danger/15 px-3.5 text-xs font-semibold text-danger transition-colors hover:bg-danger/25"
									onclick={close}
								>
									{t("profileStudio.discardClose")}
								</button>
							</div>
						</div>
					</div>
				{/if}
			</div>
		</ProfileSignature>
	</div>
{/if}

<style>
	.profile-dialog {
		animation: profile-enter 180ms cubic-bezier(0.16, 1, 0.3, 1);
	}
	.profile-accent-line {
		background: linear-gradient(90deg, transparent, var(--profile-accent, rgb(var(--brand-400))), transparent);
		opacity: 0.55;
	}
	.profile-banner-scope {
		container-type: inline-size;
	}
	.profile-banner-frame--to-tags {
		aspect-ratio: auto;
		height: 306px;
		height: calc(30cqw + 104px);
		margin-bottom: -104px;
	}
	.profile-tags-on-banner :global(.profile-badge) {
		border-color: rgb(var(--badge-accent) / 0.42);
		background: linear-gradient(120deg, rgb(var(--badge-accent) / 0.22), rgb(var(--bg-elevated) / 0.58) 82%);
		box-shadow: inset 0 1px 0 rgb(var(--surface-shine) / 0.12), 0 2px 8px rgb(0 0 0 / 0.28);
		text-shadow: 0 1px 2px rgb(0 0 0 / 0.45);
	}
	.profile-status-dot {
		background: var(--profile-accent, rgb(var(--brand-400)));
	}
	@keyframes profile-enter {
		from {
			opacity: 0;
			translate: 0 8px;
			scale: 0.992;
		}
		to {
			opacity: 1;
			translate: 0 0;
			scale: 1;
		}
	}
	.profile-body > * { animation: profile-section-in 280ms cubic-bezier(0.16, 1, 0.3, 1) both; }
	.profile-body > *:nth-child(2) { animation-delay: 30ms; }
	.profile-body > *:nth-child(3) { animation-delay: 60ms; }
	.profile-body > *:nth-child(4) { animation-delay: 90ms; }
	.profile-body > *:nth-child(n + 5) { animation-delay: 120ms; }
	@keyframes profile-section-in { from { opacity: 0; translate: 0 6px; } to { opacity: 1; translate: 0 0; } }
	:global(html.no-ui-motion) .profile-body > *,
	:global(html.no-anim) .profile-body > * { animation: none; }
	:global(html.no-ui-motion) .profile-dialog,
	:global(html.no-anim) .profile-dialog {
		animation: none;
	}
	@media (prefers-reduced-motion: reduce) {
		:global(html:not(.force-ui-motion)) .profile-dialog,
		:global(html:not(.force-ui-motion)) .profile-body > * {
			animation: none;
		}
	}
</style>
