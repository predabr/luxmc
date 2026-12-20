<script lang="ts">
	import { onMount } from "svelte";
	import { startVisibleInterval } from "$lib/utils/visiblePolling";
	import { renderCharacter3D, resolveRemotePlayerSkin } from "$lib/utils/character3dCache";
	import SkinViewer3D from "$lib/components/ui/SkinViewer3D.svelte";
	import Skin2DPreview from "$lib/components/ui/Skin2DPreview.svelte";
	import type { CapeType } from "$lib/stores/skin.svelte";

	let {
		username,
		skinUrl,
		avatarUrl,
		cape = "none",
		customCapeUrl = "",
		slim,
		liveMini = false,
		interactiveMini = false,
		showMini = true,
		speaking = false,
		status = "offline",
		headSizeClass = "h-11 w-11",
		miniSizeClass = "h-12 w-8",
		headShape = "rounded",
		class: className = ""
	}: {
		username: string;
		skinUrl?: string | null;
		avatarUrl?: string | null;
		cape?: CapeType;
		customCapeUrl?: string;
		slim?: boolean;
		liveMini?: boolean;
		interactiveMini?: boolean;
		showMini?: boolean;
		speaking?: boolean;
		status?: "online" | "in_game" | "offline" | "pending";
		headSizeClass?: string;
		miniSizeClass?: string;
		headShape?: "rounded" | "circle";
		class?: string;
	} = $props();

	let rendered3D = $state("");
	let liveReady = $state(false);
	let headFallback = $state(0);
	let remoteLiveSkin = $state("");
	let remoteLiveSlim = $state<boolean | undefined>(undefined);
	let remoteHeadDataUrl = $state("");
	let remoteCapeUrl = $state("");
	let skinRefreshNonce = $state(0);

	onMount(() => {
		const onSkinUpdated = (event: Event) => {
			const detail = (event as CustomEvent<{ username?: string }>).detail;
			const target = detail?.username?.trim().toLowerCase() || "";
			if (!target || target === (username || "").trim().toLowerCase()) {
				headFallback = 0;
				skinRefreshNonce += 1;
			}
		};
		window.addEventListener("luxmc-skin-updated", onSkinUpdated);
		const stopPoll = startVisibleInterval(() => {
			if (username) {
				skinRefreshNonce += 1;
			}
		}, 45000);
		return () => {
			window.removeEventListener("luxmc-skin-updated", onSkinUpdated);
			stopPoll();
		};
	});

	$effect(() => {
		username;
		avatarUrl;
		headFallback = 0;
	});

	$effect(() => {
		skinRefreshNonce;
		if (!username) {
			remoteHeadDataUrl = "";
			remoteCapeUrl = "";
			remoteLiveSkin = skinUrl || "/steve.png";
			remoteLiveSlim = slim;
			return;
		}
		if (skinUrl) {
			remoteLiveSkin = skinUrl;
			remoteLiveSlim = slim;
		}
		const targetUser = username;
		const targetSkin = skinUrl;
		const targetAvatar = avatarUrl;
		let active = true;
		void resolveRemotePlayerSkin(targetUser, targetSkin, targetAvatar)
			.then((resolved) => {
				if (!active) return;
				remoteHeadDataUrl = resolved.headDataUrl || "";
				remoteCapeUrl = resolved.capeUrl || "";
				if (!targetSkin) {
					remoteLiveSkin = resolved.dataUrl;
					remoteLiveSlim = resolved.slim;
				}
			})
			.catch(() => {
				if (active) {
					remoteHeadDataUrl = "";
					remoteCapeUrl = "";
					if (!targetSkin) remoteLiveSkin = "/steve.png";
				}
			});
		return () => {
			active = false;
		};
	});

	$effect(() => {
		skinRefreshNonce;
		if (!showMini || !username) return;
		const targetUser = username;
		const targetSkin = skinUrl;
		const targetSlim = slim;
		const targetAvatar = avatarUrl;
		let active = true;
		void renderCharacter3D(targetUser, targetSkin, targetSlim, targetAvatar)
			.then((url) => {
				if (active) rendered3D = url;
			})
			.catch(() => {
				if (active) rendered3D = "";
			});
		return () => {
			active = false;
		};
	});

	$effect(() => {
		if (!liveMini) {
			liveReady = false;
		}
	});

	const hasCustomPortrait = $derived(
		Boolean(
			avatarUrl &&
				!avatarUrl.includes("mc-heads.net/avatar/") &&
				!avatarUrl.includes("minotar.net/") &&
				!avatarUrl.includes("crafatar.com/avatars/")
		)
	);

	const headSrc = $derived.by(() => {
		const encoded = encodeURIComponent(username || "Steve");
		if (headFallback === 0 && hasCustomPortrait && avatarUrl) return avatarUrl;
		if (headFallback === 0 && remoteHeadDataUrl) return remoteHeadDataUrl;
		if (headFallback === 0 && avatarUrl) return avatarUrl;
		if (headFallback <= 1 && /^[A-Za-z0-9_]{3,16}$/.test(username || "")) return `https://mc-heads.net/avatar/${encoded}/96`;
		if (headFallback === 2 && /^[A-Za-z0-9_]{3,16}$/.test(username || "")) return `https://minotar.net/helm/${encoded}/96`;
		return "/grass_head.png";
	});

	const resolvedLiveSkin = $derived(skinUrl || remoteLiveSkin || "/steve.png");
	const resolvedLiveSlim = $derived(slim !== undefined ? slim : (remoteLiveSlim ?? false));
	const resolvedCape = $derived<CapeType>(cape !== "none" ? cape : remoteCapeUrl ? "custom" : "none");
	const resolvedCustomCape = $derived(customCapeUrl || remoteCapeUrl);

	const dotColor = $derived(
		status === "in_game"
			? "bg-amethyst-400"
			: status === "online"
				? "bg-success"
				: status === "pending"
					? "bg-warning"
					: "bg-fg-subtle"
	);
