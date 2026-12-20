<script lang="ts">
	import { onDestroy } from "svelte";
	import { open } from "@tauri-apps/plugin-dialog";
	import MembershipCard from "./MembershipCard.svelte";
	import AccountBadges from "$lib/components/ui/AccountBadges.svelte";
	import ProfileBanner from "$lib/components/friends/ProfileBanner.svelte";
	import ProfileSignature from "$lib/components/ui/ProfileSignature.svelte";
	import ProfileImageEditor from "$lib/components/friends/ProfileImageEditor.svelte";
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { button as launcherButton } from "$lib/components/ui/button";
	import { luxAccountLogout } from "$lib/api/luxAccount";
	import { openMembershipPortal } from "$lib/api/membership";
	import { authReadLocalImage, authRenameOffline } from "$lib/api/auth";
	import { socialSaveProfile } from "$lib/api/social";
	import { cloudAccount } from "$lib/stores/cloudAccount.svelte";
	import { membershipState } from "$lib/stores/membership.svelte";
	import { appState } from "$lib/stores/app.svelte";
	import { account, saveCurrentAccount } from "$lib/stores/account.svelte";
	import { friendsState } from "$lib/stores/friends.svelte";
	import { publicProfile } from "$lib/stores/publicProfile.svelte";
	import { activeSkinStore } from "$lib/stores/skin.svelte";
	import { settings, type AppSettings } from "$lib/stores/settings.svelte";
	import { schedulePersist } from "$lib/stores/persistence.svelte";
	import { planPrompt } from "$lib/stores/planPrompt.svelte";
	import { gamingStats } from "$lib/stores/gamingStats.svelte";
	import { profiles } from "$lib/stores/profiles.svelte";
	import { isOwnerRole, resolveRole } from "$lib/utils/owner";
	import { focusTrap } from "$lib/utils/focusTrap";
	import { invalidatePlayerSkinCache } from "$lib/utils/character3dCache";
	import { profileCover } from "$lib/utils/profileImages";
	import { isGifFile, prepareAnimatedImage } from "$lib/utils/animatedImage";
	import {
		activeProfileImage,
		activeProfileStyle,
		defaultProfileStyle,
		profileAccents,
		profileBenefits,
		profileFrames,
		type ProfilePlan,
		type ProfileStyle
	} from "$lib/utils/profileStyle";
	import MicrosoftLogo from "$lib/components/ui/MicrosoftLogo.svelte";
	import { goto } from "$app/navigation";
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
		Users,
		Pencil,
		User,
		Camera,
		Zap,
		Settings,
		Crown,
		Wrench,
		ExternalLink,
		Palette,
		Upload,
		Link2,
		RotateCcw,
		Sparkles,
		LockKeyhole,
		RefreshCw,
		Eye,
		EyeOff,
		Radio,
		Image as ImageIcon,
		Trash2,
		LoaderCircle,
		LayoutTemplate
	} from "lucide-svelte";

	type HubTab = "overview" | "customize" | "account";
	type CoverPreset = "prism" | "aurora" | "horizon" | "constellation";

	function portal(node: HTMLElement) {
		document.body.appendChild(node);
		return {
			destroy() {
				node.remove();
			}
		};
	}

	function labelOr(key: string, fallback: string): string {
		const translated = uiText(key);
		return translated === key ? fallback : translated;
	}

	let { onClose }: { onClose: () => void } = $props();

	let activeTab = $state<HubTab>("overview");
	let isEditingNick = $state(false);
	let editedNick = $state(account.value?.username || "");
	let copiedId = $state(false);
	let openingOwnerPortal = $state(false);
	let syncingAccount = $state(false);

	// Customize tab draft state
	let draftInitialized = $state(false);
	let draftDisplayName = $state("");
	let draftStatus = $state("");
	let draftDescription = $state("");
	let draftBanner = $state("");
	let draftPortrait = $state("");
	let draftStyle = $state<ProfileStyle>({ ...defaultProfileStyle });

	let portraitUrlInput = $state("");
	let bannerUrlInput = $state("");
	let showPortraitUrl = $state(false);
	let showBannerUrl = $state(false);
	let portraitFileInput = $state<HTMLInputElement | null>(null);
	let bannerFileInput = $state<HTMLInputElement | null>(null);
	let cropState = $state<{ image: HTMLImageElement; kind: "portrait" | "banner" } | null>(null);
	let processingImage = $state(false);
	let imageError = $state("");
	let savingProfile = $state(false);
	let uploadGeneration = 0;

	const currentUsername = $derived(account.value?.username || "Gamer");
	const isLuxmc = $derived(Boolean(account.value?.id.startsWith("luxmc:")));
	const isMicrosoft = $derived(
		!isLuxmc && Boolean(account.value?.minecraftToken && account.value.minecraftToken.length > 30)
	);
	const resolvedRole = $derived(
		resolveRole(
			friendsState.ownProfile?.role ?? friendsState.me?.role,
			friendsState.ownProfile ?? friendsState.me ?? account.value
		)
	);
	const isOwner = $derived(
		isOwnerRole(
			friendsState.ownProfile?.role ?? friendsState.me?.role,
			friendsState.ownProfile ?? friendsState.me ?? account.value
		)
	);
	const canManage = $derived(
		Boolean(
			isOwner &&
				account.value &&
				membershipState.ownerFor(account.value.id) &&
				friendsState.accountId === account.value.id &&
				friendsState.me?.id === membershipState.socialId &&
				friendsState.me?.role === "owner"
		)
	);

	const effectivePlan = $derived<ProfilePlan>(
		isOwner
			? "pro"
			: friendsState.ownProfile?.membership &&
			(friendsState.ownProfile.membership.expiresAt ?? 0) > Date.now() / 1000
			? friendsState.ownProfile.membership.plan
			: membershipState.current && (membershipState.current.expiresAt ?? 0) > Date.now() / 1000
				? membershipState.current.plan
				: "free"
	);

	const friendsCount = $derived(friendsState.list.filter((f) => f.status !== "pending").length);

	const activeStyle = $derived<ProfileStyle>(
		activeProfileStyle(
			friendsState.ownProfile?.profileStyle ?? friendsState.me?.profileStyle ?? defaultProfileStyle,
			effectivePlan
		)
	);

	const ownPortrait = $derived(
		activeProfileImage(friendsState.ownProfile?.portrait || "", effectivePlan) ||
			activeSkinStore.current.avatarUrl ||
			account.value?.avatarUrl ||
			"/grass_block.png"
	);

	const ownBanner = $derived(
		activeProfileImage(friendsState.ownProfile?.banner || "", effectivePlan)
	);

	const livePreviewAvatar = $derived(
		draftPortrait ||
			activeSkinStore.current.avatarUrl ||
			account.value?.avatarUrl ||
			"/grass_block.png"
	);

	const livePreviewName = $derived(draftDisplayName.trim() || currentUsername);

	const socialDisplayId = $derived(
		friendsState.me
			? `${friendsState.me.username}#${friendsState.me.id.slice(0, 8)}`
			: account.value?.uuid || ""
	);

	const quickStatusChips = $derived([
		labelOr("profileHub.statusPlaying", "Jogando Minecraft"),
		labelOr("profileHub.statusInCall", "Em call"),
		labelOr("profileHub.statusBuilding", "Construindo"),
		labelOr("profileHub.statusAfk", "AFK"),
		labelOr("profileHub.statusAvailable", "Disponível")
	]);

	let selectedCoverPreset = $state<CoverPreset | null>(null);

	const coverPresets: ReadonlyArray<{ id: CoverPreset; labelKey: string; fallback: string; swatchClass: string }> = [
		{ id: "prism", labelKey: "profileStudio.prism", fallback: "Prisma", swatchClass: "cover-swatch-prism" },
		{ id: "aurora", labelKey: "profileStudio.aurora", fallback: "Aurora", swatchClass: "cover-swatch-aurora" },
		{ id: "horizon", labelKey: "profileStudio.horizon", fallback: "Horizonte", swatchClass: "cover-swatch-horizon" },
		{ id: "constellation", labelKey: "profileStudio.constellation", fallback: "Constelação", swatchClass: "cover-swatch-constellation" }
	];

	const accentSwatches: Record<ProfileStyle["accent"], string> = {
		brand: "rgb(var(--brand-400))",
		ocean: "rgb(var(--info, var(--brand-400)))",
		mint: "rgb(var(--success))",
		sunset: "rgb(var(--warning))",
		rose: "color-mix(in oklab, rgb(var(--danger)), rgb(var(--fg)) 24%)",
		lilac: "color-mix(in oklch shorter hue, rgb(var(--info, var(--brand-400))), rgb(var(--danger)) 55%)"
	};

	const cardEffectOptions = [
		{ id: "none", kind: "none", labelKey: "planProfile.effect_none", fallback: "Sem efeito" },
		{ id: "shimmer", kind: "effect", labelKey: "planProfile.effect_shimmer", fallback: "Brilho" },
		{ id: "pulse", kind: "effect", labelKey: "planProfile.effect_pulse", fallback: "Pulso" },
		{ id: "aurora", kind: "ambient", labelKey: "planProfile.ambientEffect_aurora", fallback: "Aurora" },
		{ id: "beacon", kind: "ambient", labelKey: "planProfile.ambientEffect_beacon", fallback: "Farol" }
	] as const;

	function normalizeStyle(style?: ProfileStyle | null): ProfileStyle {
		return {
			accent: style?.accent ?? "brand",
			frame: style?.frame ?? "none",
			effect: style?.effect ?? "none",
			ambientEffect: style?.ambientEffect ?? "none",
			layout: style?.layout ?? "classic",
			frameDetail: style?.frameDetail ?? "none",
			cardBackground: style?.cardBackground ?? "none",
			showcaseLayout: style?.showcaseLayout ?? "grid"
		};
	}

	function syncDraftFromProfile() {
		const prof = friendsState.ownProfile;
		draftDisplayName = prof?.displayName ?? "";
		draftStatus = prof?.status ?? "";
		draftDescription = prof?.description ?? "";
		draftBanner = prof?.banner ?? "";
		draftPortrait = prof?.portrait ?? "";
		draftStyle = normalizeStyle(prof?.profileStyle ?? friendsState.me?.profileStyle);
		imageError = "";
		cropState = null;
		selectedCoverPreset = null;
		showBannerUrl = false;
		showPortraitUrl = false;
		bannerUrlInput = "";
		portraitUrlInput = "";
	}

	let ownProfileRefreshRequested = false;
	$effect(() => {
		if (!ownProfileRefreshRequested && friendsState.accountId) {
			ownProfileRefreshRequested = true;
			void friendsState.refreshProfile().catch(() => {});
		}
	});

	$effect(() => {
		const prof = friendsState.ownProfile;
		if (!draftInitialized && (prof || !friendsState.busy)) {
			syncDraftFromProfile();
			draftInitialized = true;
		}
	});

	const hasUnsavedChanges = $derived.by(() => {
		if (!draftInitialized) return false;
		const prof = friendsState.ownProfile;
		const baseStyle = normalizeStyle(prof?.profileStyle ?? friendsState.me?.profileStyle);
		return (
			draftDisplayName !== (prof?.displayName ?? "") ||
			draftStatus !== (prof?.status ?? "") ||
			draftDescription !== (prof?.description ?? "") ||
			draftBanner !== (prof?.banner ?? "") ||
			draftPortrait !== (prof?.portrait ?? "") ||
			JSON.stringify(normalizeStyle(draftStyle)) !== JSON.stringify(baseStyle)
		);
	});

	const activeCardEffect = $derived.by(() => {
		if (draftStyle.ambientEffect && draftStyle.ambientEffect !== "none") return draftStyle.ambientEffect;
		if (draftStyle.effect && draftStyle.effect !== "none") return draftStyle.effect;
		return "none";
	});

	const prismUnlocked = $derived(isBenefitAllowed("frameDetails", "prism"));
	const prismSelected = $derived(draftStyle.frameDetail === "prism");
	const coverUnlocked = $derived(isBenefitAllowed("cardBackgrounds", "cover"));
	const coverActive = $derived(draftStyle.cardBackground === "cover");

	function isBenefitAllowed(benefit: keyof (typeof profileBenefits)["free"], option: string): boolean {
		return (profileBenefits[effectivePlan][benefit] as readonly string[]).includes(option);
	}

	function requiredTierFor(benefit: keyof (typeof profileBenefits)["free"], option: string): "plus" | "pro" | null {
		if ((profileBenefits.free[benefit] as readonly string[]).includes(option)) return null;
		if ((profileBenefits.plus[benefit] as readonly string[]).includes(option)) return "plus";
		return "pro";
	}

	function selectAccent(accent: ProfileStyle["accent"]) {
		if (isBenefitAllowed("accents", accent)) {
			draftStyle = { ...draftStyle, accent };
			return;
		}
		const tier = requiredTierFor("accents", accent) ?? "plus";
		planPrompt.open(uiText(tier === "pro" ? "planProfile.requiresPro" : "planPrompt.style"), tier);
	}

	function selectFrame(frame: ProfileStyle["frame"]) {
		if (isBenefitAllowed("frames", frame)) {
			draftStyle = { ...draftStyle, frame, frameDetail: "none" };
			return;
		}
		const tier = requiredTierFor("frames", frame) ?? "plus";
		planPrompt.open(uiText(tier === "pro" ? "planProfile.requiresPro" : "planPrompt.style"), tier);
	}

	function selectPrismFrame() {
		if (isBenefitAllowed("frameDetails", "prism")) {
			draftStyle = {
				...draftStyle,
				frameDetail: draftStyle.frameDetail === "prism" ? "none" : "prism"
			};
			return;
		}
		planPrompt.open(uiText("planProfile.requiresPro"), "pro");
	}

	function selectCardEffect(option: (typeof cardEffectOptions)[number]) {
		if (option.id === "none") {
			draftStyle = { ...draftStyle, effect: "none", ambientEffect: "none" };
			return;
		}
		if (option.kind === "effect") {
			if (isBenefitAllowed("effects", option.id)) {
				draftStyle = { ...draftStyle, effect: option.id, ambientEffect: "none" };
				return;
			}
			planPrompt.open(uiText("planProfile.requiresPro"), "pro");
			return;
		}
		if (isBenefitAllowed("ambientEffects", option.id)) {
			draftStyle = { ...draftStyle, ambientEffect: option.id, effect: "none" };
			return;
		}
		planPrompt.open(uiText("planProfile.requiresPro"), "pro");
	}

	function selectLayout(layout: ProfileStyle["layout"]) {
		if (isBenefitAllowed("layouts", layout)) {
			draftStyle = { ...draftStyle, layout };
			return;
		}
		planPrompt.open(uiText("planProfile.requiresPro"), "pro");
	}

	function toggleCoverBackground() {
		const next = draftStyle.cardBackground === "cover" ? "none" : "cover";
		if (next === "none" || isBenefitAllowed("cardBackgrounds", "cover")) {
			draftStyle = { ...draftStyle, cardBackground: next };
			return;
		}
		planPrompt.open(uiText("planProfile.requiresPro"), "pro");
	}

	function updateSetting(patch: Partial<AppSettings>) {
		settings.patch(patch);
		schedulePersist();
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

	async function processDataUrl(dataUrl: string, kind: "portrait" | "banner", run: number) {
		if (dataUrl.startsWith("data:image/gif;")) {
			if (effectivePlan === "free") {
				imageError = uiText("publicProfile.gifRequiresPlus");
				planPrompt.open(imageError, "plus");
				return;
			}
			const file = dataUrlToFile(dataUrl, `${kind}.gif`);
			const encoded = await prepareAnimatedImage(file);
			if (run === uploadGeneration) {
				if (kind === "portrait") draftPortrait = encoded;
				else draftBanner = encoded;
			}
			return;
		}
		const img = await loadHtmlImage(dataUrl);
		if (run !== uploadGeneration) return;
		cropState = { image: img, kind };
	}

	async function pickImage(kind: "portrait" | "banner") {
		if (processingImage || savingProfile) return;
		imageError = "";
		const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
		if (!isTauri) {
			(kind === "banner" ? bannerFileInput : portraitFileInput)?.click();
			return;
		}
		cropState = null;
		const run = ++uploadGeneration;
		processingImage = true;
		try {
			const selected = await open({
				multiple: false,
				filters: [{ name: "Imagens e GIFs", extensions: ["png", "jpg", "jpeg", "webp", "gif"] }]
			});
			if (!selected || typeof selected !== "string" || run !== uploadGeneration) return;
			const dataUrl = await authReadLocalImage(selected);
			if (run !== uploadGeneration) return;
			await processDataUrl(dataUrl, kind, run);
		} catch (cause) {
			if (run === uploadGeneration) {
				const msg = String(cause || "");
				imageError = msg.includes("12 MB") || msg.includes("Formato") ? msg : uiText("publicProfile.imageLimit");
			}
		} finally {
			if (run === uploadGeneration) processingImage = false;
		}
	}

	async function handleFileUpload(event: Event, kind: "portrait" | "banner") {
		const input = event.currentTarget as HTMLInputElement;
		const file = input.files?.[0];
		input.value = "";
		if (!file || processingImage || savingProfile) return;
		imageError = "";
		if (file.size > 12 * 1024 * 1024) {
			imageError = uiText("publicProfile.imageLimit");
			return;
		}
		cropState = null;
		const run = ++uploadGeneration;
		processingImage = true;
		try {
			const gif = await isGifFile(file);
			if (run !== uploadGeneration) return;
			if (gif && effectivePlan === "free") {
				imageError = uiText("publicProfile.gifRequiresPlus");
				planPrompt.open(imageError, "plus");
				return;
			}
			if (gif) {
				const encoded = await prepareAnimatedImage(file);
				if (run === uploadGeneration) {
					if (kind === "portrait") draftPortrait = encoded;
					else draftBanner = encoded;
				}
			} else {
				const dataUrl = await new Promise<string>((resolve, reject) => {
					const reader = new FileReader();
					reader.onload = () => resolve(String(reader.result));
					reader.onerror = () => reject(new Error("read-failed"));
					reader.readAsDataURL(file);
				});
				if (run !== uploadGeneration) return;
				await processDataUrl(dataUrl, kind, run);
			}
		} catch {
			if (run === uploadGeneration) imageError = uiText("publicProfile.imageLimit");
		} finally {
			if (run === uploadGeneration) processingImage = false;
		}
	}

	function applyImageUrl(kind: "portrait" | "banner") {
		const raw = (kind === "portrait" ? portraitUrlInput : bannerUrlInput).trim();
		imageError = "";
		if (!raw) return;
		let valid = false;
		if (raw.startsWith("data:image/")) {
			valid = true;
		} else {
			try {
				const parsed = new URL(raw);
				valid = parsed.protocol === "https:";
			} catch {
				valid = false;
			}
		}
		if (!valid) {
			imageError = labelOr("profileHub.invalidImageUrl", "Use um link HTTPS válido de imagem.");
			return;
		}
		const looksAnimated = raw.startsWith("data:image/gif;") || /\.gif(\?|#|$)/i.test(raw);
		if (looksAnimated && effectivePlan === "free") {
			imageError = uiText("publicProfile.gifRequiresPlus");
			planPrompt.open(imageError, "plus");
			return;
		}
		cropState = null;
		if (kind === "portrait") {
			draftPortrait = raw;
			portraitUrlInput = "";
			showPortraitUrl = false;
		} else {
			draftBanner = raw;
			bannerUrlInput = "";
			showBannerUrl = false;
		}
	}

	function applyCoverPreset(preset: CoverPreset) {
		imageError = "";
		try {
			cropState = null;
			draftBanner = profileCover(preset);
			selectedCoverPreset = preset;
		} catch {
			imageError = uiText("publicProfile.imageLimit");
		}
	}

	async function handleSaveProfile() {
		if (!friendsState.accountId) {
			console.error(labelOr("profileHub.socialOffline", "Conecte-se à rede social para salvar seu perfil."));
			return;
		}
		if (cropState) {
			return;
		}
		if (savingProfile) return;
		savingProfile = true;
		try {
			const existing = friendsState.ownProfile;
			await socialSaveProfile(friendsState.accountId, {
				displayName: draftDisplayName.trim().slice(0, 32),
				status: draftStatus.trim().slice(0, 80),
				description: draftDescription.trim().slice(0, 400),
				banner: draftBanner,
				portrait: draftPortrait,
				packs: existing?.packs ?? [],
				collections: existing?.collections ?? [],
				packArtwork: existing?.packArtwork ?? [],
				profileStyle: normalizeStyle(draftStyle)
			});
			await friendsState.refreshProfile();
			void friendsState.refresh().catch(() => {});
			await friendsState.refresh();
			syncDraftFromProfile();
		} catch (error) {
			console.error(String(error));
		} finally {
			savingProfile = false;
		}
	}

	async function handleSaveNick() {
		if (account.value?.id.startsWith("luxmc:")) {
			return;
		}
		const trimmed = editedNick.trim();
		if (!trimmed) {
			console.error(uiText("ui.30ebf8e2f3c1346e"));
			return;
		}
		if (!/^[A-Za-z0-9_]{3,16}$/.test(trimmed)) {
			console.error(uiText("profileCard.nicknameRule"));
			return;
		}
		if (account.value) {
			try {
				await authRenameOffline(account.value.id, trimmed);
			} catch (error) {
				console.error(String(error));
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
		if (!socialDisplayId) return;
		try {
			await navigator.clipboard.writeText(socialDisplayId);
			copiedId = true;
			setTimeout(() => {
				copiedId = false;
			}, 2000);
		} catch (error) {
			console.error(String(error));
		}
	}

	async function handleSyncProfileAndCache() {
		if (syncingAccount) return;
		syncingAccount = true;
		try {
			invalidatePlayerSkinCache(currentUsername);
			const tasks: Promise<unknown>[] = [
				friendsState.refresh(),
				friendsState.refreshProfile(),
				membershipState.refresh()
			];
			if (isLuxmc) tasks.push(cloudAccount.reload());
			await Promise.allSettled(tasks);
			if (!hasUnsavedChanges) syncDraftFromProfile();
		} catch (error) {
			console.error(String(error));
		} finally {
			syncingAccount = false;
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

	function handleNavigate(path: string) {
		onClose();
		goto(path);
	}

	function handleOpenSettings() {
		onClose();
		appState.openSettings();
	}

	function handleOpenPublicProfile() {
		if (!friendsState.me) return;
		onClose();
		publicProfile.show({
			id: friendsState.me.id,
			username: friendsState.me.username,
			displayName: friendsState.ownProfile?.displayName || friendsState.me.username,
			avatarUrl: activeSkinStore.current.avatarUrl || account.value?.avatarUrl || null
		});
	}

	async function handleOpenOwnerPortal() {
		if (!account.value || !canManage || openingOwnerPortal) return;
		openingOwnerPortal = true;
		try {
			await openMembershipPortal(account.value.id, true);
		} catch (error) {
			console.error(String(error));
		} finally {
			openingOwnerPortal = false;
		}
	}

	function handleTabKeydown(event: KeyboardEvent) {
		const order: HubTab[] = ["overview", "customize", "account"];
		const currentIndex = order.indexOf(activeTab);
		let nextIndex = -1;
		if (event.key === "ArrowRight") nextIndex = (currentIndex + 1) % order.length;
		else if (event.key === "ArrowLeft") nextIndex = (currentIndex + order.length - 1) % order.length;
		else if (event.key === "Home") nextIndex = 0;
		else if (event.key === "End") nextIndex = order.length - 1;
		if (nextIndex < 0) return;
		event.preventDefault();
		activeTab = order[nextIndex];
		document.getElementById(`profile-hub-tab-${activeTab}`)?.focus();
	}

	onDestroy(() => {
		uploadGeneration++;
		cropState = null;
	});
</script>

<div
	use:portal
	class="fixed inset-0 z-[1000] flex items-center justify-center bg-bg-overlay/75 p-3 sm:p-6"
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
	<div class="profile-sheet relative flex max-h-[88vh] w-[min(860px,94vw)] max-w-[860px] flex-col overflow-hidden rounded-[16px] border border-fg/10 bg-bg-elevated text-fg shadow-[0_24px_72px_rgb(0_0_0/0.68)] select-none">
		<!-- Header with 3-Tab Segmented Control -->
		<header class="flex shrink-0 flex-wrap items-center justify-between gap-3 border-b border-fg/10 px-5 py-3.5 sm:px-6">
			<h2 id="profile-modal-heading" class="text-sm font-bold tracking-tight text-fg">
				{uiText("profileCard.title")}
			</h2>

			<div
				role="tablist"
				aria-label={uiText("profileCard.title")}
				class="inline-flex items-center gap-1 rounded-[10px] border border-fg/10 bg-bg/65 p-1"
			>
				<button
					id="profile-hub-tab-overview"
					type="button"
					role="tab"
					aria-selected={activeTab === "overview"}
					tabindex={activeTab === "overview" ? 0 : -1}
					onclick={() => (activeTab = "overview")}
					onkeydown={handleTabKeydown}
					class="inline-flex cursor-pointer items-center gap-1.5 rounded-[7px] px-3 py-1.5 text-xs font-semibold transition-colors {activeTab === 'overview'
						? 'bg-brand-500/20 text-fg'
						: 'text-fg-muted hover:text-fg'}"
				>
					<User class="h-3.5 w-3.5 {activeTab === 'overview' ? 'text-brand-400' : 'text-fg-subtle'}" />
					<span>{labelOr("profileHub.tabOverview", "Visão Geral")}</span>
				</button>

				<button
					id="profile-hub-tab-customize"
					type="button"
					role="tab"
					aria-selected={activeTab === "customize"}
					tabindex={activeTab === "customize" ? 0 : -1}
					onclick={() => (activeTab = "customize")}
					onkeydown={handleTabKeydown}
					class="relative inline-flex cursor-pointer items-center gap-1.5 rounded-[7px] px-3 py-1.5 text-xs font-semibold transition-colors {activeTab === 'customize'
						? 'bg-brand-500/20 text-fg'
						: 'text-fg-muted hover:text-fg'}"
				>
					<Palette class="h-3.5 w-3.5 {activeTab === 'customize' ? 'text-brand-400' : 'text-fg-subtle'}" />
					<span>{labelOr("profileHub.tabCustomize", "Personalizar")}</span>
					{#if hasUnsavedChanges}
						<span class="h-1.5 w-1.5 rounded-full bg-brand-400" aria-hidden="true"></span>
					{/if}
				</button>

				<button
					id="profile-hub-tab-account"
					type="button"
					role="tab"
					aria-selected={activeTab === "account"}
					tabindex={activeTab === "account" ? 0 : -1}
					onclick={() => (activeTab = "account")}
					onkeydown={handleTabKeydown}
					class="inline-flex cursor-pointer items-center gap-1.5 rounded-[7px] px-3 py-1.5 text-xs font-semibold transition-colors {activeTab === 'account'
						? 'bg-brand-500/20 text-fg'
						: 'text-fg-muted hover:text-fg'}"
				>
					<ShieldCheck class="h-3.5 w-3.5 {activeTab === 'account' ? 'text-brand-400' : 'text-fg-subtle'}" />
					<span>{labelOr("profileHub.tabAccount", "Conta")}</span>
				</button>
			</div>

			<button
				type="button"
				onclick={onClose}
				aria-label={uiText("common.close")}
				class="grid h-8 w-8 cursor-pointer place-items-center rounded-[8px] text-fg-muted transition-colors hover:bg-fg/10 hover:text-fg"
			>
				<X class="h-4 w-4" />
			</button>
		</header>

		<!-- Scrollable Tab Body -->
		<div class="custom-scrollbar flex-1 overflow-y-auto px-5 py-5 sm:px-6">
			{#if activeTab === "overview"}
				<div role="tabpanel" aria-labelledby="profile-hub-tab-overview" class="space-y-4">
					<!-- Full-Bleed Hero Card -->
					<ProfileSignature signature={activeStyle} class="block">
						<section class="relative isolate overflow-hidden rounded-[12px] border border-fg/10 bg-bg-elevated">
							<div aria-hidden="true" class="profile-banner-frame">
								<ProfileBanner src={ownBanner} variant="header" />
							</div>

							<div class="relative z-10 flex flex-col justify-between gap-4 bg-bg-elevated px-5 py-4 sm:flex-row sm:items-center">
								<div data-profile-heading class="flex min-w-0 flex-1 items-center gap-4">
									<div
										data-profile-avatar
										class="h-[72px] w-[72px] shrink-0 overflow-hidden rounded-[14px] border border-border bg-bg-subtle"
									>
										<img
											src={ownPortrait}
											alt={uiText("ui.ca8e826d9c2ec401")}
											class="h-full w-full object-cover {friendsState.ownProfile?.portrait ? '' : '[image-rendering:pixelated]'}"
											onerror={(e) => {
												const image = e.currentTarget as HTMLImageElement;
												if (!image.src.endsWith("/grass_block.png")) image.src = "/grass_block.png";
											}}
										/>
									</div>

									<div class="min-w-0 flex-1 pt-2">
										<div class="flex flex-wrap items-center gap-2">
											<h3 data-profile-name class="truncate text-xl font-bold leading-tight tracking-tight text-fg">
												{friendsState.ownProfile?.displayName || currentUsername}
											</h3>
											<span class="inline-flex shrink-0 items-center gap-1.5 rounded-[7px] border border-fg/15 bg-bg-elevated/90 px-2 py-0.5 text-[11px] font-medium text-fg-muted">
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

										<p class="mt-0.5 truncate font-mono text-xs text-fg-muted">@{currentUsername}</p>

										{#if resolvedRole === "owner" || (friendsState.ownProfile?.membership?.plan && friendsState.ownProfile.membership.plan !== "free") || friendsState.ownProfile?.tags?.length}
											<div data-profile-tags class="mt-2">
												<AccountBadges
													role={resolvedRole}
													plan={friendsState.ownProfile?.membership?.plan}
													tags={friendsState.ownProfile?.tags}
													size="sm"
												/>
											</div>
										{/if}

										{#if friendsState.ownProfile?.status}
											<p
												data-profile-status
												class="mt-2 inline-flex max-w-full items-center truncate rounded-[7px] border border-fg/10 bg-bg-subtle px-2.5 py-1 text-xs text-fg/90"
											>
												{friendsState.ownProfile.status}
											</p>
										{/if}
									</div>
								</div>

								<div class="flex shrink-0 items-center gap-2">
									<button
										type="button"
										onclick={() => (activeTab = "customize")}
										class="inline-flex h-9 cursor-pointer items-center gap-1.5 rounded-[10px] border border-fg/15 bg-bg-elevated px-3.5 text-xs font-semibold text-fg transition-colors hover:border-brand-400/50 hover:bg-bg-subtle"
									>
										<Pencil class="h-3.5 w-3.5 text-brand-400" />
										{labelOr("profileHub.customizeAction", "Personalizar")}
									</button>
								</div>
							</div>
						</section>
					</ProfileSignature>

					{#if isLuxmc}
						<div class="flex flex-wrap items-center justify-between gap-2 rounded-[10px] border border-fg/10 bg-bg-subtle/40 px-3.5 py-2 text-xs text-fg-muted" role="status">
							<p class="min-w-0 flex-1">
								{cloudAccount.busy
									? uiText("profileCard.syncing")
									: cloudAccount.ready
										? uiText("profileCard.synced")
										: uiText("profileCard.syncPending")}
							</p>
							{#if cloudAccount.error}
								<div class="flex items-center gap-2">
									<span class="text-danger">{cloudAccount.error}</span>
									<button
										type="button"
										class={launcherButton({ variant: "secondary", size: "sm" })}
										onclick={() => cloudAccount.reload()}
									>
										{uiText("ui.35754d098bca5970")}
									</button>
								</div>
							{/if}
						</div>
					{/if}

					<!-- Crisp 4-Stat Strip (No truncation, sentence case) -->
					<div class="grid grid-cols-2 gap-2.5 sm:grid-cols-4">
						<div class="rounded-[10px] border border-fg/10 bg-bg-subtle/45 px-3.5 py-3">
							<div class="flex items-center gap-2">
								<span class="grid h-6 w-6 shrink-0 place-items-center rounded-[7px] bg-brand-500/15 text-brand-400">
									<Clock class="h-3.5 w-3.5" />
								</span>
								<span class="whitespace-nowrap text-xs font-medium text-fg-muted">
									{labelOr("profileHub.statTotalTime", "Tempo total")}
								</span>
							</div>
							<p class="mt-2.5 text-lg font-bold leading-none tabular-nums tracking-tight text-fg">
								{gamingStats.formattedTotalTime}
							</p>
						</div>

						<div class="rounded-[10px] border border-fg/10 bg-bg-subtle/45 px-3.5 py-3">
							<div class="flex items-center gap-2">
								<span class="grid h-6 w-6 shrink-0 place-items-center rounded-[7px] bg-success/15 text-success">
									<Gamepad2 class="h-3.5 w-3.5" />
								</span>
								<span class="whitespace-nowrap text-xs font-medium text-fg-muted">
									{labelOr("profileCard.today", "Hoje")}
								</span>
							</div>
							<p class="mt-2.5 text-lg font-bold leading-none tabular-nums tracking-tight text-fg">
								{gamingStats.formattedTodayTime}
							</p>
						</div>

						<div class="rounded-[10px] border border-fg/10 bg-bg-subtle/45 px-3.5 py-3">
							<div class="flex items-center gap-2">
								<span class="grid h-6 w-6 shrink-0 place-items-center rounded-[7px] bg-info/15 text-info">
									<Layers class="h-3.5 w-3.5" />
								</span>
								<span class="whitespace-nowrap text-xs font-medium text-fg-muted">
									{labelOr("instances.title", "Instâncias")}
								</span>
							</div>
							<p class="mt-2.5 text-lg font-bold leading-none tabular-nums tracking-tight text-fg">
								{profiles.list.length}
							</p>
						</div>

						<div class="rounded-[10px] border border-fg/10 bg-bg-subtle/45 px-3.5 py-3">
							<div class="flex items-center gap-2">
								<span class="grid h-6 w-6 shrink-0 place-items-center rounded-[7px] bg-warning/15 text-warning">
									<Users class="h-3.5 w-3.5" />
								</span>
								<span class="whitespace-nowrap text-xs font-medium text-fg-muted">
									{labelOr("nav.friends", "Amigos")}
								</span>
							</div>
							<p class="mt-2.5 text-lg font-bold leading-none tabular-nums tracking-tight text-fg">
								{friendsCount}
							</p>
						</div>
					</div>

					<!-- Balanced 2-Column Body -->
					<div class="grid grid-cols-1 items-start gap-4 md:grid-cols-12">
						<div class="space-y-3.5 md:col-span-5">
							<section class="space-y-2.5 rounded-[12px] border border-fg/10 bg-bg-subtle/45 p-3.5">
								<button
									type="button"
									class="inline-flex h-9 w-full cursor-pointer items-center justify-center gap-2 rounded-[10px] bg-brand-500 px-3.5 text-xs font-semibold text-brand-foreground transition-colors hover:bg-brand-400"
									onclick={() => handleNavigate("/skins")}
								>
									<Shirt class="h-3.5 w-3.5" />
									{uiText("ui.3eea64827771de1e")}
								</button>

								<div class="grid grid-cols-2 gap-1.5">
									<button
										type="button"
										disabled={!friendsState.me}
										onclick={handleOpenPublicProfile}
										class="inline-flex h-9 cursor-pointer items-center gap-2 rounded-[10px] border border-fg/10 bg-bg/55 px-2.5 text-xs font-medium text-fg transition-colors hover:border-fg/20 hover:bg-bg-subtle disabled:opacity-45"
									>
										<User class="h-3.5 w-3.5 shrink-0 text-fg-muted" />
										<span class="truncate">{uiText("publicProfile.title")}</span>
									</button>

									<button
										type="button"
										onclick={handleCopyId}
										class="inline-flex h-9 cursor-pointer items-center gap-2 rounded-[10px] border border-fg/10 bg-bg/55 px-2.5 text-xs font-medium text-fg transition-colors hover:border-fg/20 hover:bg-bg-subtle"
									>
										{#if copiedId}
											<Check class="h-3.5 w-3.5 shrink-0 text-success" />
											<span class="truncate text-success">{uiText("common.copied")}</span>
										{:else}
											<Copy class="h-3.5 w-3.5 shrink-0 text-fg-muted" />
											<span class="truncate">{uiText("profileCard.copyId")}</span>
										{/if}
									</button>

									<button
										type="button"
										onclick={() => handleNavigate("/screenshots")}
										class="inline-flex h-9 cursor-pointer items-center gap-2 rounded-[10px] border border-fg/10 bg-bg/55 px-2.5 text-xs font-medium text-fg transition-colors hover:border-fg/20 hover:bg-bg-subtle"
									>
										<Camera class="h-3.5 w-3.5 shrink-0 text-fg-muted" />
										<span class="truncate">{uiText("nav.screenshots")}</span>
									</button>

									<button
										type="button"
										onclick={() => handleNavigate("/boost")}
										class="inline-flex h-9 cursor-pointer items-center gap-2 rounded-[10px] border border-fg/10 bg-bg/55 px-2.5 text-xs font-medium text-fg transition-colors hover:border-fg/20 hover:bg-bg-subtle"
									>
										<Zap class="h-3.5 w-3.5 shrink-0 text-brand-400" />
										<span class="truncate">{labelOr("profileCard.optimizer", "Otimizador")}</span>
									</button>

									<button
										type="button"
										onclick={handleOpenSettings}
										class="col-span-2 inline-flex h-9 cursor-pointer items-center justify-center gap-2 rounded-[10px] border border-fg/10 bg-bg/55 px-3 text-xs font-medium text-fg transition-colors hover:border-fg/20 hover:bg-bg-subtle"
									>
										<Settings class="h-3.5 w-3.5 shrink-0 text-fg-muted" />
										<span>{uiText("nav.settings")}</span>
									</button>
								</div>

								<div class="border-t border-fg/10 pt-2.5">
									<button
										type="button"
										class="flex h-9 w-full cursor-pointer items-center justify-center gap-2 rounded-[10px] border border-danger/25 bg-danger/10 text-xs font-semibold text-danger transition-colors hover:bg-danger/20"
										onclick={handleLogout}
									>
										<LogOut class="h-3.5 w-3.5" />
										{uiText("ui.07b09d8a74c4c8f4")}
									</button>
								</div>
							</section>

							{#if isOwner}
								<section class="space-y-2 rounded-[12px] border border-warning/25 bg-warning/5 p-3.5">
									<div class="flex items-center gap-1.5 text-xs font-semibold text-warning">
										<Crown class="h-3.5 w-3.5" />
										<span>{uiText("ownerTools.badge")}</span>
									</div>
									<div class="space-y-1.5">
										<a
											href="/owner"
											onclick={onClose}
											class="flex h-9 w-full items-center gap-2 rounded-[10px] border border-warning/25 bg-warning/10 px-3 text-xs font-semibold text-warning transition-colors hover:bg-warning/20"
										>
											<ShieldCheck class="h-3.5 w-3.5 shrink-0" />
											<span class="truncate">{labelOr("profileHub.ownerPanel", "Painel Owner")}</span>
										</a>
										{#if canManage}
											<button
												type="button"
												disabled={openingOwnerPortal}
												onclick={handleOpenOwnerPortal}
												class="flex h-9 w-full cursor-pointer items-center gap-2 rounded-[10px] border border-fg/10 bg-bg/65 px-3 text-xs font-semibold text-fg transition-colors hover:border-brand-400/50 hover:bg-bg-subtle disabled:opacity-50"
											>
												<ExternalLink class="h-3.5 w-3.5 shrink-0 text-brand-400" />
												<span class="truncate">
													{openingOwnerPortal ? uiText("membershipPanel.opening") : uiText("membershipPanel.owner")}
												</span>
											</button>
										{/if}
										<a
											href="/owner-tools"
											onclick={onClose}
											class="flex h-9 w-full items-center gap-2 rounded-[10px] border border-fg/10 bg-bg/65 px-3 text-xs font-semibold text-fg transition-colors hover:border-fg/20 hover:bg-bg-subtle"
										>
											<Wrench class="h-3.5 w-3.5 shrink-0 text-fg-muted" />
											<span class="truncate">{uiText("ownerTools.title")}</span>
										</a>
									</div>
								</section>
							{/if}
						</div>

						<div class="space-y-3 md:col-span-7">
							<MembershipCard hideOwnerPortal={isOwner && canManage} />

							<p class="rounded-[10px] border border-fg/10 bg-bg-subtle/30 px-3.5 py-2.5 text-xs leading-relaxed text-fg-muted">
								{isMicrosoft
									? uiText("profileCard.microsoftSkins")
									: isLuxmc
										? uiText("profileCard.luxmcSkins")
										: uiText("profileCard.offlineSkins")}
							</p>
						</div>
					</div>
				</div>

			{:else if activeTab === "customize"}
				<div role="tabpanel" aria-labelledby="profile-hub-tab-customize" class="space-y-5 pb-2">
					<!-- Hidden file inputs for non-Tauri fallback -->
					<input
						bind:this={portraitFileInput}
						type="file"
						accept="image/png,image/jpeg,image/webp,image/gif"
						class="hidden"
						onchange={(e) => handleFileUpload(e, "portrait")}
					/>
					<input
						bind:this={bannerFileInput}
						type="file"
						accept="image/png,image/jpeg,image/webp,image/gif"
						class="hidden"
						onchange={(e) => handleFileUpload(e, "banner")}
					/>

					<!-- Compact Live Hero Preview -->
					<ProfileSignature signature={draftStyle} class="block">
						<section class="relative isolate overflow-hidden rounded-[12px] border border-fg/15 bg-bg-elevated">
							<div aria-hidden="true" class="profile-banner-frame">
								<ProfileBanner src={draftBanner} variant="header" />
							</div>

							<div class="relative z-10 bg-bg-elevated px-4 py-4">
								<div data-profile-heading class="flex items-center gap-3.5">
									<div
										data-profile-avatar
										class="h-16 w-16 shrink-0 overflow-hidden rounded-[12px] border border-border bg-bg-subtle"
									>
										<img
											src={livePreviewAvatar}
											alt=""
											class="h-full w-full object-cover {draftPortrait ? '' : '[image-rendering:pixelated]'}"
											onerror={(e) => {
												const img = e.currentTarget as HTMLImageElement;
												if (!img.src.endsWith("/grass_block.png")) img.src = "/grass_block.png";
											}}
										/>
									</div>

									<div class="min-w-0 flex-1 pt-1.5">
										<div class="flex flex-wrap items-center gap-2">
											<h3 data-profile-name class="truncate text-base font-bold leading-tight text-fg">
												{livePreviewName}
											</h3>
											<span class="truncate font-mono text-xs text-fg-muted">@{currentUsername}</span>
											<span class="ml-auto shrink-0 rounded-[7px] border border-brand-400/40 bg-brand-500/15 px-2.5 py-0.5 text-[11px] font-semibold text-brand-300">Luxmc {effectivePlan === "pro" ? "Pro" : effectivePlan === "plus" ? "Plus" : "Free"}</span>
										</div>
										{#if draftStatus.trim()}
											<p
												data-profile-status
												class="mt-1.5 inline-flex max-w-full truncate rounded-[7px] border border-fg/10 bg-bg-subtle px-2 py-0.5 text-[11px] text-fg/90"
											>
												{draftStatus.trim()}
											</p>
										{/if}
									</div>
								</div>

								{#if draftDescription.trim()}
									<p class="mt-3 line-clamp-2 border-t border-fg/10 pt-2.5 text-xs leading-relaxed text-fg-muted">
										{draftDescription.trim()}
									</p>
								{/if}
							</div>
						</section>
					</ProfileSignature>

					{#if !friendsState.accountId}
						<div class="rounded-[10px] border border-warning/30 bg-warning/10 px-3.5 py-2.5 text-xs text-warning">
							{labelOr("profileHub.socialOffline", "Conecte-se à rede social para salvar personalizações do perfil.")}
						</div>
					{/if}

					<!-- Section 1: Identity (Free for all) -->
					<section class="space-y-4 rounded-[12px] border border-fg/10 bg-bg-subtle/40 p-4">
						<div>
							<h3 class="text-[13px] font-semibold text-fg">
								{labelOr("profileStudio.identity", "Identidade")}
							</h3>
							<p class="mt-0.5 text-xs text-fg-muted">
								{labelOr("profileHub.identityHint", "Nome exibido, status atual e bio visíveis para seus amigos.")}
							</p>
						</div>

						<div class="grid gap-3.5 sm:grid-cols-2">
							<label class="block space-y-1.5">
								<span class="flex items-center justify-between text-xs font-medium text-fg">
									<span>{labelOr("publicProfile.displayName", "Nome de exibição")}</span>
									<span class="font-mono text-[11px] text-fg-subtle">{draftDisplayName.length}/32</span>
								</span>
								<input
									type="text"
									maxlength="32"
									bind:value={draftDisplayName}
									placeholder={currentUsername}
									class="h-9 w-full rounded-[10px] border border-fg/10 bg-bg/65 px-3 text-xs text-fg outline-none placeholder:text-fg-subtle transition-colors focus:border-brand-500/70"
								/>
							</label>

							<label class="block space-y-1.5">
								<span class="flex items-center justify-between text-xs font-medium text-fg">
									<span>{labelOr("publicProfile.status", "Status personalizado")}</span>
									<span class="font-mono text-[11px] text-fg-subtle">{draftStatus.length}/80</span>
								</span>
								<div class="relative flex items-center">
									<input
										type="text"
										maxlength="80"
										bind:value={draftStatus}
										placeholder={labelOr("profileStudio.statusPlaceholder", "No que você está jogando hoje?")}
										class="h-9 w-full rounded-[10px] border border-fg/10 bg-bg/65 px-3 pr-8 text-xs text-fg outline-none placeholder:text-fg-subtle transition-colors focus:border-brand-500/70"
									/>
									{#if draftStatus}
										<button
											type="button"
											aria-label={labelOr("profileStudio.clearStatus", "Limpar status")}
											onclick={() => (draftStatus = "")}
											class="absolute right-2 grid h-5 w-5 cursor-pointer place-items-center rounded-[6px] text-fg-subtle transition-colors hover:bg-fg/10 hover:text-fg"
										>
											<X class="h-3 w-3" />
										</button>
									{/if}
								</div>
							</label>
						</div>

						<!-- 1-click quick status chips -->
						<div class="flex flex-wrap items-center gap-1.5">
							{#each quickStatusChips as chip}
								<button
									type="button"
									onclick={() => (draftStatus = chip)}
									class="cursor-pointer rounded-[8px] border px-2.5 py-1 text-[11px] font-medium transition-colors {draftStatus === chip
										? 'border-brand-400/50 bg-brand-500/15 text-fg'
										: 'border-fg/10 bg-bg/55 text-fg-muted hover:border-fg/20 hover:text-fg'}"
								>
									{chip}
								</button>
							{/each}
						</div>

						<label class="block space-y-1.5">
							<span class="flex items-center justify-between text-xs font-medium text-fg">
								<span>{labelOr("publicProfile.about", "Sobre mim")}</span>
								<span class="font-mono text-[11px] text-fg-subtle">{draftDescription.length}/400</span>
							</span>
							<textarea
								rows="3"
								maxlength="400"
								bind:value={draftDescription}
								placeholder={labelOr("profileStudio.bioPlaceholder", "Conte sobre seu estilo de jogo, modpacks favoritos ou servidores.")}
								class="w-full resize-none rounded-[10px] border border-fg/10 bg-bg/65 px-3 py-2 text-xs leading-relaxed text-fg outline-none placeholder:text-fg-subtle transition-colors focus:border-brand-500/70"
							></textarea>
						</label>
					</section>

					<!-- Section 2: Avatar & Banner -->
					<section class="space-y-4 rounded-[12px] border border-fg/10 bg-bg-subtle/40 p-4">
						<div class="flex flex-wrap items-center justify-between gap-2">
							<div>
								<h3 class="text-[13px] font-semibold text-fg">
									{labelOr("profileHub.avatarAndBanner", "Avatar e banner")}
								</h3>
								<p class="mt-0.5 text-xs text-fg-muted">
									{labelOr("profileHub.avatarBannerHint", "Envie imagens PNG, JPG ou WebP grátis. GIFs animados são exclusivos Plus e Pro.")}
								</p>
							</div>
							{#if effectivePlan === "free"}
								<span class="inline-flex items-center gap-1 rounded-[8px] border border-brand-400/30 bg-brand-500/10 px-2 py-0.5 text-[11px] font-semibold text-brand-400">
									<Sparkles class="h-3 w-3" />
									GIF · Plus
								</span>
							{/if}
						</div>

						{#if imageError}
							<p role="alert" class="rounded-[10px] border border-danger/25 bg-danger/10 px-3 py-2 text-xs text-danger">
								{imageError}
							</p>
						{/if}

						<div class="grid gap-3 sm:grid-cols-2">
							<!-- Avatar controls -->
							<div class="space-y-2.5 rounded-[10px] border border-fg/10 bg-bg/50 p-3">
								<div class="flex items-center justify-between gap-2">
									<span class="text-xs font-semibold text-fg">{labelOr("publicProfile.portrait", "Avatar")}</span>
									{#if draftPortrait}
										<button
											type="button"
											onclick={() => (draftPortrait = "")}
											class="inline-flex cursor-pointer items-center gap-1 text-[11px] font-medium text-fg-muted transition-colors hover:text-danger"
										>
											<RotateCcw class="h-3 w-3" />
											{labelOr("profileStudio.minecraftAvatar", "Usar skin")}
										</button>
									{/if}
								</div>

								<div class="flex flex-wrap gap-1.5">
									<button
										type="button"
										disabled={processingImage || savingProfile}
										onclick={() => pickImage("portrait")}
										class="inline-flex h-8 flex-1 cursor-pointer items-center justify-center gap-1.5 rounded-[8px] border border-fg/15 bg-bg-elevated px-2.5 text-xs font-medium text-fg transition-colors hover:border-brand-400/50 hover:bg-bg-subtle disabled:opacity-50"
									>
										{#if processingImage}
											<LoaderCircle class="h-3.5 w-3.5 animate-spin text-brand-400" />
										{:else}
											<Upload class="h-3.5 w-3.5 text-brand-400" />
										{/if}
										<span>{labelOr("profileStudio.selectPortrait", "Enviar imagem")}</span>
									</button>
									<button
										type="button"
										onclick={() => (showPortraitUrl = !showPortraitUrl)}
										class="inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-[8px] border border-fg/10 bg-bg-elevated px-2.5 text-xs font-medium text-fg-muted transition-colors hover:border-fg/20 hover:text-fg"
									>
										<Link2 class="h-3.5 w-3.5" />
										<span>URL</span>
									</button>
								</div>

								{#if showPortraitUrl}
									<div class="flex gap-1.5">
										<input
											type="url"
											bind:value={portraitUrlInput}
											placeholder="https://..."
											onkeydown={(e) => {
												if (e.key === "Enter") applyImageUrl("portrait");
											}}
											class="h-8 min-w-0 flex-1 rounded-[8px] border border-fg/15 bg-bg px-2.5 text-xs text-fg outline-none focus:border-brand-500/70"
										/>
										<button
											type="button"
											onclick={() => applyImageUrl("portrait")}
											class={launcherButton({ variant: "primary", size: "sm" })}
										>
											{labelOr("common.apply", "Aplicar")}
										</button>
									</div>
								{/if}
							</div>

							<!-- Banner controls -->
							<div class="space-y-2.5 rounded-[10px] border border-fg/10 bg-bg/50 p-3">
								<div class="flex items-center justify-between gap-2">
									<span class="text-xs font-semibold text-fg">{labelOr("publicProfile.banner", "Banner")}</span>
									{#if draftBanner}
										<button
											type="button"
											onclick={() => (draftBanner = "")}
											class="inline-flex cursor-pointer items-center gap-1 text-[11px] font-medium text-fg-muted transition-colors hover:text-danger"
										>
											<Trash2 class="h-3 w-3" />
											{labelOr("profileStudio.removeCover", "Remover")}
										</button>
									{/if}
								</div>

								<div class="flex flex-wrap gap-1.5">
									<button
										type="button"
										disabled={processingImage || savingProfile}
										onclick={() => pickImage("banner")}
										class="inline-flex h-8 flex-1 cursor-pointer items-center justify-center gap-1.5 rounded-[8px] border border-fg/15 bg-bg-elevated px-2.5 text-xs font-medium text-fg transition-colors hover:border-brand-400/50 hover:bg-bg-subtle disabled:opacity-50"
									>
										{#if processingImage}
											<LoaderCircle class="h-3.5 w-3.5 animate-spin text-brand-400" />
										{:else}
											<ImageIcon class="h-3.5 w-3.5 text-brand-400" />
										{/if}
										<span>{labelOr("profileStudio.selectBanner", "Enviar banner")}</span>
									</button>
									<button
										type="button"
										onclick={() => (showBannerUrl = !showBannerUrl)}
										class="inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-[8px] border border-fg/10 bg-bg-elevated px-2.5 text-xs font-medium text-fg-muted transition-colors hover:border-fg/20 hover:text-fg"
									>
										<Link2 class="h-3.5 w-3.5" />
										<span>URL</span>
									</button>
								</div>

								{#if showBannerUrl}
									<div class="flex gap-1.5">
										<input
											type="url"
											bind:value={bannerUrlInput}
											placeholder="https://..."
											onkeydown={(e) => {
												if (e.key === "Enter") applyImageUrl("banner");
											}}
											class="h-8 min-w-0 flex-1 rounded-[8px] border border-fg/15 bg-bg px-2.5 text-xs text-fg outline-none focus:border-brand-500/70"
										/>
										<button
											type="button"
											onclick={() => applyImageUrl("banner")}
											class={launcherButton({ variant: "primary", size: "sm" })}
										>
											{labelOr("common.apply", "Aplicar")}
										</button>
									</div>
								{/if}
							</div>
						</div>

						{#if cropState}
							<ProfileImageEditor
								image={cropState.image}
								kind={cropState.kind}
								onapply={(encoded) => {
									if (cropState?.kind === "portrait") draftPortrait = encoded;
									else draftBanner = encoded;
									cropState = null;
								}}
								oncancel={() => {
									cropState = null;
								}}
							/>
						{/if}

						<!-- 4 Free Cover Gradient Presets -->
						<div class="space-y-2">
							<span class="block text-xs font-medium text-fg-muted">
								{labelOr("profileStudio.coverPresets", "Capas prontas gratuitas")}
							</span>
							<div class="grid grid-cols-2 gap-2 sm:grid-cols-4">
								{#each coverPresets as presetItem (presetItem.id)}
									<button
										type="button"
										onclick={() => applyCoverPreset(presetItem.id)}
										aria-pressed={selectedCoverPreset === presetItem.id}
									class="group cursor-pointer overflow-hidden rounded-[10px] border bg-bg/60 p-1.5 text-left transition-all duration-200 hover:-translate-y-0.5 hover:border-brand-400/60 hover:shadow-[0_16px_36px_rgb(var(--bg-overlay)/0.55)] {selectedCoverPreset === presetItem.id ? 'border-brand-400/70 ring-1 ring-brand-400/35' : 'border-fg/10'}"
									>
										<span class="cover-swatch relative block h-14 w-full overflow-hidden rounded-[6px] border border-fg/10 {presetItem.swatchClass}" aria-hidden="true">{#if selectedCoverPreset === presetItem.id}<span class="absolute right-1.5 top-1.5 grid h-4 w-4 place-items-center rounded-[5px] bg-bg-overlay/80 text-brand-300"><Check class="h-2.5 w-2.5" /></span>{/if}</span>
										<span class="mt-1.5 block truncate px-0.5 text-[11px] font-medium text-fg">
											{labelOr(presetItem.labelKey, presetItem.fallback)}
										</span>
									</button>
								{/each}
							</div>
						</div>
					</section>

					<!-- Section 3: Colors, Frames, Effects & Layout -->
					<section
						class="space-y-5 rounded-[12px] border border-fg/10 bg-bg-subtle/40 p-4"
						style="--preview-accent: {accentSwatches[draftStyle.accent]};"
					>
						<div class="flex flex-wrap items-center justify-between gap-2">
							<div>
								<h3 class="text-[13px] font-semibold text-fg">
									{labelOr("profileHub.styleTitle", "Cores, moldura e estilo")}
								</h3>
								<p class="mt-0.5 text-xs text-fg-muted">
									{labelOr("profileHub.styleHint", "Destaque seu perfil na lista de amigos e no cartão público.")}
								</p>
							</div>
							<button
								type="button"
								onclick={() => (draftStyle = normalizeStyle(defaultProfileStyle))}
								class="inline-flex cursor-pointer items-center gap-1.5 rounded-[8px] border border-fg/10 bg-bg px-2.5 py-1.5 text-[11px] font-medium text-fg-muted transition-colors hover:border-fg/20 hover:text-fg"
							>
								<RotateCcw class="h-3 w-3" />
								{labelOr("planProfile.reset", "Restaurar padrão")}
							</button>
						</div>

						<!-- Accent colors: 6-column tactile swatch cards -->
						<div class="space-y-2">
							<span class="block text-xs font-medium text-fg">{labelOr("planProfile.accent", "Cor de destaque")}</span>
							<div class="grid grid-cols-3 gap-2 sm:grid-cols-6">
								{#each profileAccents as accent (accent)}
									{@const unlocked = isBenefitAllowed("accents", accent)}
									{@const tier = requiredTierFor("accents", accent)}
									{@const selected = draftStyle.accent === accent}
									<button
										type="button"
										aria-pressed={selected}
										onclick={() => selectAccent(accent)}
										class="group flex cursor-pointer flex-col gap-1.5 rounded-[10px] border p-2 text-left transition-colors {selected
											? 'border-brand-400/60 bg-brand-500/15 text-fg'
											: 'border-fg/10 bg-bg text-fg-muted hover:border-fg/20 hover:text-fg'}"
									>
										<span
											class="relative block h-5 w-full rounded-[6px] border border-fg/10"
											style="background: linear-gradient(112deg, color-mix(in oklab, {accentSwatches[accent]}, rgb(var(--bg-overlay)) 42%), {accentSwatches[accent]} 42%, color-mix(in oklab, {accentSwatches[accent]}, white 46%) 56%, {accentSwatches[accent]});"
											aria-hidden="true"
										>
											{#if selected}
												<span class="absolute right-1 top-0.5 grid h-4 w-4 place-items-center rounded-[5px] bg-bg-overlay/75 text-fg">
													<Check class="h-2.5 w-2.5" />
												</span>
											{/if}
										</span>
										<div class="flex items-center justify-between gap-1">
											<span class="min-w-0 truncate text-[11px] font-semibold">
												{labelOr(`planProfile.accent_${accent}`, accent)}
											</span>
											{#if !unlocked && tier}
												<span class="shrink-0 rounded-[5px] bg-brand-500/15 px-1 py-0.5 text-[9px] font-semibold text-brand-400">
													{tier === "pro" ? "Pro" : "Plus"}
												</span>
											{/if}
										</div>
									</button>
								{/each}
							</div>
						</div>

						<!-- Avatar Frames + Prism detail: visual miniature frame specimens -->
						<div class="space-y-2">
							<span class="block text-xs font-medium text-fg">{labelOr("planProfile.frame", "Moldura do avatar")}</span>
							<div class="grid grid-cols-2 gap-2 sm:grid-cols-5">
								{#each profileFrames as frame (frame)}
									{@const unlocked = isBenefitAllowed("frames", frame)}
									{@const tier = requiredTierFor("frames", frame)}
									{@const selected = draftStyle.frame === frame && draftStyle.frameDetail !== "prism"}
									<button
										type="button"
										aria-pressed={selected}
										onclick={() => selectFrame(frame)}
										class="relative flex cursor-pointer flex-col items-center gap-2 rounded-[10px] border p-2.5 text-center transition-colors {selected
											? 'border-brand-400/60 bg-brand-500/15 text-fg'
											: 'border-fg/10 bg-bg text-fg-muted hover:border-fg/20 hover:text-fg'}"
									>
										{#if selected}
											<span class="absolute right-2 top-2 grid h-4 w-4 place-items-center rounded-[5px] bg-brand-500/20 text-brand-400" aria-hidden="true">
												<Check class="h-2.5 w-2.5" />
											</span>
										{:else if !unlocked && tier}
											<span class="absolute right-1.5 top-1.5 inline-flex items-center gap-0.5 rounded-[5px] bg-brand-500/15 px-1 py-0.5 text-[9px] font-semibold text-brand-400">
												<LockKeyhole class="h-2.5 w-2.5" />
												{tier === "pro" ? "Pro" : "Plus"}
											</span>
										{/if}

										<span class="grid h-10 w-10 place-items-center" aria-hidden="true">
											<span class="frame-specimen frame-specimen--{frame}">
												<span class="frame-specimen-core"></span>
											</span>
										</span>

										<span class="w-full truncate text-[11px] font-semibold leading-tight">
											{labelOr(`planProfile.frame_${frame}`, frame)}
										</span>
									</button>
								{/each}

								<!-- Prism animated border (Pro) -->
								<button
									type="button"
									aria-pressed={prismSelected}
									onclick={selectPrismFrame}
									class="relative flex cursor-pointer flex-col items-center gap-2 rounded-[10px] border p-2.5 text-center transition-colors {prismSelected
										? 'border-brand-400/60 bg-brand-500/15 text-fg'
										: 'border-fg/10 bg-bg text-fg-muted hover:border-fg/20 hover:text-fg'}"
								>
									{#if prismSelected}
										<span class="absolute right-2 top-2 grid h-4 w-4 place-items-center rounded-[5px] bg-brand-500/20 text-brand-400" aria-hidden="true">
											<Check class="h-2.5 w-2.5" />
										</span>
									{:else if !prismUnlocked}
										<span class="absolute right-1.5 top-1.5 inline-flex items-center gap-0.5 rounded-[5px] bg-brand-500/15 px-1 py-0.5 text-[9px] font-semibold text-brand-400">
											<LockKeyhole class="h-2.5 w-2.5" />
											Pro
										</span>
									{/if}

									<span class="grid h-10 w-10 place-items-center" aria-hidden="true">
										<span class="frame-specimen frame-specimen--prism">
											<span class="frame-specimen-core"></span>
										</span>
									</span>

									<span class="w-full truncate text-[11px] font-semibold leading-tight">
										{labelOr("planProfile.frameDetail_prism", "Prisma")}
									</span>
								</button>
							</div>
						</div>

						<!-- Card Effects (Pro): compact 5-tile visual strip -->
						<div class="space-y-2">
							<span class="block text-xs font-medium text-fg">{labelOr("planProfile.effect", "Efeitos do cartão")}</span>
							<div class="grid grid-cols-2 gap-2 sm:grid-cols-5">
								{#each cardEffectOptions as opt (opt.id)}
									{@const unlocked =
										opt.id === "none"
											? true
											: opt.kind === "effect"
												? isBenefitAllowed("effects", opt.id)
												: isBenefitAllowed("ambientEffects", opt.id)}
									{@const selected = activeCardEffect === opt.id}
									<button
										type="button"
										aria-pressed={selected}
										onclick={() => selectCardEffect(opt)}
										class="flex cursor-pointer flex-col gap-2 rounded-[10px] border p-2.5 text-left transition-colors {selected
											? 'border-brand-400/60 bg-brand-500/15 text-fg'
											: 'border-fg/10 bg-bg text-fg-muted hover:border-fg/20 hover:text-fg'}"
									>
										<span class="effect-specimen effect-specimen--{opt.id}" aria-hidden="true">
											{#if opt.id === "none"}
												<span class="h-1 w-6 rounded-full bg-fg/15"></span>
											{:else if opt.id === "pulse"}
												<span class="effect-pulse-dot"></span>
											{:else if opt.id === "beacon"}
												<span class="effect-beacon-core"></span>
											{/if}
										</span>
										<div class="flex items-center justify-between gap-1">
											<span class="min-w-0 truncate text-[11px] font-semibold leading-tight">
												{labelOr(opt.labelKey, opt.fallback)}
											</span>
											{#if !unlocked}
												<span class="inline-flex shrink-0 items-center gap-0.5 rounded-[5px] bg-brand-500/15 px-1 py-0.5 text-[9px] font-semibold text-brand-400">
													<LockKeyhole class="h-2.5 w-2.5" />
													Pro
												</span>
											{:else if selected}
												<Check class="h-3 w-3 shrink-0 text-brand-400" />
											{/if}
										</div>
									</button>
								{/each}
							</div>
						</div>

						<!-- Layout Wireframes & Friend-Card Cover Background -->
						<div class="grid items-stretch gap-3 pt-1 sm:grid-cols-2">
							<div class="flex flex-col space-y-2">
								<span class="flex items-center gap-1.5 text-xs font-medium text-fg">
									<LayoutTemplate class="h-3.5 w-3.5 text-fg-muted" />
									{labelOr("planProfile.layout", "Layout do cabeçalho")}
								</span>
								<div class="grid flex-1 grid-cols-2 gap-2">
									{#each ["classic", "centered"] as const as layoutOption}
										{@const unlocked = isBenefitAllowed("layouts", layoutOption)}
										{@const selected = draftStyle.layout === layoutOption}
										<button
											type="button"
											aria-pressed={selected}
											onclick={() => selectLayout(layoutOption)}
											class="flex cursor-pointer flex-col justify-between gap-2 rounded-[10px] border p-2.5 text-left transition-colors {selected
												? 'border-brand-400/60 bg-brand-500/15 text-fg'
												: 'border-fg/10 bg-bg text-fg-muted hover:border-fg/20 hover:text-fg'}"
										>
											<!-- Mini layout wireframe -->
											<div class="w-full rounded-[6px] border border-fg/10 bg-bg-subtle/60 p-2" aria-hidden="true">
												{#if layoutOption === "classic"}
													<div class="flex items-center gap-2">
														<span class="h-5 w-5 shrink-0 rounded-[5px] border border-fg/15 bg-fg/15"></span>
														<div class="min-w-0 flex-1 space-y-1">
															<span class="block h-1.5 w-11 rounded-full bg-fg/35"></span>
															<span class="block h-1 w-7 rounded-full bg-fg/15"></span>
														</div>
													</div>
												{:else}
													<div class="flex flex-col items-center gap-1">
														<span class="h-4 w-4 rounded-[5px] border border-fg/15 bg-fg/15"></span>
														<span class="block h-1.5 w-10 rounded-full bg-fg/35"></span>
														<span class="block h-1 w-6 rounded-full bg-fg/15"></span>
													</div>
												{/if}
											</div>

											<div class="flex items-center justify-between gap-1">
												<span class="truncate text-[11px] font-semibold">
													{labelOr(
														`planProfile.layout_${layoutOption}`,
														layoutOption === "classic" ? "Clássico" : "Centralizado"
													)}
												</span>
												{#if !unlocked}
													<span class="inline-flex shrink-0 items-center gap-0.5 rounded-[5px] bg-brand-500/15 px-1 py-0.5 text-[9px] font-semibold text-brand-400">
														<LockKeyhole class="h-2.5 w-2.5" />
														Pro
													</span>
												{:else if selected}
													<Check class="h-3 w-3 shrink-0 text-brand-400" />
												{/if}
											</div>
										</button>
									{/each}
								</div>
							</div>

							<div class="flex flex-col space-y-2">
								<span class="block text-xs font-medium text-fg">
									{labelOr("planProfile.cardBackground", "Capa no cartão de amigos")}
								</span>
								<div class="flex flex-1 items-center justify-between gap-3 rounded-[10px] border border-fg/10 bg-bg px-3.5 py-3 transition-colors hover:border-fg/20">
									<div class="flex min-w-0 flex-1 items-start gap-2.5">
										<span class="grid h-8 w-8 shrink-0 place-items-center rounded-[8px] bg-brand-500/15 text-brand-400">
											<ImageIcon class="h-4 w-4" />
										</span>
										<div class="min-w-0 flex-1">
											<p class="text-xs font-semibold leading-snug text-fg">
												{labelOr("planProfile.cardBackground_cover", "Usar banner como fundo")}
											</p>
											<p class="mt-0.5 text-[11px] leading-snug text-fg-muted">
												{labelOr("profileHub.cardBackgroundHint", "Aplica seu banner como fundo suave na lista de amigos")}
											</p>
										</div>
									</div>

									{#if !coverUnlocked}
										<button
											type="button"
											onclick={toggleCoverBackground}
											class="inline-flex shrink-0 cursor-pointer items-center gap-1 rounded-[8px] border border-brand-400/30 bg-brand-500/15 px-2.5 py-1 text-[11px] font-semibold text-brand-400 transition-colors hover:bg-brand-500/20"
										>
											<LockKeyhole class="h-3 w-3" />
											<span>Pro</span>
										</button>
									{:else}
										<button
											type="button"
											role="switch"
											aria-checked={coverActive}
											aria-label={labelOr("planProfile.cardBackground_cover", "Usar banner como fundo")}
											onclick={toggleCoverBackground}
											class="relative shrink-0 cursor-pointer"
										>
											<span></span>
										</button>
									{/if}
								</div>
							</div>
						</div>
					</section>

					<!-- Section 4: Privacy & Activity (Free for all — instant save) -->
					<section class="space-y-3 rounded-[12px] border border-fg/10 bg-bg-subtle/40 p-4">
						<div>
							<h3 class="text-[13px] font-semibold text-fg">
								{labelOr("profileHub.privacyTitle", "Privacidade e atividade")}
							</h3>
							<p class="mt-0.5 text-xs text-fg-muted">
								{labelOr("profileHub.privacyHint", "Alterações aplicadas imediatamente neste dispositivo.")}
							</p>
						</div>

						<div class="grid gap-2.5 sm:grid-cols-2">
							<div class="flex items-center justify-between gap-3 rounded-[10px] border border-fg/10 bg-bg px-3.5 py-3 transition-colors hover:border-fg/20">
								<div class="flex min-w-0 flex-1 items-start gap-2.5">
									<span class="grid h-8 w-8 shrink-0 place-items-center rounded-[8px] bg-brand-500/15 text-brand-400">
										<Radio class="h-4 w-4" />
									</span>
									<div class="min-w-0 flex-1">
										<p class="text-xs font-semibold leading-snug text-fg">
											{labelOr("profileHub.toggleGameActivity", "Mostrar atividade de jogo")}
										</p>
										<p class="mt-0.5 text-[11px] leading-snug text-fg-muted">
											{labelOr("profileHub.toggleGameActivityHint", "Exibe instância e versão para amigos")}
										</p>
									</div>
								</div>
								<button
									type="button"
									role="switch"
									aria-checked={settings.value.publishGameActivity !== false}
									aria-label={labelOr("profileHub.toggleGameActivity", "Mostrar atividade de jogo")}
									onclick={() => updateSetting({ publishGameActivity: settings.value.publishGameActivity === false })}
									class="relative shrink-0 cursor-pointer"
								>
									<span></span>
								</button>
							</div>

							<div class="flex items-center justify-between gap-3 rounded-[10px] border border-fg/10 bg-bg px-3.5 py-3 transition-colors hover:border-fg/20">
								<div class="flex min-w-0 flex-1 items-start gap-2.5">
									<span class="grid h-8 w-8 shrink-0 place-items-center rounded-[8px] bg-info/15 text-info">
										<Gamepad2 class="h-4 w-4" />
									</span>
									<div class="min-w-0 flex-1">
										<p class="text-xs font-semibold leading-snug text-fg">
											{labelOr("profileHub.toggleDiscordRpc", "Discord Rich Presence")}
										</p>
										<p class="mt-0.5 text-[11px] leading-snug text-fg-muted">
											{labelOr("profileHub.toggleDiscordRpcHint", "Mostra seu jogo no perfil do Discord")}
										</p>
									</div>
								</div>
								<button
									type="button"
									role="switch"
									aria-checked={Boolean(settings.value.discordRpc)}
									aria-label={labelOr("profileHub.toggleDiscordRpc", "Discord Rich Presence")}
									onclick={() => updateSetting({ discordRpc: !settings.value.discordRpc })}
									class="relative shrink-0 cursor-pointer"
								>
									<span></span>
								</button>
							</div>

							<div class="flex items-center justify-between gap-3 rounded-[10px] border border-fg/10 bg-bg px-3.5 py-3 transition-colors hover:border-fg/20">
								<div class="flex min-w-0 flex-1 items-start gap-2.5">
									<span
										class="grid h-8 w-8 shrink-0 place-items-center rounded-[8px] {settings.value.streamerMode
											? 'bg-warning/15 text-warning'
											: 'bg-fg/10 text-fg-muted'}"
									>
										{#if settings.value.streamerMode}
											<EyeOff class="h-4 w-4" />
										{:else}
											<Eye class="h-4 w-4" />
										{/if}
									</span>
									<div class="min-w-0 flex-1">
										<p class="text-xs font-semibold leading-snug text-fg">
											{labelOr("profileHub.toggleStreamerMode", "Modo Streamer")}
										</p>
										<p class="mt-0.5 text-[11px] leading-snug text-fg-muted">
											{labelOr("profileHub.toggleStreamerModeHint", "Oculta IPs e identificadores sensíveis")}
										</p>
									</div>
								</div>
								<button
									type="button"
									role="switch"
									aria-checked={Boolean(settings.value.streamerMode)}
									aria-label={labelOr("profileHub.toggleStreamerMode", "Modo Streamer")}
									onclick={() => updateSetting({ streamerMode: !settings.value.streamerMode })}
									class="relative shrink-0 cursor-pointer"
								>
									<span></span>
								</button>
							</div>

							<div class="flex items-center justify-between gap-3 rounded-[10px] border border-fg/10 bg-bg px-3.5 py-3 transition-colors hover:border-fg/20">
								<div class="flex min-w-0 flex-1 items-start gap-2.5">
									<span class="grid h-8 w-8 shrink-0 place-items-center rounded-[8px] bg-success/15 text-success">
										<User class="h-4 w-4" />
									</span>
									<div class="min-w-0 flex-1">
										<p class="text-xs font-semibold leading-snug text-fg">
											{labelOr("profileHub.toggleShareAvatar", "Compartilhar avatar personalizado")}
										</p>
										<p class="mt-0.5 text-[11px] leading-snug text-fg-muted">
											{labelOr("profileHub.toggleShareAvatarHint", "Permite que amigos vejam seu avatar")}
										</p>
									</div>
								</div>
								<button
									type="button"
									role="switch"
									aria-checked={settings.value.shareCustomAvatar !== false}
									aria-label={labelOr("profileHub.toggleShareAvatar", "Compartilhar avatar personalizado")}
									onclick={() => updateSetting({ shareCustomAvatar: settings.value.shareCustomAvatar === false })}
									class="relative shrink-0 cursor-pointer"
								>
									<span></span>
								</button>
							</div>
						</div>
					</section>
				</div>

			{:else}
				<!-- Tab 3: Account & Security -->
				<div role="tabpanel" aria-labelledby="profile-hub-tab-account" class="space-y-4">
					<!-- Account Type Card -->
					<section class="flex flex-wrap items-center justify-between gap-4 rounded-[12px] border border-fg/10 bg-bg-subtle/45 p-4">
						<div class="flex min-w-0 items-center gap-3.5">
							<div class="grid h-11 w-11 shrink-0 place-items-center rounded-[10px] border border-fg/10 bg-bg-elevated">
								{#if isMicrosoft}
									<MicrosoftLogo size={20} />
								{:else if isLuxmc}
									<ShieldCheck class="h-5 w-5 text-brand-400" />
								{:else}
									<Gamepad2 class="h-5 w-5 text-fg-muted" />
								{/if}
							</div>
							<div class="min-w-0">
								<div class="flex flex-wrap items-center gap-2">
									<h3 class="text-sm font-bold text-fg">
										{isMicrosoft
											? labelOr("profileHub.accountMicrosoft", "Conta Microsoft Oficial")
											: isLuxmc
												? uiText("profileCard.luxmcAccount")
												: uiText("profileCard.offlineAccount")}
									</h3>
									<span class="rounded-[7px] border border-fg/10 bg-bg/70 px-2 py-0.5 text-[11px] font-medium text-fg-muted">
										{isMicrosoft
											? labelOr("profileHub.accountVerified", "Verificada")
											: isLuxmc
												? labelOr("profileHub.accountCloud", "Nuvem Luxmc")
												: labelOr("profileHub.accountLocal", "Local")}
									</span>
								</div>
								<p class="mt-0.5 text-xs text-fg-muted">
									{isMicrosoft
										? uiText("profileCard.microsoftSkins")
										: isLuxmc
											? uiText("profileCard.luxmcSkins")
											: uiText("profileCard.offlineSkins")}
								</p>
							</div>
						</div>
					</section>

					<!-- Identity & Player/Social ID -->
					<section class="space-y-3 rounded-[12px] border border-fg/10 bg-bg-subtle/40 p-4">
						<h3 class="text-[13px] font-semibold text-fg">
							{labelOr("profileHub.credentialsTitle", "Identidade e credenciais")}
						</h3>

						<div class="grid gap-3 sm:grid-cols-2">
							<!-- Username -->
							<div class="rounded-[10px] border border-fg/10 bg-bg/55 p-3">
								<span class="block text-[11px] font-medium text-fg-muted">
									{labelOr("profileHub.usernameLabel", "Nome de usuário")}
								</span>
								{#if !isMicrosoft && !isLuxmc && isEditingNick}
									<div class="mt-2 flex items-center gap-1.5">
										<input
											aria-label={uiText("ui.b035e0876e9c5cc3")}
											class="h-8 min-w-0 flex-1 rounded-[8px] border border-fg/15 bg-bg-elevated px-2.5 text-xs text-fg outline-none focus:border-brand-500/70"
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
											<X class="h-3.5 w-3.5" />
										</button>
									</div>
								{:else}
									<div class="mt-1 flex items-center justify-between gap-2">
										<span class="truncate font-mono text-sm font-semibold text-fg">@{currentUsername}</span>
										{#if !isMicrosoft && !isLuxmc}
											<button
												type="button"
												onclick={() => {
													editedNick = currentUsername;
													isEditingNick = true;
												}}
												class="inline-flex cursor-pointer items-center gap-1 rounded-[8px] border border-fg/10 bg-bg-elevated px-2 py-1 text-[11px] font-medium text-fg-muted transition-colors hover:border-fg/20 hover:text-fg"
											>
												<Pencil class="h-3 w-3" />
												{labelOr("common.edit", "Alterar")}
											</button>
										{/if}
									</div>
								{/if}
							</div>

							<!-- Social / Player ID -->
							<div class="rounded-[10px] border border-fg/10 bg-bg/55 p-3">
								<span class="block text-[11px] font-medium text-fg-muted">
									{labelOr("profileHub.playerIdLabel", "ID do jogador / social")}
								</span>
								<div class="mt-1 flex items-center justify-between gap-2">
									<span class="truncate font-mono text-xs font-medium text-fg">
										{settings.value.streamerMode ? "••••••••••••" : socialDisplayId || "—"}
									</span>
									<button
										type="button"
										onclick={handleCopyId}
										disabled={!socialDisplayId}
										class="inline-flex shrink-0 cursor-pointer items-center gap-1 rounded-[8px] border border-fg/10 bg-bg-elevated px-2.5 py-1 text-[11px] font-medium text-fg transition-colors hover:border-brand-400/50 disabled:opacity-45"
									>
										{#if copiedId}
											<Check class="h-3 w-3 text-success" />
											<span class="text-success">{uiText("common.copied")}</span>
										{:else}
											<Copy class="h-3 w-3 text-fg-muted" />
											<span>{uiText("profileCard.copyId")}</span>
										{/if}
									</button>
								</div>
							</div>
						</div>
					</section>

					<!-- Skin & Cape Status Summary -->
					<section class="flex flex-wrap items-center justify-between gap-4 rounded-[12px] border border-fg/10 bg-bg-subtle/40 p-4">
						<div class="flex min-w-0 items-center gap-3.5">
							<div class="h-12 w-12 shrink-0 overflow-hidden rounded-[10px] border border-fg/15 bg-bg-elevated p-1">
								<img
									src={activeSkinStore.current.avatarUrl || account.value?.avatarUrl || "/grass_block.png"}
									alt=""
									class="h-full w-full rounded-[6px] object-cover [image-rendering:pixelated]"
									onerror={(e) => {
										const img = e.currentTarget as HTMLImageElement;
										if (!img.src.endsWith("/grass_block.png")) img.src = "/grass_block.png";
									}}
								/>
							</div>
							<div class="min-w-0">
								<h3 class="text-[13px] font-semibold text-fg">
									{labelOr("profileHub.skinCapeTitle", "Skin e capa ativas")}
								</h3>
								<p class="mt-0.5 truncate text-xs text-fg-muted">
									{activeSkinStore.current.name || currentUsername} · {activeSkinStore.current.type === "alex" ? "Slim" : "Classic"} · {activeSkinStore.current.hasCape && activeSkinStore.current.capeType && activeSkinStore.current.capeType !== "none"
										? `${labelOr("profileHub.capeActive", "Capa")}: ${activeSkinStore.current.capeType}`
										: labelOr("profileHub.noCape", "Sem capa")}
								</p>
							</div>
						</div>

						<button
							type="button"
							onclick={() => handleNavigate("/skins")}
							class="inline-flex h-9 cursor-pointer items-center gap-2 rounded-[10px] border border-fg/15 bg-bg-elevated px-3.5 text-xs font-semibold text-fg transition-colors hover:border-brand-400/50 hover:bg-bg-subtle"
						>
							<Shirt class="h-3.5 w-3.5 text-brand-400" />
							{uiText("ui.3eea64827771de1e")}
						</button>
					</section>

					<!-- Sync & Cache + Logout -->
					<section class="flex flex-wrap items-center justify-between gap-3 rounded-[12px] border border-fg/10 bg-bg-subtle/40 p-4">
						<button
							type="button"
							disabled={syncingAccount}
							onclick={handleSyncProfileAndCache}
							class="inline-flex h-9 cursor-pointer items-center gap-2 rounded-[10px] border border-fg/15 bg-bg-elevated px-3.5 text-xs font-semibold text-fg transition-colors hover:border-brand-400/50 hover:bg-bg-subtle disabled:opacity-55"
						>
							<RefreshCw class="h-3.5 w-3.5 text-brand-400 {syncingAccount ? 'animate-spin' : ''}" />
							<span>
								{syncingAccount
									? labelOr("profileHub.syncingNow", "Sincronizando...")
									: labelOr("profileHub.syncCacheButton", "Sincronizar perfil e atualizar cache")}
							</span>
						</button>

						<button
							type="button"
							onclick={handleLogout}
							class="inline-flex h-9 cursor-pointer items-center gap-2 rounded-[10px] border border-danger/25 bg-danger/10 px-4 text-xs font-semibold text-danger transition-colors hover:bg-danger/20"
						>
							<LogOut class="h-3.5 w-3.5" />
							<span>{uiText("ui.07b09d8a74c4c8f4")}</span>
						</button>
					</section>
				</div>
			{/if}
		</div>

		<!-- Sticky Save Bar for Customize Tab -->
		{#if activeTab === "customize" && (hasUnsavedChanges || savingProfile)}
			<footer class="flex shrink-0 flex-wrap items-center justify-between gap-3 border-t border-fg/10 bg-bg-elevated px-5 py-3 sm:px-6">
				<p class="text-xs font-medium text-fg-muted">
					{cropState
						? labelOr("profileStudio.pendingCrop", "Aplique ou cancele o recorte antes de salvar.")
						: labelOr("profileStudio.unsaved", "Você tem alterações não salvas no perfil.")}
				</p>
				<div class="flex items-center gap-2">
					<button
						type="button"
						disabled={savingProfile}
						onclick={syncDraftFromProfile}
						class="inline-flex h-8 cursor-pointer items-center rounded-[10px] border border-fg/15 bg-bg-subtle/70 px-3 text-xs font-semibold text-fg-muted transition-colors hover:border-fg/20 hover:text-fg disabled:opacity-50"
					>
						{labelOr("profileStudio.discard", "Descartar")}
					</button>
					<button
						type="button"
						disabled={savingProfile || processingImage || Boolean(cropState) || !friendsState.accountId}
						onclick={handleSaveProfile}
						class="inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-[10px] bg-brand-500 px-3.5 text-xs font-semibold text-brand-foreground transition-colors hover:bg-brand-400 disabled:opacity-50"
					>
						{#if savingProfile}
							<LoaderCircle class="h-3.5 w-3.5 animate-spin" />
						{:else}
							<Check class="h-3.5 w-3.5" />
						{/if}
						<span>{labelOr("profileHub.saveProfile", "Salvar perfil")}</span>
					</button>
				</div>
			</footer>
		{/if}
	</div>
</div>

<style>
	.profile-sheet {
		animation: profile-sheet-in 180ms cubic-bezier(0.16, 1, 0.3, 1);
	}
	.cover-swatch-prism {
		background:
			radial-gradient(circle at 69% 38%, rgb(var(--brand-100) / 0.95) 0 5%, rgb(var(--brand-400) / 0.55) 12%, transparent 34%),
			conic-gradient(from 210deg at 69% 105%, transparent 0deg, rgb(var(--amethyst-400) / 0.75) 18deg, transparent 34deg, rgb(var(--brand-300) / 0.9) 52deg, transparent 70deg, rgb(var(--brand-600) / 0.85) 88deg, transparent 112deg),
			linear-gradient(180deg, rgb(var(--brand-950)), rgb(var(--bg-overlay)));
	}
	.cover-swatch-aurora {
		background:
			repeating-radial-gradient(ellipse 130% 62% at 50% -18%, rgb(var(--brand-300) / 0.5) 0 7%, rgb(var(--amethyst-400) / 0.42) 12%, rgb(var(--success) / 0.3) 18%, transparent 27%),
			radial-gradient(ellipse at 78% 12%, rgb(var(--brand-400) / 0.55), transparent 58%),
			linear-gradient(180deg, rgb(var(--brand-950)) 0 62%, rgb(var(--bg-overlay)) 63%);
	}
	.cover-swatch-horizon {
		background:
			radial-gradient(circle at 70% 56%, rgb(var(--brand-100)) 0 13%, rgb(var(--warning) / 0.75) 20%, transparent 42%),
			linear-gradient(168deg, transparent 58%, rgb(var(--amethyst-500) / 0.55) 59% 72%, rgb(var(--bg-overlay)) 73%),
			linear-gradient(180deg, rgb(var(--brand-950)), rgb(var(--brand-600) / 0.8) 68%, rgb(var(--bg-overlay)));
	}
	.cover-swatch-constellation {
		background:
			radial-gradient(circle at 18% 72%, rgb(var(--brand-100)) 0 2px, transparent 3px),
			radial-gradient(circle at 38% 38%, rgb(var(--brand-200)) 0 2px, transparent 3px),
			radial-gradient(circle at 58% 58%, rgb(var(--brand-100)) 0 2px, transparent 3px),
			radial-gradient(circle at 78% 26%, rgb(var(--brand-200)) 0 2px, transparent 3px),
			radial-gradient(ellipse at 30% 30%, rgb(var(--amethyst-500) / 0.5), transparent 62%),
			radial-gradient(ellipse at 82% 78%, rgb(var(--brand-500) / 0.45), transparent 60%),
			linear-gradient(135deg, rgb(var(--brand-950)), rgb(var(--bg-overlay)));
	}

	/* Miniature Avatar Frame Specimens */
	.frame-specimen {
		position: relative;
		display: grid;
		place-items: center;
		width: 28px;
		height: 28px;
		border-radius: 7px;
		background: rgb(var(--bg-subtle));
	}
	.frame-specimen-core {
		display: block;
		width: 14px;
		height: 14px;
		border-radius: 4px;
		background: rgb(var(--fg) / 0.22);
	}
	.frame-specimen--none {
		border: 1px solid rgb(var(--fg) / 0.16);
	}
	.frame-specimen--halo {
		border: 2px solid color-mix(in srgb, var(--preview-accent), white 18%);
		box-shadow:
			0 0 0 1px color-mix(in srgb, var(--preview-accent), transparent 55%),
			0 0 12px color-mix(in srgb, var(--preview-accent), transparent 28%);
	}
	.frame-specimen--double {
		border: 1.5px solid color-mix(in srgb, var(--preview-accent), white 15%);
		box-shadow:
			0 0 0 2px rgb(var(--bg)),
			0 0 0 3.5px var(--preview-accent);
	}
	.frame-specimen--orbit::after {
		content: "";
		position: absolute;
		inset: -3px;
		border-radius: 10px;
		padding: 2px;
		background: conic-gradient(
			from var(--lux-frame-angle, 20deg),
			var(--preview-accent),
			rgb(var(--info)) 34%,
			transparent 42%,
			color-mix(in srgb, var(--preview-accent), white 30%) 66%,
			transparent 84%,
			var(--preview-accent)
		);
		-webkit-mask: linear-gradient(#000 0 0) content-box, linear-gradient(#000 0 0);
		-webkit-mask-composite: xor;
		mask: linear-gradient(#000 0 0) content-box, linear-gradient(#000 0 0);
		mask-composite: exclude;
	}
	.frame-specimen--prism::after {
		content: "";
		position: absolute;
		inset: -3px;
		border-radius: 9px;
		padding: 2px;
		background: linear-gradient(
			135deg,
			var(--preview-accent),
			rgb(var(--info)),
			rgb(var(--amethyst-400)),
			rgb(var(--warning))
		);
		-webkit-mask: linear-gradient(#000 0 0) content-box, linear-gradient(#000 0 0);
		-webkit-mask-composite: xor;
		mask: linear-gradient(#000 0 0) content-box, linear-gradient(#000 0 0);
		mask-composite: exclude;
	}

	/* Miniature Card Effect Specimens */
	.effect-specimen {
		position: relative;
		display: grid;
		place-items: center;
		width: 100%;
		height: 28px;
		overflow: hidden;
		border-radius: 6px;
		border: 1px solid rgb(var(--fg) / 0.1);
		background: rgb(var(--bg-subtle) / 0.65);
	}
	.effect-specimen--shimmer {
		background:
			linear-gradient(
				115deg,
				transparent 26%,
				color-mix(in srgb, var(--preview-accent), white 45%) 48%,
				color-mix(in srgb, var(--preview-accent), transparent 45%) 56%,
				transparent 72%
			),
			rgb(var(--bg-subtle) / 0.65);
	}
	.effect-specimen--pulse {
		background:
			radial-gradient(circle at 50% 50%, color-mix(in srgb, var(--preview-accent), transparent 55%), transparent 66%),
			rgb(var(--bg-subtle) / 0.65);
	}
	.effect-pulse-dot {
		display: block;
		width: 10px;
		height: 10px;
		border-radius: 9999px;
		background: var(--preview-accent);
		box-shadow:
			0 0 0 3px color-mix(in srgb, var(--preview-accent), transparent 65%),
			0 0 0 6px color-mix(in srgb, var(--preview-accent), transparent 82%);
	}
	.effect-specimen--aurora {
		background:
			radial-gradient(ellipse 75% 95% at 18% 20%, color-mix(in srgb, var(--preview-accent), transparent 32%), transparent 68%),
			radial-gradient(ellipse 75% 95% at 85% 85%, rgb(var(--info) / 0.52), transparent 68%),
			rgb(var(--bg-subtle) / 0.7);
	}
	.effect-specimen--beacon {
		background:
			radial-gradient(ellipse 68% 95% at 50% 0%, color-mix(in srgb, var(--preview-accent), transparent 35%), transparent 75%),
			rgb(var(--bg-subtle) / 0.65);
	}
	.effect-beacon-core {
		display: block;
		width: 14px;
		height: 3px;
		border-radius: 9999px;
		align-self: start;
		margin-top: 2px;
		background: color-mix(in srgb, var(--preview-accent), white 25%);
		box-shadow: 0 2px 10px var(--preview-accent);
	}

	@keyframes profile-sheet-in {
		from {
			opacity: 0;
			transform: scale(0.97) translateY(6px);
		}
		to {
			opacity: 1;
			transform: none;
		}
	}

	.cover-swatch { box-shadow: inset 0 1px 0 rgb(var(--fg) / 0.14), inset 0 -18px 28px rgb(var(--bg-overlay) / 0.42), 0 10px 24px rgb(var(--bg-overlay) / 0.42); transition: transform 220ms cubic-bezier(0.22, 1, 0.36, 1); }
	.group:hover .cover-swatch { transform: scale(1.035); }
	.cover-swatch-prism {
		background:
			linear-gradient(118deg, transparent 30%, rgb(var(--brand-200) / 0.5) 47%, transparent 60%),
			linear-gradient(125deg, rgb(var(--brand-500) / 0.72) 0 30%, rgb(var(--brand-300) / 0.34) 30% 46%, rgb(var(--info) / 0.42) 46% 68%, rgb(var(--amethyst-500) / 0.5) 68% 84%, rgb(var(--bg-overlay)) 84%),
			rgb(var(--bg-overlay));
	}
	.cover-swatch-aurora {
		background:
			radial-gradient(ellipse 80% 90% at 18% 12%, rgb(var(--brand-400) / 0.78), transparent 62%),
			radial-gradient(ellipse 75% 90% at 58% 88%, rgb(var(--info) / 0.58), transparent 64%),
			radial-gradient(ellipse 65% 80% at 88% 18%, rgb(var(--success) / 0.52), transparent 60%),
			linear-gradient(180deg, transparent 62%, rgb(var(--bg-overlay) / 0.9)),
			rgb(var(--bg-overlay));
	}
	.cover-swatch-horizon {
		background:
			radial-gradient(circle at 74% 52%, rgb(var(--brand-100)) 0 9%, rgb(var(--warning) / 0.92) 10% 16%, rgb(var(--warning) / 0.34) 24%, transparent 42%),
			linear-gradient(180deg, rgb(var(--info) / 0.34), rgb(var(--brand-500) / 0.62) 54%, rgb(var(--warning) / 0.42) 72%, rgb(var(--bg-overlay)) 73%),
			rgb(var(--bg-overlay));
	}
	.cover-swatch-constellation {
		background:
			radial-gradient(circle at 18% 66%, rgb(var(--brand-100)) 0 2px, transparent 3px),
			radial-gradient(circle at 38% 34%, rgb(var(--brand-200)) 0 2px, transparent 3px),
			radial-gradient(circle at 58% 56%, rgb(var(--brand-100)) 0 2.5px, transparent 3.5px),
			radial-gradient(circle at 78% 26%, rgb(var(--warning)) 0 2px, transparent 3px),
			radial-gradient(circle at 90% 62%, rgb(var(--brand-200)) 0 1.6px, transparent 2.6px),
			radial-gradient(ellipse 70% 90% at 24% 12%, rgb(var(--amethyst-500) / 0.5), transparent 64%),
			radial-gradient(ellipse 75% 95% at 82% 92%, rgb(var(--brand-500) / 0.52), transparent 66%),
			rgb(var(--bg-overlay));
	}
	.frame-specimen-core {
		background: linear-gradient(145deg, rgb(var(--fg) / 0.34), rgb(var(--fg) / 0.14));
		box-shadow: inset 0 1px 0 rgb(var(--fg) / 0.24);
	}
	.frame-specimen--halo { box-shadow: 0 0 0 1px color-mix(in srgb, var(--preview-accent), transparent 52%), 0 0 18px color-mix(in srgb, var(--preview-accent), transparent 24%), 0 0 18px color-mix(in srgb, var(--preview-accent), transparent 72%); animation: lux-specimen-breathe 4.5s ease-in-out infinite; }
	.frame-specimen--orbit::after { animation: lux-frame-angle 9s linear infinite; filter: drop-shadow(0 0 6px color-mix(in srgb, var(--preview-accent), transparent 55%)); }
	.frame-specimen--prism::after { background: conic-gradient(from var(--lux-frame-angle, 210deg), var(--preview-accent), color-mix(in srgb, var(--preview-accent), white 42%) 30%, rgb(var(--brand-300)) 62%, var(--preview-accent)); animation: lux-frame-angle 11s linear infinite; filter: drop-shadow(0 0 6px color-mix(in srgb, var(--preview-accent), transparent 55%)); }
	.effect-specimen {
		height: 34px;
		background:
			radial-gradient(ellipse 90% 120% at 16% 0%, color-mix(in srgb, var(--preview-accent), transparent 66%), transparent 68%),
			linear-gradient(150deg, rgb(var(--bg-elevated)), rgb(var(--bg-overlay)));
		box-shadow: inset 0 1px 0 rgb(var(--fg) / 0.08), 0 8px 20px rgb(var(--bg-overlay) / 0.38);
	}
	.effect-specimen--shimmer { background-size: 220% 100%, auto; animation: lux-specimen-shimmer 3.8s ease-in-out infinite; }
	.effect-pulse-dot { animation: lux-specimen-pulse 2.6s cubic-bezier(0.22, 1, 0.36, 1) infinite; }
	.effect-specimen--aurora { animation: lux-specimen-aurora 5s ease-in-out infinite; }
	.effect-beacon-core { animation: lux-specimen-beacon 3s ease-in-out infinite; }
	@keyframes lux-specimen-orbit { to { --lux-frame-angle: 360deg; } }
	@keyframes lux-specimen-breathe { 0%, 100% { filter: brightness(0.97); } 50% { filter: brightness(1.2); } }
	@keyframes lux-specimen-shimmer { 0%, 30% { background-position: 130% 0, 0 0; } 75%, 100% { background-position: -70% 0, 0 0; } }
	@keyframes lux-specimen-pulse { 0%, 100% { opacity: 0.55; } 50% { opacity: 0.95; } }
	@keyframes lux-specimen-aurora { 0%, 100% { opacity: .75; } 50% { opacity: 1; } }
	@keyframes lux-specimen-beacon { 0%, 100% { opacity: 0.55; } 50% { opacity: 1; } }
	@media (prefers-reduced-motion: reduce) {
		.cover-swatch, .frame-specimen--halo, .frame-specimen--orbit::after, .frame-specimen--prism::after,
		.effect-specimen--shimmer, .effect-pulse-dot, .effect-specimen--aurora, .effect-beacon-core { animation: none !important; transition: none; }
	}
</style>
