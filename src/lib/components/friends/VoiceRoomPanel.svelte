<script lang="ts">
	import {
		Mic,
		MicOff,
		Headphones,
		HeadphoneOff,
		MonitorUp,
		MonitorOff,
		PhoneOff,
		UserPlus,
		Maximize2,
		Minimize2,
		LayoutGrid,
		Copy,
		Check,
		Radio,
		SlidersHorizontal,
		Volume2,
		VolumeX,
		Signal,
		Eye,
		EyeOff,
		Settings2,
		X
	} from "lucide-svelte";
	import { openUrl } from "@tauri-apps/plugin-opener";
	import { runtimePlatform } from "$lib/stores/platform.svelte";
	import { activeProfileImage } from "$lib/utils/profileStyle";
	import { isOwnerRole } from "$lib/utils/owner";
	import { voiceChat } from "$lib/stores/voiceChat.svelte";
	import { friendsState } from "$lib/stores/friends.svelte";
	import { account } from "$lib/stores/account.svelte";
	import { activeSkinStore } from "$lib/stores/skin.svelte";
	import Character3DAvatar from "./Character3DAvatar.svelte";
	import ScreenShareModal from "./ScreenShareModal.svelte";
	import { publicProfile } from "$lib/stores/publicProfile.svelte";
	import { toast } from "$lib/stores/toasts.svelte";
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";

	let {
		onRequestInvite,
		embedded = false
	}: {
		onRequestInvite?: () => void;
		embedded?: boolean;
	} = $props();

	let focusedVideoEl = $state<HTMLVideoElement | null>(null);
	let copiedRoom = $state(false);
	let showInvitePicker = $state(false);
	let showStreamConfig = $state(false);
	let showAudioConfig = $state(false);
	let recordingPttKey = $state(false);

	function formatPttKey(code: string): string {
		if (!code) return "V";
		if (code.startsWith("Key")) return code.slice(3);
		if (code.startsWith("Digit")) return code.slice(5);
		if (code === "Space") return "Espaço";
		if (code === "ControlLeft" || code === "ControlRight") return "Ctrl";
		if (code === "ShiftLeft" || code === "ShiftRight") return "Shift";
		if (code === "AltLeft" || code === "AltRight") return "Alt";
		return code;
	}

	function handlePttKeyCapture(e: KeyboardEvent) {
		if (!recordingPttKey) return;
		e.preventDefault();
		e.stopPropagation();
		if (e.key === "Escape") {
			recordingPttKey = false;
			return;
		}
		recordingPttKey = false;
		void voiceChat.updateAudioSettings({ pttKey: e.code });
	}
	const isLinuxClient = typeof navigator !== "undefined" && /linux/i.test(navigator.userAgent || "");
	let showLocalPreview = $state(!isLinuxClient);
	let theaterMode = $state(false);
	let multiViewMode = $state<"grid" | "focus">("grid");

	$effect(() => {
		if (voiceChat.screenPickerRequested) {
			voiceChat.screenPickerRequested = false;
			showStreamConfig = true;
		}
	});

	const selfName = $derived(friendsState.ownProfile?.displayName || friendsState.me?.username || account.value?.username || uiText("socialUi.you"));
	const selfUsername = $derived(friendsState.me?.username || account.value?.username || "Steve");
	const selfSkinUrl = $derived(activeSkinStore.current.skinUrl || account.value?.skinUrl || null);
	const selfPortraitUrl = $derived(
		activeProfileImage(
			friendsState.ownProfile?.portrait || "",
			isOwnerRole(friendsState.ownProfile?.role ?? friendsState.me?.role)
				? "pro"
				: (friendsState.ownProfile?.membership?.plan || friendsState.me?.membership?.plan || "free")
		)
	);
	const selfAvatarUrl = $derived(
		selfPortraitUrl ||
			friendsState.me?.avatarUrl ||
			activeSkinStore.current.avatarUrl ||
			account.value?.avatarUrl ||
			null
	);
	const selfSlim = $derived(activeSkinStore.current.type === "alex" || account.value?.skinVariant?.toLowerCase() === "slim");
	const selfBanner = $derived(friendsState.ownProfile?.banner || "");

	function peerBanner(peerId: string): string {
		return (
			voiceChat.participants.find((p) => p.id === peerId)?.banner ||
			friendsState.list.find((f) => f.id === peerId)?.cardBackground ||
			""
		);
	}

	const availableFriends = $derived(
		friendsState.list.filter(
			(f) => f.status !== "pending" && !voiceChat.participants.some((p) => p.id === f.id)
		)
	);

	interface StreamEntry {
		id: string;
		stream: MediaStream;
		title: string;
		username: string;
		isLocal: boolean;
	}

	const allStreams = $derived.by<StreamEntry[]>(() => {
		const list: StreamEntry[] = [];
		if (voiceChat.localScreenStream) {
			const srcLabel = voiceChat.activeStreamStats?.sourceName;
			list.push({
				id: "local",
				stream: voiceChat.localScreenStream,
				title: uiText("socialUi.yourScreenNamed", { name: srcLabel || selfName }),
				username: selfName,
				isLocal: true
			});
		}
		for (const [peerId, stream] of Object.entries(voiceChat.remoteScreenStreams)) {
			const peer = voiceChat.participants.find((p) => p.id === peerId);
			const uname = peer?.username || uiText("socialUi.friend");
			list.push({
				id: peerId,
				stream,
				title: uiText("socialUi.peerScreenTitle", { name: uname }),
				username: uname,
				isLocal: false
			});
		}
		return list;
	});

	const hasMultipleStreams = $derived(allStreams.length >= 2);
	const focusedEntry = $derived.by<StreamEntry | null>(() => {
		if (allStreams.length === 0) return null;
		const match = allStreams.find((entry) => entry.id === voiceChat.activeScreenPeerId);
		if (match) return match;
		const firstRemote = allStreams.find((entry) => !entry.isLocal);
		return firstRemote || allStreams[0];
	});

	const showRestartTurboHint = $derived(
		Boolean(
			voiceChat.screenSharing &&
				voiceChat.nativeScreenActive &&
				voiceChat.activeStreamStats &&
				voiceChat.activeStreamStats.turbo === false &&
				voiceChat.activeStreamStats.fps < 20
		)
	);

	$effect(() => {
		if (voiceChat.screenSharing && !isLinuxClient) {
			showLocalPreview = true;
		}
		voiceChat.localPreviewVisible = voiceChat.screenSharing && showLocalPreview;
	});

	function attachStream(node: HTMLVideoElement, stream: MediaStream | null) {
		const tryPlay = () => {
			if (!node.srcObject) return;
			void node.play().catch(() => {});
		};
		node.addEventListener("loadedmetadata", tryPlay);
		node.addEventListener("canplay", tryPlay);
		if (node.srcObject !== stream) {
			node.srcObject = stream;
		}
		if (stream) tryPlay();
		return {
			update(nextStream: MediaStream | null) {
				if (node.srcObject !== nextStream) {
					node.srcObject = nextStream;
				}
				if (nextStream) tryPlay();
			},
			destroy() {
				node.removeEventListener("loadedmetadata", tryPlay);
				node.removeEventListener("canplay", tryPlay);
				node.srcObject = null;
			}
		};
	}

	async function copyRoomId() {
		if (!voiceChat.roomId) return;
		try {
			await navigator.clipboard.writeText(voiceChat.roomId);
			copiedRoom = true;
			toast(uiText("socialUi.roomCodeCopied"), "success");
			setTimeout(() => {
				copiedRoom = false;
			}, 2000);
		} catch {}
	}

	function requestElementFullscreen(el: HTMLElement | null) {
		if (!el) return;
		try {
			void el.requestFullscreen?.();
		} catch {}
	}
