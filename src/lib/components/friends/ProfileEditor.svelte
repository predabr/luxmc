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
	import { button } from "$lib/components/ui/button";
	import { prepareAnimatedImage, isAnimatedImage, isGifFile } from "$lib/utils/animatedImage";
	import { planPrompt } from "$lib/stores/planPrompt.svelte";
	import { profileCover } from "$lib/utils/profileImages";
	import { resolveRole } from "$lib/utils/owner";
	import AccountBadges from "$lib/components/ui/AccountBadges.svelte";
	import Character3DAvatar from "./Character3DAvatar.svelte";
	import PackCollections from "./PackCollections.svelte";
	import ProfileFavourites from "./ProfileFavourites.svelte";
	import { distinctFavourites, favouriteKey, favouriteArtwork, safeFavouriteIcon } from "$lib/utils/profileFavourites";
	import ProfileImageEditor from "./ProfileImageEditor.svelte";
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
		Plus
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
	const favourites = $derived(profileBenefits[plan].favourites);
	const maximum = $derived(plan === "pro" ? 24 : plan === "plus" ? 12 : 6);
	const installed = $derived(
		profiles.list.filter((item, index, list) => list.findIndex((entry) => entry.name === item.name) === index)
	);
	const selfSkinUrl = $derived(activeSkinStore.current.skinUrl || account.value?.skinUrl || null);
	const selfSlim = $derived(
		activeSkinStore.current.type === "alex" || account.value?.skinVariant?.toLowerCase() === "slim"
	);

	const tabs = $derived([
		{ id: "identity", icon: UserRound, label: t("profileStudio.identity"), hint: "Nome, status e bio" },
		{ id: "appearance", icon: Palette, label: t("profileStudio.appearance"), hint: "Capa, avatar e estilo" },
		{ id: "showcase", icon: LayoutGrid, label: t("profileStudio.showcase"), hint: `${draft.packs.length}/${favourites} favoritos` }
	] as const);

	const quickStatuses = $derived([
		t("profileStudio.readyStatus"),
		t("profileStudio.buildingStatus"),
		t("profileStudio.adventureStatus"),
		"Jogando com a turma",
		"Disponível para call"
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
				filters: [{ name: "Imagens e GIFs", extensions: ["png", "jpg", "jpeg", "webp", "gif"] }]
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
	<div class="min-w-0 space-y-4">
		<div class="grid grid-cols-3 gap-1.5 rounded-md border border-fg/12 bg-bg/40 p-1.5" role="tablist" aria-label={t("profileStudio.sections")}>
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
					class="flex cursor-pointer items-center gap-2.5 rounded-sm border px-3 py-2.5 text-left transition-colors {active
						? 'border-brand-400/40 bg-brand-500/14 text-fg'
						: 'border-transparent text-fg-muted hover:bg-fg/[0.04] hover:text-fg'}"
				>
					<span
						class="grid h-8 w-8 shrink-0 place-items-center rounded-xs border {active
							? 'border-brand-400/35 bg-brand-500/20 text-brand-300'
							: 'border-fg/10 bg-bg-subtle/60 text-fg-muted'}"
					>
						<tab.icon class="h-4 w-4" />
					</span>
					<span class="min-w-0">
						<span class="block truncate text-xs font-bold">{tab.label}</span>
						<span class="hidden truncate text-[10px] text-fg-subtle sm:block">{tab.hint}</span>
					</span>
				</button>
			{/each}
		</div>

		{#if error}
			<p role="alert" class="rounded-sm border border-danger/30 bg-danger/10 p-3 text-xs font-medium text-danger">{error}</p>
		{/if}

		<div role="tabpanel" tabindex="0" id="profile-section-{section}" aria-labelledby="profile-tab-{section}" class="space-y-4">
			{#if section === "identity"}
				<section class="space-y-4 rounded-md border border-fg/10 bg-bg-subtle/35 p-4 sm:p-5">
					<div class="flex flex-wrap items-center justify-between gap-2 border-b border-fg/[0.08] pb-3">
						<div>
							<h3 class="text-sm font-bold text-fg">{t("profileStudio.identityTitle")}</h3>
							<p class="mt-0.5 text-xs text-fg-muted">{t("profileStudio.identityHelp")}</p>
						</div>
						<span class="rounded-xs border border-fg/12 bg-bg/60 px-2.5 py-1 font-mono text-[11px] text-fg-muted">
							@{profile.username}
						</span>
					</div>

					<div class="grid gap-4 sm:grid-cols-2">
						<label class="editor-field">
							<span class="flex items-center justify-between text-xs font-semibold text-fg">
								<span>{t("publicProfile.displayName")}</span>
								<span class="font-mono text-[10px] text-fg-subtle">{draft.displayName.length}/32</span>
							</span>
							<input
								aria-label={t("publicProfile.displayName")}
								disabled={locked}
								bind:value={draft.displayName}
								maxlength="32"
								placeholder={profile.username}
								autocomplete="nickname"
								class="mt-1.5 h-10 w-full rounded-sm border border-fg/12 bg-bg/70 px-3 text-xs text-fg outline-none transition-colors focus:border-brand-400/65"
							/>
							<span class="mt-1 block text-[10px] text-fg-muted">{t("profileStudio.nameHelp")}</span>
						</label>

						<label class="editor-field">
							<span class="flex items-center justify-between text-xs font-semibold text-fg">
								<span>{t("publicProfile.status")}</span>
								<span class="font-mono text-[10px] text-fg-subtle">{draft.status.length}/80</span>
							</span>
							<input
								aria-label={t("publicProfile.status")}
								disabled={locked}
								bind:value={draft.status}
								maxlength="80"
								placeholder={t("profileStudio.statusPlaceholder")}
								class="mt-1.5 h-10 w-full rounded-sm border border-fg/12 bg-bg/70 px-3 text-xs text-fg outline-none transition-colors focus:border-brand-400/65"
							/>
							<span class="mt-1 block text-[10px] text-fg-muted">{t("profileStudio.statusHelp")}</span>
						</label>
					</div>

					<div class="space-y-1.5">
						<span class="text-[10px] font-bold uppercase tracking-wider text-fg-subtle">Sugestões rápidas de status</span>
						<div class="flex flex-wrap items-center gap-1.5" aria-label={t("profileStudio.statusSuggestions")}>
							{#each quickStatuses as statusOption}
								<button
									type="button"
									disabled={locked}
									onclick={() => (draft.status = statusOption)}
									class="cursor-pointer rounded-xs border px-2.5 py-1 text-[11px] font-medium transition-colors {draft.status === statusOption
										? 'border-brand-400/50 bg-brand-500/15 text-brand-300'
										: 'border-fg/12 bg-bg/60 text-fg-muted hover:border-fg/25 hover:text-fg'}"
								>
									{statusOption}
								</button>
							{/each}
							{#if draft.status}
								<button
									type="button"
									disabled={locked}
									onclick={() => (draft.status = "")}
									class="cursor-pointer rounded-xs border border-danger/25 bg-danger/10 px-2.5 py-1 text-[11px] font-medium text-danger hover:bg-danger/20"
								>
									{t("profileStudio.clearStatus")}
								</button>
							{/if}
						</div>
					</div>
				</section>

				<section class="space-y-3 rounded-md border border-fg/10 bg-bg-subtle/35 p-4 sm:p-5">
					<label class="block">
						<span class="flex items-center justify-between text-xs font-bold text-fg">
							<span>{t("publicProfile.about")}</span>
							<span class="font-mono text-[10px] text-fg-subtle">{draft.description.length}/400</span>
						</span>
						<textarea
							aria-label={t("publicProfile.about")}
							disabled={locked}
							bind:value={draft.description}
							maxlength="400"
							rows="4"
							placeholder={t("profileStudio.bioPlaceholder")}
							class="mt-2 w-full resize-y rounded-sm border border-fg/12 bg-bg/70 p-3 text-xs leading-relaxed text-fg outline-none transition-colors focus:border-brand-400/65"
						></textarea>
						<span class="mt-1 block text-[10px] text-fg-muted">{t("profileStudio.bioHelp")}</span>
					</label>

					<div class="flex flex-wrap items-center gap-2 pt-1">
						<span class="text-[11px] text-fg-muted">{t("profileStudio.bioIdeas")}</span>
						{#each ["playStyle", "inviteBio"] as key}
							<button
								type="button"
								disabled={locked || draft.description.length + t(`profileStudio.${key}Template`).length + (draft.description.trim() ? 2 : 0) > 400}
								class="inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-xs border border-fg/12 bg-bg/65 px-2.5 text-[11px] font-semibold text-fg transition-colors hover:border-brand-400/45 disabled:opacity-45"
								onclick={() => bioTemplate(`${key}Template`)}
							>
								<Sparkles class="h-3 w-3 text-brand-400" />
								{t(`profileStudio.${key}`)}
							</button>
						{/each}
					</div>
				</section>

				<section class="flex flex-wrap items-center justify-between gap-3 rounded-md border border-fg/10 bg-bg-subtle/35 p-4">
					<div class="space-y-2">
						<div class="flex items-center gap-2 text-xs font-bold text-fg">
							<ShieldCheck class="h-4 w-4 text-brand-400" />
							{t("profileStudio.tagsTitle")}
						</div>
						<AccountBadges role={resolvedRole} tags={profile.tags} plan={profile.membership?.plan} size="md" />
						<p class="text-[11px] text-fg-muted">{t("profileStudio.tagsHelp")}</p>
					</div>
					{#if canManageTags}
						<button type="button" disabled={locked} class={button({ variant: "secondary", size: "sm" })} onclick={onmanageTags}>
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

				<section class="space-y-4 rounded-md border border-fg/10 bg-bg-subtle/35 p-4 sm:p-5">
					<div class="flex flex-wrap items-center justify-between gap-2 border-b border-fg/[0.08] pb-3">
						<div>
							<h3 class="text-sm font-bold text-fg">Capa & Retrato do Perfil</h3>
							<p class="mt-0.5 text-xs text-fg-muted">Sua capa aparece no perfil, na vitrine, na call e na sua barra de amigos.</p>
						</div>
						{#if processingImage}
							<span class="inline-flex items-center gap-1.5 text-xs text-brand-300">
								<LoaderCircle class="h-3.5 w-3.5 animate-spin" />
								{t("publicProfile.processingImage")}
							</span>
						{/if}
					</div>

					<div class="grid gap-3.5 sm:grid-cols-12">
						<div class="flex flex-col rounded-sm border border-fg/12 bg-bg/55 p-3.5 sm:col-span-7">
							<div class="flex items-center justify-between gap-2">
								<div class="flex items-center gap-2">
									<h4 class="text-xs font-bold text-fg">{t("publicProfile.banner")}</h4>
									<span class="font-mono text-[10px] text-fg-subtle">1280×384</span>
									{#if isAnimatedImage(draft.banner)}
										<span class="rounded-xs border border-brand-400/35 bg-brand-500/15 px-1.5 py-0.5 text-[9px] font-bold text-brand-300">GIF</span>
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
										class="cursor-pointer text-[11px] font-semibold text-danger hover:underline"
									>
										{t("profileStudio.removeCover")}
									</button>
								{/if}
							</div>

							<div class="relative mt-2.5 grid h-28 place-items-center overflow-hidden rounded-sm border border-fg/10 bg-bg-elevated">
								{#if draft.banner}
									<img src={draft.banner} alt="" class="h-full w-full object-cover" />
								{:else}
									<div class="flex flex-col items-center gap-1 text-fg-subtle">
										<ImageIcon class="h-5 w-5" />
										<span class="text-[10px]">Nenhuma capa personalizada</span>
									</div>
								{/if}
							</div>

							<button
								type="button"
								disabled={locked}
								onclick={() => void pickImage("banner")}
								class="mt-2.5 inline-flex h-9 w-full cursor-pointer items-center justify-center gap-1.5 rounded-sm border border-fg/14 bg-bg-elevated px-3 text-xs font-semibold text-fg transition-colors hover:border-brand-400/50 disabled:opacity-45"
							>
								<Upload class="h-3.5 w-3.5 text-brand-400" />
								{t("publicProfile.chooseImage")}
							</button>

							<div class="mt-3 space-y-1.5">
								<span class="text-[10px] font-bold uppercase tracking-wider text-fg-subtle">{t("profileStudio.coverPresets")}</span>
								<div class="grid grid-cols-4 gap-1.5">
									{#each ["prism", "aurora", "horizon", "constellation"] as presetId}
										<button
											type="button"
											disabled={locked}
											onclick={() => preset(presetId as "prism" | "aurora" | "horizon" | "constellation")}
											class="group cursor-pointer overflow-hidden rounded-xs border border-fg/12 bg-bg-elevated text-center transition-colors hover:border-brand-400/50"
										>
											<span class="cover-art cover-art--{presetId} block h-7 w-full" aria-hidden="true"></span>
											<span class="block truncate px-1 py-1 text-[10px] font-medium text-fg-muted group-hover:text-fg">
												{t(`profileStudio.${presetId}`)}
											</span>
										</button>
									{/each}
								</div>
							</div>
						</div>

						<div class="flex flex-col rounded-sm border border-fg/12 bg-bg/55 p-3.5 sm:col-span-5">
							<div class="flex items-center justify-between gap-2">
								<div class="flex items-center gap-2">
									<h4 class="text-xs font-bold text-fg">{t("publicProfile.portrait")}</h4>
									<span class="font-mono text-[10px] text-fg-subtle">320×320</span>
									{#if isAnimatedImage(draft.portrait)}
										<span class="rounded-xs border border-brand-400/35 bg-brand-500/15 px-1.5 py-0.5 text-[9px] font-bold text-brand-300">GIF</span>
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
										class="cursor-pointer text-[11px] font-semibold text-danger hover:underline"
									>
										Usar skin
									</button>
								{/if}
							</div>

							<div class="mt-2.5 flex h-28 items-center justify-center gap-3 overflow-hidden rounded-sm border border-fg/10 bg-bg-elevated px-3">
								{#if draft.portrait}
									<img src={draft.portrait} alt="" class="h-18 w-18 rounded-sm border border-fg/12 object-cover" />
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
								class="mt-2.5 inline-flex h-9 w-full cursor-pointer items-center justify-center gap-1.5 rounded-sm border border-fg/14 bg-bg-elevated px-3 text-xs font-semibold text-fg transition-colors hover:border-brand-400/50 disabled:opacity-45"
							>
								<Upload class="h-3.5 w-3.5 text-brand-400" />
								{t("publicProfile.chooseImage")}
							</button>

							<p class="mt-2.5 text-[10px] leading-relaxed text-fg-muted">
								PNG, JPG, WebP ou GIF (Plus/Pro). Sem retrato personalizado, o Luxmc exibe a cabeça da sua skin e seu personagem 3D.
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
				<section class="space-y-4 rounded-md border border-fg/10 bg-bg-subtle/35 p-4 sm:p-5">
					<div class="flex flex-wrap items-center justify-between gap-2 border-b border-fg/[0.08] pb-3">
						<div>
							<h3 class="text-sm font-bold text-fg">{t("profileStudio.showcaseTitle")}</h3>
							<p class="mt-0.5 text-xs text-fg-muted">{t("profileStudio.showcaseHelp")}</p>
						</div>
						<span class="rounded-xs border border-brand-400/30 bg-brand-500/12 px-2.5 py-1 font-mono text-xs font-bold text-brand-300">
							{draft.packs.length}/{favourites} favoritos
						</span>
					</div>

					<div class="space-y-1.5">
						<span class="text-[10px] font-bold uppercase tracking-wider text-fg-subtle">Layout da Vitrine</span>
						<div class="grid grid-cols-3 gap-2">
							{#each profileShowcaseLayouts as layoutOpt}
								{@const layoutAllowed = (profileBenefits[plan].showcaseLayouts as readonly string[]).includes(layoutOpt)}
								{@const isSelected = (draft.profileStyle.showcaseLayout || "grid") === layoutOpt}
								<button
									type="button"
									disabled={locked}
									onclick={() => {
										if (layoutAllowed) draft.profileStyle = { ...draft.profileStyle, showcaseLayout: layoutOpt };
										else planPrompt.open(t("planPrompt.style"), "plus");
									}}
									class="flex cursor-pointer items-center justify-between gap-2 rounded-sm border px-3 py-2 text-xs font-semibold transition-colors {isSelected
										? 'border-brand-400/50 bg-brand-500/14 text-fg'
										: 'border-fg/12 bg-bg/60 text-fg-muted hover:border-fg/25 hover:text-fg'}"
								>
									<span>{t(`planProfile.showcaseLayout_${layoutOpt}`)}</span>
									{#if isSelected}
										<Check class="h-3.5 w-3.5 text-brand-400" />
									{/if}
								</button>
							{/each}
						</div>
					</div>

					{#if draft.packs.length}
						<ol class="space-y-1.5">
							{#each draft.packs as name, index (name)}
								{@const art = favouriteArtwork(name, draft.packArtwork, installed)}
								<li class="flex items-center gap-2.5 rounded-sm border border-fg/10 bg-bg/65 px-3 py-2">
									<span class="w-6 shrink-0 font-mono text-[10px] font-bold text-brand-400">#{String(index + 1).padStart(2, "0")}</span>
									<img src={art.icon} alt="" loading="lazy" class="h-9 w-9 shrink-0 rounded-xs border border-fg/10 bg-bg-elevated object-contain p-0.5" onerror={fallbackImage} />
									<div class="min-w-0 flex-1">
										<p class="truncate text-xs font-semibold text-fg" title={name}>{art.title}</p>
										<p class="text-[10px] uppercase tracking-wider text-fg-subtle">{art.kind === "mod" ? "Mod" : "Modpack"}</p>
									</div>
									<div class="flex shrink-0 items-center gap-1">
										<button
											type="button"
											disabled={locked || index === 0}
											aria-label={t("profileStudio.moveUp", { name })}
											class="grid h-7 w-7 cursor-pointer place-items-center rounded-xs border border-fg/10 bg-bg-subtle/60 text-fg-muted hover:text-fg disabled:opacity-35"
											onclick={() => reorder(index, -1)}
										>
											<ArrowUp class="h-3.5 w-3.5" />
										</button>
										<button
											type="button"
											disabled={locked || index === draft.packs.length - 1}
											aria-label={t("profileStudio.moveDown", { name })}
											class="grid h-7 w-7 cursor-pointer place-items-center rounded-xs border border-fg/10 bg-bg-subtle/60 text-fg-muted hover:text-fg disabled:opacity-35"
											onclick={() => reorder(index, 1)}
										>
											<ArrowDown class="h-3.5 w-3.5" />
										</button>
										<button
											type="button"
											disabled={locked}
											aria-label={`${t("common.remove")}: ${name}`}
											class="grid h-7 w-7 cursor-pointer place-items-center rounded-xs border border-danger/25 bg-danger/10 text-danger hover:bg-danger/20 disabled:opacity-35"
											onclick={() => toggleFavourite(name)}
										>
											<X class="h-3.5 w-3.5" />
										</button>
									</div>
								</li>
							{/each}
						</ol>
					{:else}
						<div class="rounded-sm border border-dashed border-fg/15 bg-bg/40 p-5 text-center text-xs text-fg-muted">
							{t("profileStudio.favouritesEmpty")}
						</div>
					{/if}

					<div class="space-y-2.5 pt-1">
						<div class="flex flex-wrap items-center justify-between gap-2">
							<span class="text-xs font-bold text-fg">{t("publicProfile.addFavourite")}</span>
							<div class="inline-flex rounded-xs border border-fg/12 bg-bg/70 p-0.5">
								<button
									type="button"
									disabled={locked}
									onclick={() => (favouriteType = "modpack")}
									class="cursor-pointer rounded-xs px-2.5 py-1 text-[11px] font-semibold {favouriteType === 'modpack'
										? 'bg-brand-500 text-brand-foreground'
										: 'text-fg-muted hover:text-fg'}"
								>
									Modpacks
								</button>
								<button
									type="button"
									disabled={locked}
									onclick={() => (favouriteType = "mod")}
									class="cursor-pointer rounded-xs px-2.5 py-1 text-[11px] font-semibold {favouriteType === 'mod'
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
									class="h-9 w-full rounded-sm border border-fg/12 bg-bg/75 pl-9 pr-3 text-xs text-fg outline-none transition-colors focus:border-brand-400/65"
								/>
							</div>
							<button
								type="submit"
								disabled={locked || !favouriteName.trim() || draft.packs.length >= favourites || draft.packs.includes(favouriteName.trim())}
								class="inline-flex h-9 shrink-0 cursor-pointer items-center gap-1.5 rounded-sm border border-fg/14 bg-bg-elevated px-3.5 text-xs font-semibold text-fg hover:border-brand-400/50 disabled:opacity-45"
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
										class="flex cursor-pointer items-center gap-2.5 rounded-sm border border-fg/12 bg-bg/70 p-2 text-left transition-colors hover:border-brand-400/45 disabled:opacity-45"
									>
										<img src={item.iconUrl || "/grass_block.png"} alt="" class="h-9 w-9 shrink-0 rounded-xs object-contain" onerror={fallbackImage} />
										<span class="min-w-0 flex-1">
											<span class="block truncate text-xs font-semibold text-fg">{item.title}</span>
											<span class="block text-[10px] text-fg-muted">{item.source === "curseforge" ? "CurseForge" : "Modrinth"}</span>
										</span>
										<Star class="h-3.5 w-3.5 shrink-0 text-brand-400" />
									</button>
								{/each}
							</div>
						{/if}
					</div>

					{#if installed.length}
						<div class="space-y-2 border-t border-fg/[0.08] pt-3">
							<h4 class="text-xs font-bold text-fg">{t("profileStudio.fromLibrary")}</h4>
							<div class="grid gap-2 sm:grid-cols-2">
								{#each installed as instance (instance.id)}
									{@const activePack = draft.packs.includes(instance.name)}
									<button
										type="button"
										disabled={locked || (!activePack && draft.packs.length >= favourites)}
										aria-pressed={activePack}
										onclick={() => toggleFavourite(instance.name)}
										class="flex cursor-pointer items-center gap-2.5 rounded-sm border p-2 text-left transition-colors disabled:opacity-45 {activePack
											? 'border-brand-400/45 bg-brand-500/12'
											: 'border-fg/10 bg-bg/55 hover:border-fg/25'}"
									>
										<img src={instance.icon || "/grass_block.png"} alt="" class="h-8 w-8 shrink-0 rounded-xs object-cover" onerror={fallbackImage} />
										<span class="min-w-0 flex-1">
											<span class="block truncate text-xs font-semibold text-fg">{instance.name}</span>
											<span class="block text-[10px] text-fg-muted">Minecraft {instance.mcVersion}</span>
										</span>
										{#if activePack}
											<Check class="h-4 w-4 shrink-0 text-brand-400" />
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

	<aside class="profile-live-preview space-y-3" aria-label={t("profileStudio.livePreview")}>
		<div class="flex items-center justify-between text-[10px] font-bold uppercase tracking-widest text-fg-muted">
			<span class="flex items-center gap-1.5">
				<Eye class="h-3.5 w-3.5 text-brand-400" />
				{t("profileStudio.livePreview")}
			</span>
			<span class="font-mono text-[10px] text-brand-300">{plan.toUpperCase()}</span>
		</div>

		<ProfileSignature signature={draft.profileStyle}>
			<article class="overflow-hidden rounded-md border border-fg/14 bg-bg-subtle/45 shadow-soft">
				<div data-profile-banner class="relative h-28 overflow-hidden bg-gradient-to-br from-brand-500/25 via-bg-subtle to-bg-elevated">
					{#if draft.banner}
						<img src={draft.banner} alt="" class="h-full w-full object-cover" />
					{/if}
					<div class="absolute inset-0 bg-gradient-to-t from-bg-elevated via-bg-elevated/25 to-transparent"></div>
				</div>

				<div data-profile-preview class="relative space-y-3 px-4 pb-4">
					<div class="-mt-8 flex items-end justify-between gap-2">
						<div data-profile-avatar class="h-16 w-16 shrink-0 rounded-sm border-3 border-bg-elevated bg-bg-subtle shadow-soft">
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
						<h4 data-profile-name class="break-words text-sm font-bold text-fg">
							{draft.displayName.trim() || profile.username}
						</h4>
						<p class="mt-0.5 truncate font-mono text-[11px] text-fg-muted">@{profile.username}</p>
					</div>

					<AccountBadges role={resolvedRole} tags={profile.tags} plan={profile.membership?.plan} />

					{#if draft.status.trim()}
						<p data-profile-status class="rounded-xs border border-brand-400/25 bg-brand-500/10 px-2.5 py-2 text-xs leading-snug text-fg">
							{draft.status}
						</p>
					{/if}

					{#if draft.description.trim()}
						<p class="line-clamp-4 whitespace-pre-wrap break-words text-xs leading-relaxed text-fg-muted">
							{draft.description}
						</p>
					{/if}

					{#if draft.packs.length}
						<div class="border-t border-fg/[0.08] pt-2.5">
							<p class="mb-2 text-[10px] font-bold uppercase tracking-wider text-fg-muted">{t("publicProfile.packs")}</p>
							<ProfileFavourites names={draft.packs.slice(0, 3)} artwork={draft.packArtwork} compact />
							{#if draft.packs.length > 3}
								<span class="mt-1 block text-[10px] text-fg-subtle">+{draft.packs.length - 3} na vitrine</span>
							{/if}
						</div>
					{/if}
				</div>
			</article>
		</ProfileSignature>

		<div class="space-y-1.5 rounded-md border border-fg/10 bg-bg-subtle/35 p-3">
			<span class="text-[10px] font-bold uppercase tracking-wider text-fg-subtle">Prévia na Barra de Amigos</span>
			<div class="relative flex items-center gap-2.5 overflow-hidden rounded-sm border border-fg/12 bg-bg-elevated px-3 py-2.5">
				{#if draft.banner}
					<img src={draft.banner} alt="" aria-hidden="true" class="pointer-events-none absolute inset-0 h-full w-full object-cover opacity-55" />
					<div class="pointer-events-none absolute inset-0 bg-gradient-to-r from-bg-elevated/92 via-bg-elevated/55 to-bg-elevated/85"></div>
				{/if}
				<div class="relative z-10 flex min-w-0 flex-1 items-center gap-2.5">
					<img
						src={draft.portrait || profile.avatarUrl || "/grass_head.png"}
						alt=""
						class="h-8 w-8 shrink-0 rounded-xs object-cover [image-rendering:pixelated]"
					/>
					<div class="min-w-0 flex-1">
						<p class="truncate text-xs font-bold text-fg">{draft.displayName.trim() || profile.username}</p>
						<p class="truncate text-[10px] text-fg-muted">{draft.status.trim() || "Online no Luxmc"}</p>
					</div>
				</div>
			</div>
		</div>

		<button
			type="button"
			class="inline-flex h-9 w-full cursor-pointer items-center justify-center gap-1.5 rounded-sm border border-fg/14 bg-bg-subtle/75 px-3 text-xs font-semibold text-fg transition-colors hover:border-brand-400/50 disabled:opacity-45"
			disabled={locked || pendingImage}
			onclick={onpreview}
		>
			<Eye class="h-3.5 w-3.5 text-brand-400" />
			{t("profileStudio.fullPreview")}
		</button>
	</aside>
</div>

<style>
	.profile-editor-grid {
		display: grid;
		grid-template-columns: minmax(0, 1fr) 304px;
		gap: 20px;
		align-items: start;
	}
	.profile-live-preview {
		position: sticky;
		top: 0;
		min-width: 0;
	}
	.cover-art {
		background-color: rgb(var(--bg-overlay));
	}
	.cover-art--prism {
		background-image: repeating-linear-gradient(40deg, rgb(var(--brand-400) / 0.35) 0 14px, rgb(var(--info) / 0.14) 14px 32px);
	}
	.cover-art--aurora {
		background-image: radial-gradient(ellipse at 20% 15%, rgb(var(--brand-400) / 0.65), transparent 70%),
			radial-gradient(ellipse at 85% 85%, rgb(var(--success) / 0.55), transparent 70%);
	}
	.cover-art--horizon {
		background-image: linear-gradient(180deg, rgb(var(--info) / 0.65), transparent 70%),
			linear-gradient(150deg, transparent 50%, rgb(var(--bg-subtle)) 50%);
	}
	.cover-art--constellation {
		background-image: radial-gradient(circle, rgb(var(--brand-300) / 0.85) 1px, transparent 2px);
		background-size: 18px 14px;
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
