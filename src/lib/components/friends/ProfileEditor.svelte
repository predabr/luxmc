<script lang="ts">
	import { onDestroy } from "svelte";
	import { open } from "@tauri-apps/plugin-dialog";
	import { authReadLocalImage } from "$lib/api/auth";
	import { modsSearch } from "$lib/api/mods";
	import type { ModSearchResultItem } from "$lib/api/types";
	import type { PublicProfile, PublicProfileDraft } from "$lib/api/social";
	import { profiles } from "$lib/stores/profiles.svelte";
	import { membershipState } from "$lib/stores/membership.svelte";
	import { activeSkinStore } from "$lib/stores/skin.svelte";
	import { account } from "$lib/stores/account.svelte";
	import { translateUi as t } from "$lib/i18n/useTranslation.svelte";
	import { prepareAnimatedImage, isAnimatedImage, isGifFile } from "$lib/utils/animatedImage";
	import { planPrompt } from "$lib/stores/planPrompt.svelte";
	import { profileCover } from "$lib/utils/profileImages";
	import { getIconSrc } from "$lib/utils/icons";
	import { resolveRole } from "$lib/utils/owner";
	import AccountBadges from "$lib/components/ui/AccountBadges.svelte";
	import Character3DAvatar from "./Character3DAvatar.svelte";
	import PackCollections from "./PackCollections.svelte";
	import ProfileFavourites from "./ProfileFavourites.svelte";
	import { distinctFavourites, favouriteKey, favouriteArtwork, safeFavouriteIcon } from "$lib/utils/profileFavourites";
	import ProfileImageEditor from "./ProfileImageEditor.svelte";
	import ProfileBanner from "./ProfileBanner.svelte";
	import ProfileStyleEditor from "./ProfileStyleEditor.svelte";
	import ProfileSignature from "$lib/components/ui/ProfileSignature.svelte";
	import { profileBenefits, profileShowcaseLayouts } from "$lib/utils/profileStyle";
	import {
		UserRound,
		Palette,
		LayoutGrid,
		Image as ImageIcon,
		Upload,
		Eye,
		Check,
		Star,
		X,
		ArrowUp,
		ArrowDown,
		ShieldCheck,
		LoaderCircle,
		Sparkles,
		Search,
		Plus,
		LockKeyhole,
		Trash2
	} from "lucide-svelte";

	let {
		draft = $bindable(),
		profile,
		busy = false,
		canManageTags = false,
		processingImage = $bindable(false),
		pendingImage = $bindable(false),
		section = $bindable("identity"),
		onpreview,
		onmanageTags
	}: {
		draft: PublicProfileDraft;
		profile: PublicProfile;
		busy?: boolean;
		canManageTags?: boolean;
		processingImage?: boolean;
		pendingImage?: boolean;
		section?: "identity" | "appearance" | "showcase";
		onpreview: () => void;
		onmanageTags: () => void;
	} = $props();

	let favouriteName = $state("");
	let error = $state("");
	let favouriteType = $state<"mod" | "modpack">("modpack");
	let catalogue = $state<ModSearchResultItem[]>([]);
	let catalogueBusy = $state(false);
	let catalogueError = $state(false);
	let bannerInput = $state<HTMLInputElement | null>(null);
	let portraitInput = $state<HTMLInputElement | null>(null);
	let crop = $state<{ image: HTMLImageElement; kind: "portrait" | "banner" } | null>(null);
	let generation = 0;

	const locked = $derived(busy || processingImage);
	const resolvedRole = $derived(resolveRole(profile.role));
	const plan = $derived(
		profile.membership
			? (profile.membership.expiresAt ?? 0) > Date.now() / 1000
				? profile.membership.plan
				: "free"
			: membershipState.current && (membershipState.current.expiresAt ?? 0) > Date.now() / 1000
				? membershipState.current.plan
				: "free"
	);
	const tierLabel = $derived(
		plan === "pro" ? t("planProfile.tierPro") : plan === "plus" ? t("planProfile.tierPlus") : t("planProfile.tierFree")
	);
	const favourites = $derived(profileBenefits[plan].favourites);
	const maximum = $derived(plan === "pro" ? 24 : plan === "plus" ? 12 : 6);
	const installed = $derived(
		profiles.list.filter((item, index, list) => list.findIndex((entry) => entry.name === item.name) === index)
	);
	const selfSkinUrl = $derived(activeSkinStore.current.skinUrl || account.value?.skinUrl || null);
	const selfSlim = $derived(
		account.value?.skinVariant ? account.value.skinVariant.toLowerCase() === "slim" : activeSkinStore.current.type === "alex"
	);

	const tabs = $derived([
		{ id: "identity", icon: UserRound, label: t("profileStudio.identity"), hint: t("profileStudio.tabIdentityHint") },
		{ id: "appearance", icon: Palette, label: t("profileStudio.appearance"), hint: t("profileStudio.tabAppearanceHint") },
		{
			id: "showcase",
			icon: LayoutGrid,
			label: t("profileStudio.showcase"),
			hint: t("profileStudio.tabShowcaseHint", { count: draft.packs.length, max: favourites })
		}
	] as const);

	const quickStatuses = $derived([
		t("profileStudio.readyStatus"),
		t("profileStudio.buildingStatus"),
		t("profileStudio.adventureStatus"),
		t("profileStudio.squadStatus"),
		t("profileStudio.callStatus")
	]);

	$effect(() => {
		const query = favouriteName.trim();
		const kind = favouriteType;
		catalogue = [];
		catalogueError = false;
		catalogueBusy = false;
		if (section !== "showcase" || query.length < 3 || locked) return;
		let current = true;
		const timer = setTimeout(() => {
			catalogueBusy = true;
			void modsSearch(query, "", 6, 0, kind, "relevance", undefined, undefined, "all")
				.then((items) => {
					if (current) catalogue = items;
				})
				.catch(() => {
					if (current) catalogueError = true;
				})
				.finally(() => {
					if (current) catalogueBusy = false;
				});
		}, 380);
		return () => {
			current = false;
			clearTimeout(timer);
		};
	});

	function chooseFavourite(item: ModSearchResultItem) {
		if (locked || draft.packs.length >= favourites) return;
		const name = item.title.trim().slice(0, 80);
		if (!name) return;
		if (!draft.packs.includes(name)) draft.packs = [...draft.packs, name];
		if (item.iconUrl && safeFavouriteIcon(item.iconUrl)) {
			draft.packArtwork = [
				...draft.packArtwork.filter((entry) => entry.name !== name),
				{ name, title: name, icon: item.iconUrl, kind: favouriteType }
			];
		}
		favouriteName = "";
	}

	$effect(() => {
		const entries = distinctFavourites(draft.packs, draft.packArtwork, installed);
		const names = entries.map((item) => item.title);
		const artwork = entries
			.filter((item) => safeFavouriteIcon(item.icon))
			.map((item) => ({ ...item, name: item.title }));
		if (JSON.stringify(names) !== JSON.stringify(draft.packs)) draft.packs = names;
		if (JSON.stringify(artwork) !== JSON.stringify(draft.packArtwork)) draft.packArtwork = artwork;
	});

	function tabKey(event: KeyboardEvent) {
		const index = tabs.findIndex((tab) => tab.id === section);
		const target =
			event.key === "ArrowRight"
				? (index + 1) % tabs.length
				: event.key === "ArrowLeft"
					? (index + tabs.length - 1) % tabs.length
					: event.key === "Home"
						? 0
						: event.key === "End"
							? tabs.length - 1
							: -1;
		if (target < 0) return;
		event.preventDefault();
		section = tabs[target].id;
		document.getElementById(`profile-tab-${section}`)?.focus();
	}

	function fallbackImage(event: Event) {
		const image = event.currentTarget as HTMLImageElement;
		if (!image.src.endsWith("/grass_block.png")) image.src = "/grass_block.png";
	}

	function closeCrop() {
		crop = null;
		pendingImage = false;
	}

	function loadHtmlImage(src: string, timeoutMs = 15000): Promise<HTMLImageElement> {
		return new Promise<HTMLImageElement>((resolve, reject) => {
			const img = new window.Image();
			const timer = setTimeout(() => {
				img.onload = null;
				img.onerror = null;
				reject(new Error("image-decode-timeout"));
			}, timeoutMs);
			img.onload = () => {
				clearTimeout(timer);
				if (!img.naturalWidth || !img.naturalHeight) {
					reject(new Error("image-empty"));
					return;
				}
				resolve(img);
			};
			img.onerror = () => {
				clearTimeout(timer);
				reject(new Error("image-decode-error"));
			};
			img.src = src;
		});
	}

	function dataUrlToFile(dataUrl: string, filename: string): File {
		const [header, base64] = dataUrl.split(",");
		const mimeMatch = /data:([^;]+);base64/.exec(header || "");
		const mime = mimeMatch?.[1] || "application/octet-stream";
		const binary = atob(base64 || "");
		const bytes = new Uint8Array(binary.length);
		for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
		return new File([bytes], filename, { type: mime });
	}

	onDestroy(() => {
		generation++;
		closeCrop();
	});

	async function processDataUrl(dataUrl: string, kind: "portrait" | "banner", run: number) {
		if (dataUrl.startsWith("data:image/gif;")) {
			if (plan === "free") {
				error = t("publicProfile.gifRequiresPlus");
				planPrompt.open(error);
				return;
			}
			const file = dataUrlToFile(dataUrl, `${kind}.gif`);
			const value = await prepareAnimatedImage(file);
			if (run === generation) draft[kind] = value;
			return;
		}
		const img = await loadHtmlImage(dataUrl);
		if (run !== generation) return;
		crop = { image: img, kind };
		pendingImage = true;
	}

	async function pickImage(kind: "portrait" | "banner") {
		if (locked) return;
		error = "";
		const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
		if (!isTauri) {
			(kind === "banner" ? bannerInput : portraitInput)?.click();
			return;
		}
		closeCrop();
		const run = ++generation;
		processingImage = true;
		try {
			const selected = await open({
				multiple: false,
				filters: [{ name: t("profileStudio.imageDialogFilter"), extensions: ["png", "jpg", "jpeg", "webp", "gif"] }]
			});
			if (!selected || typeof selected !== "string" || run !== generation) return;
			const dataUrl = await authReadLocalImage(selected);
			if (run !== generation) return;
			await processDataUrl(dataUrl, kind, run);
		} catch (cause) {
			if (run === generation) {
				const msg = String(cause || "");
				error = msg.includes("12 MB") || msg.includes("Formato") ? msg : t("publicProfile.imageLimit");
			}
		} finally {
			if (run === generation) processingImage = false;
		}
	}

	async function upload(event: Event, kind: "portrait" | "banner") {
		const input = event.currentTarget as HTMLInputElement;
		const file = input.files?.[0];
		input.value = "";
		if (!file || locked) return;
		error = "";
		if (file.size > 12 * 1024 * 1024) {
			error = t("publicProfile.imageLimit");
			return;
		}
		closeCrop();
		const run = ++generation;
		processingImage = true;
		try {
			const gif = await isGifFile(file);
			if (run !== generation) return;
			if (gif && plan === "free") {
				error = t("publicProfile.gifRequiresPlus");
				planPrompt.open(error);
				return;
			}
			if (gif) {
				const value = await prepareAnimatedImage(file);
				if (run === generation) draft[kind] = value;
			} else {
				const dataUrl = await new Promise<string>((resolve, reject) => {
					const reader = new FileReader();
					reader.onload = () => resolve(String(reader.result));
					reader.onerror = () => reject(new Error("read-failed"));
					reader.readAsDataURL(file);
				});
				if (run !== generation) return;
				await processDataUrl(dataUrl, kind, run);
			}
		} catch {
			if (run === generation) error = t("publicProfile.imageLimit");
		} finally {
			if (run === generation) processingImage = false;
		}
	}

	function preset(value: "prism" | "aurora" | "horizon" | "constellation") {
		error = "";
		try {
			closeCrop();
			draft.banner = profileCover(value);
		} catch {
			error = t("publicProfile.imageLimit");
		}
	}

	function toggleFavourite(name: string) {
		if (locked) return;
		if (draft.packs.includes(name)) draft.packs = draft.packs.filter((pack) => pack !== name);
		else if (draft.packs.length < favourites) draft.packs = [...draft.packs, name];
	}

	function addFavourite() {
		const typed = favouriteName.trim();
		const name = installed.find((instance) => favouriteKey(instance.name) === favouriteKey(typed))?.name || typed;
		if (!name || name.length > 80 || draft.packs.length >= favourites || locked) return;
		if (!draft.packs.some((pack) => favouriteKey(pack) === favouriteKey(name))) draft.packs = [...draft.packs, name];
		favouriteName = "";
	}

	function reorder(index: number, direction: number) {
		const next = [...draft.packs];
		const target = index + direction;
		if (locked || target < 0 || target >= next.length) return;
		[next[index], next[target]] = [next[target], next[index]];
		draft.packs = next;
	}

	function bioTemplate(key: string) {
		const template = t(`profileStudio.${key}`);
		const next = draft.description.trim() ? `${draft.description.trim()}\n\n${template}` : template;
		if (next.length <= 400) draft.description = next;
	}