</script>

<div class="inline-flex shrink-0 items-center gap-2 {className}">
	<div class="relative shrink-0 {headSizeClass}">
		<div
			class="h-full w-full overflow-hidden bg-transparent transition-all {headShape === 'circle'
				? 'rounded-full'
				: 'rounded-sm'} {speaking
				? 'ring-2 ring-success shadow-[0_0_16px_rgb(var(--success)/0.45)]'
				: ''}"
		>
			<img
				src={headSrc}
				alt={`Cabeça da skin de ${username || "Steve"}`}
				decoding="async"
				loading="lazy"
				referrerpolicy="no-referrer"
				class="h-full w-full object-cover {hasCustomPortrait && headFallback === 0 ? '[image-rendering:auto]' : '[image-rendering:pixelated]'} {status === 'offline' ? 'opacity-75' : ''}"
				onerror={() => {
					if (headFallback < 3) headFallback = Math.max(headFallback + 1, avatarUrl ? 1 : 2);
				}}
			/>
		</div>
		<span
			class="pointer-events-none absolute -bottom-0.5 -right-0.5 h-3 w-3 rounded-full border-2 border-bg-elevated {dotColor}"
		></span>
	</div>

	{#if showMini}
		<div class="relative shrink-0 select-none {miniSizeClass}">
			{#if rendered3D && (!liveMini || !liveReady)}
				<img
					src={rendered3D}
					alt=""
					aria-hidden="true"
					class="pointer-events-none absolute inset-0 h-full w-full object-contain transition-[transform,opacity] duration-200 {status !== 'offline' ? 'group-hover:-translate-y-0.5' : 'opacity-70'}"
					decoding="async"
				/>
			{:else if !liveMini || !liveReady}
				<div class="pointer-events-none absolute inset-0 flex items-center justify-center {status === 'offline' ? 'opacity-70' : ''}">
					<Skin2DPreview
						src={resolvedLiveSkin}
						model={resolvedLiveSlim ? "alex" : "steve"}
						className="h-full w-auto"
					/>
				</div>
			{/if}
			{#if liveMini}
				<div class="h-full w-full transition-opacity duration-200 {liveReady ? 'opacity-100' : 'opacity-0'}">
					<SkinViewer3D
						skinUrl={resolvedLiveSkin}
						cape={resolvedCape}
						customCapeUrl={resolvedCustomCape}
						slim={resolvedLiveSlim}
						animation={speaking ? "run" : "walk"}
						autoRotate={false}
						compact={true}
						interactive={interactiveMini}
						onReadyChange={(r) => (liveReady = r)}
						className="h-full w-full"
					/>
				</div>
			{/if}
		</div>
	{/if}
</div>
