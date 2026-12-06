<script lang="ts">
	import { fade, scale } from "svelte/transition";
	import { quintOut } from "svelte/easing";
	import AccountBadges from "$lib/components/ui/AccountBadges.svelte";
	import Character3DAvatar from "$lib/components/friends/Character3DAvatar.svelte";
	import { publicProfile } from "$lib/stores/publicProfile.svelte";
	import { friendsState } from "$lib/stores/friends.svelte";
	import { socialPublicProfile, socialSaveProfile, type PublicProfile, type PublicProfileDraft } from "$lib/api/social";
	import { translateUi as t } from "$lib/i18n/useTranslation.svelte";
	import { button } from "$lib/components/ui/button";
	import { focusTrap } from "$lib/utils/focusTrap";
	import { X, Pencil, Save, LoaderCircle, Eye, Check, Undo2, AlertTriangle, Sparkles } from "lucide-svelte";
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
			? activeSkinStore.current.type === "alex" || account.value?.skinVariant?.toLowerCase() === "slim"
			: undefined
	);
	const ownCapeType = $derived(publicProfile.own ? (activeSkinStore.current.capeType ?? "none") : "none");
	const ownCustomCapeUrl = $derived(publicProfile.own ? (activeSkinStore.current.customCapeUrl ?? "") : "");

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
		transition:fade={{ duration: 150 }}
		class="fixed inset-0 z-[180] grid place-items-center bg-bg-overlay/75 p-2.5 backdrop-blur-md sm:p-4"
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
				transition:scale={{ start: 0.97, duration: 170, easing: quintOut }}
				use:focusTrap
				role="dialog"
				aria-modal="true"
				aria-labelledby="public-profile-title"
				tabindex="-1"
				class="profile-dialog public-player-profile relative flex max-h-[92dvh] w-full flex-col overflow-hidden rounded-md border border-fg/14 bg-bg-elevated/95 text-fg shadow-elevated {fullEditor
					? 'max-w-[1120px]'
					: 'max-w-2xl'}"
			>
				{#if fullEditor}
					<header class="flex shrink-0 flex-wrap items-center justify-between gap-3 border-b border-fg/[0.08] bg-bg/25 px-5 py-4 sm:px-6">
						<div class="flex items-center gap-3.5">
							<span class="grid h-10 w-10 shrink-0 place-items-center rounded-sm border border-brand-400/25 bg-brand-500/12 text-brand-300">
								<Sparkles class="h-5 w-5" />
							</span>
							<div>
								<div class="flex flex-wrap items-center gap-2">
									<p class="text-[10px] font-bold uppercase tracking-[0.18em] text-brand-300">
										Luxmc · {t("profileStudio.community")}
									</p>
									{#if profile}
										<span
											class="inline-flex items-center gap-1.5 rounded-xs border px-2 py-0.5 text-[10px] font-semibold {dirty || pendingImage
												? 'border-warning/30 bg-warning/10 text-warning'
												: 'border-success/30 bg-success/10 text-success'}"
										>
											<span class="h-1.5 w-1.5 rounded-full {dirty || pendingImage ? 'bg-warning' : 'bg-success'}"></span>
											{pendingImage ? t("profileStudio.pendingCrop") : dirty ? t("profileStudio.unsaved") : t("profileStudio.upToDate")}
										</span>
									{/if}
								</div>
								<h2 id="public-profile-title" class="mt-0.5 text-lg font-bold tracking-tight text-fg sm:text-xl">
									{t("profileStudio.title")}
								</h2>
							</div>
						</div>

						<div class="flex items-center gap-2">
							{#if profile}
								<button
									type="button"
									disabled={locked || pendingImage}
									onclick={() => (preview = true)}
									class="inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-sm border border-fg/14 bg-bg-subtle/70 px-3 text-xs font-semibold text-fg transition-colors hover:border-brand-400/45 disabled:opacity-45"
								>
									<Eye class="h-3.5 w-3.5 text-brand-400" />
									{t("profileStudio.preview")}
								</button>
							{/if}
							<button
								type="button"
								disabled={busy && !!profile}
								onclick={() => requestClose()}
								class="grid h-8 w-8 cursor-pointer place-items-center rounded-sm border border-fg/14 bg-bg-subtle/70 text-fg-muted transition-colors hover:border-fg/25 hover:text-fg disabled:opacity-45"
								aria-label={t("common.close")}
							>
								<X class="h-4 w-4" />
							</button>
						</div>
					</header>
				{:else}
					<button
						type="button"
						disabled={busy && !!profile}
						onclick={() => requestClose()}
						class="absolute right-3.5 top-3.5 z-30 grid h-8 w-8 cursor-pointer place-items-center rounded-full border border-fg/12 bg-bg/25 text-fg/75 backdrop-blur-sm transition-all hover:border-fg/25 hover:bg-bg/50 hover:text-fg disabled:opacity-45"
						aria-label={t("common.close")}
					>
						<X class="h-4 w-4" />
					</button>
				{/if}

				<div class="custom-scrollbar min-h-0 flex-1 overflow-y-auto {fullEditor ? 'px-5 py-5 sm:px-6' : ''}">
					{#if !fullEditor}
						<div data-profile-banner class="relative h-48 w-full shrink-0 overflow-hidden bg-gradient-to-br from-brand-500/25 via-bg-subtle to-bg-elevated">
							{#if draft.banner}
								<img src={draft.banner} alt="" class="h-full w-full object-cover" />
							{/if}
							<div class="pointer-events-none absolute inset-x-0 bottom-0 h-20 bg-gradient-to-t from-bg-elevated via-bg-elevated/40 to-transparent"></div>
						</div>
					{/if}

					<div class={fullEditor ? "" : "relative z-10 space-y-4 px-5 pb-6 sm:px-6"}>
						{#if error}
							<p role="alert" class="mt-4 rounded-sm border border-danger/30 bg-danger/10 p-3 text-xs font-medium text-danger">{error}</p>
						{/if}
						{#if busy && !profile}
							<p role="status" class="flex min-h-56 items-center justify-center gap-2 text-sm text-fg-muted">
								<LoaderCircle class="h-4 w-4 animate-spin text-brand-400" />
								{t("common.loading")}
							</p>
						{/if}
						{#if profile}
							{#if fullEditor}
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
							{:else}
								<div data-profile-heading class="relative -mt-12 flex flex-wrap items-end justify-between gap-4 pt-1">
									<div class="flex min-w-0 items-end gap-4">
										{#if draft.portrait}
											<div data-profile-avatar class="h-24 w-24 shrink-0 rounded-md border-4 border-bg-elevated bg-bg-subtle shadow-elevated">
												<img src={draft.portrait} alt="" class="h-full w-full rounded-[inherit] object-cover" />
											</div>
										{:else}
											<div data-profile-avatar class="rounded-md border-4 border-bg-elevated bg-bg-subtle/95 px-2.5 py-2 shadow-elevated">
												<Character3DAvatar
													username={profile.username}
													skinUrl={ownSkinUrl}
													avatarUrl={profile.avatarUrl}
													cape={ownCapeType}
													customCapeUrl={ownCustomCapeUrl}
													slim={ownSlim}
													liveMini={true}
													interactiveMini={true}
													status="online"
													headSizeClass="h-16 w-16"
													miniSizeClass="h-20 w-14"
												/>
											</div>
										{/if}
										<div class="min-w-0 pb-1">
											<h2 id="public-profile-title" data-profile-name class="break-words text-2xl font-bold tracking-tight text-fg">
												{draft.displayName || profile.username}
											</h2>
											<p class="mt-0.5 truncate font-mono text-xs text-fg-muted">
												@{profile.username} · #{profile.id.slice(0, 8)}
											</p>
										</div>
									</div>

									{#if draft.portrait}
										<div class="rounded-sm border border-fg/12 bg-bg-subtle/80 px-2.5 py-1.5 shadow-soft">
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
												status="online"
												headSizeClass="h-11 w-11"
												miniSizeClass="h-16 w-11"
											/>
										</div>
									{/if}
								</div>

								<AccountBadges role={resolveRole(profile.role, profile)} plan={profile.membership?.plan} tags={profile.tags} size="md" />

								{#if saved}
									<p role="status" class="flex items-center gap-2 rounded-sm border border-success/30 bg-success/10 px-3.5 py-2.5 text-xs font-medium text-success">
										<Check class="h-4 w-4 shrink-0" />
										{t("profileStudio.saved")}
									</p>
								{/if}

								{#if draft.status}
									<p data-profile-status class="rounded-sm border border-brand-400/25 bg-brand-500/10 px-4 py-2.5 text-sm text-fg">
										{draft.status}
									</p>
								{/if}

								{#if draft.description}
									<section class="rounded-md border border-fg/10 bg-bg-subtle/50 p-4">
										<h3 class="text-[11px] font-bold uppercase tracking-wider text-fg-muted">{t("publicProfile.about")}</h3>
										<p class="mt-2 whitespace-pre-wrap break-words text-sm leading-relaxed text-fg">{draft.description}</p>
									</section>
								{/if}

								{#if draft.packs.length}
									<section class="rounded-md border border-fg/10 bg-bg-subtle/50 p-4">
										<h3 class="text-[11px] font-bold uppercase tracking-wider text-fg-muted">{t("publicProfile.packs")}</h3>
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

								{#if publicProfile.own && !editing}
									<button
										type="button"
										class="inline-flex h-10 w-full cursor-pointer items-center justify-center gap-2 rounded-sm border border-brand-400/35 bg-brand-500/15 px-4 text-xs font-bold text-fg transition-colors hover:bg-brand-500/25 disabled:opacity-45"
										disabled={busy}
										onclick={() => {
											editing = true;
											preview = false;
											saved = false;
											section = "identity";
										}}
									>
										<Pencil class="h-3.5 w-3.5 text-brand-300" />
										{t("publicProfile.edit")}
									</button>
								{/if}
							{/if}
						{/if}
					</div>
				</div>

				{#if editing && profile}
					<footer class="flex shrink-0 flex-wrap items-center justify-between gap-3 border-t border-fg/[0.08] bg-bg/30 px-5 py-3.5 sm:px-6">
						<div class="min-w-0 text-xs text-fg-muted">
							<p class="flex items-center gap-2 font-medium text-fg">
								<span class="h-1.5 w-1.5 rounded-full {dirty || pendingImage ? 'bg-warning' : 'bg-success'}"></span>
								{pendingImage ? t("profileStudio.pendingCrop") : dirty ? t("profileStudio.unsaved") : t("profileStudio.upToDate")}
							</p>
							<p class="mt-0.5 hidden text-[10px] text-fg-subtle sm:block">{t("profileStudio.shortcut")}</p>
						</div>
						<div class="flex flex-wrap items-center gap-2">
							<button
								type="button"
								class={button({ variant: "ghost", size: "sm" })}
								disabled={locked || (!dirty && !pendingImage)}
								onclick={discard}
							>
								<Undo2 class="h-3.5 w-3.5" />
								{t("profileStudio.discard")}
							</button>
							<button
								type="button"
								disabled={locked || pendingImage}
								class={button({ variant: "secondary", size: "sm" })}
								onclick={() => (preview = !preview)}
							>
								<Eye class="h-3.5 w-3.5" />
								{preview ? t("profileStudio.continueEditing") : t("profileStudio.preview")}
							</button>
							<button
								type="button"
								disabled={locked || pendingImage || !dirty}
								class={button({ variant: "primary", size: "sm" })}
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
					<div class="absolute inset-0 z-20 grid place-items-center bg-bg-overlay/80 p-5 backdrop-blur-sm">
						<div
							use:focusTrap
							role="alertdialog"
							aria-modal="true"
							aria-labelledby="profile-discard-title"
							aria-describedby="profile-discard-description"
							tabindex="-1"
							class="w-full max-w-sm rounded-md border border-fg/15 bg-bg-elevated p-5 shadow-elevated"
						>
							<AlertTriangle class="h-6 w-6 text-warning" />
							<h3 id="profile-discard-title" class="mt-3 text-base font-bold text-fg">{t("profileStudio.closeTitle")}</h3>
							<p id="profile-discard-description" class="mt-1.5 text-xs leading-5 text-fg-muted">{t("profileStudio.closeHelp")}</p>
							<div class="mt-4 flex flex-wrap justify-end gap-2">
								<button type="button" class={button({ variant: "secondary", size: "sm" })} onclick={() => (confirmClose = false)}>
									{t("profileStudio.continueEditing")}
								</button>
								<button type="button" class={button({ variant: "ghostDanger", size: "sm" })} onclick={close}>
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
	:global(html.no-ui-motion) .profile-dialog,
	:global(html.no-anim) .profile-dialog {
		animation: none;
	}
	@media (prefers-reduced-motion: reduce) {
		:global(html:not(.force-ui-motion)) .profile-dialog {
			animation: none;
		}
	}
</style>