</script>

<div class="profile-editor-grid">
	<div class="min-w-0 space-y-5">
		<div
			class="grid grid-cols-3 gap-1 rounded-[12px] border border-fg/[0.07] bg-bg/70 p-1"
			role="tablist"
			aria-label={t("profileStudio.sections")}
		>
			{#each tabs as tab}
				{@const active = section === tab.id}
				<button
					type="button"
					role="tab"
					id="profile-tab-{tab.id}"
					aria-controls="profile-section-{tab.id}"
					aria-selected={active}
					tabindex={active ? 0 : -1}
					disabled={locked}
					onclick={() => (section = tab.id)}
					onkeydown={tabKey}
					class="flex cursor-pointer items-center justify-center gap-2.5 rounded-[10px] px-3 py-2 text-left transition-colors sm:justify-start {active
						? 'bg-bg-elevated text-fg shadow-[0_1px_3px_rgb(0_0_0/0.35)]'
						: 'text-fg-muted hover:bg-fg/[0.04] hover:text-fg'}"
				>
					<tab.icon class="h-4 w-4 shrink-0 {active ? 'text-brand-400' : 'text-fg-subtle'}" />
					<span class="min-w-0">
						<span class="block truncate text-xs font-semibold">{tab.label}</span>
						<span class="hidden truncate text-[10px] text-fg-subtle md:block">{tab.hint}</span>
					</span>
				</button>
			{/each}
		</div>

		{#if error}
			<p role="alert" class="rounded-[10px] border border-danger/25 bg-danger/10 p-3 text-xs font-medium text-danger">{error}</p>
		{/if}

		<div role="tabpanel" tabindex="0" id="profile-section-{section}" aria-labelledby="profile-tab-{section}" class="space-y-5">
			{#if section === "identity"}
				<section class="space-y-5 rounded-[12px] border border-fg/[0.07] bg-fg/[0.025] p-5">
					<div class="flex flex-wrap items-start justify-between gap-2">
						<div>
							<h3 class="text-sm font-semibold tracking-tight text-fg">{t("profileStudio.identityTitle")}</h3>
							<p class="mt-0.5 text-xs text-fg-muted">{t("profileStudio.identityHelp")}</p>
						</div>
						<span class="rounded-[8px] bg-bg/80 px-2.5 py-1 font-mono text-[11px] text-fg-muted">
							@{profile.username}
						</span>
					</div>

					<div class="grid gap-4 sm:grid-cols-2">
						<label class="block">
							<span class="flex items-center justify-between text-xs font-medium text-fg">
								<span>{t("publicProfile.displayName")}</span>
								<span class="font-mono text-[10px] tabular-nums text-fg-subtle">{draft.displayName.length}/32</span>
							</span>
							<input
								aria-label={t("publicProfile.displayName")}
								disabled={locked}
								bind:value={draft.displayName}
								maxlength="32"
								placeholder={profile.username}
								autocomplete="nickname"
								class="mt-1.5 h-10 w-full rounded-[10px] border border-fg/[0.08] bg-bg/80 px-3 text-xs text-fg outline-none transition-colors placeholder:text-fg-subtle focus:border-brand-400/70"
							/>
							<span class="mt-1.5 block text-[11px] text-fg-muted">{t("profileStudio.nameHelp")}</span>
						</label>

						<label class="block">
							<span class="flex items-center justify-between text-xs font-medium text-fg">
								<span>{t("publicProfile.status")}</span>
								<span class="font-mono text-[10px] tabular-nums text-fg-subtle">{draft.status.length}/80</span>
							</span>
							<input
								aria-label={t("publicProfile.status")}
								disabled={locked}
								bind:value={draft.status}
								maxlength="80"
								placeholder={t("profileStudio.statusPlaceholder")}
								class="mt-1.5 h-10 w-full rounded-[10px] border border-fg/[0.08] bg-bg/80 px-3 text-xs text-fg outline-none transition-colors placeholder:text-fg-subtle focus:border-brand-400/70"
							/>
							<span class="mt-1.5 block text-[11px] text-fg-muted">{t("profileStudio.statusHelp")}</span>
						</label>
					</div>

					<div class="space-y-2">
						<span class="block text-xs font-medium text-fg-muted">{t("profileStudio.quickStatusLabel")}</span>
						<div class="flex flex-wrap items-center gap-1.5" aria-label={t("profileStudio.statusSuggestions")}>
							{#each quickStatuses as statusOption}
								{@const activeStatus = draft.status === statusOption}
								<button
									type="button"
									disabled={locked}
									onclick={() => (draft.status = statusOption)}
									class="cursor-pointer !rounded-[8px] border px-2.5 py-1 text-[11px] font-medium transition-colors {activeStatus
										? 'border-brand-400/40 bg-brand-500/15 text-brand-300'
										: 'border-transparent bg-fg/[0.04] text-fg-muted hover:bg-fg/[0.09] hover:text-fg'}"
								>
									{statusOption}
								</button>
							{/each}
							{#if draft.status}
								<button
									type="button"
									disabled={locked}
									onclick={() => (draft.status = "")}
									class="cursor-pointer !rounded-[8px] bg-danger/10 px-2.5 py-1 text-[11px] font-medium text-danger transition-colors hover:bg-danger/20"
								>
									{t("profileStudio.clearStatus")}
								</button>
							{/if}
						</div>
					</div>
				</section>

				<section class="space-y-3.5 rounded-[12px] border border-fg/[0.07] bg-fg/[0.025] p-5">
					<label class="block">
						<span class="flex items-center justify-between text-xs font-semibold text-fg">
							<span>{t("publicProfile.about")}</span>
							<span class="font-mono text-[10px] tabular-nums text-fg-subtle">{draft.description.length}/400</span>
						</span>
						<textarea
							aria-label={t("publicProfile.about")}
							disabled={locked}
							bind:value={draft.description}
							maxlength="400"
							rows="4"
							placeholder={t("profileStudio.bioPlaceholder")}
							class="mt-2 w-full resize-y rounded-[10px] border border-fg/[0.08] bg-bg/80 p-3 text-xs leading-relaxed text-fg outline-none transition-colors placeholder:text-fg-subtle focus:border-brand-400/70"
						></textarea>
						<span class="mt-1.5 block text-[11px] text-fg-muted">{t("profileStudio.bioHelp")}</span>
					</label>

					<div class="flex flex-wrap items-center gap-2 pt-0.5">
						<span class="text-xs text-fg-muted">{t("profileStudio.bioIdeas")}</span>
						{#each ["playStyle", "inviteBio"] as key}
							<button
								type="button"
								disabled={locked || draft.description.length + t(`profileStudio.${key}Template`).length + (draft.description.trim() ? 2 : 0) > 400}
								class="inline-flex h-7 cursor-pointer items-center gap-1.5 !rounded-[8px] bg-fg/[0.05] px-2.5 text-[11px] font-medium text-fg transition-colors hover:bg-fg/10 disabled:opacity-40"
								onclick={() => bioTemplate(`${key}Template`)}
							>
								<Sparkles class="h-3 w-3 text-brand-400" />
								{t(`profileStudio.${key}`)}
							</button>
						{/each}
					</div>
				</section>

				<section class="flex flex-wrap items-center justify-between gap-3 rounded-[12px] border border-fg/[0.07] bg-fg/[0.025] p-4 sm:px-5">
					<div class="space-y-2">
						<div class="flex items-center gap-2 text-xs font-semibold text-fg">
							<ShieldCheck class="h-4 w-4 text-brand-400" />
							{t("profileStudio.tagsTitle")}
						</div>
						<AccountBadges role={resolvedRole} tags={profile.tags} plan={profile.membership?.plan} size="md" />
						<p class="text-[11px] text-fg-muted">{t("profileStudio.tagsHelp")}</p>
					</div>
					{#if canManageTags}
						<button
							type="button"
							disabled={locked}
							class="inline-flex h-9 cursor-pointer items-center rounded-[10px] bg-fg/[0.06] px-3.5 text-xs font-medium text-fg transition-colors hover:bg-fg/10 disabled:opacity-45"
							onclick={onmanageTags}
						>
							{t("profileStudio.manageTags")}
						</button>
					{/if}
				</section>
			{:else if section === "appearance"}
				<input
					bind:this={bannerInput}
					type="file"
					accept="image/png,image/jpeg,image/webp,image/gif"
					disabled={locked}
					aria-label={t("profileStudio.selectBanner")}
					onchange={(event) => void upload(event, "banner")}
					class="hidden"
				/>
				<input
					bind:this={portraitInput}
					type="file"
					accept="image/png,image/jpeg,image/webp,image/gif"
					disabled={locked}
					aria-label={t("profileStudio.selectPortrait")}
					onchange={(event) => void upload(event, "portrait")}
					class="hidden"
				/>

				<section class="space-y-4 rounded-[12px] border border-fg/[0.07] bg-fg/[0.025] p-4 sm:p-5">
					<div class="flex flex-wrap items-start justify-between gap-2">
						<div>
							<h3 class="text-sm font-semibold tracking-tight text-fg">{t("profileStudio.mediaTitle")}</h3>
							<p class="mt-0.5 text-xs text-fg-muted">{t("profileStudio.mediaHelp")}</p>
						</div>
						{#if processingImage}
							<span class="inline-flex items-center gap-1.5 text-xs font-medium text-brand-300">
								<LoaderCircle class="h-3.5 w-3.5 animate-spin" />
								{t("publicProfile.processingImage")}
							</span>
						{/if}
					</div>

					<div class="grid gap-4 sm:grid-cols-12">
						<div class="flex flex-col rounded-[12px] border border-fg/[0.07] bg-bg/55 p-3.5 sm:col-span-7">
							<div class="flex items-center justify-between gap-2">
								<div class="flex items-center gap-2">
									<h4 class="text-xs font-semibold text-fg">{t("publicProfile.banner")}</h4>
									<span class="font-mono text-[10px] text-fg-subtle">1280×384</span>
									{#if isAnimatedImage(draft.banner)}
										<span class="rounded-[6px] bg-brand-500/15 px-1.5 py-0.5 text-[10px] font-semibold text-brand-300">GIF</span>
									{/if}
								</div>
								{#if draft.banner}
									<button
										type="button"
										disabled={locked}
										onclick={() => {
											closeCrop();
											draft.banner = "";
										}}
										class="cursor-pointer text-[11px] font-medium text-fg-muted transition-colors hover:text-danger"
									>
										{t("profileStudio.removeCover")}
									</button>
								{/if}
							</div>

							<div class="group profile-banner-frame mt-2.5 grid place-items-center rounded-[10px] border border-fg/[0.07]">
								{#if draft.banner}
									<img src={draft.banner} alt="" class="h-full w-full object-cover object-center" />
								{:else}
									<div class="flex flex-col items-center gap-1.5 text-fg-subtle">
										<ImageIcon class="h-5 w-5" />
										<span class="text-[11px]">{t("profileStudio.noCustomBanner")}</span>
									</div>
								{/if}
								<div
									class="absolute inset-0 flex items-center justify-center gap-2 bg-black/60 opacity-0 transition-opacity duration-150 focus-within:opacity-100 group-hover:opacity-100"
								>
									<button
										type="button"
										disabled={locked}
										onclick={() => void pickImage("banner")}
										class="inline-flex h-8 cursor-pointer items-center gap-1.5 !rounded-[8px] bg-bg-elevated px-3 text-xs font-medium text-fg transition-colors hover:bg-bg-subtle disabled:opacity-45"
									>
										<Upload class="h-3.5 w-3.5 text-brand-400" />
										{t("profileStudio.changeBanner")}
									</button>
									{#if draft.banner}
										<button
											type="button"
											disabled={locked}
											onclick={() => {
												closeCrop();
												draft.banner = "";
											}}
											aria-label={t("profileStudio.removeCover")}
											class="inline-flex h-8 cursor-pointer items-center gap-1 !rounded-[8px] bg-danger/20 px-2.5 text-xs font-medium text-danger transition-colors hover:bg-danger/30 disabled:opacity-45"
										>
											<Trash2 class="h-3.5 w-3.5" />
											{t("common.remove")}
										</button>
									{/if}
								</div>
							</div>

							<button
								type="button"
								disabled={locked}
								onclick={() => void pickImage("banner")}
								class="mt-2.5 inline-flex h-9 w-full cursor-pointer items-center justify-center gap-1.5 rounded-[10px] bg-fg/[0.06] px-3 text-xs font-medium text-fg transition-colors hover:bg-fg/10 disabled:opacity-45"
							>
								<Upload class="h-3.5 w-3.5 text-brand-400" />
								{t("publicProfile.chooseImage")}
							</button>

							<div class="mt-3.5 space-y-2">
								<span class="block text-xs font-medium text-fg-muted">{t("profileStudio.coverPresets")}</span>
								<div class="grid grid-cols-4 gap-2">
									{#each ["prism", "aurora", "horizon", "constellation"] as presetId}
										<button
											type="button"
											disabled={locked}
											onclick={() => preset(presetId as "prism" | "aurora" | "horizon" | "constellation")}
											class="group cursor-pointer overflow-hidden !rounded-[8px] border border-fg/[0.08] bg-bg/85 text-center transition-[transform,border-color] duration-150 hover:-translate-y-0.5 hover:border-brand-400/50"
										>
											<span class="cover-art cover-art--{presetId} block h-8 w-full" aria-hidden="true"></span>
											<span class="block truncate px-1 py-1 text-[10px] font-medium text-fg-muted group-hover:text-fg">
												{t(`profileStudio.${presetId}`)}
											</span>
										</button>
									{/each}
								</div>
							</div>
						</div>

						<div class="flex flex-col rounded-[12px] border border-fg/[0.07] bg-bg/55 p-3.5 sm:col-span-5">
							<div class="flex items-center justify-between gap-2">
								<div class="flex items-center gap-2">
									<h4 class="text-xs font-semibold text-fg">{t("publicProfile.portrait")}</h4>
									<span class="font-mono text-[10px] text-fg-subtle">320×320</span>
									{#if isAnimatedImage(draft.portrait)}
										<span class="rounded-[6px] bg-brand-500/15 px-1.5 py-0.5 text-[10px] font-semibold text-brand-300">GIF</span>
									{/if}
								</div>
								{#if draft.portrait}
									<button
										type="button"
										disabled={locked}
										onclick={() => {
											closeCrop();
											draft.portrait = "";
										}}
										class="cursor-pointer text-[11px] font-medium text-fg-muted transition-colors hover:text-danger"
									>
										{t("profileStudio.useSkin")}
									</button>
								{/if}
							</div>

							<div class="mt-2.5 flex h-32 items-center justify-center gap-3 overflow-hidden rounded-[10px] border border-fg/[0.07] bg-transparent px-3">
								{#if draft.portrait}
									<img src={draft.portrait} alt="" class="h-[72px] w-[72px] rounded-[10px] border border-fg/10 object-cover" />
								{/if}
								<Character3DAvatar
									username={profile.username}
									skinUrl={selfSkinUrl}
									avatarUrl={profile.avatarUrl}
									slim={selfSlim}
									status="online"
									headSizeClass="h-14 w-14"
									miniSizeClass="h-20 w-14"
								/>
							</div>

							<button
								type="button"
								disabled={locked}
								onclick={() => void pickImage("portrait")}
								class="mt-2.5 inline-flex h-9 w-full cursor-pointer items-center justify-center gap-1.5 rounded-[10px] bg-fg/[0.06] px-3 text-xs font-medium text-fg transition-colors hover:bg-fg/10 disabled:opacity-45"
							>
								<Upload class="h-3.5 w-3.5 text-brand-400" />
								{t("publicProfile.chooseImage")}
							</button>

							<p class="mt-3 text-[11px] leading-relaxed text-fg-muted">
								{t("profileStudio.portraitHelper")}
							</p>
						</div>
					</div>

					{#if crop}
						<ProfileImageEditor
							image={crop.image}
							kind={crop.kind}
							onapply={(value) => {
								if (crop) draft[crop.kind] = value;
								closeCrop();
							}}
							oncancel={closeCrop}
						/>
					{/if}
				</section>

				<ProfileStyleEditor
					bind:value={draft.profileStyle}
					{plan}
					disabled={locked}
					previewName={draft.displayName || profile.username}
					previewImage={draft.portrait || profile.avatarUrl || "/grass_head.png"}
					previewBanner={draft.banner}
				/>
			{:else}
				<section class="space-y-5 rounded-[12px] border border-fg/[0.07] bg-fg/[0.025] p-4 sm:p-5">
					<div class="flex flex-wrap items-start justify-between gap-2">
						<div>
							<h3 class="text-sm font-semibold tracking-tight text-fg">{t("profileStudio.showcaseTitle")}</h3>
							<p class="mt-0.5 text-xs text-fg-muted">{t("profileStudio.showcaseHelp")}</p>
						</div>
						<span class="rounded-[8px] bg-brand-500/15 px-2.5 py-1 font-mono text-[11px] font-medium tabular-nums text-brand-300">
							{t("profileStudio.favouritesCounter", { count: draft.packs.length, max: favourites })}
						</span>
					</div>

					<div class="space-y-2">
						<span class="block text-xs font-medium text-fg-muted">{t("planProfile.showcaseLayout")}</span>
						<div class="grid grid-cols-3 gap-2">
							{#each profileShowcaseLayouts as layoutOpt}
								{@const layoutAllowed = (profileBenefits[plan].showcaseLayouts as readonly string[]).includes(layoutOpt)}
								{@const isSelected = (draft.profileStyle.showcaseLayout || "grid") === layoutOpt}
								<button
									type="button"
									disabled={locked}
									onclick={() => {
										if (layoutAllowed) draft.profileStyle = { ...draft.profileStyle, showcaseLayout: layoutOpt };
										else planPrompt.open(t("planPrompt.style"), "pro");
									}}
									class="flex cursor-pointer flex-col gap-2 rounded-[10px] border p-2.5 text-left transition-colors {isSelected
										? 'border-brand-400/60 bg-brand-500/15 ring-1 ring-brand-400/25'
										: 'border-fg/[0.08] bg-bg/65 hover:border-fg/20 hover:bg-bg/85'}"
								>
									<div class="layout-wireframe layout-wireframe--{layoutOpt}" aria-hidden="true">
										<span class="layout-wireframe-tile"></span>
										<span class="layout-wireframe-tile"></span>
										<span class="layout-wireframe-tile"></span>
									</div>
									<span class="flex w-full items-center justify-between gap-1.5">
										<span class="truncate text-[11px] font-medium {isSelected ? 'text-fg' : 'text-fg-muted'}">
											{t(`planProfile.showcaseLayout_${layoutOpt}`)}
										</span>
										{#if !layoutAllowed}
											<LockKeyhole class="h-3 w-3 shrink-0 text-fg-subtle" />
										{:else if isSelected}
											<Check class="h-3.5 w-3.5 shrink-0 text-brand-400" />
										{/if}
									</span>
								</button>
							{/each}
						</div>
					</div>

					{#if draft.packs.length}
						<ul class="space-y-2">
							{#each draft.packs as name, index (name)}
								{@const art = favouriteArtwork(name, draft.packArtwork, installed)}
								<li class="flex items-center gap-3 rounded-[10px] border border-fg/[0.07] bg-bg/65 px-3 py-2.5">
									<img
										src={art.icon}
										alt=""
										loading="lazy"
										class="h-9 w-9 shrink-0 rounded-[8px] bg-bg-elevated object-cover"
										onerror={fallbackImage}
									/>
									<div class="min-w-0 flex-1">
										<p class="truncate text-xs font-semibold text-fg" title={name}>{art.title}</p>
										<p class="mt-0.5 text-[11px] text-fg-subtle">{art.kind === "mod" ? "Mod" : "Modpack"}</p>
									</div>
									<div class="flex shrink-0 items-center gap-1">
										<button
											type="button"
											disabled={locked || index === 0}
											aria-label={t("profileStudio.moveUp", { name })}
											class="grid h-7 w-7 cursor-pointer place-items-center !rounded-[8px] bg-fg/[0.05] text-fg-muted transition-colors hover:bg-fg/10 hover:text-fg disabled:opacity-30"
											onclick={() => reorder(index, -1)}
										>
											<ArrowUp class="h-3.5 w-3.5" />
										</button>
										<button
											type="button"
											disabled={locked || index === draft.packs.length - 1}
											aria-label={t("profileStudio.moveDown", { name })}
											class="grid h-7 w-7 cursor-pointer place-items-center !rounded-[8px] bg-fg/[0.05] text-fg-muted transition-colors hover:bg-fg/10 hover:text-fg disabled:opacity-30"
											onclick={() => reorder(index, 1)}
										>
											<ArrowDown class="h-3.5 w-3.5" />
										</button>
										<button
											type="button"
											disabled={locked}
											aria-label={`${t("common.remove")}: ${name}`}
											class="grid h-7 w-7 cursor-pointer place-items-center !rounded-[8px] bg-fg/[0.05] text-fg-muted transition-colors hover:bg-danger/15 hover:text-danger disabled:opacity-30"
											onclick={() => toggleFavourite(name)}
										>
											<X class="h-3.5 w-3.5" />
										</button>
									</div>
								</li>
							{/each}
						</ul>
					{:else}
						<div class="rounded-[10px] border border-dashed border-fg/10 bg-bg/40 p-5 text-center text-xs text-fg-muted">
							{t("profileStudio.favouritesEmpty")}
						</div>
					{/if}

					<div class="space-y-3 pt-1">
						<div class="flex flex-wrap items-center justify-between gap-2">
							<span class="text-xs font-semibold text-fg">{t("publicProfile.addFavourite")}</span>
							<div class="inline-flex rounded-[10px] border border-fg/[0.07] bg-bg/70 p-0.5">
								<button
									type="button"
									disabled={locked}
									onclick={() => (favouriteType = "modpack")}
									class="cursor-pointer !rounded-[8px] px-2.5 py-1 text-[11px] font-medium transition-colors {favouriteType === 'modpack'
										? 'bg-brand-500 text-brand-foreground'
										: 'text-fg-muted hover:text-fg'}"
								>
									Modpacks
								</button>
								<button
									type="button"
									disabled={locked}
									onclick={() => (favouriteType = "mod")}
									class="cursor-pointer !rounded-[8px] px-2.5 py-1 text-[11px] font-medium transition-colors {favouriteType === 'mod'
										? 'bg-brand-500 text-brand-foreground'
										: 'text-fg-muted hover:text-fg'}"
								>
									Mods
								</button>
							</div>
						</div>

						<form
							class="flex gap-2"
							onsubmit={(event) => {
								event.preventDefault();
								addFavourite();
							}}
						>
							<div class="relative min-w-0 flex-1">
								<Search class="pointer-events-none absolute left-3 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-fg-subtle" />
								<input
									disabled={locked || draft.packs.length >= favourites}
									bind:value={favouriteName}
									maxlength="80"
									placeholder={t("profileStudio.favouritePlaceholder")}
									class="h-9 w-full rounded-[10px] border border-fg/[0.08] bg-bg/80 pl-9 pr-3 text-xs text-fg outline-none transition-colors placeholder:text-fg-subtle focus:border-brand-400/70"
								/>
							</div>
							<button
								type="submit"
								disabled={locked || !favouriteName.trim() || draft.packs.length >= favourites || draft.packs.includes(favouriteName.trim())}
								class="inline-flex h-9 shrink-0 cursor-pointer items-center gap-1.5 rounded-[10px] bg-fg/[0.06] px-3.5 text-xs font-medium text-fg transition-colors hover:bg-fg/10 disabled:opacity-45"
							>
								<Plus class="h-3.5 w-3.5 text-brand-400" />
								{t("common.add")}
							</button>
						</form>

						{#if catalogueBusy}
							<p role="status" class="flex items-center gap-2 text-xs text-fg-muted">
								<LoaderCircle class="h-3.5 w-3.5 animate-spin text-brand-400" />
								{t("common.loading")}
							</p>
						{/if}
						{#if catalogueError}
							<p class="text-xs text-fg-muted">{t("showcaseCatalogue.unavailable")}</p>
						{/if}
						{#if catalogue.length}
							<div aria-label={t("showcaseCatalogue.results")} class="grid gap-2 sm:grid-cols-2">
								{#each catalogue as item (`${item.source}:${item.sourceId}`)}
									<button
										type="button"
										disabled={locked || draft.packs.length >= favourites}
										onclick={() => chooseFavourite(item)}
										class="flex cursor-pointer items-center gap-2.5 rounded-[10px] border border-fg/[0.07] bg-bg/65 p-2.5 text-left transition-colors hover:border-brand-400/45 hover:bg-bg/90 disabled:opacity-45"
									>
										<img
											src={item.iconUrl || "/grass_block.png"}
											alt=""
											class="h-9 w-9 shrink-0 rounded-[8px] bg-bg-elevated object-cover"
											onerror={fallbackImage}
										/>
										<span class="min-w-0 flex-1">
											<span class="block truncate text-xs font-semibold text-fg">{item.title}</span>
											<span class="block text-[11px] text-fg-muted">{item.source === "curseforge" ? "CurseForge" : "Modrinth"}</span>
										</span>
										<Star class="h-3.5 w-3.5 shrink-0 text-brand-400" />
									</button>
								{/each}
							</div>
						{/if}
					</div>

					{#if installed.length}
						<div class="space-y-2.5 border-t border-fg/[0.07] pt-4">
							<h4 class="text-xs font-semibold text-fg">{t("profileStudio.fromLibrary")}</h4>
							<div class="grid gap-2 sm:grid-cols-2">
								{#each installed as instance (instance.id)}
									{@const activePack = draft.packs.includes(instance.name)}
									<button
										type="button"
										disabled={locked || (!activePack && draft.packs.length >= favourites)}
										aria-pressed={activePack}
										onclick={() => toggleFavourite(instance.name)}
										class="flex cursor-pointer items-center gap-2.5 rounded-[10px] border p-2.5 text-left transition-colors disabled:opacity-45 {activePack
											? 'border-brand-400/50 bg-brand-500/15'
											: 'border-fg/[0.07] bg-bg/60 hover:border-fg/15 hover:bg-bg/85'}"
									>
										<img
											src={getIconSrc(instance.icon)}
											alt=""
											class="h-9 w-9 shrink-0 rounded-[8px] bg-bg-elevated object-cover"
											onerror={fallbackImage}
										/>
										<span class="min-w-0 flex-1">
											<span class="block truncate text-xs font-semibold text-fg">{instance.name}</span>
											<span class="block text-[11px] text-fg-muted">Minecraft {instance.mcVersion}</span>
										</span>
										{#if activePack}
											<span class="grid h-5 w-5 shrink-0 place-items-center rounded-[6px] bg-brand-500/20 text-brand-400">
												<Check class="h-3.5 w-3.5" />
											</span>
										{/if}
									</button>
								{/each}
							</div>
						</div>
					{/if}
				</section>

				<PackCollections bind:value={draft.collections} editing disabled={locked} {maximum} />
			{/if}
		</div>
	</div>

	<aside
		class="profile-live-preview showcase-stage relative overflow-hidden rounded-[14px] border border-fg/[0.07] bg-bg/65 p-4"
		aria-label={t("profileStudio.livePreview")}
	>
		<div class="relative z-10 space-y-4">
			<div class="flex items-center justify-between gap-2">
				<span class="flex items-center gap-2 text-xs font-semibold text-fg">
					<Eye class="h-3.5 w-3.5 text-brand-400" />
					{t("profileStudio.livePreview")}
				</span>
				<span class="rounded-[8px] bg-brand-500/15 px-2 py-0.5 text-[11px] font-medium text-brand-300">
					{tierLabel}
				</span>
			</div>

			<ProfileSignature signature={draft.profileStyle}>
				<article class="relative isolate overflow-hidden rounded-[12px] border border-fg/10 bg-bg-elevated shadow-[0_14px_36px_rgb(0_0_0/0.45)]">
					<div
						data-profile-banner
						aria-hidden="true"
						class="profile-banner-frame pointer-events-none border-b border-fg/[0.08]"
					>
						<ProfileBanner src={draft.banner} variant="header" />
					</div>

					<div data-profile-preview class="relative z-10 -mt-8 space-y-3 px-4 pb-4">
						<div data-profile-heading class="flex items-end justify-between gap-2">
							<div data-profile-avatar class="h-16 w-16 shrink-0 rounded-[12px] border-[3px] border-bg-elevated bg-transparent shadow-soft">
								{#if draft.portrait}
									<img src={draft.portrait} alt="" class="h-full w-full rounded-[inherit] object-cover" />
								{:else}
									<img
										src={profile.avatarUrl || "/grass_head.png"}
										alt=""
										class="h-full w-full rounded-[inherit] object-cover [image-rendering:pixelated]"
									/>
								{/if}
							</div>
							<Character3DAvatar
								username={profile.username}
								skinUrl={selfSkinUrl}
								avatarUrl={profile.avatarUrl}
								slim={selfSlim}
								showMini={true}
								status="online"
								headSizeClass="hidden"
								miniSizeClass="h-14 w-10"
							/>
						</div>

						<div>
							<h4 data-profile-name class="break-words text-sm font-semibold tracking-tight text-fg">
								{draft.displayName.trim() || profile.username}
							</h4>
							<p class="mt-0.5 truncate font-mono text-[11px] text-fg-muted">@{profile.username}</p>
						</div>

						<div data-profile-tags><AccountBadges role={resolvedRole} tags={profile.tags} plan={profile.membership?.plan} /></div>

						{#if draft.status.trim()}
							<p data-profile-status class="rounded-[10px] border border-brand-400/25 bg-brand-500/10 px-3 py-2 text-xs leading-snug text-fg">
								{draft.status}
							</p>
						{/if}

						{#if draft.description.trim()}
							<p class="line-clamp-4 whitespace-pre-wrap break-words text-xs leading-relaxed text-fg-muted">
								{draft.description}
							</p>
						{/if}

						{#if draft.packs.length}
							<div class="border-t border-fg/[0.07] pt-3">
								<p class="mb-2 text-xs font-medium text-fg-muted">{t("publicProfile.packs")}</p>
								<ProfileFavourites names={draft.packs.slice(0, 3)} artwork={draft.packArtwork} compact />
								{#if draft.packs.length > 3}
									<span class="mt-1.5 block text-[11px] text-fg-subtle">
										{t("profileStudio.moreInShowcase", { count: draft.packs.length - 3 })}
									</span>
								{/if}
							</div>
						{/if}
					</div>
				</article>
			</ProfileSignature>

			<div class="space-y-2 pt-0.5">
				<span class="block text-xs font-medium text-fg-muted">{t("profileStudio.friendsSidebarPreview")}</span>
				<div class="relative isolate overflow-hidden rounded-[10px] border border-fg/[0.08] bg-bg-elevated">
					<div aria-hidden="true" class="profile-banner-frame border-b border-fg/[0.08]">
						<ProfileBanner src={draft.banner} variant="header" />
					</div>
					<div class="relative z-10 flex min-w-0 flex-1 items-center gap-2.5 bg-bg-elevated px-3 py-2.5">
						<div class="relative shrink-0">
							<img
								src={draft.portrait || profile.avatarUrl || "/grass_head.png"}
								alt=""
								class="h-8 w-8 rounded-[8px] object-cover [image-rendering:pixelated]"
							/>
							<span class="absolute -bottom-0.5 -right-0.5 h-2.5 w-2.5 rounded-full border-2 border-bg-elevated bg-success"></span>
						</div>
						<div class="min-w-0 flex-1">
							<p class="truncate text-xs font-semibold text-fg">{draft.displayName.trim() || profile.username}</p>
							<p class="truncate text-[11px] text-fg-muted">{draft.status.trim() || t("profileStudio.onlineInLuxmc")}</p>
						</div>
					</div>
				</div>
			</div>

			<button
				type="button"
				class="inline-flex h-9 w-full cursor-pointer items-center justify-center gap-1.5 rounded-[10px] bg-fg/[0.06] px-3 text-xs font-medium text-fg transition-colors hover:bg-fg/10 disabled:opacity-45"
				disabled={locked || pendingImage}
				onclick={onpreview}
			>
				<Eye class="h-3.5 w-3.5 text-brand-400" />
				{t("profileStudio.fullPreview")}
			</button>
		</div>
	</aside>
</div>

<style>
	.profile-editor-grid {
		display: grid;
		grid-template-columns: minmax(0, 1fr) 316px;
		gap: 20px;
		align-items: start;
	}
	.profile-live-preview {
		position: sticky;
		top: 0;
		min-width: 0;
	}
	.showcase-stage::before {
		content: "";
		position: absolute;
		inset: -20% -15% auto;
		height: 220px;
		pointer-events: none;
		background: radial-gradient(ellipse at 50% 0%, color-mix(in srgb, var(--profile-accent, rgb(var(--brand-500))), transparent 86%), transparent 72%);
	}
	.layout-wireframe {
		display: grid;
		grid-template-columns: repeat(3, minmax(0, 1fr));
		gap: 4px;
		height: 36px;
		width: 100%;
		padding: 4px;
		border-radius: 7px;
		background: rgb(var(--bg-elevated));
		border: 1px solid rgb(var(--fg) / 0.06);
	}
	.layout-wireframe-tile {
		border-radius: 4px;
		background: rgb(var(--fg) / 0.12);
	}
	.layout-wireframe--spotlight {
		grid-template-columns: repeat(2, minmax(0, 1fr));
		grid-template-rows: 1.35fr 1fr;
	}
	.layout-wireframe--spotlight .layout-wireframe-tile:first-child {
		grid-column: 1 / -1;
		background: rgb(var(--brand-400) / 0.35);
	}
	.layout-wireframe--poster .layout-wireframe-tile {
		background: linear-gradient(180deg, rgb(var(--brand-400) / 0.28) 58%, rgb(var(--fg) / 0.1) 58%);
	}
	.cover-art {
		background-color: rgb(var(--bg-overlay));
	}
	.cover-art--prism {
		background-image:
			radial-gradient(circle at 69% 38%, rgb(var(--brand-100) / 0.95) 0 6%, rgb(var(--brand-400) / 0.55) 14%, transparent 36%),
			conic-gradient(from 210deg at 69% 105%, transparent 0deg, rgb(var(--amethyst-400) / 0.75) 18deg, transparent 34deg, rgb(var(--brand-300) / 0.9) 52deg, transparent 70deg, rgb(var(--brand-600) / 0.85) 88deg, transparent 112deg),
			linear-gradient(180deg, rgb(var(--brand-950)), rgb(var(--bg-overlay)));
	}
	.cover-art--aurora {
		background-image:
			repeating-radial-gradient(ellipse 130% 62% at 50% -18%, rgb(var(--brand-300) / 0.5) 0 7%, rgb(var(--amethyst-400) / 0.42) 12%, rgb(var(--success) / 0.3) 18%, transparent 27%),
			linear-gradient(180deg, rgb(var(--brand-950)) 0 62%, rgb(var(--bg-overlay)) 63%);
	}
	.cover-art--horizon {
		background-image:
			radial-gradient(circle at 70% 56%, rgb(var(--brand-100)) 0 14%, rgb(var(--warning) / 0.75) 21%, transparent 44%),
			linear-gradient(168deg, transparent 58%, rgb(var(--amethyst-500) / 0.55) 59% 72%, rgb(var(--bg-overlay)) 73%),
			linear-gradient(180deg, rgb(var(--brand-950)), rgb(var(--brand-600) / 0.8) 68%, rgb(var(--bg-overlay)));
	}
	.cover-art--constellation {
		background-image:
			radial-gradient(circle at 18% 72%, rgb(var(--brand-100)) 0 2px, transparent 3px),
			radial-gradient(circle at 38% 38%, rgb(var(--brand-200)) 0 2px, transparent 3px),
			radial-gradient(circle at 58% 58%, rgb(var(--brand-100)) 0 2px, transparent 3px),
			radial-gradient(circle at 78% 26%, rgb(var(--brand-200)) 0 2px, transparent 3px),
			radial-gradient(ellipse at 30% 30%, rgb(var(--amethyst-500) / 0.5), transparent 62%),
			linear-gradient(135deg, rgb(var(--brand-950)), rgb(var(--bg-overlay)));
	}
	@media (max-width: 900px) {
		.profile-editor-grid {
			grid-template-columns: minmax(0, 1fr);
		}
		.profile-live-preview {
			position: static;
		}
	}
</style>