</script>

<svelte:window onkeydown={handlePttKeyCapture} />

<ScreenShareModal bind:open={showStreamConfig} />

<section class={embedded ? "space-y-3 border-t border-fg/[0.08] pt-3.5" : "voice-panel overflow-hidden rounded-2xl border border-fg/[0.1] bg-bg-elevated/95 shadow-card"}>
	{#if embedded}
		<div class="flex flex-wrap items-center justify-between gap-2">
			<div class="flex items-center gap-2">
				<span class="inline-flex h-2 w-2 rounded-full bg-success shadow-[0_0_8px_rgb(var(--success)/0.8)]"></span>
				<span class="text-xs font-bold text-fg">{uiText("socialUi.voiceAndStream")}</span>
				<span class="rounded-xs border border-success/30 bg-success/10 px-1.5 py-0.5 font-mono text-[9px] font-bold uppercase text-success">
					{voiceChat.audioSettings.quality === "studio" ? "Opus 128 kbps" : "Opus 64 kbps"}
				</span>
				<span class="hidden text-[11px] text-fg-muted sm:inline">· {uiText("socialUi.webrtcEncrypted")}</span>
			</div>
			<div class="flex items-center gap-1.5">
				{#if availableFriends.length > 0}
					<button
						type="button"
						onclick={() => (showInvitePicker = !showInvitePicker)}
						class="inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-xs border border-fg/10 bg-bg-subtle/70 px-2.5 text-[11px] font-semibold text-fg-muted transition-colors hover:border-brand-400/40 hover:text-fg"
					>
						<UserPlus class="h-3 w-3" />
						{uiText("socialUi.inviteFriend")}
					</button>
				{/if}
				{#if voiceChat.roomId}
					<button
						type="button"
						onclick={copyRoomId}
						class="inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-xs border border-fg/10 bg-bg-subtle/70 px-2.5 font-mono text-[10px] text-fg-muted transition-colors hover:border-brand-400/40 hover:text-fg"
					>
						{#if copiedRoom}
							<Check class="h-3 w-3 text-success" />
						{:else}
							<Copy class="h-3 w-3" />
						{/if}
						{voiceChat.roomId}
					</button>
				{/if}
			</div>
		</div>
	{:else}
		<header class="flex flex-wrap items-center justify-between gap-3 border-b border-fg/[0.08] px-4 py-3">
			<div class="flex items-center gap-2.5">
				<span class="inline-flex h-2.5 w-2.5 rounded-full bg-success"></span>
				<div>
					<div class="flex items-center gap-2">
						<h3 class="text-xs font-bold tracking-tight text-fg">{uiText("socialUi.voiceAndStream")}</h3>
						<span class="rounded-xs border border-success/30 bg-success/10 px-1.5 py-0.5 font-mono text-[9px] font-bold uppercase text-success">
							{voiceChat.audioSettings.quality === "studio" ? "Opus 128 kbps" : "Opus 64 kbps"}
						</span>
					</div>
					<p class="text-[11px] text-fg-muted">
						{uiText("socialUi.inRoomCount", { count: voiceChat.participants.length + 1 })} · {uiText("socialUi.webrtcAudioEncrypted")}
					</p>
				</div>
			</div>

			<div class="flex items-center gap-2">
				{#if voiceChat.roomId}
					<button
						type="button"
						onclick={copyRoomId}
						class="inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-xs border border-fg/10 bg-bg-subtle/70 px-2.5 font-mono text-[10px] text-fg-muted transition-colors hover:border-brand-400/40 hover:text-fg"
					>
						{#if copiedRoom}
							<Check class="h-3 w-3 text-success" />
						{:else}
							<Copy class="h-3 w-3" />
						{/if}
						{voiceChat.roomId}
					</button>
				{/if}
				<button
					type="button"
					onclick={() => (voiceChat.panelOpen = false)}
					class="grid h-7 w-7 cursor-pointer place-items-center rounded-xs text-fg-muted transition-colors hover:bg-fg/10 hover:text-fg"
					title={uiText("socialUi.minimizePanel")}
					aria-label={uiText("socialUi.minimizePanel")}
				>
					<X class="h-3.5 w-3.5" />
				</button>
			</div>
		</header>
	{/if}

	<div class={embedded ? "space-y-3" : "space-y-4 p-4"}>
		{#if voiceChat.micError || voiceChat.screenError}
			<div role="alert" class="flex flex-wrap items-center justify-between gap-3 rounded-sm border border-warning/35 bg-warning/10 px-3.5 py-2.5 text-xs text-warning">
				<div class="min-w-0 flex-1 space-y-0.5">
					<p class="font-semibold">{voiceChat.micError || voiceChat.screenError}</p>
					{#if voiceChat.micPermissionDenied}
						<p class="text-[11px] text-warning/85">
							{uiText("socialUi.micPermissionHint")}
						</p>
					{/if}
				</div>
				<div class="flex shrink-0 items-center gap-2">
					{#if voiceChat.micPermissionDenied && runtimePlatform.isWindows}
						<button
							type="button"
							onclick={() => void openUrl("ms-settings:privacy-microphone").catch(() => {})}
							class="cursor-pointer rounded-xs border border-brand-400/45 bg-brand-500/20 px-2.5 py-1 text-[11px] font-bold text-brand-200 transition-colors hover:bg-brand-500/30"
						>
							{uiText("socialUi.openWindowsMic")}
						</button>
					{/if}
					{#if voiceChat.micPermissionDenied || voiceChat.micError}
						<button
							type="button"
							onclick={() => void voiceChat.retryPermissions()}
							class="cursor-pointer rounded-xs border border-warning/45 bg-warning/20 px-2.5 py-1 text-[11px] font-bold text-warning transition-colors hover:bg-warning/30"
						>
							{uiText("socialUi.retryPermissions")}
						</button>
					{/if}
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
		{#if voiceChat.signalingNotice}
			<p role="status" class="rounded-sm border border-info/30 bg-info/10 px-3 py-2 text-xs text-info">
				{voiceChat.signalingNotice}
			</p>
		{/if}
		{#if showRestartTurboHint}
			<p role="status" class="rounded-sm border border-brand-400/35 bg-brand-500/15 px-3.5 py-2 text-xs text-brand-300">
				{uiText("socialUi.restartTurboHint")}
			</p>
		{/if}

		{#if allStreams.length > 0}
			<div class="space-y-3">
				{#if hasMultipleStreams}
					<div class="flex flex-wrap items-center justify-between gap-3 rounded-sm border border-fg/10 bg-bg-subtle/45 px-3.5 py-2.5">
						<div class="flex items-center gap-2">
							<span class="inline-flex items-center gap-1 rounded-xs bg-danger/20 px-2 py-0.5 text-[10px] font-bold uppercase tracking-wider text-danger">
								<Radio class="h-3 w-3" />
								{uiText("socialUi.activeStreamsCount", { count: allStreams.length })}
							</span>
							<span class="text-xs text-fg-muted">{uiText("socialUi.multiStreamHint")}</span>
						</div>

						<div class="inline-flex items-center gap-1 rounded-xs border border-fg/10 bg-bg/60 p-0.5">
							<button
								type="button"
								onclick={() => (multiViewMode = "grid")}
								class="inline-flex cursor-pointer items-center gap-1.5 rounded-xs px-2.5 py-1 text-[11px] font-semibold transition-colors {multiViewMode === 'grid'
									? 'bg-brand-500 text-brand-foreground'
									: 'text-fg-muted hover:text-fg'}"
							>
								<LayoutGrid class="h-3 w-3" />
								{uiText("socialUi.sideBySide")}
							</button>
							<button
								type="button"
								onclick={() => (multiViewMode = "focus")}
								class="inline-flex cursor-pointer items-center gap-1.5 rounded-xs px-2.5 py-1 text-[11px] font-semibold transition-colors {multiViewMode === 'focus'
									? 'bg-brand-500 text-brand-foreground'
									: 'text-fg-muted hover:text-fg'}"
							>
								<Maximize2 class="h-3 w-3" />
								{uiText("socialUi.singleFocus")}
							</button>
						</div>
					</div>
				{/if}

				{#if hasMultipleStreams && multiViewMode === "grid"}
					<div class="grid grid-cols-1 gap-4 lg:grid-cols-2">
						{#each allStreams as item (item.id)}
							<div class="flex flex-col overflow-hidden rounded-md border border-fg/10 bg-bg-overlay shadow-soft">
								<div class="flex flex-wrap items-center justify-between gap-2 border-b border-fg/[0.08] bg-bg-subtle/65 px-3.5 py-2.5">
									<div class="flex min-w-0 items-center gap-2">
										<span class="inline-flex shrink-0 items-center gap-1 rounded-xs bg-danger/20 px-2 py-0.5 text-[10px] font-bold uppercase tracking-wider text-danger">
											<Radio class="h-2.5 w-2.5" />
											{uiText("socialUi.liveBadge")}
										</span>
										<span class="truncate text-xs font-semibold text-fg">{item.title}</span>
										{#if item.isLocal && voiceChat.activeStreamStats}
											<span class="shrink-0 rounded-xs border border-fg/10 bg-bg/70 px-1.5 py-0.5 font-mono text-[10px] text-brand-300">
												{voiceChat.activeStreamStats.height}p · {voiceChat.activeStreamStats.fps} FPS
											</span>
											{#if voiceChat.localScreenAudioMode !== "none"}
												<span class="shrink-0 inline-flex items-center gap-1 rounded-xs border border-success/35 bg-success/15 px-1.5 py-0.5 text-[10px] font-semibold text-success">
													<Volume2 class="h-2.5 w-2.5" />
													{voiceChat.localScreenAudioMode === "app" ? "App" : "Som"}
												</span>
											{/if}
										{:else if !item.isLocal}
											{@const rStats = voiceChat.remoteStreamStats[item.id]}
											{#if rStats && rStats.height > 0}
												<span class="shrink-0 rounded-xs border border-fg/10 bg-bg/70 px-1.5 py-0.5 font-mono text-[10px] text-brand-300">
													{rStats.height}p · {rStats.fps} FPS
												</span>
											{/if}
										{/if}
									</div>

									<div class="flex shrink-0 items-center gap-1.5">
										{#if !item.isLocal && voiceChat.remoteScreenHasAudio[item.id]}
											{@const sMuted = Boolean(voiceChat.screenAudioMuted[item.id])}
											{@const sVol = voiceChat.screenAudioVolumes[item.id] ?? 100}
											<div class="inline-flex h-7 items-center gap-1.5 rounded-xs border border-fg/10 bg-bg/65 px-2">
												<button
													type="button"
													onclick={() => voiceChat.toggleScreenAudioMute(item.id)}
													class="cursor-pointer text-fg-muted hover:text-fg"
													title={sMuted ? "Ativar som da transmissão" : "Silenciar transmissão"}
												>
													{#if sMuted || sVol === 0}
														<VolumeX class="h-3 w-3 text-danger" />
													{:else}
														<Volume2 class="h-3 w-3 text-success" />
													{/if}
												</button>
												<input
													type="range"
													min="0"
													max="200"
													value={sMuted ? 0 : sVol}
													oninput={(e) => voiceChat.setScreenAudioVolume(item.id, Number(e.currentTarget.value))}
													aria-label="Volume do áudio da transmissão"
													class="h-1 w-14 cursor-pointer accent-[rgb(var(--brand-500))]"
												/>
											</div>
										{/if}
										{#if item.isLocal}
											<button
												type="button"
												onclick={() => (showLocalPreview = !showLocalPreview)}
												class="inline-flex h-7 cursor-pointer items-center gap-1 rounded-xs border border-fg/10 bg-bg/60 px-2 text-[10px] font-semibold text-fg-muted hover:text-fg"
											>
												{#if showLocalPreview}
													<EyeOff class="h-3 w-3" />
													{uiText("socialUi.hide")}
												{:else}
													<Eye class="h-3 w-3" />
													{uiText("socialUi.preview")}
												{/if}
											</button>
										{/if}
										<button
											type="button"
											onclick={() => {
												voiceChat.activeScreenPeerId = item.id;
												multiViewMode = "focus";
											}}
											class="inline-flex h-7 cursor-pointer items-center gap-1 rounded-xs border border-fg/10 bg-bg/60 px-2.5 text-[10px] font-semibold text-fg-muted transition-colors hover:border-brand-400/45 hover:text-fg"
										>
											<Maximize2 class="h-3 w-3" />
											{uiText("socialUi.expand")}
										</button>
									</div>
								</div>

								{#if !item.isLocal || showLocalPreview}
									{@const frameUrl = item.isLocal ? voiceChat.localScreenFrameUrl : voiceChat.remoteScreenFrameUrls[item.id]}
									<div class="relative aspect-video w-full bg-bg-overlay">
										{#if frameUrl}
											<img
												src={frameUrl}
												alt={item.title}
												ondblclick={(e) => requestElementFullscreen(e.currentTarget)}
												class="h-full w-full object-contain"
											/>
										{:else}
											<video
												use:attachStream={item.stream}
												autoplay
												playsinline
												muted
												ondblclick={(e) => requestElementFullscreen(e.currentTarget)}
												class="h-full w-full object-contain"
											></video>
										{/if}
									</div>
								{:else}
									<div class="flex aspect-video w-full flex-col items-center justify-center gap-2.5 bg-bg-subtle/25 p-4 text-center">
										<p class="max-w-xs text-xs text-fg-muted">
											{uiText("socialUi.localPreviewPausedShort")}
										</p>
										<div class="flex flex-wrap items-center justify-center gap-2">
											<button
												type="button"
												onclick={() => (showLocalPreview = true)}
												class="inline-flex h-7 cursor-pointer items-center gap-1 rounded-xs border border-brand-400/35 bg-brand-500/15 px-2.5 text-[11px] font-semibold text-brand-300 hover:bg-brand-500/20"
											>
												<Eye class="h-3 w-3" />
												{uiText("socialUi.showPreview")}
											</button>
											<button
												type="button"
												onclick={() => (showStreamConfig = true)}
												class="inline-flex h-7 cursor-pointer items-center gap-1 rounded-xs border border-fg/10 bg-bg/60 px-2.5 text-[11px] font-semibold text-fg-muted hover:text-fg"
											>
												<Settings2 class="h-3 w-3" />
												{uiText("socialUi.options")}
											</button>
										</div>
									</div>
								{/if}
							</div>
						{/each}
					</div>
				{:else if focusedEntry}
					<div class="overflow-hidden rounded-xl border border-fg/12 bg-bg-overlay shadow-card">
						<div class="flex flex-wrap items-center justify-between gap-2.5 border-b border-fg/[0.08] bg-bg-frame/75 px-4 py-2.5">
							<div class="flex flex-wrap items-center gap-2">
								<span class="inline-flex items-center gap-1.5 rounded-full border border-danger/35 bg-danger/15 px-2.5 py-0.5 text-[10px] font-bold tracking-wide text-danger">
									<span class="h-1.5 w-1.5 rounded-full bg-danger"></span>
									{uiText("socialUi.liveBadge")}
								</span>
								<span class="text-xs font-semibold text-fg">{focusedEntry.title}</span>
								{#if focusedEntry.isLocal && voiceChat.activeStreamStats}
									{@const fpsVal = voiceChat.activeStreamStats.fps}
									{@const fpsOk = fpsVal >= Math.min(55, Math.round(voiceChat.screenSettings.fps * 0.75))}
									<span class="rounded-md border px-2 py-0.5 font-mono text-[11px] font-semibold tabular-nums {fpsOk
										? 'border-success/35 bg-success/12 text-success'
										: 'border-brand-400/35 bg-brand-500/15 text-brand-300'}">
										{voiceChat.activeStreamStats.height > 0 ? `${voiceChat.activeStreamStats.height}p` : voiceChat.screenSettings.resolution}
										· {fpsVal} FPS
									</span>
									{#if voiceChat.activeStreamStats.engine === "hyprland-toplevel"}
										<span class="rounded-md border border-brand-400/35 bg-brand-500/15 px-2 py-0.5 text-[10px] font-semibold text-brand-300" title="Captura direta da janela pelo compositor Hyprland (funciona mesmo em segundo plano)">
											Janela isolada
										</span>
									{/if}
									{#if voiceChat.localScreenAudioMode !== "none"}
										<span class="inline-flex items-center gap-1 rounded-md border border-success/35 bg-success/15 px-2 py-0.5 text-[10px] font-semibold text-success">
											<Volume2 class="h-3 w-3" />
											{voiceChat.localScreenAudioMode === "app" ? "Áudio do app" : "Áudio do sistema"}
										</span>
									{/if}
								{:else if !focusedEntry.isLocal}
									{@const rStats = voiceChat.remoteStreamStats[focusedEntry.id]}
									{#if rStats && rStats.height > 0}
										<span class="rounded-md border border-fg/12 bg-bg/70 px-2 py-0.5 font-mono text-[11px] font-semibold tabular-nums text-brand-300">
											{rStats.height}p · {rStats.fps} FPS
										</span>
									{/if}
								{/if}
							</div>

							<div class="flex flex-wrap items-center gap-2">
								{#if !focusedEntry.isLocal && voiceChat.remoteScreenHasAudio[focusedEntry.id]}
									{@const sMuted = Boolean(voiceChat.screenAudioMuted[focusedEntry.id])}
									{@const sVol = voiceChat.screenAudioVolumes[focusedEntry.id] ?? 100}
									<div class="inline-flex h-7 items-center gap-1.5 rounded-xs border border-fg/10 bg-bg/65 px-2.5">
										<button
											type="button"
											onclick={() => voiceChat.toggleScreenAudioMute(focusedEntry.id)}
											class="cursor-pointer text-fg-muted transition-colors hover:text-fg"
											title={sMuted ? "Ativar som da transmissão" : "Silenciar transmissão"}
										>
											{#if sMuted || sVol === 0}
												<VolumeX class="h-3.5 w-3.5 text-danger" />
											{:else}
												<Volume2 class="h-3.5 w-3.5 text-success" />
											{/if}
										</button>
										<input
											type="range"
											min="0"
											max="200"
											value={sMuted ? 0 : sVol}
											oninput={(e) => voiceChat.setScreenAudioVolume(focusedEntry.id, Number(e.currentTarget.value))}
											aria-label="Volume do áudio da transmissão"
											class="h-1 w-16 cursor-pointer accent-[rgb(var(--brand-500))]"
										/>
										<span class="w-7 text-right font-mono text-[10px] tabular-nums text-fg-muted">{sMuted ? 0 : sVol}%</span>
									</div>
								{/if}
								{#if focusedEntry.isLocal}
									<button
										type="button"
										onclick={() => (showStreamConfig = true)}
										class="inline-flex h-7 cursor-pointer items-center gap-1 rounded-xs border border-fg/10 bg-bg/60 px-2.5 text-[11px] font-semibold text-fg-muted transition-colors hover:border-brand-400/45 hover:text-fg"
									>
										<Settings2 class="h-3 w-3 text-brand-300" />
										{uiText("socialUi.changeWindowQuality")}
									</button>
									<button
										type="button"
										onclick={() => (showLocalPreview = !showLocalPreview)}
										class="inline-flex h-7 cursor-pointer items-center gap-1 rounded-xs border border-fg/10 bg-bg/60 px-2.5 text-[11px] font-semibold text-fg-muted transition-colors hover:text-fg"
									>
										{#if showLocalPreview}
											<EyeOff class="h-3 w-3" />
											{uiText("socialUi.hidePreview")}
										{:else}
											<Eye class="h-3 w-3" />
											{uiText("socialUi.showPreview")}
										{/if}
									</button>
								{/if}

								{#if !focusedEntry.isLocal || showLocalPreview}
									<button
										type="button"
										onclick={() => (theaterMode = !theaterMode)}
										class="grid h-7 w-7 cursor-pointer place-items-center rounded-xs border border-fg/10 bg-bg/60 text-fg-muted transition-colors hover:text-fg"
										title={theaterMode ? uiText("socialUi.compactMode") : uiText("socialUi.expandView")}
										aria-label={theaterMode ? uiText("socialUi.compactMode") : uiText("socialUi.expandView")}
									>
										{#if theaterMode}
											<Minimize2 class="h-3.5 w-3.5" />
										{:else}
											<Maximize2 class="h-3.5 w-3.5" />
										{/if}
									</button>
									<button
										type="button"
										onclick={() => requestElementFullscreen(focusedVideoEl)}
										class="inline-flex h-7 cursor-pointer items-center gap-1 rounded-xs border border-fg/10 bg-bg/60 px-2.5 text-[10px] font-semibold text-fg-muted transition-colors hover:text-fg"
									>
										{uiText("socialUi.fullscreen")}
									</button>
								{/if}
							</div>
						</div>

						{#if !focusedEntry.isLocal || showLocalPreview}
							{@const focusedFrameUrl = focusedEntry.isLocal ? voiceChat.localScreenFrameUrl : voiceChat.remoteScreenFrameUrls[focusedEntry.id]}
							<div class="relative w-full bg-bg-overlay {theaterMode ? 'aspect-video max-h-[70dvh]' : 'aspect-video max-h-[440px]'}">
								{#if focusedFrameUrl}
									<img
										src={focusedFrameUrl}
										alt={focusedEntry.title}
										class="h-full w-full object-contain"
									/>
								{:else}
									<video
										bind:this={focusedVideoEl}
										use:attachStream={focusedEntry.stream}
										autoplay
										playsinline
										muted
										class="h-full w-full object-contain"
									></video>
								{/if}
							</div>
						{:else}
							<div class="flex flex-wrap items-center justify-between gap-3 bg-bg-subtle/30 px-4 py-3 text-xs text-fg-muted">
								<span>
									{uiText("socialUi.localPreviewPausedLong")}
								</span>
								<div class="flex items-center gap-2.5">
									<button
										type="button"
										onclick={() => (showLocalPreview = true)}
										class="cursor-pointer font-semibold text-brand-300 hover:underline"
									>
										{uiText("socialUi.showPreview")}
									</button>
									<span>·</span>
									<button
										type="button"
										onclick={() => voiceChat.stopScreenShare()}
										class="cursor-pointer font-semibold text-danger hover:underline"
									>
										{uiText("socialUi.endStream")}
									</button>
								</div>
							</div>
						{/if}
					</div>

					{#if hasMultipleStreams}
						<div class="flex flex-wrap items-center gap-2.5 pt-0.5">
							{#each allStreams as item (item.id)}
								{@const selected = focusedEntry.id === item.id}
								<button
									type="button"
									onclick={() => (voiceChat.activeScreenPeerId = item.id)}
									class="inline-flex h-8 cursor-pointer items-center gap-2 rounded-sm border px-3 text-xs font-semibold transition-colors {selected
										? 'border-brand-400 bg-brand-500/20 text-brand-300'
										: 'border-fg/10 bg-bg-subtle/60 text-fg-muted hover:border-fg/25 hover:text-fg'}"
								>
									<span class="h-2 w-2 rounded-full {selected ? 'bg-danger' : 'bg-fg-subtle'}"></span>
									<span>{item.isLocal ? uiText("socialUi.myStream") : item.username}</span>
								</button>
							{/each}
						</div>
					{/if}
				{/if}
			</div>
		{/if}

		{#if showAudioConfig}
			<div
				class="space-y-3.5 rounded-xl border border-fg/14 bg-bg-elevated/95 p-4"
				role="region"
				aria-label={uiText("socialUi.voiceMicQuality")}
			>
				<div class="flex items-center justify-between gap-2">
					<div class="flex items-center gap-2">
						<h4 class="text-xs font-bold text-fg">{uiText("socialUi.voiceMicQuality")}</h4>
						{#if voiceChat.audioSettings.inputMode === "push_to_talk"}
							<span class="rounded-md border border-brand-400/35 bg-brand-500/15 px-1.5 py-0.5 font-mono text-[10px] font-semibold text-brand-300">
								PTT: {formatPttKey(voiceChat.audioSettings.pttKey)}
							</span>
						{/if}
					</div>
					<button
						type="button"
						onclick={() => {
							recordingPttKey = false;
							voiceChat.stopMicTest();
							showAudioConfig = false;
						}}
						class="grid h-7 w-7 cursor-pointer place-items-center rounded-lg text-fg-muted hover:bg-fg/10 hover:text-fg"
						aria-label={uiText("socialUi.closeAudioSettings")}
					>
						<X class="h-3.5 w-3.5" />
					</button>
				</div>

				<div class="grid gap-3 sm:grid-cols-2">
					<label class="space-y-1">
						<span class="block text-[10px] font-bold uppercase tracking-wider text-fg-muted">{uiText("socialUi.microphone")}</span>
						<select
							value={voiceChat.audioSettings.deviceId}
							onchange={(e) => void voiceChat.updateAudioSettings({ deviceId: e.currentTarget.value })}
							class="h-9 w-full rounded-lg border border-fg/15 bg-bg-subtle px-2.5 text-xs text-fg outline-none focus:border-brand-400"
						>
							<option value="">{uiText("socialUi.systemDefault")}</option>
							{#each voiceChat.audioDevices as dev (dev.deviceId)}
								<option value={dev.deviceId}>{dev.label}</option>
							{/each}
						</select>
					</label>

					<label class="space-y-1">
						<span class="block text-[10px] font-bold uppercase tracking-wider text-fg-muted">Saída de áudio</span>
						<select
							value={voiceChat.audioSettings.outputDeviceId}
							onchange={(e) => void voiceChat.updateAudioSettings({ outputDeviceId: e.currentTarget.value })}
							class="h-9 w-full rounded-lg border border-fg/15 bg-bg-subtle px-2.5 text-xs text-fg outline-none focus:border-brand-400"
						>
							<option value="">{uiText("socialUi.systemDefault")}</option>
							{#each voiceChat.outputDevices as dev (dev.deviceId)}
								<option value={dev.deviceId}>{dev.label}</option>
							{/each}
						</select>
					</label>

					<!-- Live Mic Test + dB Sensitivity Meter -->
					<div class="space-y-2 rounded-lg border border-fg/[0.08] bg-fg/[0.03] p-3 sm:col-span-2">
						<div class="flex flex-wrap items-center justify-between gap-2">
							<div>
								<span class="block text-[11px] font-semibold text-fg">Teste de microfone & sensibilidade</span>
								<span class="text-[10.5px] text-fg-muted">Ouça sua voz ao vivo e ajuste o corte de ruído</span>
							</div>
							<button
								type="button"
								onclick={() => void voiceChat.toggleMicTest()}
								class="inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-lg border px-3 text-[11.5px] font-semibold transition-colors {voiceChat.micTestActive
									? 'border-danger/45 bg-danger/15 text-danger hover:bg-danger/20'
									: 'border-brand-400/45 bg-brand-500/15 text-brand-300 hover:bg-brand-500/25'}"
							>
								<Mic class="h-3.5 w-3.5" />
								{voiceChat.micTestActive ? "Parar teste" : "Testar microfone"}
							</button>
						</div>

						<!-- Live meter bar with threshold marker -->
						<div class="relative h-2.5 w-full overflow-hidden rounded-full bg-fg/10">
							<div
								class="h-full rounded-full transition-[width] duration-75 {voiceChat.localAudioLevel >= voiceChat.audioSettings.inputSensitivity ? 'bg-success' : 'bg-fg-subtle/60'}"
								style:width={`${Math.min(100, Math.max(0, voiceChat.localAudioLevel))}%`}
							></div>
							{#if voiceChat.audioSettings.inputMode === "voice_activity"}
								<div
									class="pointer-events-none absolute top-0 bottom-0 w-0.5 bg-warning shadow-[0_0_6px_rgb(var(--warning))]"
									style:left={`${voiceChat.audioSettings.inputSensitivity}%`}
								></div>
							{/if}
						</div>

						{#if voiceChat.audioSettings.inputMode === "voice_activity"}
							<div class="flex items-center gap-2.5 pt-0.5">
								<span class="text-[10.5px] font-medium text-fg-muted">Sensibilidade</span>
								<input
									type="range"
									min="0"
									max="80"
									value={voiceChat.audioSettings.inputSensitivity}
									oninput={(e) => void voiceChat.updateAudioSettings({ inputSensitivity: Number(e.currentTarget.value) })}
									class="h-1 flex-1 cursor-pointer accent-[rgb(var(--brand-500))]"
								/>
								<span class="w-8 text-right font-mono text-[10px] tabular-nums text-fg-muted">{voiceChat.audioSettings.inputSensitivity}%</span>
							</div>
						{/if}
					</div>

					<!-- Input Mode (Voice Activity vs Push-to-Talk) -->
					<div class="space-y-1.5">
						<span class="block text-[10px] font-bold uppercase tracking-wider text-fg-muted">Modo de entrada</span>
						<div class="grid grid-cols-2 gap-1.5">
							<button
								type="button"
								onclick={() => void voiceChat.updateAudioSettings({ inputMode: "voice_activity" })}
								class="h-9 cursor-pointer rounded-lg border text-xs font-semibold transition-colors {voiceChat.audioSettings.inputMode === 'voice_activity'
									? 'border-brand-400 bg-brand-500/20 text-brand-300'
									: 'border-fg/10 bg-bg-subtle/60 text-fg-muted hover:text-fg'}"
							>
								Detecção de voz
							</button>
							<button
								type="button"
								onclick={() => void voiceChat.updateAudioSettings({ inputMode: "push_to_talk" })}
								class="h-9 cursor-pointer rounded-lg border text-xs font-semibold transition-colors {voiceChat.audioSettings.inputMode === 'push_to_talk'
									? 'border-brand-400 bg-brand-500/20 text-brand-300'
									: 'border-fg/10 bg-bg-subtle/60 text-fg-muted hover:text-fg'}"
							>
								Push-to-Talk
							</button>
						</div>
					</div>

					{#if voiceChat.audioSettings.inputMode === "push_to_talk"}
						<div class="space-y-1.5">
							<span class="block text-[10px] font-bold uppercase tracking-wider text-fg-muted">Tecla Push-to-Talk</span>
							<button
								type="button"
								onclick={() => (recordingPttKey = !recordingPttKey)}
								class="flex h-9 w-full cursor-pointer items-center justify-between rounded-lg border px-3 text-xs font-semibold transition-colors {recordingPttKey
									? 'border-warning/60 bg-warning/15 text-warning'
									: 'border-fg/15 bg-bg-subtle text-fg hover:border-brand-400/50'}"
							>
								<span>{recordingPttKey ? "Pressione qualquer tecla..." : `Segurar ${formatPttKey(voiceChat.audioSettings.pttKey)}`}</span>
								<kbd class="rounded border border-fg/15 bg-fg/[0.06] px-1.5 py-0.5 font-mono text-[10px]">{formatPttKey(voiceChat.audioSettings.pttKey)}</kbd>
							</button>
						</div>
					{:else}
						<div class="space-y-1.5">
							<span class="block text-[10px] font-bold uppercase tracking-wider text-fg-muted">{uiText("socialUi.opusAudioProfile")}</span>
							<div class="grid grid-cols-2 gap-1.5">
								<button
									type="button"
									onclick={() => void voiceChat.updateAudioSettings({ quality: "voice" })}
									class="h-9 cursor-pointer rounded-lg border text-xs font-semibold {voiceChat.audioSettings.quality === 'voice'
										? 'border-brand-400 bg-brand-500/20 text-brand-300'
										: 'border-fg/10 bg-bg-subtle/60 text-fg-muted hover:text-fg'}"
								>
									{uiText("socialUi.voiceHd64k")}
								</button>
								<button
									type="button"
									onclick={() => void voiceChat.updateAudioSettings({ quality: "studio" })}
									class="h-9 cursor-pointer rounded-lg border text-xs font-semibold {voiceChat.audioSettings.quality === 'studio'
										? 'border-brand-400 bg-brand-500/20 text-brand-300'
										: 'border-fg/10 bg-bg-subtle/60 text-fg-muted hover:text-fg'}"
								>
									{uiText("socialUi.studio128k")}
								</button>
							</div>
						</div>
					{/if}
					<div class="space-y-1.5 sm:col-span-2">
						<div class="flex items-center justify-between gap-2">
							<span class="block text-[10px] font-bold uppercase tracking-wider text-fg-muted">{uiText("socialUi.krispTitle")}</span>
							<span class="rounded-full border border-success/30 bg-success/10 px-2 py-0.5 text-[10px] font-semibold text-success">
								{voiceChat.audioSettings.krispMode === "off"
									? uiText("socialUi.off")
									: voiceChat.audioSettings.krispMode === "mild"
										? uiText("socialUi.mild")
										: voiceChat.audioSettings.krispMode === "max"
											? uiText("socialUi.max")
											: uiText("socialUi.krispActive")}
							</span>
						</div>
						<div class="grid grid-cols-4 gap-1.5">
							{#each [
								{ id: "off", label: uiText("socialUi.off") },
								{ id: "mild", label: uiText("socialUi.mild") },
								{ id: "krisp", label: "Krisp" },
								{ id: "max", label: uiText("socialUi.max") }
							] as opt (opt.id)}
								<button
									type="button"
									onclick={() => void voiceChat.updateAudioSettings({ krispMode: opt.id as "off" | "mild" | "krisp" | "max" })}
									class="h-9 cursor-pointer rounded-xs border text-xs font-semibold transition-colors {voiceChat.audioSettings.krispMode === opt.id
										? 'border-success/55 bg-success/15 text-success'
										: 'border-fg/10 bg-bg-subtle/60 text-fg-muted hover:text-fg'}"
								>
									{opt.label}
								</button>
							{/each}
						</div>
						<p class="text-[11px] text-fg-muted">{uiText("socialUi.krispDesc")}</p>
					</div>
				</div>

				<div class="flex flex-wrap items-center gap-4 pt-1 text-xs text-fg">
					<label class="inline-flex cursor-pointer items-center gap-2">
						<input
							type="checkbox"
							checked={voiceChat.audioSettings.noiseSuppression}
							onchange={(e) => void voiceChat.updateAudioSettings({ noiseSuppression: e.currentTarget.checked })}
							class="h-3.5 w-3.5 accent-[rgb(var(--brand-500))]"
						/>
						<span>{uiText("socialUi.noiseSuppression")}</span>
					</label>
					<label class="inline-flex cursor-pointer items-center gap-2">
						<input
							type="checkbox"
							checked={voiceChat.audioSettings.echoCancellation}
							onchange={(e) => void voiceChat.updateAudioSettings({ echoCancellation: e.currentTarget.checked })}
							class="h-3.5 w-3.5 accent-[rgb(var(--brand-500))]"
						/>
						<span>{uiText("socialUi.echoCancellation")}</span>
					</label>
					<label class="inline-flex cursor-pointer items-center gap-2">
						<input
							type="checkbox"
							checked={voiceChat.audioSettings.autoGainControl}
							onchange={(e) => void voiceChat.updateAudioSettings({ autoGainControl: e.currentTarget.checked })}
							class="h-3.5 w-3.5 accent-[rgb(var(--brand-500))]"
						/>
						<span>{uiText("socialUi.autoGainControl")}</span>
					</label>
				</div>
			</div>
		{/if}

		{#if !embedded}
		<div class="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-5">
			<div class="relative flex flex-col items-center gap-2 overflow-hidden rounded-sm border p-3 text-center transition-colors {voiceChat.localSpeaking ? 'border-success/60' : 'border-fg/10'}">
				{#if selfBanner}
					<img src={selfBanner} alt="" aria-hidden="true" class="pointer-events-none absolute inset-0 h-full w-full object-cover" />
				{/if}
				<Character3DAvatar
					username={selfUsername}
					skinUrl={selfSkinUrl}
					avatarUrl={selfAvatarUrl}
					cape={activeSkinStore.current.capeType ?? "none"}
					customCapeUrl={activeSkinStore.current.customCapeUrl ?? ""}
					slim={selfSlim}
					liveMini={true}
					interactiveMini={false}
					speaking={voiceChat.localSpeaking}
					status="online"
					headSizeClass="h-12 w-12"
					miniSizeClass="h-16 w-11"
					class="relative z-10"
				/>
				<div class="relative z-10 min-w-0 w-full">
					<p class="truncate text-xs font-semibold text-fg">{selfName}</p>
					<p class="mt-0.5 text-[10px] {voiceChat.muted ? 'text-danger' : voiceChat.localSpeaking ? 'text-success' : 'text-fg-muted'}">
						{voiceChat.deafened ? uiText("socialUi.audioOff") : voiceChat.muted ? uiText("socialUi.muted") : voiceChat.localSpeaking ? uiText("socialUi.speaking") : voiceChat.isHost ? uiText("socialUi.youLeader") : uiText("socialUi.youInRoom")}
					</p>
				</div>
				<div class="relative z-10 h-1 w-full overflow-hidden rounded-xs bg-fg/10">
					<div
						class="h-full w-full origin-left rounded-xs bg-success transition-transform duration-75"
						style:transform={`scaleX(${(voiceChat.muted ? 0 : voiceChat.localAudioLevel) / 100})`}
					></div>
				</div>
			</div>

			{#each voiceChat.participants as peer (peer.id)}
				{@const banner = peerBanner(peer.id)}
				<div class="relative flex flex-col items-center gap-2 overflow-hidden rounded-sm border p-3 text-center transition-colors {peer.speaking ? 'border-success/60' : 'border-fg/10'}">
					{#if banner}
						<img src={banner} alt="" aria-hidden="true" class="pointer-events-none absolute inset-0 h-full w-full object-cover" />
					{/if}
					<button
						type="button"
						onclick={() => publicProfile.show({ id: peer.id, username: peer.username, avatarUrl: peer.avatarUrl })}
						class="relative z-10 flex w-full cursor-pointer flex-col items-center gap-2 rounded-xs focus-visible:ring-2 focus-visible:ring-brand-400"
						aria-label={uiText("socialUi.viewProfileOf", { name: peer.displayName || peer.username })}
					>
						<Character3DAvatar
							username={peer.username}
							avatarUrl={peer.avatarUrl}
							liveMini={true}
							interactiveMini={false}
							speaking={peer.speaking}
							status={peer.status === "connected" ? "online" : "pending"}
							headSizeClass="h-12 w-12"
							miniSizeClass="h-16 w-11"
						/>
						<div class="min-w-0 w-full">
							<div class="flex items-center justify-center gap-1">
								<p class="truncate text-xs font-semibold text-fg">{peer.displayName || peer.username}</p>
								{#if peer.pingMs !== null}
									<span class="inline-flex items-center gap-0.5 font-mono text-[9px] {peer.pingMs < 90 ? 'text-success' : peer.pingMs < 180 ? 'text-warning' : 'text-danger'}">
										<Signal class="h-2.5 w-2.5" />{peer.pingMs}ms
									</span>
								{/if}
							</div>
							<p class="mt-0.5 text-[10px] {peer.speaking ? 'text-success' : peer.status === 'calling' ? 'text-warning' : 'text-fg-muted'}">
								{peer.screenSharing
									? uiText("socialUi.sharingScreen")
									: peer.speaking
										? uiText("socialUi.speaking")
										: peer.status === "calling"
											? uiText("socialUi.calling")
											: peer.status === "connecting"
												? uiText("socialUi.connecting")
												: uiText("socialUi.connectedPeer")}
							</p>
						</div>
					</button>
					{#if peer.status === "connected"}
						<div class="relative z-10 flex w-full items-center gap-1.5 pt-0.5">
							<Volume2 class="h-3 w-3 shrink-0 text-fg-subtle" />
							<input
								type="range"
								min="0"
								max="200"
								value={peer.volume}
								aria-label={uiText("socialUi.volumeOf", { name: peer.username })}
								oninput={(e) => voiceChat.setParticipantVolume(peer.id, Number(e.currentTarget.value))}
								class="h-1 w-full cursor-pointer accent-[rgb(var(--brand-500))]"
							/>
							<span class="w-7 shrink-0 text-right font-mono text-[9px] tabular-nums text-fg-subtle">{peer.volume}%</span>
						</div>
					{/if}
				</div>
			{/each}

			<button
				type="button"
				onclick={() => {
					if (availableFriends.length > 0) showInvitePicker = !showInvitePicker;
					else onRequestInvite?.();
				}}
				class="flex min-h-[124px] cursor-pointer flex-col items-center justify-center gap-2 rounded-sm border border-dashed border-fg/15 bg-bg/30 p-3 text-fg-muted transition-colors hover:border-brand-400/50 hover:text-fg"
			>
				<UserPlus class="h-5 w-5" />
				<span class="text-[11px] font-semibold">{uiText("socialUi.callFriend")}</span>
			</button>
		</div>
		{/if}

		{#if showInvitePicker && availableFriends.length > 0}
			<div class="space-y-2 rounded-sm border border-fg/10 bg-bg/60 p-3">
				<div class="flex items-center justify-between">
					<span class="text-[11px] font-semibold text-fg-muted">{uiText("socialUi.pickFriendForCall")}</span>
					<button
						type="button"
						onclick={() => (showInvitePicker = false)}
						class="cursor-pointer text-fg-subtle hover:text-fg"
					>
						<X class="h-3.5 w-3.5" />
					</button>
				</div>
				<div class="flex flex-wrap gap-2">
					{#each availableFriends as friend (friend.id)}
						<button
							type="button"
							onclick={() => {
								void voiceChat.inviteFriend(friend);
								showInvitePicker = false;
							}}
							class="inline-flex cursor-pointer items-center gap-2 rounded-xs border border-fg/10 bg-bg-subtle/70 px-2.5 py-1.5 text-xs font-medium text-fg transition-colors hover:border-brand-400/50 hover:bg-brand-500/10"
						>
							<span class="h-2 w-2 rounded-full {friend.status === 'offline' ? 'bg-fg-subtle' : 'bg-success'}"></span>
							{friend.username}
						</button>
					{/each}
				</div>
			</div>
		{/if}

		<div class="flex flex-wrap items-center justify-between gap-2.5 border-t border-fg/[0.08] pt-3">
			<div class="flex flex-wrap items-center gap-2">
				<button
					type="button"
					onclick={() => voiceChat.toggleMute()}
					class="inline-flex h-9 cursor-pointer items-center gap-2 rounded-sm border px-3.5 text-xs font-semibold transition-colors {voiceChat.muted
						? 'border-danger/40 bg-danger/15 text-danger'
						: 'border-fg/10 bg-bg-subtle/75 text-fg hover:border-fg/25'}"
				>
					{#if voiceChat.muted}
						<MicOff class="h-3.5 w-3.5" />
						{uiText("socialUi.muted")}
					{:else}
						<Mic class="h-3.5 w-3.5 text-success" />
						{uiText("socialUi.microphone")}
					{/if}
				</button>

				<button
					type="button"
					onclick={() => voiceChat.toggleDeafen()}
					class="inline-flex h-9 cursor-pointer items-center gap-2 rounded-sm border px-3.5 text-xs font-semibold transition-colors {voiceChat.deafened
						? 'border-danger/40 bg-danger/15 text-danger'
						: 'border-fg/10 bg-bg-subtle/75 text-fg hover:border-fg/25'}"
				>
					{#if voiceChat.deafened}
						<HeadphoneOff class="h-3.5 w-3.5" />
						{uiText("socialUi.audioOff")}
					{:else}
						<Headphones class="h-3.5 w-3.5 text-fg-muted" />
						{uiText("socialUi.audio")}
					{/if}
				</button>

				<div class="inline-flex items-stretch">
					<button
						type="button"
						onclick={() => {
							if (voiceChat.screenSharing) voiceChat.stopScreenShare();
							else showStreamConfig = true;
						}}
						class="inline-flex h-9 cursor-pointer items-center gap-2 rounded-l-sm border px-3.5 text-xs font-semibold transition-colors {voiceChat.screenSharing
							? 'border-brand-400/60 bg-brand-500/20 text-brand-300'
							: 'border-fg/10 bg-bg-subtle/75 text-fg hover:border-brand-400/40'}"
					>
						{#if voiceChat.screenSharing}
							<MonitorOff class="h-3.5 w-3.5" />
							{uiText("socialUi.stopScreen")}
						{:else}
							<MonitorUp class="h-3.5 w-3.5 text-brand-400" />
							{uiText("socialUi.shareScreen")}
						{/if}
					</button>
					<button
						type="button"
						onclick={() => (showStreamConfig = true)}
						aria-expanded={showStreamConfig}
						title={uiText("socialUi.chooseScreenAndQuality")}
						class="inline-flex h-9 cursor-pointer items-center gap-1 rounded-r-sm border border-l-0 px-2.5 font-mono text-[10px] font-bold transition-colors {showStreamConfig
							? 'border-brand-400/60 bg-brand-500/20 text-brand-300'
							: 'border-fg/10 bg-bg-subtle/60 text-fg-muted hover:text-fg'}"
					>
						{voiceChat.screenSettings.resolution === "source" ? uiText("socialUi.screenNative") : voiceChat.screenSettings.resolution} · {voiceChat.screenSettings.fps}fps
					</button>
				</div>

				<button
					type="button"
					onclick={() =>
						void voiceChat.updateAudioSettings({
							krispMode: voiceChat.audioSettings.krispMode === "off" ? "krisp" : "off"
						})
					}
					aria-pressed={voiceChat.audioSettings.krispMode !== "off"}
					class="inline-flex h-9 cursor-pointer items-center gap-1.5 rounded-sm border px-3 text-xs font-semibold transition-colors {voiceChat.audioSettings.krispMode !== 'off'
						? 'border-success/50 bg-success/15 text-success hover:bg-success/20'
						: 'border-fg/10 bg-bg-subtle/70 text-fg-muted hover:text-fg'}"
					title={uiText("socialUi.krispTooltip")}
				>
					<span class="h-2 w-2 rounded-full {voiceChat.audioSettings.krispMode !== 'off' ? 'bg-success' : 'bg-fg-subtle'}"></span>
					{voiceChat.audioSettings.krispMode !== "off" ? "Krisp ON" : "Krisp OFF"}
				</button>

				<button
					type="button"
					onclick={() => (showAudioConfig = !showAudioConfig)}
					aria-expanded={showAudioConfig}
					class="inline-flex h-9 cursor-pointer items-center gap-1.5 rounded-sm border px-3 text-xs font-semibold transition-colors {showAudioConfig
						? 'border-brand-400/60 bg-brand-500/20 text-brand-300'
						: 'border-fg/10 bg-bg-subtle/70 text-fg-muted hover:text-fg'}"
					title={uiText("socialUi.audioAndMicQuality")}
				>
					<SlidersHorizontal class="h-3.5 w-3.5" />
					{uiText("socialUi.hdAudio")}
				</button>
			</div>

			<button
				type="button"
				onclick={() => void voiceChat.leaveCall()}
				class="inline-flex h-9 cursor-pointer items-center gap-2 rounded-sm border border-danger/30 bg-danger/15 px-3.5 text-xs font-semibold text-danger transition-colors hover:bg-danger/25"
			>
				<PhoneOff class="h-3.5 w-3.5" />
				{uiText("socialUi.disconnect")}
			</button>
		</div>
	</div>
</section>
