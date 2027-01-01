import {
	socialVoiceInvite,
	socialVoiceLeave,
	socialVoicePoll,
	socialVoiceSignal,
	socialVoiceIce,
	socialVoiceRelay,
	socialStreamTicket,
	socialPublicProfile,
	type VoiceSignalEvent
} from "$lib/api/social";
import { friendsState } from "$lib/stores/friends.svelte";
import { account } from "$lib/stores/account.svelte";
import { getMediaServerPort, getMediaServerToken, hideSharingIndicator, listCaptureSources, type CaptureSource } from "$lib/api/screenCapture";
import { audioOutputDevices, setAudioOutputDevice } from "$lib/api/audio";
import { createKrispPipeline, type NoiseSuppressorHandle } from "$lib/utils/noiseSuppressor";
import {
	effectiveNativeCapture,
	RelayScreenPacer,
	resolveScreenSenderBitrate,
	screenDegradationPreference,
	screenJpegQuality
} from "$lib/utils/screenShareQuality";
import {
	advanceRemoteAudioSink,
	isRelaySinkLive,
	httpRelayCoveredByP2p,
	initialRemoteAudioSinkMachine,
	resolveRemoteAudioSink,
	shouldRelayVoiceAudio,
	type RemoteAudioSinkMachine
} from "$lib/utils/voicePlayback";
import {
	MAX_VOICE_PARTICIPANTS,
	RESOLUTION_MAP,
	detectScreenPreset,
	type AudioSettings,
	type IncomingVoiceInvite,
	type ScreenQualityPreset,
	type ScreenShareSettings,
	type VoiceParticipant
} from "./voiceChatModel";
export { MAX_VOICE_PARTICIPANTS, detectScreenPreset };
export type {
	AudioQualityPreset,
	AudioSettings,
	IncomingVoiceInvite,
	NoiseSuppressionMode,
	ScreenBitratePreset,
	ScreenContentHint,
	ScreenFps,
	ScreenQualityPreset,
	ScreenResolution,
	ScreenShareSettings,
	VoiceInputMode,
	VoiceParticipant
} from "./voiceChatModel";

const DEFAULT_ICE_SERVERS: RTCIceServer[] = [
	{ urls: "stun:stun.l.google.com:19302" },
	{ urls: "stun:stun1.l.google.com:19302" },
	{ urls: "stun:stun2.l.google.com:19302" },
	{ urls: "stun:stun3.l.google.com:19302" },
	{ urls: "stun:stun4.l.google.com:19302" },
	{ urls: "stun:stun.cloudflare.com:3478" },
	{ urls: "stun:global.stun.twilio.com:3478" }
];

const UNSAFE_PEER_IDS = new Set(["__proto__", "constructor", "prototype"]);
function isSafePeerId(peerId: unknown): peerId is string {
	return typeof peerId === "string" && peerId.length > 0 && peerId.length <= 128 && !UNSAFE_PEER_IDS.has(peerId);
}
function isLinuxWebKitEnv(): boolean {
	return (
		typeof navigator !== "undefined" &&
		/linux/i.test(navigator.userAgent || "") &&
		!/chrome|chromium|edg/i.test(navigator.userAgent || "")
	);
}

let activeIceServers: RTCIceServer[] = DEFAULT_ICE_SERVERS;
let iceLoadedAt = 0;

async function refreshIceServers() {
	if (Date.now() - iceLoadedAt < 25 * 60 * 1000 && activeIceServers.length > 0) return;
	const accountId = friendsState.accountId;
	if (!accountId) return;
	try {
		const fetched = await Promise.race([
			socialVoiceIce(accountId),
			new Promise<RTCIceServer[]>((_, reject) => setTimeout(() => reject(new Error("ice timeout")), 4000))
		]);
		if (Array.isArray(fetched) && fetched.length > 0) {
			activeIceServers = fetched;
			iceLoadedAt = Date.now();
		}
	} catch {}
}

function resolveMaxBitrate(settings: ScreenShareSettings, peerCount: number): number {
	return resolveScreenSenderBitrate(settings, peerCount);
}

let active = $state(false);
let panelOpen = $state(false);
let isRoomHost = $state(false);
let screenPickerRequested = $state(false);
let roomId = $state("");
let muted = $state(false);
let deafened = $state(false);
let localSpeaking = $state(false);
let localAudioLevel = $state(0);
let screenSharing = $state(false);
let localScreenStream = $state<MediaStream | null>(null);
let localScreenFrameUrl = $state<string | null>(null);
let remoteScreenStreams = $state<Record<string, MediaStream>>({});
let remoteScreenFrameUrls = $state<Record<string, string>>({});
let activeScreenPeerId = $state<string | null>(null);
let participants = $state<VoiceParticipant[]>([]);
let incomingInvite = $state<IncomingVoiceInvite | null>(null);
let micError = $state("");
let micPermissionDenied = $state(false);
let screenError = $state("");
let signalingNotice = $state("");
let remoteSignalingAvailable = $state(true);
let audioDevices = $state<Array<{ deviceId: string; label: string }>>([]);
let outputDevices = $state<Array<{ deviceId: string; label: string }>>([]);
let outputDeviceError = $state("");
let outputDeviceStatus = $state("");
let lastNativeOutputRouteAttemptAt = 0;
let micTestActive = $state(false);
let pttPressed = $state(false);
let micTestSource: MediaStreamAudioSourceNode | null = null;
let micTestGain: GainNode | null = null;
let pttBound = false;
let activeStreamStats = $state<{ width: number; height: number; fps: number; sourceName?: string; turbo?: boolean; engine?: string } | null>(null);
let remoteStreamStats = $state<Record<string, { width: number; height: number; fps: number }>>({});
let localScreenAudioMode = $state<"none" | "app" | "desktop" | "system">("none");
let remoteScreenHasAudio = $state<Record<string, boolean>>({});
let screenAudioVolumes = $state<Record<string, number>>({});
let screenAudioMuted = $state<Record<string, boolean>>({});
let captureSources = $state<CaptureSource[]>([]);
let selectedSourceId = $state("");
let loadingSources = $state(false);
let nativeScreenActive = $state(false);
let nativeCaptureToken = 0;
let nativeCanvas: HTMLCanvasElement | null = null;
let nativeCaptureTimer: ReturnType<typeof setTimeout> | undefined;

function targetCaptureDims(source?: CaptureSource): { w: number; h: number } {
	if (screenSettings.resolution === "source") {
		const w = Math.min(2560, Math.max(640, source?.width || 1920));
		const h = Math.min(1440, Math.max(360, source?.height || 1080));
		return { w, h };
	}
	const dims = RESOLUTION_MAP[screenSettings.resolution];
	return { w: dims.width, h: dims.height };
}

function jpegQualityForBitrate(): number {
	return screenJpegQuality(screenSettings);
}

let screenSettings = $state<ScreenShareSettings>({
	fps: 60,
	resolution: "720p",
	bitrate: "auto",
	contentHint: "motion",
	includeAudio: true
});

const AUDIO_PREFS_KEY = "luxmc_voice_audio_prefs_v1";

function loadAudioPrefs(): Partial<AudioSettings> {
	if (typeof localStorage === "undefined") return {};
	try {
		const raw = localStorage.getItem(AUDIO_PREFS_KEY);
		if (!raw) return {};
		return JSON.parse(raw) as Partial<AudioSettings>;
	} catch {
		return {};
	}
}

function saveAudioPrefs(next: AudioSettings) {
	try {
		localStorage.setItem(
			AUDIO_PREFS_KEY,
			JSON.stringify({
				deviceId: next.deviceId,
				outputDeviceId: next.outputDeviceId,
				quality: next.quality,
				krispMode: next.krispMode,
			echoCancellation: next.echoCancellation,
			noiseSuppression: next.noiseSuppression,
			autoGainControl: next.autoGainControl,
				inputMode: next.inputMode,
				inputSensitivity: next.inputSensitivity,
				pttKey: next.pttKey
			})
		);
	} catch {}
}

const savedAudioPrefs = loadAudioPrefs();

let audioSettings = $state<AudioSettings>({
	deviceId: savedAudioPrefs.deviceId ?? "",
	outputDeviceId: savedAudioPrefs.outputDeviceId ?? "",
	quality: savedAudioPrefs.quality ?? "studio",
	echoCancellation: savedAudioPrefs.echoCancellation ?? true,
	noiseSuppression: savedAudioPrefs.noiseSuppression ?? true,
	autoGainControl: savedAudioPrefs.autoGainControl ?? true,
	krispMode: savedAudioPrefs.krispMode ?? "off",
	inputMode: savedAudioPrefs.inputMode === "push_to_talk" ? "push_to_talk" : "voice_activity",
	inputSensitivity: typeof savedAudioPrefs.inputSensitivity === "number" ? Math.max(0, Math.min(100, savedAudioPrefs.inputSensitivity)) : 16,
	pttKey: savedAudioPrefs.pttKey || "KeyV"
});

let rawMicStream: MediaStream | null = null;
let krispHandle: NoiseSuppressorHandle | null = null;
let localAudioStream: MediaStream | null = null;
let audioContext: AudioContext | null = null;
let playbackAudioContext: AudioContext | null = null;
const PEER_VOLUMES_KEY = "luxmc_voice_peer_volumes_v1";

function loadSavedPeerVolumes(): Record<string, number> {
	if (typeof localStorage === "undefined") return {};
	try {
		const raw = localStorage.getItem(PEER_VOLUMES_KEY);
		if (!raw) return {};
		const parsed = JSON.parse(raw) as Record<string, unknown>;
		const out: Record<string, number> = {};
		for (const [k, v] of Object.entries(parsed)) {
			if (typeof v === "number" && Number.isFinite(v)) {
				out[k] = Math.max(0, Math.min(200, Math.round(v)));
			}
		}
		return out;
	} catch {
		return {};
	}
}

const savedPeerVolumes: Record<string, number> = loadSavedPeerVolumes();

function persistPeerVolume(peerId: string, volume: number) {
	savedPeerVolumes[peerId] = volume;
	try {
		localStorage.setItem(PEER_VOLUMES_KEY, JSON.stringify(savedPeerVolumes));
	} catch {}
}

const relayPeerGainNodes = new Map<string, GainNode>();
const peerReceivingP2PAudio = new Set<string>();
const peerLastInboundAudioBytes = new Map<string, number>();
let nativeStreamReturnsJpeg = false;
let meterTimer: ReturnType<typeof setInterval> | undefined;
let localPreviewVisible = $state(false);
let pollTimer: ReturnType<typeof setTimeout> | undefined;
let statsTimer: ReturnType<typeof setInterval> | undefined;
let pollingRunning = false;
let pollFailures = 0;

const peerConnections = new Map<string, RTCPeerConnection>();
const makingOfferPeers = new Set<string>();
const pendingNegotiationPeers = new Set<string>();
const pendingIceCandidates = new Map<string, RTCIceCandidateInit[]>();
const holdingOutgoingIce = new Set<string>();
const pendingOutgoingIce = new Map<string, RTCIceCandidateInit[]>();
const peerSendQueues = new Map<string, Promise<void>>();
const peerIceRestarts = new Map<string, number>();
const peerWatchdogs = new Map<string, ReturnType<typeof setTimeout>>();
let audioUnlockBound = false;

const RELAY_SAMPLE_RATE = 24000;
const LEGACY_RELAY_SAMPLE_RATE = 16000;
const peerRelayAudioRates = new Map<string, number>();
const peerReceivingP2PVideo = new Set<string>();
const peerLastInboundVideoFrames = new Map<string, number>();
const peerSendingP2PVideo = new Set<string>();
const peerLastOutboundVideoFrames = new Map<string, number>();
const peerRelayAudioLastRate = new Map<string, number>();
let lastRelayScreenHeartbeatAt = 0;
let relayPreRoll: Uint8Array | null = null;
let relayWasSpeaking = false;
let lastHttpRelayScreenAt = 0;

function negotiatedRelaySampleRate(): number {
	let rate = RELAY_SAMPLE_RATE;
	const group = new Set<string>([...relayPeers, ...participants.map((p) => p.id)]);
	for (const peerId of group) {
		rate = Math.min(rate, peerRelayAudioRates.get(peerId) ?? LEGACY_RELAY_SAMPLE_RATE);
	}
	return rate;
}

function peerRelaySampleRate(peerId: string): number {
	if (peerRelayAudioRates.get(peerId) !== RELAY_SAMPLE_RATE) return LEGACY_RELAY_SAMPLE_RATE;
	for (const participant of participants) {
		if (participant.id !== peerId && peerRelayAudioRates.get(participant.id) !== RELAY_SAMPLE_RATE) {
			return LEGACY_RELAY_SAMPLE_RATE;
		}
	}
	return RELAY_SAMPLE_RATE;
}

function allParticipantsSendingP2PVideo(): boolean {
	return participants.length > 0 && participants.every((p) => peerSendingP2PVideo.has(p.id) && isPeerP2PConnected(p.id));
}

function hasRelayScreenAudience(): boolean {
	return relayPeers.size > 0 || participants.length > 0;
}
const RELAY_SCREEN_AUDIO_RATE = 24000;
let relaySocket: WebSocket | null = null;
let relayReconnectTimer: ReturnType<typeof setTimeout> | undefined;
let relayProcessor: ScriptProcessorNode | null = null;
let relayMuteGain: GainNode | null = null;
let relayScreenAudioProcessor: ScriptProcessorNode | null = null;
let relayScreenAudioMuteGain: GainNode | null = null;
let nativeScreenAudioAbort: AbortController | null = null;
let nativeVideoStreamAbort: AbortController | null = null;
let screenAudioCaptureCtx: AudioContext | null = null;
let screenAudioCaptureDest: MediaStreamAudioDestinationNode | null = null;
let relayScreenTimer: ReturnType<typeof setInterval> | undefined;
let relayScreenVideo: HTMLVideoElement | null = null;
let relayScreenCanvas: HTMLCanvasElement | null = null;
const relayPeers = new Set<string>();
const relayScreenPacer = new RelayScreenPacer();
const relayFrameDecodeInFlight = new Set<string>();
const peersNeedingRelay = new Set<string>();
const relayPlaybackCursor = new Map<string, number>();
const relayScreenAudioCursor = new Map<string, number>();
const relayScreenAudioGainNodes = new Map<string, GainNode>();
const peerReceivingRelayScreenAudio = new Set<string>();
const peerReceivingRelayVoiceAudio = new Set<string>();
const remoteScreenAudioElements = new Map<string, HTMLAudioElement>();
const relaySpeakingTimers = new Map<string, ReturnType<typeof setTimeout>>();
const relayRemoteCanvases = new Map<string, { canvas: HTMLCanvasElement; ctx: CanvasRenderingContext2D; stream: MediaStream }>();
let httpRelayActive = false;
let httpRelayTimer: ReturnType<typeof setTimeout> | undefined;
let httpRelaySeq = 0;
let httpRelayInFlight = false;
let httpRelayAudioChunks: Uint8Array[] = [];
let httpRelayScreenAudioChunks: Int16Array[] = [];
let httpRelayPendingScreen: string | null = null;
let httpRelayPendingScreenStop = false;
let httpRelayFailures = 0;
let relayLastSpeechAt = 0;

const pendingUrlRevokes = new Map<string, ReturnType<typeof setTimeout>>();
const FRAME_URL_REVOKE_DELAY_MS = 900;

function scheduleUrlRevoke(url: string | null) {
	if (!url || !url.startsWith("blob:")) return;
	const existing = pendingUrlRevokes.get(url);
	if (existing) clearTimeout(existing);
	pendingUrlRevokes.set(
		url,
		setTimeout(() => {
			pendingUrlRevokes.delete(url);
			try { URL.revokeObjectURL(url); } catch {}
		}, FRAME_URL_REVOKE_DELAY_MS)
	);
}

function revokeUrlNow(url: string) {
	if (!url || !url.startsWith("blob:")) return;
	const existing = pendingUrlRevokes.get(url);
	if (existing) {
		clearTimeout(existing);
		pendingUrlRevokes.delete(url);
	}
	try { URL.revokeObjectURL(url); } catch {}
}

function setLocalScreenFrame(blob: Blob) {
	const nextUrl = URL.createObjectURL(blob);
	const prev = localScreenFrameUrl;
	localScreenFrameUrl = nextUrl;
	scheduleUrlRevoke(prev);
}

function setLocalScreenDirectUrl(url: string) {
	const prev = localScreenFrameUrl;
	if (prev === url) return;
	localScreenFrameUrl = url;
	scheduleUrlRevoke(prev);
}

function clearLocalScreenFrame() {
	if (localScreenFrameUrl) {
		revokeUrlNow(localScreenFrameUrl);
		localScreenFrameUrl = null;
	}
}

function setRemoteScreenFrame(peerId: string, blob: Blob) {
	if (!isSafePeerId(peerId)) return;
	const nextUrl = URL.createObjectURL(blob);
	const prev = remoteScreenFrameUrls[peerId];
	remoteScreenFrameUrls = { ...remoteScreenFrameUrls, [peerId]: nextUrl };
	scheduleUrlRevoke(prev);
}

function clearRemoteScreenFrame(peerId: string) {
	if (!isSafePeerId(peerId)) return;
	const prev = remoteScreenFrameUrls[peerId];
	if (prev) {
		revokeUrlNow(prev);
		const next = { ...remoteScreenFrameUrls };
		delete next[peerId];
		remoteScreenFrameUrls = next;
	}
}

function clearAllRemoteScreenFrames() {
	for (const url of Object.values(remoteScreenFrameUrls)) revokeUrlNow(url);
	remoteScreenFrameUrls = {};
}

function bytesToBase64(bytes: Uint8Array): string {
	let binary = "";
	const step = 0x8000;
	for (let i = 0; i < bytes.length; i += step) {
		binary += String.fromCharCode(...bytes.subarray(i, i + step));
	}
	return btoa(binary);
}

function base64ToBytes(b64: string): Uint8Array {
	const binary = atob(b64);
	const out = new Uint8Array(binary.length);
	for (let i = 0; i < binary.length; i++) out[i] = binary.charCodeAt(i);
	return out;
}

function isPeerP2PConnected(peerId: string): boolean {
	const pc = peerConnections.get(peerId);
	if (!pc) return false;
	return (
		pc.connectionState === "connected" ||
		pc.iceConnectionState === "connected" ||
		pc.iceConnectionState === "completed"
	);
}

function hasAnyRelayOnlyPeer(): boolean {
	for (const pid of relayPeers) {
		if (!isPeerP2PConnected(pid)) return true;
	}
	return false;
}

function hasAnyP2pConnectedPeer(): boolean {
	for (const pid of peerConnections.keys()) {
		if (isPeerP2PConnected(pid)) return true;
	}
	return false;
}

function tryRelayScreenJpeg(jpegBytes: Uint8Array): boolean {
	if (!hasRelayScreenAudience()) return false;
	const wsOpen = relaySocket?.readyState === WebSocket.OPEN;
	if (!wsOpen && !httpRelayActive) return false;
	const now = performance.now();
	if (allParticipantsSendingP2PVideo() && now - lastRelayScreenHeartbeatAt < 500) return false;
	if (!relayScreenPacer.shouldSend(now, jpegBytes.byteLength, wsOpen ? relaySocket!.bufferedAmount : 0)) {
		return false;
	}
	if (wsOpen) {
		const frame = new Uint8Array(1 + jpegBytes.byteLength);
		frame[0] = 2;
		frame.set(jpegBytes, 1);
		try {
			relaySocket!.send(frame);
		} catch {
			return false;
		}
	} else {
		if (now - lastHttpRelayScreenAt < 150) return false;
		lastHttpRelayScreenAt = now;
		httpRelayPendingScreen = bytesToBase64(jpegBytes);
	}
	relayScreenPacer.noteSent(now, jpegBytes.byteLength);
	lastRelayScreenHeartbeatAt = now;
	return true;
}

// Mirror lightweight speech PCM over the persistent WebSocket relay whenever open;
// when falling back to HTTP polling (proxies that block WS), ONLY relay for peers that are not P2P-connected
// so we never flood Cloudflare Workers / portal HTTP rate limits.
function hasPeerNeedingRelay(): boolean {
	for (const pid of peersNeedingRelay) {
		if (participants.some((p) => p.id === pid)) return true;
	}
	return false;
}

function notePeerRelayNeed(peerId: string, payload: Record<string, unknown> | undefined) {
	if (!peerId || peerId === selfId() || !payload) return;
	if (payload.needsRelayAudio === true) {
		peersNeedingRelay.add(peerId);
	} else if (payload.needsRelayAudio === false) {
		peersNeedingRelay.delete(peerId);
	}
	const announcedRate = payload.relayAudioRate;
	if (announcedRate === 24000 || announcedRate === 16000) {
		peerRelayAudioRates.set(peerId, announcedRate);
	}
}

function hasAnyRelayAudioPeer(): boolean {
	return shouldRelayVoiceAudio({
		selfLinuxWebKit: isLinuxWebKitEnv(),
		wsOpen: Boolean(relaySocket && relaySocket.readyState === WebSocket.OPEN),
		relayPeerCount: relayPeers.size,
		hasRelayOnlyPeer: hasAnyRelayOnlyPeer(),
		hasPeerNeedingRelay: hasPeerNeedingRelay()
	});
}

function downsampleToInt16(input: Float32Array, fromRate: number, toRate: number): Int16Array {
	const ratio = fromRate / toRate;
	const newLen = Math.max(1, Math.round(input.length / ratio));
	const out = new Int16Array(newLen);
	const cutoff = Math.min(1, toRate / fromRate);
	const taps = 16;
	for (let i = 0; i < newLen; i++) {
		const center = i * ratio;
		let sum = 0;
		let weightSum = 0;
		const startIdx = Math.max(0, Math.ceil(center - taps));
		const endIdx = Math.min(input.length - 1, Math.floor(center + taps));
		for (let j = startIdx; j <= endIdx; j++) {
			const x = (j - center) * cutoff;
			const sinc = x === 0 ? 1 : Math.sin(Math.PI * x) / (Math.PI * x);
			const window = 0.5 + 0.5 * Math.cos((Math.PI * (j - center)) / taps);
			const weight = sinc * window;
			sum += input[j] * weight;
			weightSum += weight;
		}
		const sample = weightSum !== 0 ? sum / weightSum : 0;
		const clamped = Math.max(-1, Math.min(1, sample));
		out[i] = clamped < 0 ? clamped * 0x8000 : clamped * 0x7fff;
	}
	return out;
}

function startRelayAudioCapture() {
	const captureStream = localAudioStream || rawMicStream;
	if (relayProcessor || !captureStream) return;
	const ctx = ensureAudioContext();
	if (!ctx) return;
	try {
		const src = ctx.createMediaStreamSource(captureStream);
		const processor = ctx.createScriptProcessor(2048, 1, 1);
		const silentGain = ctx.createGain();
		silentGain.gain.value = 0;
		processor.onaudioprocess = (ev) => {
			const wsOpen = Boolean(relaySocket && relaySocket.readyState === WebSocket.OPEN);
			const pttBlocked = audioSettings.inputMode === "push_to_talk" && !pttPressed;
			if (
				!active ||
				muted ||
				deafened ||
				pttBlocked ||
				(!wsOpen && !httpRelayActive) ||
				!hasAnyRelayAudioPeer() ||
				(wsOpen && relaySocket!.bufferedAmount > 98304)
			) {
				return;
			}
			const input = ev.inputBuffer.getChannelData(0);
			let peak = 0;
			for (let i = 0; i < input.length; i += 4) {
				const v = Math.abs(input[i]);
				if (v > peak) peak = v;
			}
			const nowMs = performance.now();
			const sensitivityGate =
				audioSettings.inputMode === "push_to_talk"
					? 0.0005
					: Math.max(0.0008, (audioSettings.inputSensitivity / 100) * 0.045);
			const speaking = peak >= sensitivityGate;
			if (speaking) {
				relayLastSpeechAt = nowMs;
			} else if (nowMs - relayLastSpeechAt > 700) {
				const pcmSilent = downsampleToInt16(input, ctx.sampleRate, negotiatedRelaySampleRate());
				relayPreRoll = new Uint8Array(pcmSilent.buffer, pcmSilent.byteOffset, pcmSilent.byteLength).slice();
				relayWasSpeaking = false;
				return;
			}
			const pcm = downsampleToInt16(input, ctx.sampleRate, negotiatedRelaySampleRate());
			const payload = new Uint8Array(pcm.buffer, pcm.byteOffset, pcm.byteLength);
			const sendPayload = (bytes: Uint8Array) => {
				if (wsOpen && relaySocket) {
					const frame = new Uint8Array(1 + bytes.byteLength);
					frame[0] = 1;
					frame.set(bytes, 1);
					try {
						relaySocket.send(frame);
					} catch {}
				} else if (httpRelayActive) {
					const copy = new Uint8Array(bytes.byteLength);
					copy.set(bytes);
					httpRelayAudioChunks.push(copy);
					if (httpRelayAudioChunks.length > 24) httpRelayAudioChunks.shift();
				}
			};
			if (speaking && !relayWasSpeaking && relayPreRoll) {
				sendPayload(relayPreRoll);
			}
			relayPreRoll = null;
			relayWasSpeaking = speaking;
			sendPayload(payload);
		};
		src.connect(processor);
		processor.connect(silentGain);
		silentGain.connect(ctx.destination);
		relayProcessor = processor;
		relayMuteGain = silentGain;
	} catch {}
}

function stopRelayAudioCapture() {
	if (relayProcessor) {
		try { relayProcessor.disconnect(); } catch {}
		relayProcessor.onaudioprocess = null;
		relayProcessor = null;
	}
	if (relayMuteGain) {
		try { relayMuteGain.disconnect(); } catch {}
		relayMuteGain = null;
	}
}

function sendRelayScreenAudioStereo24k(stereo24k: Int16Array) {
	if (!active || !screenSharing || !hasAnyRelayAudioPeer()) return;
	const wsOpen = Boolean(relaySocket && relaySocket.readyState === WebSocket.OPEN);
	if (wsOpen && relaySocket) {
		if (relaySocket.bufferedAmount > 131072) return;
		const frame = new Uint8Array(1 + stereo24k.byteLength);
		frame[0] = 3;
		frame.set(new Uint8Array(stereo24k.buffer, stereo24k.byteOffset, stereo24k.byteLength), 1);
		try {
			relaySocket.send(frame);
		} catch {}
	} else if (httpRelayActive) {
		// Downmix 24kHz stereo -> 16kHz mono for HTTP relay fallback so screen audio is still audible
		const frames24 = Math.floor(stereo24k.length / 2);
		const outLen = Math.max(1, Math.round((frames24 * negotiatedRelaySampleRate()) / RELAY_SCREEN_AUDIO_RATE));
		const mono = new Int16Array(outLen);
		const ratio = frames24 / outLen;
		for (let i = 0; i < outLen; i++) {
			const idx = Math.min(frames24 - 1, Math.floor(i * ratio)) * 2;
			mono[i] = Math.round((stereo24k[idx] + stereo24k[idx + 1]) * 0.5);
		}
		httpRelayScreenAudioChunks.push(mono);
		if (httpRelayScreenAudioChunks.length > 24) httpRelayScreenAudioChunks.shift();
	}
}

function startRelayScreenAudioMirror(stream: MediaStream) {
	stopRelayScreenAudioMirror();
	const audioTrack = stream.getAudioTracks()[0];
	if (!audioTrack) return;
	const ctx = ensureAudioContext();
	if (!ctx) return;
	try {
		const audioOnlyStream = new MediaStream([audioTrack]);
		const src = ctx.createMediaStreamSource(audioOnlyStream);
		const processor = ctx.createScriptProcessor(2048, 2, 2);
		const silentGain = ctx.createGain();
		silentGain.gain.value = 0;
		processor.onaudioprocess = (ev) => {
			if (!active || !screenSharing || !hasAnyRelayAudioPeer()) return;
			const ch0 = ev.inputBuffer.getChannelData(0);
			const ch1 = ev.inputBuffer.numberOfChannels > 1 ? ev.inputBuffer.getChannelData(1) : ch0;
			let peak = 0;
			for (let i = 0; i < ch0.length; i += 8) {
				const v = Math.max(Math.abs(ch0[i]), Math.abs(ch1[i]));
				if (v > peak) peak = v;
			}
			if (peak < 0.0005) return;
			const ratio = ctx.sampleRate / RELAY_SCREEN_AUDIO_RATE;
			const outFrames = Math.max(1, Math.round(ch0.length / ratio));
			const stereo = new Int16Array(outFrames * 2);
			for (let i = 0; i < outFrames; i++) {
				const start = Math.floor(i * ratio);
				const end = Math.min(ch0.length, Math.max(start + 1, Math.floor((i + 1) * ratio)));
				let sumL = 0;
				let sumR = 0;
				let cnt = 0;
				for (let j = start; j < end; j++) {
					sumL += ch0[j];
					sumR += ch1[j];
					cnt++;
				}
				const l = Math.max(-1, Math.min(1, cnt > 0 ? sumL / cnt : 0));
				const r = Math.max(-1, Math.min(1, cnt > 0 ? sumR / cnt : 0));
				stereo[i * 2] = l < 0 ? Math.round(l * 0x8000) : Math.round(l * 0x7fff);
				stereo[i * 2 + 1] = r < 0 ? Math.round(r * 0x8000) : Math.round(r * 0x7fff);
			}
			sendRelayScreenAudioStereo24k(stereo);
		};
		src.connect(processor);
		processor.connect(silentGain);
		silentGain.connect(ctx.destination);
		relayScreenAudioProcessor = processor;
		relayScreenAudioMuteGain = silentGain;
	} catch {}
}

function stopRelayScreenAudioMirror() {
	if (relayScreenAudioProcessor) {
		try { relayScreenAudioProcessor.disconnect(); } catch {}
		relayScreenAudioProcessor.onaudioprocess = null;
		relayScreenAudioProcessor = null;
	}
	if (relayScreenAudioMuteGain) {
		try { relayScreenAudioMuteGain.disconnect(); } catch {}
		relayScreenAudioMuteGain = null;
	}
}

function stopNativeScreenAudioCapture() {
	if (nativeScreenAudioAbort) {
		try { nativeScreenAudioAbort.abort(); } catch {}
		nativeScreenAudioAbort = null;
	}
	if (screenAudioCaptureDest) {
		try {
			for (const t of screenAudioCaptureDest.stream.getTracks()) t.stop();
		} catch {}
		screenAudioCaptureDest = null;
	}
	if (screenAudioCaptureCtx) {
		const c = screenAudioCaptureCtx;
		screenAudioCaptureCtx = null;
		void c.close().catch(() => {});
	}
	httpRelayScreenAudioChunks = [];
	localScreenAudioMode = "none";
}

async function startNativeScreenAudioCapture(
	mediaPort: number,
	mediaToken: string,
	sourceId: string,
	token: number
): Promise<MediaStreamTrack | null> {
	stopNativeScreenAudioCapture();
	if (!screenSettings.includeAudio) return null;
	const abort = new AbortController();
	nativeScreenAudioAbort = abort;
	const tokenQuery = mediaToken ? `&token=${encodeURIComponent(mediaToken)}` : "";
	try {
		const res = await fetch(
			`http://127.0.0.1:${mediaPort}/screen-audio?id=${encodeURIComponent(sourceId)}${tokenQuery}`,
			{ cache: "no-store", signal: abort.signal }
		);
		if (!res.ok || !res.body || token !== nativeCaptureToken) {
			abort.abort();
			return null;
		}
		const rate = Number(res.headers.get("x-audio-rate") || "48000") || 48000;
		const channels = Number(res.headers.get("x-audio-channels") || "2") || 2;
		const modeHdr = (res.headers.get("x-audio-mode") || "desktop").toLowerCase();
		localScreenAudioMode = modeHdr === "app" ? "app" : "desktop";

		const Ctx = window.AudioContext || (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
		if (!Ctx) {
			abort.abort();
			return null;
		}
		const capCtx = new Ctx({ sampleRate: rate, latencyHint: "interactive" });
		screenAudioCaptureCtx = capCtx;
		if (capCtx.state === "suspended") void capCtx.resume().catch(() => {});
		const dest = capCtx.createMediaStreamDestination();
		screenAudioCaptureDest = dest;
		const track = dest.stream.getAudioTracks()[0] ?? null;

		const reader = res.body.getReader();
		const frameBytes = channels * 2;
		let leftover: Uint8Array<ArrayBuffer> = new Uint8Array(0);
		let playCursor = 0;

		void (async () => {
			try {
				while (token === nativeCaptureToken && !abort.signal.aborted) {
					const { value, done } = await reader.read();
					if (done || !value || token !== nativeCaptureToken) break;
					let chunk: Uint8Array<ArrayBuffer>;
					if (leftover.byteLength > 0) {
						chunk = new Uint8Array(leftover.byteLength + value.byteLength);
						chunk.set(leftover, 0);
						chunk.set(value, leftover.byteLength);
						leftover = new Uint8Array(0);
					} else {
						chunk = value;
					}
					const usableBytes = Math.floor(chunk.byteLength / frameBytes) * frameBytes;
					if (usableBytes < frameBytes) {
						leftover = chunk;
						continue;
					}
					if (usableBytes < chunk.byteLength) {
						leftover = chunk.slice(usableBytes);
					}
					const numFrames = usableBytes / frameBytes;
					const view = new DataView(chunk.buffer, chunk.byteOffset, usableBytes);

					// 1) Feed low-latency stereo AudioBuffer into WebRTC MediaStreamTrack
					if (capCtx.state !== "closed") {
						if (capCtx.state === "suspended") void capCtx.resume().catch(() => {});
						const audioBuf = capCtx.createBuffer(2, numFrames, rate);
						const outL = audioBuf.getChannelData(0);
						const outR = audioBuf.getChannelData(1);
						let peak = 0;
						for (let i = 0; i < numFrames; i++) {
							const off = i * frameBytes;
							const l = view.getInt16(off, true) / 32768;
							const r = channels >= 2 ? view.getInt16(off + 2, true) / 32768 : l;
							outL[i] = l;
							outR[i] = r;
							const a = Math.max(Math.abs(l), Math.abs(r));
							if (a > peak) peak = a;
						}
						const src = capCtx.createBufferSource();
						src.buffer = audioBuf;
						src.connect(dest);
						src.onended = () => {
							try { src.disconnect(); } catch {}
						};
						const now = capCtx.currentTime;
						if (playCursor < now + 0.004 || playCursor > now + 0.16) {
							playCursor = now + 0.018;
						}
						try {
							src.start(playCursor);
							playCursor += audioBuf.duration;
						} catch {}

						// 2) Mirror crisp 24kHz stereo PCM over WS relay (kind=3) so Linux/Windows/CGNAT peers hear it flawlessly
						if (peak >= 0.0005 && hasAnyRelayAudioPeer()) {
							const ratio = rate / RELAY_SCREEN_AUDIO_RATE;
							const out24 = Math.max(1, Math.floor(numFrames / ratio));
							const stereo24 = new Int16Array(out24 * 2);
							for (let i = 0; i < out24; i++) {
								const s0 = Math.min(numFrames - 1, Math.floor(i * ratio));
								const s1 = Math.min(numFrames - 1, Math.floor((i + 0.5) * ratio));
								const l = Math.max(-1, Math.min(1, (outL[s0] + outL[s1]) * 0.5));
								const r = Math.max(-1, Math.min(1, (outR[s0] + outR[s1]) * 0.5));
								stereo24[i * 2] = l < 0 ? Math.round(l * 0x8000) : Math.round(l * 0x7fff);
								stereo24[i * 2 + 1] = r < 0 ? Math.round(r * 0x8000) : Math.round(r * 0x7fff);
							}
							sendRelayScreenAudioStereo24k(stereo24);
						}
					}
				}
			} catch {} finally {
				try { reader.releaseLock(); } catch {}
			}
		})();

		return track;
	} catch {
		if (nativeScreenAudioAbort === abort) nativeScreenAudioAbort = null;
		return null;
	}
}

function effectiveScreenAudioGain(peerId: string): number {
	if (deafened || screenAudioMuted[peerId]) return 0;
	const vol = screenAudioVolumes[peerId] ?? 100;
	return Math.max(0, Math.min(2, vol / 100));
}

function playRelayScreenAudio(peerId: string, pcmBytes: Uint8Array) {
	if (!isSafePeerId(peerId)) return;
	const linuxWebKit = isLinuxWebKitEnv();
	peerReceivingRelayScreenAudio.add(peerId);
	if (!remoteScreenHasAudio[peerId]) {
		remoteScreenHasAudio = { ...remoteScreenHasAudio, [peerId]: true };
	}
	const hasActiveWebRtcScreenAudio = Array.from(remoteScreenAudioElements.keys()).some(
		(k) => k === peerId || k.startsWith(`${peerId}:`)
	);
	if (deafened) return;
	// On Windows/macOS prefer native WebRTC 192kbps stereo Opus when P2P audio is already active;
	// on Linux WebKitGTK (where WebRTC <audio> is silent on PipeWire) always play crisp stereo WebAudio!
	if (!linuxWebKit && isPeerP2PConnected(peerId) && hasActiveWebRtcScreenAudio && peerReceivingP2PAudio.has(peerId)) {
		return;
	}
	relayScreenLastFrameAt.set(peerId, performance.now());
	if (linuxWebKit) {
		for (const [key, audio] of remoteScreenAudioElements.entries()) {
			if (key === peerId || key.startsWith(`${peerId}:`)) {
				audio.muted = true;
			}
		}
		for (const [key, gNode] of remoteGainNodes.entries()) {
			if ((key === peerId || key.startsWith(`${peerId}:`)) && remoteScreenAudioElements.has(key) && remoteSinkMachines.get(key)?.phase === "element") {
				gNode.gain.value = 0;
			}
		}
	}
	const ctx = ensurePlaybackAudioContext();
	if (!ctx) return;
	if (ctx.state === "suspended") void ctx.resume().catch(() => {});
	const frameCount = Math.floor(pcmBytes.byteLength / 4);
	if (frameCount <= 0) return;
	const view = new DataView(pcmBytes.buffer, pcmBytes.byteOffset, frameCount * 4);
	const targetRate = ctx.sampleRate || 48000;
	const ratio = targetRate / RELAY_SCREEN_AUDIO_RATE;
	const outCount = Math.max(1, Math.round(frameCount * ratio));
	const audioBuffer = ctx.createBuffer(2, outCount, targetRate);
	const chL = audioBuffer.getChannelData(0);
	const chR = audioBuffer.getChannelData(1);
	const invRatio = RELAY_SCREEN_AUDIO_RATE / targetRate;
	for (let i = 0; i < outCount; i++) {
		const srcPos = i * invRatio;
		const idx0 = Math.min(frameCount - 1, Math.floor(srcPos));
		const idx1 = Math.min(frameCount - 1, idx0 + 1);
		const frac = srcPos - idx0;
		const l0 = view.getInt16(idx0 * 4, true) / 32768;
		const r0 = view.getInt16(idx0 * 4 + 2, true) / 32768;
		const l1 = view.getInt16(idx1 * 4, true) / 32768;
		const r1 = view.getInt16(idx1 * 4 + 2, true) / 32768;
		chL[i] = l0 + (l1 - l0) * frac;
		chR[i] = r0 + (r1 - r0) * frac;
	}
	const source = ctx.createBufferSource();
	source.buffer = audioBuffer;
	let gain = relayScreenAudioGainNodes.get(peerId);
	if (!gain || gain.context !== ctx) {
		gain = ctx.createGain();
		gain.connect(ctx.destination);
		relayScreenAudioGainNodes.set(peerId, gain);
	}
	gain.gain.value = effectiveScreenAudioGain(peerId);
	source.connect(gain);
	routeNativeOutputWhenActive();
	source.onended = () => {
		try { source.disconnect(); } catch {}
	};
	const schedulePlay = () => {
		const now = ctx.currentTime;
		const prevEnd = relayScreenAudioCursor.get(peerId) ?? 0;
		const isGap = prevEnd <= now + 0.004 || prevEnd > now + 0.35;
		const startAt = isGap ? now + 0.035 : prevEnd;
		if (isGap && outCount > 64) {
			const fadeLen = Math.min(Math.round(targetRate * 0.003), outCount);
			for (let i = 0; i < fadeLen; i++) {
				const w = i / fadeLen;
				chL[i] *= w;
				chR[i] *= w;
			}
		}
		relayScreenAudioCursor.set(peerId, startAt + audioBuffer.duration);
		try {
			source.start(startAt);
		} catch {}
	};
	if (ctx.state === "running") {
		schedulePlay();
	} else {
		void ctx.resume().then(() => {
			if (ctx.state === "running" && !deafened) schedulePlay();
		}).catch(() => {});
	}
}

function playRelayAudio(peerId: string, pcmBytes: Uint8Array) {
	const linuxWebKit = isLinuxWebKitEnv();
	const p2pSinkProven = [...remoteSinkMachines.entries()].some(
		([key, machine]) => (key === peerId || key.startsWith(`${peerId}:`)) && machine.phase === "webaudio"
	);
	if (deafened || (isPeerP2PConnected(peerId) && peerReceivingP2PAudio.has(peerId) && (!linuxWebKit || p2pSinkProven))) return;
	relayVoiceLastFrameAt.set(peerId, performance.now());
	if (linuxWebKit && !p2pSinkProven) {
		peerReceivingRelayVoiceAudio.add(peerId);
		for (const [key, audio] of remoteAudioElements.entries()) {
			if (key === peerId || key.startsWith(`${peerId}:`)) {
				audio.muted = true;
			}
		}
		for (const [key, gNode] of remoteGainNodes.entries()) {
			if ((key === peerId || key.startsWith(`${peerId}:`)) && remoteAudioElements.has(key) && remoteSinkMachines.get(key)?.phase !== "trial") {
				gNode.gain.value = 0;
			}
		}
	}
	const ctx = ensurePlaybackAudioContext();
	if (!ctx) return;
	if (ctx.state === "suspended") void ctx.resume().catch(() => {});
	const sampleCount = Math.floor(pcmBytes.byteLength / 2);
	if (sampleCount <= 0) return;
	const view = new DataView(pcmBytes.buffer, pcmBytes.byteOffset, sampleCount * 2);
	const sourceRate = peerRelaySampleRate(peerId);
	if (peerRelayAudioLastRate.get(peerId) !== sourceRate) {
		peerRelayAudioLastRate.set(peerId, sourceRate);
		relayPlaybackCursor.delete(peerId);
	}
	const audioBuffer = ctx.createBuffer(1, sampleCount, sourceRate);
	const channel = audioBuffer.getChannelData(0);
	let sumSq = 0;
	for (let i = 0; i < sampleCount; i++) {
		const sample = view.getInt16(i * 2, true) / 32768;
		channel[i] = sample;
		sumSq += sample * sample;
	}
	const outCount = sampleCount;
	const rms = Math.sqrt(sumSq / outCount);
	const source = ctx.createBufferSource();
	source.buffer = audioBuffer;
	let gain = relayPeerGainNodes.get(peerId);
	if (!gain || gain.context !== ctx) {
		gain = ctx.createGain();
		gain.connect(ctx.destination);
		relayPeerGainNodes.set(peerId, gain);
	}
	const peer = participants.find((p) => p.id === peerId);
	const vol = peer?.volume ?? savedPeerVolumes[peerId] ?? 100;
	const inTrial = [...remoteSinkMachines.entries()].some(
		([key, machine]) => (key === peerId || key.startsWith(`${peerId}:`)) && machine.phase === "trial"
	);
	gain.gain.value = deafened ? 0 : Math.min(1.5, vol / 100) * (inTrial ? 0.5 : 1);
	source.connect(gain);
	routeNativeOutputWhenActive();
	source.onended = () => {
		try { source.disconnect(); } catch {}
	};
	const schedulePlay = () => {
		const now = ctx.currentTime;
		const prevEnd = relayPlaybackCursor.get(peerId) ?? 0;
		const isGap = prevEnd <= now + 0.004 || prevEnd > now + 0.22;
		const startAt = isGap ? now + 0.04 : prevEnd;
		if (isGap && outCount > 64) {
			const fadeLen = Math.min(Math.round(sourceRate * 0.003), outCount);
			for (let i = 0; i < fadeLen; i++) {
				channel[i] *= i / fadeLen;
			}
		}
		relayPlaybackCursor.set(peerId, startAt + audioBuffer.duration);
		try {
			source.start(startAt);
		} catch {}
	};
	if (ctx.state === "running") {
		schedulePlay();
	} else {
		void ctx.resume().then(() => {
			if (ctx.state === "running" && !deafened) {
				schedulePlay();
			}
		}).catch(() => {});
	}
	if (rms > 0.012) {
		if (peer && !peer.speaking) {
			participants = participants.map((p) => (p.id === peerId ? { ...p, speaking: true } : p));
		}
		const prevTimer = relaySpeakingTimers.get(peerId);
		if (prevTimer) clearTimeout(prevTimer);
		relaySpeakingTimers.set(
			peerId,
			setTimeout(() => {
				relaySpeakingTimers.delete(peerId);
				participants = participants.map((p) => (p.id === peerId ? { ...p, speaking: false } : p));
			}, 320)
		);
	}
}

function handleRelayScreenFrame(peerId: string, jpegBytes: Uint8Array) {
	if (peerReceivingP2PVideo.has(peerId) && remoteScreenStreams[peerId]) {
		clearRemoteScreenFrame(peerId);
		return;
	}
	if (relayFrameDecodeInFlight.has(peerId)) return;
	relayFrameDecodeInFlight.add(peerId);
	const copy = new Uint8Array(jpegBytes.byteLength);
	copy.set(jpegBytes);
	const blob = new Blob([copy], { type: "image/jpeg" });
	setRemoteScreenFrame(peerId, blob);
	if (!remoteScreenStreams[peerId]) {
		const known = participants.find((p) => p.id === peerId);
		if (!activeScreenPeerId || activeScreenPeerId === peerId || !participants.find((p) => p.id === activeScreenPeerId)?.screenSharing) {
			activeScreenPeerId = peerId;
		}
		if (!known?.screenSharing || known.status !== "connected") {
			upsertParticipant({ id: peerId, username: known?.username || "Amigo", screenSharing: true, status: "connected" });
		}
	}
	void createImageBitmap(blob)
		.then((bmp) => {
			if (!active) {
				bmp.close();
				return;
			}
			if (!isSafePeerId(peerId)) { bmp.close(); return; }
			let entry = relayRemoteCanvases.get(peerId);
			if (!entry) {
				const canvas = document.createElement("canvas");
				canvas.width = bmp.width;
				canvas.height = bmp.height;
				const ctx = canvas.getContext("2d", { alpha: false });
				if (!ctx) {
					bmp.close();
					return;
				}
				const stream = canvas.captureStream(60);
				entry = { canvas, ctx, stream };
				relayRemoteCanvases.set(peerId, entry);
				remoteScreenStreams = { ...remoteScreenStreams, [peerId]: stream };
				activeScreenPeerId = peerId;
				const peer = participants.find((p) => p.id === peerId);
				upsertParticipant({ id: peerId, username: peer?.username || "Amigo", screenSharing: true, status: "connected" });
			}
			if (entry.canvas.width !== bmp.width || entry.canvas.height !== bmp.height) {
				entry.canvas.width = bmp.width;
				entry.canvas.height = bmp.height;
			}
			entry.ctx.drawImage(bmp, 0, 0);
			bmp.close();
		})
		.catch(() => {})
		.finally(() => {
			relayFrameDecodeInFlight.delete(peerId);
		});
}

function startRelayScreenPump() {
	stopRelayScreenPump();
	if (!localScreenStream || (nativeScreenActive && nativeStreamReturnsJpeg)) return;
	const video = document.createElement("video");
	video.srcObject = localScreenStream;
	video.muted = true;
	video.playsInline = true;
	void video.play().catch(() => {});
	relayScreenVideo = video;
	const canvas = document.createElement("canvas");
	relayScreenCanvas = canvas;
	let encoding = false;
	const pumpIntervalMs = Math.max(16, Math.round(1000 / Math.min(60, screenSettings.fps)));
	relayScreenTimer = setInterval(() => {
		const wsOpen = Boolean(relaySocket && relaySocket.readyState === WebSocket.OPEN);
		if (
			encoding ||
			!active ||
			!screenSharing ||
			(nativeScreenActive && nativeStreamReturnsJpeg) ||
			(!wsOpen && !httpRelayActive) ||
			!hasRelayScreenAudience() ||
			video.videoWidth === 0
		) {
			return;
		}
		encoding = true;
		const maxW = wsOpen ? 1280 : 1280;
		const maxH = wsOpen ? 720 : 720;
		const scale = Math.min(1, maxW / video.videoWidth, maxH / video.videoHeight);
		const w = Math.max(2, Math.round(video.videoWidth * scale));
		const h = Math.max(2, Math.round(video.videoHeight * scale));
		if (canvas.width !== w || canvas.height !== h) {
			canvas.width = w;
			canvas.height = h;
		}
		const ctx = canvas.getContext("2d", { alpha: false });
		if (!ctx) {
			encoding = false;
			return;
		}
		ctx.drawImage(video, 0, 0, w, h);
		canvas.toBlob(
			(blob) => {
				if (!blob) {
					encoding = false;
					return;
				}
				void blob
					.arrayBuffer()
					.then((buf) => {
						tryRelayScreenJpeg(new Uint8Array(buf));
					})
					.finally(() => {
						encoding = false;
					});
			},
			"image/jpeg",
			jpegQualityForBitrate() / 100
		);
	}, pumpIntervalMs);
}

function stopRelayScreenPump() {
	if (relayScreenTimer) {
		clearInterval(relayScreenTimer);
		relayScreenTimer = undefined;
	}
	if (relayScreenVideo) {
		relayScreenVideo.srcObject = null;
		relayScreenVideo = null;
	}
	relayScreenCanvas = null;
}

function stopHttpVoiceRelay() {
	httpRelayActive = false;
	httpRelayInFlight = false;
	httpRelaySeq = 0;
	httpRelayFailures = 0;
	httpRelayAudioChunks = [];
	httpRelayPendingScreen = null;
	httpRelayPendingScreenStop = false;
	if (httpRelayTimer) {
		clearTimeout(httpRelayTimer);
		httpRelayTimer = undefined;
	}
}

async function httpRelayTick() {
	if (!httpRelayActive || httpRelayInFlight || !active || !roomId || !friendsState.accountId) return;
	// If all room peers are already connected via WebRTC P2P, stay completely silent on HTTP
	// (avoids burning Cloudflare Workers / portal request quotas).
	const p2pCoversAll = httpRelayCoveredByP2p({
		selfLinuxWebKit: isLinuxWebKitEnv(),
		participantCount: participants.length,
		hasRelayOnlyPeer: hasAnyRelayOnlyPeer(),
		hasPeerNeedingRelay: hasPeerNeedingRelay(),
		allParticipantsP2pConnected:
			participants.length > 0 && participants.every((peer) => isPeerP2PConnected(peer.id))
	});
	if (p2pCoversAll && !(screenSharing && httpRelayPendingScreen && !allParticipantsSendingP2PVideo())) {
		httpRelayAudioChunks = [];
		httpRelayScreenAudioChunks = [];
		httpRelayPendingScreen = null;
		httpRelayTimer = setTimeout(() => {
			void httpRelayTick();
		}, 5000);
		return;
	}
	httpRelayInFlight = true;
	try {
		let audioB64: string | undefined;
		if ((httpRelayAudioChunks.length > 0 || httpRelayScreenAudioChunks.length > 0) && hasAnyRelayAudioPeer()) {
			const micTotal = httpRelayAudioChunks.reduce((sum, c) => sum + c.byteLength, 0);
			const scrTotal = httpRelayScreenAudioChunks.reduce((sum, c) => sum + c.byteLength, 0);
			const total = Math.max(micTotal, scrTotal);
			if (total > 0) {
				const micBuf = new Int16Array(Math.floor(total / 2));
				if (micTotal > 0) {
					const rawMic = new Uint8Array(micBuf.buffer, 0, micTotal);
					let offset = 0;
					for (const chunk of httpRelayAudioChunks) {
						rawMic.set(chunk, offset);
						offset += chunk.byteLength;
					}
				}
				if (scrTotal > 0) {
					let sampleOff = 0;
					for (const chunk of httpRelayScreenAudioChunks) {
						for (let i = 0; i < chunk.length && sampleOff < micBuf.length; i++, sampleOff++) {
							const mixed = micBuf[sampleOff] + Math.round(chunk[i] * 0.85);
							micBuf[sampleOff] = Math.max(-32768, Math.min(32767, mixed));
						}
					}
				}
				audioB64 = bytesToBase64(new Uint8Array(micBuf.buffer));
			}
			httpRelayAudioChunks = [];
			httpRelayScreenAudioChunks = [];
		} else {
			httpRelayAudioChunks = [];
			httpRelayScreenAudioChunks = [];
		}
		const screenFrame = httpRelayPendingScreen || undefined;
		httpRelayPendingScreen = null;
		const screenStop = httpRelayPendingScreenStop || undefined;
		httpRelayPendingScreenStop = false;

		const res = await socialVoiceRelay(friendsState.accountId, {
			roomId,
			seq: httpRelaySeq,
			audio: audioB64,
			screen: screenFrame,
			screenStop
		});
		httpRelayFailures = 0;
		httpRelaySeq = res.nextSeq;
		for (const pid of res.peers) {
			if (pid && pid !== selfId()) {
				relayPeers.add(pid);
				const existing = participants.find((p) => p.id === pid);
				if (existing && existing.status !== "connected") {
					upsertParticipant({ id: pid, username: existing.username, status: "connected" });
				}
			}
		}
		if (localAudioStream) startRelayAudioCapture();
		if (screenSharing && localScreenStream && !relayScreenTimer) startRelayScreenPump();
		for (const ev of res.events) {
			if (!ev.from || ev.from === selfId()) continue;
			relayPeers.add(ev.from);
			const existing = participants.find((p) => p.id === ev.from);
			if (existing && existing.status !== "connected") {
				upsertParticipant({ id: ev.from, username: existing.username, status: "connected" });
			}
			if (ev.kind === "audio" && ev.data) {
				playRelayAudio(ev.from, base64ToBytes(ev.data));
			} else if (ev.kind === "screen" && ev.data) {
				handleRelayScreenFrame(ev.from, base64ToBytes(ev.data));
			} else if (ev.kind === "screen_stop") {
				relayRemoteCanvases.delete(ev.from);
				clearRemoteScreenFrame(ev.from);
				if (remoteScreenStreams[ev.from]) {
					const next = { ...remoteScreenStreams };
					delete next[ev.from];
					remoteScreenStreams = next;
					upsertParticipant({ id: ev.from, username: participants.find((p) => p.id === ev.from)?.username || "Amigo", screenSharing: false });
				}
			}
		}
	} catch {
		httpRelayFailures += 1;
		if (httpRelayFailures === 6 && participants.some((p) => p.status === "connecting")) {
			signalingNotice = "Relay de voz indisponível no servidor do portal. Atualize o host com luxmc-sldz-host.zip ou configure Cloudflare TURN.";
		}
	} finally {
		httpRelayInFlight = false;
		if (httpRelayActive && active && roomId) {
			const errBackoff = httpRelayFailures > 0 ? Math.min(15000, 1500 * Math.pow(2, Math.min(httpRelayFailures - 1, 4))) : 0;
			const nextDelay = errBackoff || (httpRelayAudioChunks.length > 0 ? 250 : hasAnyRelayAudioPeer() ? 650 : 2500);
			httpRelayTimer = setTimeout(() => {
				void httpRelayTick();
			}, nextDelay);
		}
	}
}

function startHttpVoiceRelay() {
	if (httpRelayActive || !active || !roomId || !friendsState.accountId) return;
	httpRelayActive = true;
	httpRelaySeq = 0;
	httpRelayFailures = 0;
	startRelayAudioCapture();
	if (screenSharing && localScreenStream) startRelayScreenPump();
	void httpRelayTick();
}

function disconnectVoiceRelay() {
	if (relayReconnectTimer) {
		clearTimeout(relayReconnectTimer);
		relayReconnectTimer = undefined;
	}
	stopHttpVoiceRelay();
	stopRelayAudioCapture();
	stopRelayScreenAudioMirror();
	stopRelayScreenPump();
	if (relaySocket) {
		try { relaySocket.close(); } catch {}
		relaySocket = null;
	}
	relayPeers.clear();
	peersNeedingRelay.clear();
	relayPlaybackCursor.clear();
	relayScreenAudioCursor.clear();
	peerReceivingRelayScreenAudio.clear();
	peerReceivingRelayVoiceAudio.clear();
	relayScreenLastFrameAt.clear();
	relayVoiceLastFrameAt.clear();
	for (const key of [...remoteSinkProbes.keys()]) clearRemoteSinkProbes(key);
	remoteSinkMachines.clear();
	for (const g of relayPeerGainNodes.values()) {
		try { g.disconnect(); } catch {}
	}
	relayPeerGainNodes.clear();
	for (const g of relayScreenAudioGainNodes.values()) {
		try { g.disconnect(); } catch {}
	}
	relayScreenAudioGainNodes.clear();
	for (const timer of relaySpeakingTimers.values()) clearTimeout(timer);
	relaySpeakingTimers.clear();
	relayRemoteCanvases.clear();
}

async function connectVoiceRelay() {
	if (!active || !roomId || !friendsState.accountId) return;
	if (relaySocket && (relaySocket.readyState === WebSocket.OPEN || relaySocket.readyState === WebSocket.CONNECTING)) {
		return;
	}
	try {
		const streamUrl = await socialStreamTicket(friendsState.accountId);
		if (!streamUrl || !active || !roomId) {
			startHttpVoiceRelay();
			return;
		}
		const parsed = new URL(streamUrl);
		parsed.pathname = "/voice-relay";
		parsed.searchParams.set("room", roomId);
		const ws = new WebSocket(parsed.toString());
		ws.binaryType = "arraybuffer";
		relaySocket = ws;
		let opened = false;
		ws.onopen = () => {
			if (relaySocket !== ws || !active) {
				try { ws.close(); } catch {}
				return;
			}
			opened = true;
			stopHttpVoiceRelay();
			startRelayAudioCapture();
			if (screenSharing && localScreenStream) {
				startRelayScreenPump();
			}
		};
		ws.onmessage = (ev) => {
			if (relaySocket !== ws || !active) return;
			if (typeof ev.data === "string") {
				try {
					const msg = JSON.parse(ev.data) as { type?: string; peers?: string[]; userId?: string; from?: string };
					if (msg.type === "peers" && Array.isArray(msg.peers)) {
						for (const pid of msg.peers) {
							if (pid && pid !== selfId()) {
								relayPeers.add(pid);
								const existing = participants.find((p) => p.id === pid);
								if (existing && existing.status !== "connected") {
									upsertParticipant({ id: pid, username: existing.username, status: "connected" });
								}
							}
						}
						if (localAudioStream) startRelayAudioCapture();
					} else if (msg.type === "peer_join" && msg.userId && msg.userId !== selfId()) {
						relayPeers.add(msg.userId);
						const existing = participants.find((p) => p.id === msg.userId);
						if (existing && existing.status !== "connected") {
							upsertParticipant({ id: msg.userId, username: existing.username, status: "connected" });
						}
						if (localAudioStream) startRelayAudioCapture();
					} else if (msg.type === "peer_leave" && msg.userId) {
						relayPeers.delete(msg.userId);
						relayPlaybackCursor.delete(msg.userId);
						relayScreenAudioCursor.delete(msg.userId);
						peerReceivingRelayScreenAudio.delete(msg.userId);
						peerReceivingRelayVoiceAudio.delete(msg.userId);
						relayRemoteCanvases.delete(msg.userId);
					} else if (msg.type === "screen_stop" && msg.from && isSafePeerId(msg.from)) {
						relayRemoteCanvases.delete(msg.from);
						relayScreenAudioCursor.delete(msg.from);
						peerReceivingRelayScreenAudio.delete(msg.from);
						if (remoteScreenHasAudio[msg.from]) {
							const nextAud = { ...remoteScreenHasAudio };
							delete nextAud[msg.from];
							remoteScreenHasAudio = nextAud;
						}
						if (remoteStreamStats[msg.from]) {
							const nextSt = { ...remoteStreamStats };
							delete nextSt[msg.from];
							remoteStreamStats = nextSt;
						}
						if (remoteScreenStreams[msg.from]) {
							const next = { ...remoteScreenStreams };
							delete next[msg.from];
							remoteScreenStreams = next;
							upsertParticipant({ id: msg.from, username: participants.find((p) => p.id === msg.from)?.username || "Amigo", screenSharing: false });
						}
					}
				} catch {}
				return;
			}
			if (ev.data instanceof ArrayBuffer && ev.data.byteLength > 37) {
				const bytes = new Uint8Array(ev.data);
				const kind = bytes[0];
				const senderId = new TextDecoder().decode(bytes.subarray(1, 37)).trim();
				const body = bytes.subarray(37);
				if (!senderId || senderId === selfId()) return;
				relayPeers.add(senderId);
				const existing = participants.find((p) => p.id === senderId);
				if (existing && existing.status !== "connected") {
					upsertParticipant({ id: senderId, username: existing.username, status: "connected" });
				}
				if (kind === 1) {
					playRelayAudio(senderId, body);
				} else if (kind === 2) {
					handleRelayScreenFrame(senderId, body);
				} else if (kind === 3) {
					playRelayScreenAudio(senderId, body);
				}
			}
		};
		ws.onclose = () => {
			if (relaySocket === ws) relaySocket = null;
			if (active && roomId) {
				if (!opened) {
					// Proxy (e.g., Cloudflare / sldz.shop) does not forward WebSocket upgrades; fall back to HTTPS relay immediately
					startHttpVoiceRelay();
				} else {
					relayReconnectTimer = setTimeout(() => void connectVoiceRelay(), 3000);
				}
			}
		};
		ws.onerror = () => {
			if (!opened && active && roomId) {
				startHttpVoiceRelay();
			}
		};
	} catch {
		if (active && roomId) {
			startHttpVoiceRelay();
		}
	}
}

function ensureAudioUnlockListener() {
	ensurePttListeners();
	if (audioUnlockBound || typeof window === "undefined") return;
	audioUnlockBound = true;
	const unlock = () => {
		if (audioContext && audioContext.state === "suspended") {
			void audioContext.resume().catch(() => {});
		}
		if (playbackAudioContext && playbackAudioContext.state === "suspended") {
			void playbackAudioContext.resume().catch(() => {});
		}
		for (const audio of remoteAudioElements.values()) {
			if (audio.paused && audio.srcObject) {
				void audio.play().catch(() => {});
			}
		}
		for (const audio of remoteScreenAudioElements.values()) {
			if (audio.paused && audio.srcObject) {
				void audio.play().catch(() => {});
			}
		}
	};
	window.addEventListener("pointerdown", unlock, { passive: true });
	window.addEventListener("keydown", unlock, { passive: true });
}
const remoteAudioElements = new Map<string, HTMLAudioElement>();
const remoteSourceNodes = new Map<string, MediaStreamAudioSourceNode>();
const remoteGainNodes = new Map<string, GainNode>();
const remoteAnalysers = new Map<string, { analyser: AnalyserNode; data: Uint8Array<ArrayBuffer> }>();
const remoteInputAnalysers = new Map<string, AnalyserNode>();
const relayVoiceLastFrameAt = new Map<string, number>();
const relayScreenLastFrameAt = new Map<string, number>();
const remoteSinkProbes = new Map<string, ReturnType<typeof setTimeout>[]>();
const remoteSinkMachines = new Map<string, RemoteAudioSinkMachine>();
const RELAY_LIVE_WINDOW_MS = 1400;

function relayVoiceIsLive(peerId: string): boolean {
	const at = relayVoiceLastFrameAt.get(peerId);
	return isRelaySinkLive({
		frameAgeMs: typeof at === "number" ? performance.now() - at : null,
		playbackState: playbackAudioContext?.state ?? null,
		windowMs: RELAY_LIVE_WINDOW_MS
	});
}

function relayScreenIsLive(peerId: string): boolean {
	const at = relayScreenLastFrameAt.get(peerId);
	return isRelaySinkLive({
		frameAgeMs: typeof at === "number" ? performance.now() - at : null,
		playbackState: playbackAudioContext?.state ?? null,
		windowMs: RELAY_LIVE_WINDOW_MS
	});
}

function isWebAudioSinkActive(trackKey: string): boolean {
	const phase = remoteSinkMachines.get(trackKey)?.phase;
	return phase === "trial" || phase === "webaudio";
}

function clearRemoteSinkProbes(trackKey: string) {
	const timers = remoteSinkProbes.get(trackKey);
	if (!timers) return;
	for (const timer of timers) clearTimeout(timer);
	remoteSinkProbes.delete(trackKey);
}

function probeRemoteSinkIsAudible(analyser: AnalyserNode): boolean {
	const data = new Uint8Array(new ArrayBuffer(analyser.fftSize));
	analyser.getByteTimeDomainData(data);
	for (let i = 0; i < data.length; i++) {
		if (Math.abs(data[i] - 128) > 2) return true;
	}
	return false;
}

function resolvePeerVolume(peerId: string): number {
	const peer = participants.find((p) => p.id === peerId);
	return Math.max(0, Math.min(2, (peer?.volume ?? savedPeerVolumes[peerId] ?? 100) / 100));
}

function startRemoteSinkWatchdog(
	trackKey: string,
	audio: HTMLAudioElement,
	peerId: string,
	analyser: AnalyserNode,
	isScreenAudio: boolean
) {
	clearRemoteSinkProbes(trackKey);
	const tick = () => {
		const targetMap = isScreenAudio ? remoteScreenAudioElements : remoteAudioElements;
		if (!remoteGainNodes.has(trackKey) || targetMap.get(trackKey) !== audio) {
			clearRemoteSinkProbes(trackKey);
			return;
		}
		const relayLive = isScreenAudio ? relayScreenIsLive(peerId) : relayVoiceIsLive(peerId);
		let machine = remoteSinkMachines.get(trackKey) ?? initialRemoteAudioSinkMachine();
		if (!deafened) {
			const inputAnalyser = remoteInputAnalysers.get(trackKey);
			machine = advanceRemoteAudioSink(
				machine,
				probeRemoteSinkIsAudible(analyser),
				inputAnalyser ? probeRemoteSinkIsAudible(inputAnalyser) : probeRemoteSinkIsAudible(analyser)
			);
			remoteSinkMachines.set(trackKey, machine);
		}
		const desiredGain = isScreenAudio ? effectiveScreenAudioGain(peerId) : resolvePeerVolume(peerId);
		const sink = resolveRemoteAudioSink({
			relayLive,
			sinkPhase: machine.phase,
			deafened,
			screenMuted: isScreenAudio && Boolean(screenAudioMuted[peerId]),
			desiredGain
		});
		const gain = remoteGainNodes.get(trackKey);
		if (gain) gain.gain.value = sink.gain;
		audio.muted = sink.elementMuted;
		audio.volume = Math.min(1, desiredGain);
		if (!sink.elementMuted && audio.paused && audio.srcObject) {
			void audio.play().catch(() => {});
		}
		remoteSinkProbes.set(trackKey, [setTimeout(tick, 600)]);
	};
	remoteSinkProbes.set(trackKey, [setTimeout(tick, 350)]);
}
let localSourceNode: MediaStreamAudioSourceNode | null = null;
let localAnalyser: { analyser: AnalyserNode; data: Uint8Array<ArrayBuffer> } | null = null;
let broadcastChannel: BroadcastChannel | null = null;

function selfId(): string {
	return friendsState.me?.id || account.value?.uuid || account.value?.id || "local-self";
}

function selfUsername(): string {
	return friendsState.me?.username || account.value?.username || "Você";
}

function selfAvatar(): string | null {
	return friendsState.ownProfile?.portrait || friendsState.me?.avatarUrl || account.value?.avatarUrl || null;
}

function generateRoomId(): string {
	return `lux-${crypto.randomUUID().slice(0, 8)}`;
}

function ensureAudioContext(): AudioContext | null {
	if (typeof window === "undefined") return null;
	if (!audioContext) {
		const Ctx = window.AudioContext || (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
		if (Ctx) audioContext = new Ctx({ latencyHint: "interactive" });
	}
	if (audioContext && audioContext.state === "suspended") {
		void audioContext.resume().catch(() => {});
	}
	return audioContext;
}

function ensurePlaybackAudioContext(): AudioContext | null {
	if (typeof window === "undefined") return null;
	if (!playbackAudioContext || playbackAudioContext.state === "closed") {
		const Ctx = window.AudioContext || (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
		if (Ctx) playbackAudioContext = new Ctx({ latencyHint: "interactive" });
		if (playbackAudioContext && audioSettings.outputDeviceId) {
			void applyOutputDevice(audioSettings.outputDeviceId)
				.then((routed) => {
					outputDeviceError = "";
					outputDeviceStatus = routed === 0 ? "A saída será ativada quando o áudio começar." : "";
				})
				.catch((error) => { outputDeviceError = String(error); });
		}
	}
	if (playbackAudioContext && playbackAudioContext.state === "suspended") {
		void playbackAudioContext.resume().catch(() => {});
	}
	return playbackAudioContext;
}

function tuneOpusSdp(sdp: string): string {
	const hasScreenAudio = Boolean(localScreenStream && localScreenStream.getAudioTracks().length > 0);
	const bitrate = hasScreenAudio ? 192000 : audioSettings.quality === "studio" ? 128000 : 64000;
	const stereo = hasScreenAudio || audioSettings.quality === "studio" ? 1 : 0;
	const lines = sdp.split("\r\n");
	let opusPayload = "";
	for (const line of lines) {
		const match = /^a=rtpmap:(\d+)\s+opus\/48000\/2/i.exec(line);
		if (match) {
			opusPayload = match[1];
			break;
		}
	}
	if (!opusPayload) return sdp;
	const fmtpPrefix = `a=fmtp:${opusPayload} `;
	const desired: Record<string, string> = {
		minptime: "10",
		useinbandfec: "1",
		usedtx: "0",
		stereo: String(stereo),
		"sprop-stereo": String(stereo),
		maxaveragebitrate: String(bitrate),
		maxplaybackrate: "48000"
	};
	let foundFmtp = false;
	const patched = lines.map((line) => {
		if (!line.startsWith(fmtpPrefix)) return line;
		foundFmtp = true;
		const map = new Map<string, string>();
		for (const rawParam of line.slice(fmtpPrefix.length).split(";")) {
			const token = rawParam.trim();
			if (!token) continue;
			const eqIdx = token.indexOf("=");
			if (eqIdx >= 0) {
				map.set(token.slice(0, eqIdx).trim().toLowerCase(), token.slice(eqIdx + 1).trim());
			} else {
				map.set(token.toLowerCase(), "");
			}
		}
		for (const [k, v] of Object.entries(desired)) {
			map.set(k, v);
		}
		const serialized = Array.from(map.entries())
			.map(([k, v]) => (v === "" ? k : `${k}=${v}`))
			.join(";");
		return `${fmtpPrefix}${serialized}`;
	});
	if (!foundFmtp) {
		const idx = patched.findIndex((line) => line.startsWith(`a=rtpmap:${opusPayload} `));
		const serialized = Object.entries(desired)
			.map(([k, v]) => `${k}=${v}`)
			.join(";");
		if (idx >= 0) patched.splice(idx + 1, 0, `${fmtpPrefix}${serialized}`);
	}
	return patched.join("\r\n");
}

function preferHardwareVideoCodecs(pc: RTCPeerConnection) {
	try {
		if (typeof RTCRtpSender === "undefined" || typeof RTCRtpSender.getCapabilities !== "function") return;
		const caps = RTCRtpSender.getCapabilities("video");
		if (!caps?.codecs?.length) return;
		// Prioritize hardware-accelerated H.264 Constrained Baseline (packetization-mode=1, 42e01f)
		// across AMD VAAPI / NVIDIA NVENC / Intel QSV / Windows AMF, followed by other H.264 and VP8.
		// Avoid software-heavy VP9/AV1 at the front so 60-120 FPS screen share stays ultra-light on CPU.
		const h264Hw = caps.codecs.filter((c) => {
			if (c.mimeType.toLowerCase() !== "video/h264") return false;
			const fmtp = (c.sdpFmtpLine || "").toLowerCase();
			return fmtp.includes("packetization-mode=1") && (fmtp.includes("42e0") || fmtp.includes("4200"));
		});
		const h264Other = caps.codecs.filter(
			(c) => c.mimeType.toLowerCase() === "video/h264" && !h264Hw.includes(c)
		);
		const vp8 = caps.codecs.filter((c) => c.mimeType.toLowerCase() === "video/vp8");
		const vp9 = caps.codecs.filter((c) => c.mimeType.toLowerCase() === "video/vp9");
		const rest = caps.codecs.filter(
			(c) =>
				c.mimeType.toLowerCase() !== "video/vp8" &&
				c.mimeType.toLowerCase() !== "video/h264" &&
				c.mimeType.toLowerCase() !== "video/vp9"
		);
		const ordered = screenSettings.fps > 120 ? [...h264Hw, ...h264Other, ...vp8, ...vp9, ...rest] : [...vp8, ...h264Hw, ...h264Other, ...vp9, ...rest];
		for (const transceiver of pc.getTransceivers()) {
			if (transceiver.sender.track?.kind === "video" && typeof transceiver.setCodecPreferences === "function") {
				try {
					transceiver.setCodecPreferences(ordered);
				} catch {}
			}
		}
	} catch {}
}

function syncMicTrackEnabled() {
	if (!localAudioStream) return;
	const pttBlocked = audioSettings.inputMode === "push_to_talk" && !pttPressed;
	const shouldTransmit = !muted && !deafened && !pttBlocked;
	for (const track of localAudioStream.getAudioTracks()) {
		track.enabled = shouldTransmit;
	}
}

function ensurePttListeners() {
	if (pttBound || typeof window === "undefined") return;
	pttBound = true;
	const onDown = (e: KeyboardEvent) => {
		if (!active || audioSettings.inputMode !== "push_to_talk") return;
		const el = e.target as HTMLElement | null;
		if (el && (el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.isContentEditable)) return;
		if (e.code === audioSettings.pttKey && !pttPressed) {
			pttPressed = true;
			syncMicTrackEnabled();
		}
	};
	const onUp = (e: KeyboardEvent) => {
		if (e.code === audioSettings.pttKey && pttPressed) {
			pttPressed = false;
			syncMicTrackEnabled();
		}
	};
	const onBlur = () => {
		if (pttPressed) {
			pttPressed = false;
			syncMicTrackEnabled();
		}
	};
	window.addEventListener("keydown", onDown);
	window.addEventListener("keyup", onUp);
	window.addEventListener("blur", onBlur);
}

async function applyOutputDevice(deviceId: string) {
	const sinkId = deviceId || "";
	if (isLinuxWebKitEnv()) {
		const route = await setAudioOutputDevice(sinkId);
		return route.routedInputs;
	}
	let applied = false;
	if (playbackAudioContext) {
		const ctx = playbackAudioContext as AudioContext & { setSinkId?: (id: string) => Promise<void> };
		if (typeof ctx.setSinkId === "function") {
			await ctx.setSinkId(sinkId);
			applied = true;
		} else if (deviceId) {
			throw new Error("Este runtime não permite direcionar o áudio de voz para uma saída específica.");
		}
	}
	for (const audio of remoteAudioElements.values()) {
		const el = audio as HTMLAudioElement & { setSinkId?: (id: string) => Promise<void> };
		if (typeof el.setSinkId === "function") {
			await el.setSinkId(sinkId);
			applied = true;
		}
	}
	for (const audio of remoteScreenAudioElements.values()) {
		const el = audio as HTMLAudioElement & { setSinkId?: (id: string) => Promise<void> };
		if (typeof el.setSinkId === "function") {
			await el.setSinkId(sinkId);
			applied = true;
		}
	}
	if (deviceId && !applied) {
		throw new Error("Este runtime não permite direcionar o áudio de voz para uma saída específica.");
	}
	return null;
}

function routeNativeOutputWhenActive() {
	if (!isLinuxWebKitEnv() || !audioSettings.outputDeviceId) return;
	const now = Date.now();
	if (now - lastNativeOutputRouteAttemptAt < 2000) return;
	lastNativeOutputRouteAttemptAt = now;
	void applyOutputDevice(audioSettings.outputDeviceId)
		.then((routed) => {
			if (routed) {
				outputDeviceError = "";
				outputDeviceStatus = "Saída de áudio ativa.";
			}
		})
		.catch((error) => { outputDeviceError = String(error); });
}

function stopMicTestInternal() {
	micTestActive = false;
	if (micTestSource) {
		try { micTestSource.disconnect(); } catch {}
		micTestSource = null;
	}
	if (micTestGain) {
		try { micTestGain.disconnect(); } catch {}
		micTestGain = null;
	}
}

async function applySenderQualityParams(pc: RTCPeerConnection) {
	preferHardwareVideoCodecs(pc);
	const maxVideoBitrate = resolveMaxBitrate(screenSettings, Math.max(1, peerConnections.size));
	const maxMicBitrate = audioSettings.quality === "studio" ? 128000 : 64000;
	const screenAudioTracks = new Set(localScreenStream?.getAudioTracks() ?? []);
	for (const sender of pc.getSenders()) {
		if (!sender.track) continue;
		try {
			const params = sender.getParameters();
			if (!params.encodings || params.encodings.length === 0) {
				params.encodings = [{}];
			}
			if (sender.track.kind === "video") {
				params.encodings[0].maxBitrate = maxVideoBitrate;
				params.encodings[0].maxFramerate = screenSettings.fps;
				params.encodings[0].scaleResolutionDownBy = 1.0;
				const enc = params.encodings[0] as RTCRtpEncodingParameters & { priority?: string; networkPriority?: string };
				enc.priority = "high";
				enc.networkPriority = "high";
				(params as RTCRtpSendParameters & { degradationPreference?: string }).degradationPreference =
					screenDegradationPreference(screenSettings.contentHint);
			} else if (sender.track.kind === "audio") {
				const isScreenAudioTrack = screenAudioTracks.has(sender.track);
				params.encodings[0].maxBitrate = isScreenAudioTrack ? 192000 : maxMicBitrate;
			}
			await sender.setParameters(params);
		} catch {}
	}
}

async function refreshAudioDevices() {
	if (typeof navigator === "undefined") return;
	let devices: MediaDeviceInfo[] = [];
	if (navigator.mediaDevices?.enumerateDevices) {
		try {
			devices = await navigator.mediaDevices.enumerateDevices();
		} catch {}
	}
	audioDevices = devices
		.filter((device) => device.kind === "audioinput")
		.map((device, index) => ({ deviceId: device.deviceId, label: device.label || `Microfone ${index + 1}` }));
	if (isLinuxWebKitEnv()) {
		try {
			outputDevices = await audioOutputDevices();
			outputDeviceError = "";
		} catch (error) {
			outputDevices = [];
			outputDeviceError = `Não foi possível listar as saídas do PipeWire: ${String(error)}`;
		}
		return;
	}
	outputDevices = devices
		.filter((device) => device.kind === "audiooutput")
		.map((device, index) => ({ deviceId: device.deviceId, label: device.label || `Saída de áudio ${index + 1}` }));
}

function startAudioMeter() {
	if (meterTimer) clearInterval(meterTimer);
	meterTimer = setInterval(() => {
		if (!active) {
			localSpeaking = false;
			localAudioLevel = 0;
			if (meterTimer) {
				clearInterval(meterTimer);
				meterTimer = undefined;
			}
			return;
		}
		if (localAnalyser && !muted && !deafened) {
			localAnalyser.analyser.getByteFrequencyData(localAnalyser.data);
			let sum = 0;
			for (let i = 0; i < localAnalyser.data.length; i += 2) sum += localAnalyser.data[i];
			const avg = sum / (localAnalyser.data.length / 2);
			const nextLevel = Math.min(100, Math.round((avg / 85) * 100));
			if (Math.abs(nextLevel - localAudioLevel) >= 3 || (nextLevel === 0 && localAudioLevel !== 0)) {
				localAudioLevel = nextLevel;
			}
			const pttOk = audioSettings.inputMode !== "push_to_talk" || pttPressed;
			const thresholdLevel = audioSettings.inputMode === "push_to_talk" ? 6 : Math.max(4, audioSettings.inputSensitivity);
			const nextSpeaking = pttOk && nextLevel >= thresholdLevel;
			if (nextSpeaking !== localSpeaking) localSpeaking = nextSpeaking;
		} else {
			if (localAudioLevel !== 0) localAudioLevel = 0;
			if (localSpeaking) localSpeaking = false;
		}

		let changed = false;
		const updated = participants.map((p) => {
			if (deafened) {
				if (p.speaking) {
					changed = true;
					return { ...p, speaking: false };
				}
				return p;
			}
			if (relaySpeakingTimers.has(p.id)) {
				return p;
			}
			const entry = remoteAnalysers.get(p.id);
			if (!entry) {
				if (p.speaking) {
					changed = true;
					return { ...p, speaking: false };
				}
				return p;
			}
			entry.analyser.getByteFrequencyData(entry.data);
			let sum = 0;
			for (let i = 0; i < entry.data.length; i += 2) sum += entry.data[i];
			const isTalking = sum / (entry.data.length / 2) > 12;
			if (isTalking !== p.speaking) {
				changed = true;
				return { ...p, speaking: isTalking };
			}
			return p;
		});
		if (changed) participants = updated;
	}, 120);
}

function startStatsPolling() {
	if (statsTimer) clearInterval(statsTimer);
	statsTimer = setInterval(() => {
		if (!active) return;
		if (!nativeScreenActive) {
			const track = localScreenStream?.getVideoTracks()[0];
			if (track) {
				const s = track.getSettings();
				activeStreamStats = {
					width: s.width || 0,
					height: s.height || 0,
					fps: Math.round(s.frameRate || screenSettings.fps)
				};
			} else {
				activeStreamStats = null;
			}
		}
		for (const [peerId, pc] of peerConnections.entries()) {
			const isConnected =
				pc.connectionState === "connected" ||
				pc.iceConnectionState === "connected" ||
				pc.iceConnectionState === "completed";
			if (isConnected) {
				const peer = participants.find((p) => p.id === peerId);
				if (peer && peer.status !== "connected") {
					markPeerConnected(peerId, peer.username, pc);
				}
			}
			void pc
				.getStats()
				.then((report) => {
					let rttMs: number | null = null;
					let hasSucceededPair = false;
					let inboundAudioActive = false;
					let inboundAudioLevel = 0;
					let inboundVideoFps = 0;
					let inboundVideoW = 0;
					let inboundVideoH = 0;
					report.forEach((stat) => {
						if (stat.type === "candidate-pair" && stat.state === "succeeded") {
							hasSucceededPair = true;
							if (typeof stat.currentRoundTripTime === "number") {
								rttMs = Math.round(stat.currentRoundTripTime * 1000);
							}
						}
						if (stat.type === "inbound-rtp" && (stat as { kind?: string; mediaType?: string }).kind === "video") {
							const vStat = stat as { framesPerSecond?: number; frameWidth?: number; frameHeight?: number; framesDecoded?: number };
							if (typeof vStat.framesPerSecond === "number") inboundVideoFps = Math.round(vStat.framesPerSecond);
							if (typeof vStat.frameWidth === "number") inboundVideoW = vStat.frameWidth;
							if (typeof vStat.frameHeight === "number") inboundVideoH = vStat.frameHeight;
							const decoded = vStat.framesDecoded ?? 0;
							const prevDecoded = peerLastInboundVideoFrames.get(peerId) ?? 0;
							if (decoded > prevDecoded) { peerReceivingP2PVideo.add(peerId); clearRemoteScreenFrame(peerId); } else if (inboundVideoFps === 0 && decoded === 0) { peerReceivingP2PVideo.delete(peerId); }
							peerLastInboundVideoFrames.set(peerId, decoded);
						}
						if (stat.type === "outbound-rtp" && (stat as { kind?: string; mediaType?: string }).kind === "video") {
						const encoded = (stat as { framesEncoded?: number }).framesEncoded ?? 0;
						const prevEncoded = peerLastOutboundVideoFrames.get(peerId) ?? 0;
						if (encoded > prevEncoded) peerSendingP2PVideo.add(peerId);
						else if (encoded === prevEncoded) peerSendingP2PVideo.delete(peerId);
						peerLastOutboundVideoFrames.set(peerId, encoded);
					}
					if (stat.type === "inbound-rtp" && (stat as { kind?: string; mediaType?: string }).kind === "audio") {
							const bytes = (stat as { bytesReceived?: number }).bytesReceived ?? 0;
							if (bytes > 0) {
								inboundAudioActive = true;
								const prevBytes = peerLastInboundAudioBytes.get(peerId) ?? 0;
								if (bytes > prevBytes) {
									peerReceivingP2PAudio.add(peerId);
								} else {
									peerReceivingP2PAudio.delete(peerId);
								}
								peerLastInboundAudioBytes.set(peerId, bytes);
							} else {
								peerReceivingP2PAudio.delete(peerId);
							}
							const level = (stat as { audioLevel?: number }).audioLevel;
							if (typeof level === "number" && level > inboundAudioLevel) {
								inboundAudioLevel = level;
							}
						}
					});
					if (inboundVideoW > 0 && inboundVideoH > 0) {
						remoteStreamStats = {
							...remoteStreamStats,
							[peerId]: { width: inboundVideoW, height: inboundVideoH, fps: inboundVideoFps }
						};
					}
					for (const [key, audioEl] of remoteAudioElements.entries()) {
						if ((key === peerId || key.startsWith(`${peerId}:`)) && audioEl.paused && audioEl.srcObject && !deafened) {
							void audioEl.play().catch(() => {});
						}
					}
					for (const [key, audioEl] of remoteScreenAudioElements.entries()) {
						if ((key === peerId || key.startsWith(`${peerId}:`)) && audioEl.paused && audioEl.srcObject && !deafened && !screenAudioMuted[peerId]) {
							void audioEl.play().catch(() => {});
						}
					}
					if (hasSucceededPair || inboundAudioActive) {
						const peer = participants.find((p) => p.id === peerId);
						if (peer && peer.status !== "connected") {
							markPeerConnected(peerId, peer.username, pc);
						}
					}
					if (rttMs !== null || (isLinuxWebKitEnv() && !deafened && inboundAudioActive)) {
						participants = participants.map((p) =>
							p.id === peerId
								? {
										...p,
										...(rttMs !== null ? { pingMs: rttMs } : {}),
										...(isLinuxWebKitEnv() && !deafened && !remoteAnalysers.has(peerId)
											? { speaking: inboundAudioLevel > 0.015 }
											: {})
									}
								: p
						);
					}
				})
				.catch(() => {});
		}
	}, 2500);
}

async function acquireMicrophone(forceReacquire = false): Promise<MediaStream | null> {
	if (localAudioStream && !forceReacquire) return localAudioStream;
	if (forceReacquire) {
		if (krispHandle) {
			krispHandle.dispose();
			krispHandle = null;
		}
		if (rawMicStream) {
			for (const track of rawMicStream.getTracks()) track.stop();
			rawMicStream = null;
		}
		if (localAudioStream) {
			for (const track of localAudioStream.getTracks()) track.stop();
			localAudioStream = null;
		}
	}
	micError = "";
	micPermissionDenied = false;
	try {
		ensureAudioUnlockListener();
		const constraints: MediaTrackConstraints = {
			echoCancellation: audioSettings.echoCancellation,
			noiseSuppression: audioSettings.noiseSuppression,
			autoGainControl: audioSettings.autoGainControl,
			sampleRate: { ideal: 48000 },
			channelCount: { ideal: audioSettings.quality === "studio" ? 2 : 1 },
			...(audioSettings.deviceId ? { deviceId: { exact: audioSettings.deviceId } } : {})
		};
		let rawStream: MediaStream;
		try {
			rawStream = await navigator.mediaDevices.getUserMedia({ audio: constraints, video: false });
		} catch (firstErr) {
			const errName = firstErr instanceof DOMException ? firstErr.name : "";
			if (errName === "NotAllowedError" || errName === "SecurityError") {
				throw firstErr;
			}
			if (audioSettings.deviceId) {
				audioSettings = { ...audioSettings, deviceId: "" };
			}
			try {
				rawStream = await navigator.mediaDevices.getUserMedia({
					audio: {
						echoCancellation: audioSettings.echoCancellation,
						noiseSuppression: audioSettings.noiseSuppression,
						autoGainControl: audioSettings.autoGainControl
					},
					video: false
				});
			} catch {
				rawStream = await navigator.mediaDevices.getUserMedia({ audio: true, video: false });
			}
		}
		rawMicStream = rawStream;

		let outgoingStream = rawStream;
		const ctx = ensureAudioContext();
		if (ctx) {
			if (ctx.state === "suspended") void ctx.resume().catch(() => {});
			stopMicTestInternal();
		pttPressed = false;
		if (localSourceNode) {
				try { localSourceNode.disconnect(); } catch {}
				localSourceNode = null;
			}
			if (audioSettings.krispMode !== "off" && !isLinuxWebKitEnv()) {
				try {
					if (ctx.state === "suspended") await ctx.resume().catch(() => {});
					krispHandle = createKrispPipeline(ctx, rawStream, audioSettings.krispMode);
					const krispTrack = krispHandle.stream.getAudioTracks()[0];
					outgoingStream = krispTrack && krispTrack.readyState === "live" ? krispHandle.stream : rawStream;
				} catch {
					outgoingStream = rawStream;
				}
			}
			const src = ctx.createMediaStreamSource(outgoingStream);
			localSourceNode = src;
			const analyser = ctx.createAnalyser();
			analyser.fftSize = 256;
			analyser.smoothingTimeConstant = 0.75;
			src.connect(analyser);
			localAnalyser = { analyser, data: new Uint8Array(new ArrayBuffer(analyser.frequencyBinCount)) };
		}

		localAudioStream = outgoingStream;
		stopRelayAudioCapture();
		if (relaySocket?.readyState === WebSocket.OPEN || httpRelayActive) {
			startRelayAudioCapture();
		}
		const newTrack = outgoingStream.getAudioTracks()[0];
		syncMicTrackEnabled();
		if (newTrack) {
			for (const [peerId, pc] of peerConnections.entries()) {
				const audioTransceiver = pc.getTransceivers().find(
					(t) => t.sender?.track?.kind === "audio" || t.receiver?.track?.kind === "audio"
				);
				if (audioTransceiver) {
					try { await audioTransceiver.sender.replaceTrack(newTrack); } catch {}
					if (audioTransceiver.direction !== "sendrecv" && audioTransceiver.direction !== "sendonly") {
						try { audioTransceiver.direction = "sendrecv"; } catch {}
						const peer = participants.find((p) => p.id === peerId);
						if (peer) {
							void negotiateWithPeer(peerId, peer.username, peer.avatarUrl);
						}
					}
				} else {
					pc.addTrack(newTrack, outgoingStream);
					const peer = participants.find((p) => p.id === peerId);
					if (peer) {
						void negotiateWithPeer(peerId, peer.username, peer.avatarUrl);
					}
				}
				void applySenderQualityParams(pc);
			}
		}
		void refreshAudioDevices();
		return outgoingStream;
	} catch (error) {
		const errName = error instanceof DOMException ? error.name : "";
		if (errName === "NotAllowedError" || errName === "PermissionDeniedError" || errName === "SecurityError") {
			micPermissionDenied = true;
			micError = "Permissão de microfone recusada ou bloqueada. Clique em Permitir / Tentar novamente abaixo ou redefina as permissões do Luxmc no sistema.";
		} else if (isLinuxWebKitEnv()) {
			micPermissionDenied = false;
			micError = "Microfone/áudio WebRTC indisponível no Linux. Instale os plugins GStreamer (Arch/CachyOS: sudo pacman -S gst-plugins-base gst-plugins-good) e reinicie o launcher.";
		} else {
			micPermissionDenied = false;
			micError = "Não foi possível acessar o microfone. Verifique as permissões do sistema.";
		}
		console.error(micError);
		console.warn("Luxmc voice mic error:", error);
		return null;
	}
}

let incomingRingTimer: ReturnType<typeof setInterval> | undefined;

function stopIncomingRingtone() {
	if (incomingRingTimer) {
		clearInterval(incomingRingTimer);
		incomingRingTimer = undefined;
	}
}

function startIncomingRingtone() {
	stopIncomingRingtone();
	playVoiceTone("incoming");
	incomingRingTimer = setInterval(() => {
		if (!incomingInvite) {
			stopIncomingRingtone();
			return;
		}
		playVoiceTone("incoming");
	}, 2300);
}

function playVoiceTone(kind: "outgoing" | "incoming") {
	try {
		const ctx = ensurePlaybackAudioContext();
		if (!ctx) return;
		if (ctx.state === "suspended") void ctx.resume().catch(() => {});
		const now = ctx.currentTime;
		if (kind === "incoming") {
			const sequence: Array<[number, number, number]> = [
				[587.33, 0.0, 0.16],
				[739.99, 0.12, 0.16],
				[880.0, 0.24, 0.2],
				[1174.66, 0.38, 0.34],
				[880.0, 0.62, 0.18],
				[1174.66, 0.76, 0.42]
			];
			for (const [freq, offset, dur] of sequence) {
				const osc = ctx.createOscillator();
				const sub = ctx.createOscillator();
				const gain = ctx.createGain();
				osc.type = "triangle";
				sub.type = "sine";
				osc.frequency.setValueAtTime(freq, now + offset);
				sub.frequency.setValueAtTime(freq * 0.5, now + offset);
				gain.gain.setValueAtTime(0.0001, now + offset);
				gain.gain.exponentialRampToValueAtTime(0.11, now + offset + 0.02);
				gain.gain.exponentialRampToValueAtTime(0.0001, now + offset + dur);
				osc.connect(gain);
				sub.connect(gain);
				gain.connect(ctx.destination);
				osc.start(now + offset);
				sub.start(now + offset);
				osc.stop(now + offset + dur + 0.02);
				sub.stop(now + offset + dur + 0.02);
			}
			return;
		}
		const notes = [523.25, 659.25];
		notes.forEach((freq, idx) => {
			const osc = ctx.createOscillator();
			const gain = ctx.createGain();
			osc.type = "sine";
			osc.frequency.setValueAtTime(freq, now + idx * 0.11);
			gain.gain.setValueAtTime(0.0001, now + idx * 0.11);
			gain.gain.exponentialRampToValueAtTime(0.08, now + idx * 0.11 + 0.02);
			gain.gain.exponentialRampToValueAtTime(0.0001, now + idx * 0.11 + 0.22);
			osc.connect(gain);
			gain.connect(ctx.destination);
			osc.start(now + idx * 0.11);
			osc.stop(now + idx * 0.11 + 0.24);
		});
	} catch {}
}

const hydratedPeerProfiles = new Set<string>();

function ownProfileMetadata(): { displayName: string; avatarUrl: string | null; banner: string | null } {
	const displayName = friendsState.ownProfile?.displayName || friendsState.me?.displayName || selfUsername();
	return {
		displayName,
		avatarUrl: null,
		banner: null
	};
}

function hydrateParticipantProfile(peerId: string) {
	if (!peerId || peerId === selfId() || hydratedPeerProfiles.has(peerId)) return;
	const accountId = friendsState.accountId;
	if (!accountId) return;
	hydratedPeerProfiles.add(peerId);
	void socialPublicProfile(accountId, peerId)
		.then((profile) => {
			if (!participants.some((p) => p.id === peerId)) return;
			upsertParticipant({
				id: peerId,
				username: profile.username,
				displayName: profile.displayName || undefined,
				avatarUrl: profile.portrait || profile.avatarUrl || undefined,
				banner: profile.banner || undefined
			});
		})
		.catch(() => {
			hydratedPeerProfiles.delete(peerId);
		});
}

function extractSenderProfile(event: VoiceSignalEvent): { displayName?: string; avatarUrl?: string | null; banner?: string | null } {
	const p = (event.payload?._senderProfile ?? event.payload?.profile) as Record<string, unknown> | undefined;
	if (!p || typeof p !== "object") return {};
	return {
		displayName: typeof p.displayName === "string" && p.displayName.trim() ? p.displayName.trim() : undefined,
		avatarUrl: typeof p.avatarUrl === "string" && p.avatarUrl ? p.avatarUrl : undefined,
		banner: typeof p.banner === "string" && p.banner ? p.banner : undefined
	};
}

async function sendSignal(
	targetId: string,
	kind: VoiceSignalEvent["kind"],
	payload: Record<string, unknown> = {},
	throwOnRemoteError = false
) {
	if (!roomId) return;
	const withRelayNeed =
		["invite", "accept", "offer", "answer"].includes(kind) && payload.needsRelayAudio === undefined
			? { ...payload, needsRelayAudio: isLinuxWebKitEnv(), relayAudioRate: RELAY_SAMPLE_RATE }
			: payload;
	const enrichedPayload =
		["invite", "accept", "room_peers"].includes(kind) && !withRelayNeed.profile
			? { ...withRelayNeed, profile: ownProfileMetadata() }
			: withRelayNeed;
	const localEnvelope = {
		id: crypto.randomUUID(),
		roomId,
		senderId: selfId(),
		senderName: selfUsername(),
		senderAvatar: selfAvatar(),
		targetId,
		kind,
		payload: enrichedPayload,
		createdAt: Math.floor(Date.now() / 1000)
	};
	try {
		broadcastChannel?.postMessage(localEnvelope);
	} catch {}
	const accountId = friendsState.accountId;
	if (!accountId) {
		if (throwOnRemoteError) throw new Error("Conecte-se à rede social antes de chamar por voz.");
		return;
	}
	try {
		if (kind === "invite") {
			await socialVoiceInvite(accountId, targetId, roomId);
		} else {
			await socialVoiceSignal(accountId, targetId, roomId, kind, enrichedPayload);
		}
		remoteSignalingAvailable = true;
		signalingNotice = "";
	} catch (err) {
		const msg = String(err);
		console.warn("Luxmc voice sendSignal error:", kind, msg);
		if (msg.includes("Unknown action") || msg.includes("404")) {
			signalingNotice = "Atualize o portal do Luxmc para ativar chamadas remotas entre amigos.";
		} else if (kind === "offer" || kind === "answer") {
			signalingNotice = `Erro ao conectar chamada (${kind}): ${msg}`;
		}
		if (throwOnRemoteError) throw err;
	}
}

function upsertParticipant(peer: Partial<VoiceParticipant> & { id: string; username: string }) {
	if (!peer.id || peer.id === selfId()) return;
	const relayOrP2P = relayPeers.has(peer.id) || isPeerP2PConnected(peer.id);
	const resolvedStatus: VoiceParticipant["status"] | undefined =
		relayOrP2P && (!peer.status || peer.status === "connecting" || peer.status === "calling")
			? "connected"
			: peer.status;
	const existing = participants.find((item) => item.id === peer.id);
	if (existing) {
		participants = participants.map((item) =>
			item.id === peer.id
				? {
						...item,
						...peer,
						status: resolvedStatus ?? (relayOrP2P ? "connected" : item.status),
						displayName: peer.displayName ?? item.displayName ?? null,
						avatarUrl: peer.avatarUrl !== undefined ? peer.avatarUrl : item.avatarUrl,
						banner: peer.banner !== undefined ? peer.banner : item.banner ?? null
					}
				: item
		);
	} else {
		const knownFriend = friendsState.list.find((f) => f.id === peer.id);
		participants = [
			...participants,
			{
				id: peer.id,
				username: peer.username,
				displayName: peer.displayName ?? knownFriend?.displayName ?? null,
				avatarUrl: peer.avatarUrl ?? knownFriend?.avatarUrl ?? null,
				banner: peer.banner ?? knownFriend?.cardBackground ?? null,
				status: resolvedStatus ?? (relayOrP2P ? "connected" : "connecting"),
				muted: peer.muted ?? false,
				speaking: peer.speaking ?? false,
				screenSharing: peer.screenSharing ?? false,
				volume: peer.volume ?? savedPeerVolumes[peer.id] ?? 100,
				pingMs: peer.pingMs ?? null
			}
		];
	}
}

function enqueuePeerSignal(peerId: string, task: () => Promise<void>) {
	const prev = peerSendQueues.get(peerId) ?? Promise.resolve();
	const next = prev.then(task, task).finally(() => {
		if (peerSendQueues.get(peerId) === next) {
			peerSendQueues.delete(peerId);
		}
	});
	peerSendQueues.set(peerId, next);
	return next;
}

function flushOutgoingIce(peerId: string) {
	holdingOutgoingIce.delete(peerId);
	const queued = pendingOutgoingIce.get(peerId);
	if (!queued?.length) return;
	pendingOutgoingIce.delete(peerId);
	for (const candidate of queued) {
		void enqueuePeerSignal(peerId, () => sendSignal(peerId, "ice", { candidate }));
	}
}

function clearPeerWatchdog(peerId: string) {
	const timer = peerWatchdogs.get(peerId);
	if (timer) {
		clearTimeout(timer);
		peerWatchdogs.delete(peerId);
	}
}

function markPeerConnected(peerId: string, peerName: string, pc: RTCPeerConnection) {
	clearPeerWatchdog(peerId);
	peerIceRestarts.delete(peerId);
	if (signalingNotice.includes("NAT")) {
		signalingNotice = "";
	}
	upsertParticipant({ id: peerId, username: peerName, status: "connected" });
	void applySenderQualityParams(pc);
}

function schedulePeerIceRestart(
	peerId: string,
	peerName: string,
	peerAvatar: string | null,
	pc: RTCPeerConnection,
	delayMs = 2000
) {
	const attempts = peerIceRestarts.get(peerId) ?? 0;
	if (attempts >= 3) {
		if (!relayPeers.has(peerId)) {
			signalingNotice = "Conexão P2P bloqueada pelo NAT/roteador. Verifique firewall ou configure TURN no portal.";
		}
		return;
	}
	clearPeerWatchdog(peerId);
	peerWatchdogs.set(
		peerId,
		setTimeout(() => {
			peerWatchdogs.delete(peerId);
			if (peerConnections.get(peerId) !== pc) return;
			if (
				pc.connectionState === "connected" ||
				pc.iceConnectionState === "connected" ||
				pc.iceConnectionState === "completed" ||
				pc.connectionState === "closed"
			) {
				return;
			}
			peerIceRestarts.set(peerId, attempts + 1);
			try {
				pc.restartIce();
			} catch {}
			void negotiateWithPeer(peerId, peerName, peerAvatar, true);
		}, delayMs)
	);
}

function cleanupPeer(peerId: string) {
	if (!isSafePeerId(peerId)) return;
	peersNeedingRelay.delete(peerId);
	clearPeerWatchdog(peerId);
	peerIceRestarts.delete(peerId);
	peerReceivingP2PAudio.delete(peerId);
	peerReceivingP2PVideo.delete(peerId);
	peerSendingP2PVideo.delete(peerId);
	peerLastOutboundVideoFrames.delete(peerId);
	peerRelayAudioLastRate.delete(peerId);
	peerLastInboundVideoFrames.delete(peerId);
	peerRelayAudioRates.delete(peerId);
	peerLastInboundAudioBytes.delete(peerId);
	holdingOutgoingIce.delete(peerId);
	pendingOutgoingIce.delete(peerId);
	peerSendQueues.delete(peerId);
	makingOfferPeers.delete(peerId);
	pendingNegotiationPeers.delete(peerId);
	const pc = peerConnections.get(peerId);
	if (pc) {
		pc.onicecandidate = null;
		pc.ontrack = null;
		pc.onconnectionstatechange = null;
		pc.oniceconnectionstatechange = null;
		pc.close();
		peerConnections.delete(peerId);
	}
	pendingIceCandidates.delete(peerId);
	for (const [key, audio] of Array.from(remoteAudioElements.entries())) {
		if (key === peerId || key.startsWith(`${peerId}:`)) {
			clearRemoteSinkProbes(key);
			remoteSinkMachines.delete(key);
			audio.srcObject = null;
			audio.remove();
			remoteAudioElements.delete(key);
		}
	}
	relayVoiceLastFrameAt.delete(peerId);
	relayScreenLastFrameAt.delete(peerId);
	relayPeers.delete(peerId);
	relayPlaybackCursor.delete(peerId);
	peerReceivingRelayVoiceAudio.delete(peerId);
	clearRemoteScreenFrame(peerId);
	const voiceRelayGain = relayPeerGainNodes.get(peerId);
	if (voiceRelayGain) {
		try { voiceRelayGain.disconnect(); } catch {}
		relayPeerGainNodes.delete(peerId);
	}
	for (const [key, audio] of Array.from(remoteScreenAudioElements.entries())) {
		if (key === peerId || key.startsWith(`${peerId}:`)) {
			clearRemoteSinkProbes(key);
			remoteSinkMachines.delete(key);
			audio.srcObject = null;
			audio.remove();
			remoteScreenAudioElements.delete(key);
		}
	}
	relayScreenAudioCursor.delete(peerId);
	peerReceivingRelayScreenAudio.delete(peerId);
	const scrGain = relayScreenAudioGainNodes.get(peerId);
	if (scrGain) {
		try { scrGain.disconnect(); } catch {}
		relayScreenAudioGainNodes.delete(peerId);
	}
	if (remoteScreenHasAudio[peerId]) {
		const nextAud = { ...remoteScreenHasAudio };
		delete nextAud[peerId];
		remoteScreenHasAudio = nextAud;
	}
	if (remoteStreamStats[peerId]) {
		const nextSt = { ...remoteStreamStats };
		delete nextSt[peerId];
		remoteStreamStats = nextSt;
	}
	for (const [key, prevSource] of Array.from(remoteSourceNodes.entries())) {
		if (key === peerId || key.startsWith(`${peerId}:`)) {
			try { prevSource.disconnect(); } catch {}
			remoteSourceNodes.delete(key);
		}
	}
	for (const [key, prevGain] of Array.from(remoteGainNodes.entries())) {
		if (key === peerId || key.startsWith(`${peerId}:`)) {
			try { prevGain.disconnect(); } catch {}
			remoteGainNodes.delete(key);
		}
	}
	remoteAnalysers.delete(peerId);
	for (const key of Array.from(remoteInputAnalysers.keys())) {
		if (key === peerId || key.startsWith(`${peerId}:`)) remoteInputAnalysers.delete(key);
	}
	if (remoteScreenStreams[peerId]) {
		const next = { ...remoteScreenStreams };
		delete next[peerId];
		remoteScreenStreams = next;
	}
	if (activeScreenPeerId === peerId) {
		activeScreenPeerId = localScreenStream ? "local" : Object.keys(remoteScreenStreams)[0] ?? null;
	}
	participants = participants.filter((p) => p.id !== peerId);
}

function createPeerConnection(peerId: string, peerName: string, peerAvatar: string | null): RTCPeerConnection {
	const existing = peerConnections.get(peerId);
	if (existing && existing.connectionState !== "closed") return existing;

	const linuxWebKit = isLinuxWebKitEnv();
	const pc = new RTCPeerConnection(
		linuxWebKit
			? {
					iceServers: activeIceServers,
					bundlePolicy: "max-bundle"
				}
			: {
					iceServers: activeIceServers,
					iceCandidatePoolSize: 4,
					bundlePolicy: "max-bundle",
					rtcpMuxPolicy: "require"
				}
	);
	peerConnections.set(peerId, pc);
	upsertParticipant({ id: peerId, username: peerName, avatarUrl: peerAvatar, status: "connecting" });

	clearPeerWatchdog(peerId);
	peerWatchdogs.set(
		peerId,
		setTimeout(() => {
			peerWatchdogs.delete(peerId);
			if (peerConnections.get(peerId) !== pc) return;
			if (
				pc.connectionState !== "connected" &&
				pc.iceConnectionState !== "connected" &&
				pc.iceConnectionState !== "completed" &&
				(isRoomHost || !isPolitePeer(peerId))
			) {
				schedulePeerIceRestart(peerId, peerName, peerAvatar, pc, 200);
			}
		}, 10000)
	);

	if (localAudioStream && localAudioStream.getAudioTracks().length > 0) {
		for (const track of localAudioStream.getAudioTracks()) {
			pc.addTrack(track, localAudioStream);
		}
	} else {
		try {
			pc.addTransceiver("audio", { direction: "sendrecv" });
		} catch {}
	}
	if (localScreenStream) {
		for (const track of localScreenStream.getTracks()) {
			pc.addTrack(track, localScreenStream);
		}
	}

	pc.onicecandidate = (event) => {
		if (event.candidate) {
			const candidate = event.candidate.toJSON();
			if (holdingOutgoingIce.has(peerId)) {
				const list = pendingOutgoingIce.get(peerId) ?? [];
				list.push(candidate);
				pendingOutgoingIce.set(peerId, list);
			} else {
				void enqueuePeerSignal(peerId, () => sendSignal(peerId, "ice", { candidate }));
			}
		}
	};

	pc.oniceconnectionstatechange = () => {
		if (pc.iceConnectionState === "connected" || pc.iceConnectionState === "completed") {
			markPeerConnected(peerId, peerName, pc);
		} else if (pc.iceConnectionState === "failed") {
			schedulePeerIceRestart(peerId, peerName, peerAvatar, pc, 1500);
		} else if (pc.iceConnectionState === "disconnected") {
			schedulePeerIceRestart(peerId, peerName, peerAvatar, pc, 4000);
		}
	};

	pc.onconnectionstatechange = () => {
		if (pc.connectionState === "connected") {
			markPeerConnected(peerId, peerName, pc);
		} else if (pc.connectionState === "failed") {
			schedulePeerIceRestart(peerId, peerName, peerAvatar, pc, 1500);
		} else if (pc.connectionState === "closed") {
			cleanupPeer(peerId);
		}
	};

	pc.ontrack = (event) => {
		if (event.track.kind === "audio") {
			const trackKey = `${peerId}:${event.track.id}`;
			// Always isolate the single audio track in its own MediaStream — passing a mixed
			// video+audio stream to <audio> silently stalls playback on Linux WebKitGTK.
			const trackStream = new MediaStream([event.track]);
			const isScreenAudio = Boolean(
				event.streams?.[0]?.getVideoTracks().length ||
					(remoteScreenStreams[peerId] &&
						Array.from(remoteAudioElements.keys()).some((k) => k === peerId || k.startsWith(`${peerId}:`)))
			);
			const targetMap = isScreenAudio ? remoteScreenAudioElements : remoteAudioElements;
			let audio = targetMap.get(trackKey);
			if (!audio) {
				audio = document.createElement("audio");
				audio.autoplay = true;
				audio.setAttribute("playsinline", "true");
				audio.style.cssText = "position:fixed;width:1px;height:1px;opacity:0.001;pointer-events:none;right:0;bottom:0;";
				document.body.appendChild(audio);
				targetMap.set(trackKey, audio);
			}
			const currentPeer = participants.find((p) => p.id === peerId);
			const desiredGain = isScreenAudio
				? Math.min(1, effectiveScreenAudioGain(peerId))
				: deafened
					? 0
					: Math.min(1, (currentPeer?.volume ?? 100) / 100);
			const muteForRelayDup =
				(isScreenAudio && isLinuxWebKitEnv() && relayScreenIsLive(peerId)) ||
				(!isScreenAudio && isLinuxWebKitEnv() && relayVoiceIsLive(peerId));
			audio.srcObject = trackStream;
			audio.muted = deafened || (isScreenAudio && Boolean(screenAudioMuted[peerId])) || muteForRelayDup;
			audio.volume = desiredGain;
			if (isScreenAudio && isSafePeerId(peerId)) {
				remoteScreenHasAudio = { ...remoteScreenHasAudio, [peerId]: true };
			}
			audio.oncanplay = () => {
				void audio?.play().catch(() => {});
			};
			event.track.onunmute = () => {
				void audio?.play().catch(() => {});
			};
			ensureAudioUnlockListener();
			void audio.play().catch(() => {});
			if (isLinuxWebKitEnv()) {
				// On Linux WebKitGTK/PipeWire, hidden <audio> WebRTC sinks are frequently silent.
				// Route the remote WebRTC MediaStream directly through playbackAudioContext -> GainNode -> destination
				// so direct P2P voice & screen audio are always audible even without relay PCM.
				const pCtx = ensurePlaybackAudioContext();
				if (pCtx) {
					try {
						const oldSrc = remoteSourceNodes.get(trackKey);
						if (oldSrc) {
							try { oldSrc.disconnect(); } catch {}
						}
						const oldGain = remoteGainNodes.get(trackKey);
						if (oldGain) {
							try { oldGain.disconnect(); } catch {}
						}
						const src = pCtx.createMediaStreamSource(trackStream);
						const gain = pCtx.createGain();
						gain.gain.value = 0;
						src.connect(gain);
						gain.connect(pCtx.destination);
						const sinkAnalyser = pCtx.createAnalyser();
						sinkAnalyser.fftSize = 256;
						sinkAnalyser.smoothingTimeConstant = 0.75;
						gain.connect(sinkAnalyser);
						const inputAnalyser = pCtx.createAnalyser();
						inputAnalyser.fftSize = 256;
						inputAnalyser.smoothingTimeConstant = 0.75;
						src.connect(inputAnalyser);
						remoteInputAnalysers.set(trackKey, inputAnalyser);
						if (!isScreenAudio && !remoteAnalysers.has(peerId)) {
							remoteAnalysers.set(peerId, {
								analyser: sinkAnalyser,
								data: new Uint8Array(new ArrayBuffer(sinkAnalyser.frequencyBinCount))
							});
						}
						routeNativeOutputWhenActive();
						remoteSourceNodes.set(trackKey, src);
						remoteGainNodes.set(trackKey, gain);
						void pCtx.resume().catch(() => {});
						remoteSinkMachines.set(trackKey, initialRemoteAudioSinkMachine());
						startRemoteSinkWatchdog(trackKey, audio, peerId, sinkAnalyser, isScreenAudio);
					} catch {
						// If WebAudio capture of WebRTC MediaStream throws on this WebKit build, keep <audio> unmuted as fallback
					}
				}
			} else if (!isScreenAudio) {
				const ctx = ensureAudioContext();
				if (ctx) {
					try {
						const oldSrc = remoteSourceNodes.get(trackKey);
						if (oldSrc) {
							try { oldSrc.disconnect(); } catch {}
						}
						const src = ctx.createMediaStreamSource(trackStream);
						const analyser = ctx.createAnalyser();
						analyser.fftSize = 256;
						analyser.smoothingTimeConstant = 0.75;
						src.connect(analyser);
						remoteSourceNodes.set(trackKey, src);
						if (!remoteAnalysers.has(peerId)) {
							remoteAnalysers.set(peerId, {
								analyser,
								data: new Uint8Array(new ArrayBuffer(analyser.frequencyBinCount))
							});
						}
					} catch {}
				}
			}
			event.track.onended = () => {
				clearRemoteSinkProbes(trackKey);
				remoteSinkMachines.delete(trackKey);
				if (!isScreenAudio) remoteAnalysers.delete(peerId);
				const el = targetMap.get(trackKey);
				if (el) {
					el.srcObject = null;
					el.remove();
					targetMap.delete(trackKey);
				}
				if (isScreenAudio) {
					const stillHas = Array.from(remoteScreenAudioElements.keys()).some(
						(k) => k === peerId || k.startsWith(`${peerId}:`)
					);
					if (!stillHas && !peerReceivingRelayScreenAudio.has(peerId)) {
						const nextAud = { ...remoteScreenHasAudio };
						delete nextAud[peerId];
						remoteScreenHasAudio = nextAud;
					}
				}
				const srcNode = remoteSourceNodes.get(trackKey);
				if (srcNode) {
					try { srcNode.disconnect(); } catch {}
					remoteSourceNodes.delete(trackKey);
				}
				const gNode = remoteGainNodes.get(trackKey);
				if (gNode) {
					try { gNode.disconnect(); } catch {}
					remoteGainNodes.delete(trackKey);
				}
			};
		} else if (event.track.kind === "video" && isSafePeerId(peerId)) {
			// Request minimum playout/jitter buffer latency for 60-120 FPS screen shares
			try {
				const recv = event.receiver as RTCRtpReceiver & {
					playoutDelayHint?: number;
					jitterBufferTarget?: number;
				};
				if ("playoutDelayHint" in recv) recv.playoutDelayHint = 0;
				if ("jitterBufferTarget" in recv) recv.jitterBufferTarget = 0;
			} catch {}
			const videoStream = new MediaStream([event.track]);
			remoteScreenStreams = { ...remoteScreenStreams, [peerId]: videoStream };
			activeScreenPeerId = peerId;
			upsertParticipant({ id: peerId, username: peerName, screenSharing: true });
			event.track.onunmute = () => {
				remoteScreenStreams = { ...remoteScreenStreams, [peerId]: new MediaStream([event.track]) };
				upsertParticipant({ id: peerId, username: peerName, screenSharing: true });
			};
			event.track.onended = () => {
				const next = { ...remoteScreenStreams };
				delete next[peerId];
				remoteScreenStreams = next;
				if (remoteStreamStats[peerId]) {
					const nextSt = { ...remoteStreamStats };
					delete nextSt[peerId];
					remoteStreamStats = nextSt;
				}
				upsertParticipant({ id: peerId, username: peerName, screenSharing: false });
				if (activeScreenPeerId === peerId) {
					activeScreenPeerId = localScreenStream ? "local" : Object.keys(next)[0] ?? null;
				}
			};
		}
	};

	return pc;
}

async function flushPendingIce(peerId: string, pc: RTCPeerConnection) {
	const queued = pendingIceCandidates.get(peerId);
	if (!queued?.length) return;
	pendingIceCandidates.delete(peerId);
	for (const cand of queued) {
		try {
			await pc.addIceCandidate(cand);
		} catch {}
	}
}

function isPolitePeer(peerId: string): boolean {
	return selfId() < peerId;
}

function flushPendingNegotiation(peerId: string) {
	if (!pendingNegotiationPeers.has(peerId)) return;
	const pc = peerConnections.get(peerId);
	if (!pc || pc.signalingState !== "stable" || makingOfferPeers.has(peerId)) return;
	pendingNegotiationPeers.delete(peerId);
	const peer = participants.find((p) => p.id === peerId);
	if (peer) {
		void negotiateWithPeer(peerId, peer.username, peer.avatarUrl);
	}
}

async function negotiateWithPeer(peerId: string, peerName: string, peerAvatar: string | null, iceRestart = false) {
	const pc = createPeerConnection(peerId, peerName, peerAvatar);
	if (makingOfferPeers.has(peerId) || (!iceRestart && pc.signalingState !== "stable")) {
		pendingNegotiationPeers.add(peerId);
		return;
	}
	makingOfferPeers.add(peerId);
	try {
		preferHardwareVideoCodecs(pc);
		const offer = await pc.createOffer({ iceRestart });
		if (pc.signalingState !== "stable" && !iceRestart) {
			pendingNegotiationPeers.add(peerId);
			return;
		}
		const tunedSdp = offer.sdp ? tuneOpusSdp(offer.sdp) : offer.sdp;
		holdingOutgoingIce.add(peerId);
		try {
			await pc.setLocalDescription({ type: offer.type, sdp: tunedSdp });
		} catch {
			await pc.setLocalDescription(offer);
		}
		await applySenderQualityParams(pc);
		await enqueuePeerSignal(peerId, () =>
			sendSignal(peerId, "offer", { sdp: pc.localDescription?.sdp ?? tunedSdp, type: offer.type })
		);
		flushOutgoingIce(peerId);
	} catch (err) {
		console.warn("Luxmc voice negotiate error:", err);
	} finally {
		flushOutgoingIce(peerId);
		makingOfferPeers.delete(peerId);
		if (pc.signalingState === "stable") {
			flushPendingNegotiation(peerId);
		}
	}
}

async function handleSignalEvent(event: VoiceSignalEvent) {
	if (event.senderId === selfId()) return;
	notePeerRelayNeed(event.senderId, event.payload);

	if (event.kind === "invite") {
		if (active && roomId === event.roomId) return;
		const ageSec = event.createdAt ? Math.floor(Date.now() / 1000) - event.createdAt : 0;
		if (ageSec > 75) return;
		const senderProf = extractSenderProfile(event);
		const senderAvatar = senderProf.avatarUrl ?? event.senderAvatar;
		const mutuallyCalling = active && participants.some((p) => p.id === event.senderId && p.status === "calling");
		if (mutuallyCalling) {
			if (selfId() > event.senderId) {
				incomingInvite = null; stopIncomingRingtone();
				await voiceChat.joinOrCreateRoom(event.roomId);
				upsertParticipant({
					id: event.senderId,
					username: event.senderName,
					displayName: senderProf.displayName,
					avatarUrl: senderAvatar,
					banner: senderProf.banner,
					status: "connecting"
				});
				hydrateParticipantProfile(event.senderId);
				await sendSignal(event.senderId, "accept", { roomId: event.roomId });
			}
			return;
		}
		incomingInvite = {
			id: event.id,
			roomId: event.roomId,
			senderId: event.senderId,
			senderName: senderProf.displayName || event.senderName,
			senderAvatar,
			senderBanner: senderProf.banner ?? null,
			receivedAt: Date.now()
		};
		startIncomingRingtone();
		return;
	}

	if (!active || event.roomId !== roomId) return;

	if (event.kind === "accept") {
		const senderProf = extractSenderProfile(event);
		const senderAvatar = senderProf.avatarUrl ?? event.senderAvatar;
		const existingOthers = participants.filter((p) => p.id !== event.senderId && p.status !== "calling");
		upsertParticipant({
			id: event.senderId,
			username: event.senderName,
			displayName: senderProf.displayName,
			avatarUrl: senderAvatar,
			banner: senderProf.banner,
			status: "connecting"
		});
		hydrateParticipantProfile(event.senderId);
		if (existingOthers.length > 0) {
			const peersPayload = existingOthers.map((p) => ({
				needsRelayAudio: peersNeedingRelay.has(p.id),
				id: p.id,
				username: p.username,
				displayName: p.displayName ?? null,
				avatarUrl: p.avatarUrl && p.avatarUrl.length <= 16384 ? p.avatarUrl : null,
				banner: p.banner && p.banner.length <= 16384 ? p.banner : null
			}));
			await sendSignal(event.senderId, "room_peers", { peers: peersPayload });
			const newPeerPayload = [{
				needsRelayAudio: peersNeedingRelay.has(event.senderId),
				id: event.senderId,
				username: event.senderName,
				displayName: senderProf.displayName ?? null,
				avatarUrl: senderAvatar && senderAvatar.length <= 16384 ? senderAvatar : null,
				banner: senderProf.banner && senderProf.banner.length <= 16384 ? senderProf.banner : null
			}];
			for (const other of existingOthers) {
				await sendSignal(other.id, "room_peers", { peers: newPeerPayload });
			}
		}
		await negotiateWithPeer(event.senderId, event.senderName, senderAvatar);
		if (screenSharing && localScreenStream) {
			await sendSignal(event.senderId, "screen_state", { sharing: true });
		}
		return;
	}

	if (event.kind === "room_peers") {
		const rawPeers = Array.isArray(event.payload?.peers) ? event.payload.peers : [];
		for (const item of rawPeers) {
			if (!item || typeof item !== "object") continue;
			const p = item as Record<string, unknown>;
			const pid = typeof p.id === "string" ? p.id : "";
			const puname = typeof p.username === "string" ? p.username : "Jogador";
			if (!pid || pid === selfId()) continue;
			notePeerRelayNeed(pid, p);
			const alreadyKnown = participants.some((existing) => existing.id === pid && existing.status !== "calling");
			upsertParticipant({
				id: pid,
				username: puname,
				displayName: typeof p.displayName === "string" ? p.displayName : undefined,
				avatarUrl: typeof p.avatarUrl === "string" ? p.avatarUrl : undefined,
				banner: typeof p.banner === "string" ? p.banner : undefined,
				status: alreadyKnown ? undefined : "connecting"
			});
			hydrateParticipantProfile(pid);
			if (!peerConnections.has(pid) && selfId() < pid) {
				await negotiateWithPeer(pid, puname, typeof p.avatarUrl === "string" ? p.avatarUrl : null);
				if (screenSharing && localScreenStream) {
					await sendSignal(pid, "screen_state", { sharing: true });
				}
			}
		}
		return;
	}

	if (event.kind === "decline") {
		cleanupPeer(event.senderId);
		return;
	}

	if (event.kind === "leave") {
		cleanupPeer(event.senderId);
		return;
	}

	if (event.kind === "screen_state") {
		const sharing = Boolean(event.payload.sharing);
		upsertParticipant({ id: event.senderId, username: event.senderName, screenSharing: sharing });
		if (!sharing && remoteScreenStreams[event.senderId]) {
			const next = { ...remoteScreenStreams };
			delete next[event.senderId];
			remoteScreenStreams = next;
			if (activeScreenPeerId === event.senderId) {
				activeScreenPeerId = localScreenStream ? "local" : Object.keys(next)[0] ?? null;
			}
		}
		return;
	}

	if (event.kind === "offer") {
		const sdp = typeof event.payload.sdp === "string" ? event.payload.sdp : "";
		if (!sdp) return;
		const senderProf = extractSenderProfile(event);
		const senderAvatar = senderProf.avatarUrl ?? event.senderAvatar;
		upsertParticipant({
			id: event.senderId,
			username: event.senderName,
			displayName: senderProf.displayName,
			avatarUrl: senderAvatar,
			banner: senderProf.banner
		});
		hydrateParticipantProfile(event.senderId);
		const pc = createPeerConnection(event.senderId, event.senderName, senderAvatar);
		const offerCollision = makingOfferPeers.has(event.senderId) || pc.signalingState !== "stable";
		if (offerCollision) {
			if (!isPolitePeer(event.senderId)) return;
			try {
				await pc.setLocalDescription({ type: "rollback" });
			} catch {}
		}
		await pc.setRemoteDescription({ type: "offer", sdp });
		await flushPendingIce(event.senderId, pc);
		if (!localAudioStream || localAudioStream.getAudioTracks().every((t) => t.readyState !== "live")) {
			await acquireMicrophone(Boolean(localAudioStream));
		}
		const localTracks = localAudioStream?.getAudioTracks().filter((t) => t.readyState === "live") ?? [];
		if (localTracks.length > 0) {
			const hasLiveAudioSender = pc.getTransceivers().some(
				(t) =>
					(t.sender?.track?.kind === "audio" || t.receiver?.track?.kind === "audio") &&
					Boolean(t.sender?.track) &&
					(t.direction === "sendrecv" || t.direction === "sendonly")
			);
			if (!hasLiveAudioSender) {
				const audioTransceiver = pc.getTransceivers().find(
					(t) => t.sender?.track?.kind === "audio" || t.receiver?.track?.kind === "audio"
				);
				if (audioTransceiver) {
					try { await audioTransceiver.sender.replaceTrack(localTracks[0]); } catch {}
					if (audioTransceiver.direction !== "sendrecv" && audioTransceiver.direction !== "sendonly") {
						try { audioTransceiver.direction = "sendrecv"; } catch {}
						pendingNegotiationPeers.add(event.senderId);
					}
				} else {
					pc.addTrack(localTracks[0], localAudioStream!);
					pendingNegotiationPeers.add(event.senderId);
				}
			}
		}
		const answer = await pc.createAnswer();
		const tunedSdp = answer.sdp ? tuneOpusSdp(answer.sdp) : answer.sdp;
		holdingOutgoingIce.add(event.senderId);
		try {
			try {
				await pc.setLocalDescription({ type: answer.type, sdp: tunedSdp });
			} catch {
				await pc.setLocalDescription(answer);
			}
			await applySenderQualityParams(pc);
			await enqueuePeerSignal(event.senderId, () =>
				sendSignal(event.senderId, "answer", { sdp: pc.localDescription?.sdp ?? tunedSdp, type: answer.type })
			);
		} finally {
			flushOutgoingIce(event.senderId);
		}
		flushPendingNegotiation(event.senderId);
		return;
	}

	if (event.kind === "answer") {
		const sdp = typeof event.payload.sdp === "string" ? event.payload.sdp : "";
		const senderProf = extractSenderProfile(event);
		if (senderProf.displayName || senderProf.avatarUrl || senderProf.banner) {
			upsertParticipant({
				id: event.senderId,
				username: event.senderName,
				displayName: senderProf.displayName,
				avatarUrl: senderProf.avatarUrl ?? event.senderAvatar,
				banner: senderProf.banner
			});
		}
		hydrateParticipantProfile(event.senderId);
		const pc = peerConnections.get(event.senderId);
		if (!pc || !sdp || pc.signalingState !== "have-local-offer") return;
		await pc.setRemoteDescription({ type: "answer", sdp });
		await flushPendingIce(event.senderId, pc);
		await applySenderQualityParams(pc);
		flushPendingNegotiation(event.senderId);
		return;
	}

	if (event.kind === "ice") {
		const single = event.payload.candidate as RTCIceCandidateInit | undefined;
		const batch = Array.isArray(event.payload.candidates)
			? (event.payload.candidates as RTCIceCandidateInit[])
			: [];
		const incomingCandidates = single ? [single, ...batch] : batch;
		if (incomingCandidates.length === 0) return;
		const pc = peerConnections.get(event.senderId);
		if (!pc || !pc.remoteDescription) {
			const list = pendingIceCandidates.get(event.senderId) ?? [];
			list.push(...incomingCandidates);
			pendingIceCandidates.set(event.senderId, list);
			return;
		}
		for (const candidate of incomingCandidates) {
			try {
				await pc.addIceCandidate(candidate);
			} catch {}
		}
	}
}

async function pollSignals() {
	if (!pollingRunning) return;
	if (incomingInvite && Date.now() - incomingInvite.receivedAt > 60000) {
		incomingInvite = null; stopIncomingRingtone();
	}
	const accountId = friendsState.accountId;
	if (accountId && friendsState.me) {
		try {
			const events = await socialVoicePoll(accountId, active ? roomId : undefined);
			pollFailures = 0;
			remoteSignalingAvailable = true;
			signalingNotice = "";
			const order: Record<string, number> = {
				invite: 0,
				accept: 1,
				room_peers: 2,
				offer: 3,
				answer: 4,
				ice: 5,
				screen_state: 6,
				leave: 7,
				decline: 8
			};
			const ordered = [...events].sort(
				(a, b) => a.createdAt - b.createdAt || (order[a.kind] ?? 9) - (order[b.kind] ?? 9)
			);
			for (const ev of ordered) {
				try {
					await handleSignalEvent(ev);
				} catch (sigErr) {
					console.warn("Luxmc voice signal error:", sigErr);
				}
			}
		} catch (err) {
			pollFailures += 1;
			if (String(err).includes("Unknown action")) {
				signalingNotice = "Publique o site (publicar-site.cmd) para ativar chamadas remotas entre amigos.";
			}
		}
	}
	if (pollingRunning) {
		const hidden = typeof document !== "undefined" && document.hidden;
		const backoff = pollFailures > 0 ? Math.min(30000, 3000 * Math.min(pollFailures, 6)) : 0;
		const allP2PConnected = active && participants.length > 0 && participants.every((p) => isPeerP2PConnected(p.id));
		const delay = backoff || (active ? (allP2PConnected ? 4500 : 1800) : hidden ? 30000 : 10000);
		pollTimer = setTimeout(() => void pollSignals(), delay);
	}
}

export const voiceChat = {
	get active() { return active; },
	get panelOpen() { return panelOpen; },
	set panelOpen(value: boolean) { panelOpen = value; },
	get roomId() { return roomId; },
	get muted() { return muted; },
	get deafened() { return deafened; },
	get localSpeaking() { return localSpeaking; },
	get localAudioLevel() { return localAudioLevel; },
	get screenSharing() { return screenSharing; },
	get localScreenStream() { return localScreenStream; },
	get localScreenFrameUrl() { return localScreenFrameUrl; },
	get remoteScreenStreams() { return remoteScreenStreams; },
	get remoteScreenFrameUrls() { return remoteScreenFrameUrls; },
	get activeScreenPeerId() { return activeScreenPeerId; },
	set activeScreenPeerId(id: string | null) { activeScreenPeerId = id; },
	get participants() { return participants; },
	get incomingInvite() { return incomingInvite; },
	get micError() { return micError; },
	get micPermissionDenied() { return micPermissionDenied; },
	get screenError() { return screenError; },
	get signalingNotice() { return signalingNotice; },
	async retryPermissions() {
		micError = "";
		micPermissionDenied = false;
		screenError = "";
		await acquireMicrophone(true);
	},
	clearPermissionErrors() {
		micError = "";
		micPermissionDenied = false;
		screenError = "";
	},
	get screenSettings() { return screenSettings; },
	get audioSettings() { return audioSettings; },
	get audioDevices() { return audioDevices; },
	get outputDevices() { return outputDevices; },
	get outputDeviceError() { return outputDeviceError; },
	get outputDeviceStatus() { return outputDeviceStatus; },
	get micTestActive() { return micTestActive; },
	get pttPressed() { return pttPressed; },
	get activeStreamStats() { return activeStreamStats; },
	get remoteStreamStats() { return remoteStreamStats; },
	get localScreenAudioMode() { return localScreenAudioMode; },
	get remoteScreenHasAudio() { return remoteScreenHasAudio; },
	get screenAudioVolumes() { return screenAudioVolumes; },
	get screenAudioMuted() { return screenAudioMuted; },
	setScreenAudioVolume(peerId: string, volume: number) {
		if (!isSafePeerId(peerId)) return;
		const clamped = Math.max(0, Math.min(200, Math.round(volume)));
		screenAudioVolumes = { ...screenAudioVolumes, [peerId]: clamped };
		if (clamped > 0 && screenAudioMuted[peerId]) {
			screenAudioMuted = { ...screenAudioMuted, [peerId]: false };
		}
		const gain = effectiveScreenAudioGain(peerId);
		const muteForRelayDup = isLinuxWebKitEnv() && relayScreenIsLive(peerId);
		for (const [key, audio] of remoteScreenAudioElements.entries()) {
			if (key === peerId || key.startsWith(`${peerId}:`)) {
				audio.muted = deafened || Boolean(screenAudioMuted[peerId]) || muteForRelayDup;
				audio.volume = Math.min(1, gain);
			}
		}
		const relayGain = relayScreenAudioGainNodes.get(peerId);
		if (relayGain) relayGain.gain.value = gain;
	},
	toggleScreenAudioMute(peerId: string) {
		if (!isSafePeerId(peerId)) return;
		const nextMuted = !screenAudioMuted[peerId];
		screenAudioMuted = { ...screenAudioMuted, [peerId]: nextMuted };
		const gain = effectiveScreenAudioGain(peerId);
		const muteForRelayDup = isLinuxWebKitEnv() && relayScreenIsLive(peerId);
		for (const [key, audio] of remoteScreenAudioElements.entries()) {
			if (key === peerId || key.startsWith(`${peerId}:`)) {
				audio.muted = deafened || nextMuted || muteForRelayDup;
				audio.volume = Math.min(1, gain);
			}
		}
		const relayGain = relayScreenAudioGainNodes.get(peerId);
		if (relayGain) relayGain.gain.value = gain;
	},
	get captureSources() { return captureSources; },
	get selectedSourceId() { return selectedSourceId; },
	set selectedSourceId(id: string) { selectedSourceId = id; },
	get loadingSources() { return loadingSources; },
	get nativeScreenActive() { return nativeScreenActive; },
	get localPreviewVisible() { return localPreviewVisible; },
	set localPreviewVisible(val: boolean) { localPreviewVisible = val; },
	get isHost() { return isRoomHost; },
	get screenPickerRequested() { return screenPickerRequested; },
	set screenPickerRequested(val: boolean) { screenPickerRequested = val; },
	get activeScreenStream(): MediaStream | null {
		if (activeScreenPeerId === "local") return localScreenStream;
		if (activeScreenPeerId && remoteScreenStreams[activeScreenPeerId]) {
			return remoteScreenStreams[activeScreenPeerId];
		}
		if (localScreenStream) return localScreenStream;
		const first = Object.values(remoteScreenStreams)[0];
		return first ?? null;
	},

	startListener() {
		if (pollingRunning) return;
		pollingRunning = true;
		pollFailures = 0;
		remoteSignalingAvailable = true;
		if (typeof BroadcastChannel !== "undefined" && !broadcastChannel) {
			broadcastChannel = new BroadcastChannel("luxmc-voice-signaling");
			broadcastChannel.onmessage = (msg) => {
				const data = msg.data as (VoiceSignalEvent & { targetId?: string }) | undefined;
				if (!data || (data.targetId && data.targetId !== selfId())) return;
				void handleSignalEvent(data);
			};
		}
		void pollSignals();
	},

	stopListener() {
		pollingRunning = false;
		clearTimeout(pollTimer);
		if (broadcastChannel) {
			broadcastChannel.close();
			broadcastChannel = null;
		}
	},

	async joinOrCreateRoom(existingRoomId?: string) {
		ensureAudioContext();
		ensurePlaybackAudioContext();
		ensureAudioUnlockListener();
		panelOpen = true;
		if (active && (!existingRoomId || existingRoomId === roomId)) return;
		if (active) await this.leaveCall();
		isRoomHost = !existingRoomId;
		roomId = existingRoomId || generateRoomId();
		active = true;
		muted = false;
		deafened = false;
		await refreshIceServers();
		await acquireMicrophone();
		startAudioMeter();
		startStatsPolling();
		this.startListener();
		void connectVoiceRelay();
	},

	async inviteFriend(friend: { id: string; username: string; avatarUrl?: string | null }) {
		ensureAudioContext();
		ensurePlaybackAudioContext();
		ensureAudioUnlockListener();
		if (!friendsState.me || !friendsState.accountId) {
			console.warn("Aguarde a conexão com a rede social antes de chamar por voz.");
			return;
		}
		if (friend.id === selfId()) return;
		if (incomingInvite && incomingInvite.senderId === friend.id) {
			await this.acceptInvite();
			return;
		}
		if (!active) {
			await this.joinOrCreateRoom();
		} else {
			panelOpen = true;
		}
		const alreadyConnected = participants.some((p) => p.id === friend.id && p.status === "connected");
		if (alreadyConnected) {
			return;
		}
		if (participants.length + 1 >= MAX_VOICE_PARTICIPANTS) {
			console.warn(`A call atingiu o limite máximo de ${MAX_VOICE_PARTICIPANTS} jogadores.`);
			return;
		}
		upsertParticipant({
			id: friend.id,
			username: friend.username,
			avatarUrl: friend.avatarUrl ?? null,
			status: "calling"
		});
		try {
			await sendSignal(friend.id, "invite", { roomId }, true);
			playVoiceTone("outgoing");
		} catch (error) {
			cleanupPeer(friend.id);
			console.error(String(error));
		}
	},

	async acceptInvite() {
		ensureAudioContext();
		ensurePlaybackAudioContext();
		ensureAudioUnlockListener();
		const invite = incomingInvite;
		if (!invite) return;
		incomingInvite = null; stopIncomingRingtone();
		await this.joinOrCreateRoom(invite.roomId);
		upsertParticipant({
			id: invite.senderId,
			username: invite.senderName,
			avatarUrl: invite.senderAvatar,
			status: "connecting"
		});
		await sendSignal(invite.senderId, "accept", { roomId: invite.roomId });
	},

	async declineInvite() {
		const invite = incomingInvite;
		if (!invite) return;
		incomingInvite = null; stopIncomingRingtone();
		const prevRoom = roomId;
		roomId = invite.roomId;
		await sendSignal(invite.senderId, "decline", { roomId: invite.roomId });
		roomId = prevRoom;
	},

	setParticipantVolume(peerId: string, volume: number) {
		const clamped = Math.max(0, Math.min(200, Math.round(volume)));
		persistPeerVolume(peerId, clamped);
		participants = participants.map((p) => (p.id === peerId ? { ...p, volume: clamped } : p));
		for (const [key, audio] of remoteAudioElements.entries()) {
			if (key === peerId || key.startsWith(`${peerId}:`)) {
				const hasWebAudioRoute = isLinuxWebKitEnv() && isWebAudioSinkActive(key);
				audio.muted = deafened || hasWebAudioRoute || (isLinuxWebKitEnv() && relayVoiceIsLive(peerId));
				audio.volume = deafened ? 0 : Math.min(1, clamped / 100);
			}
		}
		for (const [key, gNode] of remoteGainNodes.entries()) {
			if (key === peerId || key.startsWith(`${peerId}:`)) {
				const mutedByRelay = isLinuxWebKitEnv() && relayVoiceIsLive(peerId);
				gNode.gain.value = deafened || mutedByRelay || !isWebAudioSinkActive(key) ? 0 : Math.min(2, clamped / 100);
			}
		}
		const relayGain = relayPeerGainNodes.get(peerId);
		if (relayGain) {
			relayGain.gain.value = deafened ? 0 : Math.min(2, clamped / 100);
		}
	},

	async toggleMicTest() {
		if (micTestActive) {
			stopMicTestInternal();
			return;
		}
		const stream = localAudioStream || rawMicStream;
		if (!stream) {
			console.error("Microfone indisponível para teste.");
			return;
		}
		const ctx = ensurePlaybackAudioContext();
		if (!ctx) return;
		try {
			if (ctx.state === "suspended") await ctx.resume();
			const src = ctx.createMediaStreamSource(stream);
			const gain = ctx.createGain();
			gain.gain.value = 0.85;
			src.connect(gain);
			gain.connect(ctx.destination);
			micTestSource = src;
			micTestGain = gain;
			micTestActive = true;
		} catch (err) {
			stopMicTestInternal();
			console.error(`Não foi possível iniciar o teste de microfone: ${String(err)}`);
		}
	},

	async testOutputDevice() {
		const ctx = ensurePlaybackAudioContext();
		if (!ctx) {
			outputDeviceError = "O teste de áudio não está disponível neste ambiente.";
			outputDeviceStatus = "";
			return;
		}
		try {
			outputDeviceError = "";
			outputDeviceStatus = "";
			if (!isLinuxWebKitEnv()) await applyOutputDevice(audioSettings.outputDeviceId);
			if (ctx.state === "suspended") await ctx.resume();
			let routedBeforeTest = false;
			if (isLinuxWebKitEnv()) routedBeforeTest = Boolean(await applyOutputDevice(audioSettings.outputDeviceId));
			const oscillator = ctx.createOscillator();
			const gain = ctx.createGain();
			oscillator.type = "sine";
			oscillator.frequency.value = 660;
			gain.gain.setValueAtTime(0.0001, ctx.currentTime);
			gain.gain.exponentialRampToValueAtTime(0.08, ctx.currentTime + 0.02);
			gain.gain.exponentialRampToValueAtTime(0.0001, ctx.currentTime + 0.45);
			oscillator.connect(gain);
			gain.connect(ctx.destination);
			oscillator.start();
			oscillator.stop(ctx.currentTime + 0.46);
			if (isLinuxWebKitEnv() && !routedBeforeTest) {
				await new Promise((resolve) => setTimeout(resolve, 70));
				const routed = await applyOutputDevice(audioSettings.outputDeviceId);
				if (!routed) throw new Error("O fluxo de áudio do launcher não apareceu no PipeWire. Tente novamente com uma sala de voz ativa.");
			}
			outputDeviceError = "";
			outputDeviceStatus = `Teste enviado para ${outputDevices.find((device) => device.deviceId === audioSettings.outputDeviceId)?.label || "a saída padrão"}.`;
		} catch (error) {
			outputDeviceError = String(error);
			outputDeviceStatus = "";
		}
	},

	stopMicTest() {
		stopMicTestInternal();
	},

	async updateAudioSettings(patch: Partial<AudioSettings>) {
		const deviceChanged = patch.deviceId !== undefined && patch.deviceId !== audioSettings.deviceId;
		const outputChanged = patch.outputDeviceId !== undefined && patch.outputDeviceId !== audioSettings.outputDeviceId;
		const qualityChanged = patch.quality !== undefined && patch.quality !== audioSettings.quality;
		const inputModeChanged = patch.inputMode !== undefined && patch.inputMode !== audioSettings.inputMode;
		const prevKrisp = audioSettings.krispMode;
		const krispChanged = patch.krispMode !== undefined && patch.krispMode !== prevKrisp;
		const krispToggledOnOff = krispChanged && (prevKrisp === "off" || patch.krispMode === "off");
		audioSettings = { ...audioSettings, ...patch };
		saveAudioPrefs(audioSettings);
		if (audioSettings.inputMode === "push_to_talk") {
			ensurePttListeners();
		}
		if (inputModeChanged) {
			pttPressed = false;
			syncMicTrackEnabled();
		}
		if (outputChanged) {
			outputDeviceError = "";
			outputDeviceStatus = "";
			try {
				const routed = await applyOutputDevice(audioSettings.outputDeviceId);
				if (isLinuxWebKitEnv() && routed === 0) outputDeviceStatus = "A saída será aplicada assim que o áudio da sala começar.";
			} catch (error) {
				outputDeviceError = String(error);
			}
		}
		if (krispChanged && !krispToggledOnOff && krispHandle) {
			krispHandle.setMode(audioSettings.krispMode);
		}
		if (!active) return;
		if (deviceChanged || qualityChanged || krispToggledOnOff) {
			const wasTesting = micTestActive;
			stopMicTestInternal();
			await acquireMicrophone(true);
			syncMicTrackEnabled();
			if (wasTesting) void this.toggleMicTest();
			for (const [peerId, pc] of peerConnections.entries()) {
				await applySenderQualityParams(pc);
				const peer = participants.find((p) => p.id === peerId);
				if (peer && qualityChanged) {
					await negotiateWithPeer(peerId, peer.username, peer.avatarUrl);
				}
			}
		} else if (localAudioStream) {
			const track = localAudioStream.getAudioTracks()[0];
			if (track) {
				try {
					await track.applyConstraints({
						echoCancellation: audioSettings.echoCancellation,
						noiseSuppression: audioSettings.noiseSuppression,
						autoGainControl: audioSettings.autoGainControl
					});
				} catch {
					await acquireMicrophone(true);
				}
			}
		}
	},

	async applyScreenPreset(preset: Exclude<ScreenQualityPreset, "custom">) {
		if (preset === "ultra_120") {
			await this.updateScreenSettings({ fps: 120, resolution: "720p", bitrate: "auto", contentHint: "motion" });
		} else if (preset === "ultra_fluid") {
			await this.updateScreenSettings({ fps: 60, resolution: "720p", bitrate: "auto", contentHint: "motion" });
		} else if (preset === "hd_balanced") {
			await this.updateScreenSettings({ fps: 60, resolution: "1080p", bitrate: "auto", contentHint: "motion" });
		} else if (preset === "sharp_text") {
			await this.updateScreenSettings({ fps: 30, resolution: "1080p", bitrate: "6000", contentHint: "detail" });
		}
	},

	switchCaptureSource(sourceId: string) {
		if (!sourceId) return;
		selectedSourceId = sourceId;
		if (screenSharing && nativeScreenActive) {
			const src = captureSources.find((s) => s.id === sourceId);
			if (src && activeStreamStats) {
				activeStreamStats = { ...activeStreamStats, sourceName: src.name };
			}
			if (src) {
			}
		}
	},

	async updateScreenSettings(patch: Partial<ScreenShareSettings>) {
		screenSettings = { ...screenSettings, ...patch };
		if (!screenSharing || !localScreenStream) return;
		const videoTrack = localScreenStream.getVideoTracks()[0];
		if (videoTrack) {
			try {
				if ("contentHint" in videoTrack) {
					videoTrack.contentHint = screenSettings.contentHint;
				}
				if (!nativeScreenActive) {
					const dims = screenSettings.resolution === "source" ? {} : RESOLUTION_MAP[screenSettings.resolution];
					await videoTrack.applyConstraints({
						...dims,
						frameRate: { ideal: screenSettings.fps, max: screenSettings.fps }
					});
					const s = videoTrack.getSettings();
					activeStreamStats = {
						width: s.width || 0,
						height: s.height || 0,
						fps: Math.round(s.frameRate || screenSettings.fps)
					};
				}
			} catch {}
		}
		if (patch.includeAudio !== undefined && nativeScreenActive && localScreenStream) {
			if (!screenSettings.includeAudio) {
				stopNativeScreenAudioCapture();
				for (const track of localScreenStream.getAudioTracks()) {
					localScreenStream.removeTrack(track);
					track.stop();
					for (const pc of peerConnections.values()) {
						const sender = pc.getSenders().find((s) => s.track === track);
						if (sender) {
							try { pc.removeTrack(sender); } catch {}
						}
					}
				}
				for (const [peerId] of peerConnections.entries()) {
					const peer = participants.find((p) => p.id === peerId);
					if (peer) void negotiateWithPeer(peerId, peer.username, peer.avatarUrl).catch(() => {});
				}
			} else {
				const [mediaPort, mediaToken] = await Promise.all([getMediaServerPort(), getMediaServerToken()]);
				if (mediaPort && selectedSourceId) {
					const audioTrack = await startNativeScreenAudioCapture(mediaPort, mediaToken, selectedSourceId, nativeCaptureToken);
					if (audioTrack && localScreenStream) {
						localScreenStream.addTrack(audioTrack);
						for (const [peerId, pc] of peerConnections.entries()) {
							pc.addTrack(audioTrack, localScreenStream);
							await applySenderQualityParams(pc);
							const peer = participants.find((p) => p.id === peerId);
							if (peer) void negotiateWithPeer(peerId, peer.username, peer.avatarUrl).catch(() => {});
						}
					}
				}
			}
		}
		for (const pc of peerConnections.values()) {
			await applySenderQualityParams(pc);
		}
	},

	toggleMute() {
		muted = !muted;
		if (!muted && deafened) {
			deafened = false;
			for (const [key, audio] of remoteAudioElements.entries()) {
				const peerId = key.split(":")[0];
				const peer = participants.find((p) => p.id === peerId);
				const hasWebAudioRoute = isLinuxWebKitEnv() && isWebAudioSinkActive(key);
				audio.muted = hasWebAudioRoute || (isLinuxWebKitEnv() && relayVoiceIsLive(peerId));
				audio.volume = Math.min(1, (peer?.volume ?? 100) / 100);
			}
			for (const [key, gNode] of remoteGainNodes.entries()) {
				const peerId = key.split(":")[0];
				const peer = participants.find((p) => p.id === peerId);
				const mutedByRelay = isLinuxWebKitEnv() && relayVoiceIsLive(peerId);
				gNode.gain.value = mutedByRelay || !isWebAudioSinkActive(key) ? 0 : Math.min(2, (peer?.volume ?? 100) / 100);
			}
			for (const [key, audio] of remoteScreenAudioElements.entries()) {
				const peerId = key.split(":")[0];
				const muteForRelayDup = isLinuxWebKitEnv() && relayScreenIsLive(peerId);
				audio.muted = Boolean(screenAudioMuted[peerId]) || muteForRelayDup;
				audio.volume = Math.min(1, effectiveScreenAudioGain(peerId));
			}
			for (const [peerId, relayGain] of relayScreenAudioGainNodes.entries()) {
				relayGain.gain.value = effectiveScreenAudioGain(peerId);
			}
			for (const [peerId, relayGain] of relayPeerGainNodes.entries()) {
				const peer = participants.find((p) => p.id === peerId);
				relayGain.gain.value = Math.min(2, (peer?.volume ?? savedPeerVolumes[peerId] ?? 100) / 100);
			}
		}
		if (localAudioStream) {
			syncMicTrackEnabled();
		}
	},

	toggleDeafen() {
		deafened = !deafened;
		if (deafened) muted = true;
		if (localAudioStream) {
			syncMicTrackEnabled();
		}
		for (const [key, audio] of remoteAudioElements.entries()) {
			const peerId = key.split(":")[0];
			const peer = participants.find((p) => p.id === peerId);
			const hasWebAudioRoute = isLinuxWebKitEnv() && isWebAudioSinkActive(key);
			audio.muted = deafened || hasWebAudioRoute || (isLinuxWebKitEnv() && relayVoiceIsLive(peerId));
			audio.volume = deafened ? 0 : Math.min(1, (peer?.volume ?? 100) / 100);
		}
		for (const [key, gNode] of remoteGainNodes.entries()) {
			const peerId = key.split(":")[0];
			const peer = participants.find((p) => p.id === peerId);
			const mutedByRelay = isLinuxWebKitEnv() && relayVoiceIsLive(peerId);
			gNode.gain.value = deafened || mutedByRelay || !isWebAudioSinkActive(key) ? 0 : Math.min(2, (peer?.volume ?? 100) / 100);
		}
		for (const [key, audio] of remoteScreenAudioElements.entries()) {
			const peerId = key.split(":")[0];
			const muteForRelayDup = isLinuxWebKitEnv() && relayScreenIsLive(peerId);
			audio.muted = deafened || Boolean(screenAudioMuted[peerId]) || muteForRelayDup;
			audio.volume = Math.min(1, effectiveScreenAudioGain(peerId));
		}
		for (const [peerId, relayGain] of relayScreenAudioGainNodes.entries()) {
			relayGain.gain.value = effectiveScreenAudioGain(peerId);
		}
		for (const [peerId, relayGain] of relayPeerGainNodes.entries()) {
			const peer = participants.find((p) => p.id === peerId);
			relayGain.gain.value = deafened ? 0 : Math.min(2, (peer?.volume ?? savedPeerVolumes[peerId] ?? 100) / 100);
		}
	},

	async refreshCaptureSources() {
		loadingSources = true;
		try {
			const sources = await listCaptureSources();
			captureSources = sources;
			if (sources.length > 0 && (!selectedSourceId || !sources.some((s) => s.id === selectedSourceId))) {
				const mcWin = sources.find(
					(s) => s.kind === "window" && s.name.toLowerCase().includes("minecraft")
				);
				const preferred = mcWin || sources.find((s) => s.kind === "monitor") || sources[0];
				selectedSourceId = preferred.id;
			}
		} finally {
			loadingSources = false;
		}
	},

	async startScreenShare(override?: Partial<ScreenShareSettings>, explicitSourceId?: string) {
		if (override) {
			screenSettings = { ...screenSettings, ...override };
		}
		if (screenSharing && nativeScreenActive && explicitSourceId) {
			this.switchCaptureSource(explicitSourceId);
			for (const pc of peerConnections.values()) {
				await applySenderQualityParams(pc);
			}
			return;
		}
		if (screenSharing) {
			this.stopScreenShare();
		}
		screenError = "";

		const isLinuxWebKit =
			typeof navigator !== "undefined" &&
			/linux/i.test(navigator.userAgent || "") &&
			!/chrome|chromium|edg/i.test(navigator.userAgent || "");

		if (!isLinuxWebKit && typeof navigator !== "undefined" && navigator.mediaDevices?.getDisplayMedia) {
			try {
				let stream: MediaStream;
				if (isLinuxWebKit) {
					const linuxDims =
						screenSettings.resolution !== "source" ? RESOLUTION_MAP[screenSettings.resolution] : null;
					stream = await navigator.mediaDevices.getDisplayMedia({
						video: {
							frameRate: { ideal: screenSettings.fps, max: screenSettings.fps },
							...(linuxDims ? { width: { ideal: linuxDims.width }, height: { ideal: linuxDims.height } } : {})
						},
						audio: false
					});
				} else {
					const videoConstraints: MediaTrackConstraints & { displaySurface?: string } = {
						frameRate: { ideal: screenSettings.fps, max: screenSettings.fps },
						displaySurface: "monitor",
						...(screenSettings.resolution !== "source"
							? {
									width: { ideal: RESOLUTION_MAP[screenSettings.resolution].width },
									height: { ideal: RESOLUTION_MAP[screenSettings.resolution].height }
								}
							: {})
					};
					const displayOptions: DisplayMediaStreamOptions & Record<string, unknown> = {
						video: videoConstraints,
						audio: screenSettings.includeAudio
							? {
									echoCancellation: false,
									noiseSuppression: false,
									autoGainControl: false
								}
							: false,
						systemAudio: screenSettings.includeAudio ? "include" : "exclude",
						selfBrowserSurface: "exclude",
						preferCurrentTab: false,
						surfaceSwitching: "include",
						monitorTypeSurfaces: "include"
					};
					try {
						stream = await navigator.mediaDevices.getDisplayMedia(displayOptions);
					} catch (audioErr) {
						const errName = audioErr instanceof DOMException ? audioErr.name : "";
						if (errName === "AbortError" || errName === "NotAllowedError" || errName === "PermissionDeniedError") {
							if (errName === "NotAllowedError" || errName === "PermissionDeniedError") {
								screenError = "Permissão de captura de tela recusada. Clique novamente em Compartilhar Tela para permitir.";
								console.warn(screenError);
							}
							return;
						}
						stream = await navigator.mediaDevices.getDisplayMedia({ video: videoConstraints, audio: false });
					}
				}
				if (!active) {
					await this.joinOrCreateRoom();
				}
				nativeScreenActive = false;
				localScreenStream = stream;
				screenSharing = true;
				activeScreenPeerId = "local";
				startRelayScreenPump();
				const hasAudioTrack = stream.getAudioTracks().length > 0;
				localScreenAudioMode = hasAudioTrack ? "system" : "none";
				if (hasAudioTrack) {
					startRelayScreenAudioMirror(stream);
				}
				let hideAttempts = 0;
				const tryHide = () => {
					if (!screenSharing || hideAttempts >= 10) return;
					hideAttempts++;
					void hideSharingIndicator().then((n) => {
						if (n === 0 && screenSharing && hideAttempts < 10) {
							setTimeout(tryHide, 400);
						}
					});
				};
				tryHide();
				const videoTrack = stream.getVideoTracks()[0];
				if (videoTrack) {
					if ("contentHint" in videoTrack) {
						videoTrack.contentHint = screenSettings.contentHint;
					}
					const s = videoTrack.getSettings();
					activeStreamStats = {
						width: s.width || (screenSettings.resolution === "source" ? 1920 : RESOLUTION_MAP[screenSettings.resolution].width),
						height: s.height || (screenSettings.resolution === "source" ? 1080 : RESOLUTION_MAP[screenSettings.resolution].height),
						fps: Math.round(s.frameRate || screenSettings.fps),
						sourceName: videoTrack.label || "Tela",
						turbo: true
					};
					videoTrack.onended = () => {
						this.stopScreenShare();
					};
				}
				for (const [peerId, pc] of peerConnections.entries()) {
					let needsRenegotiate = false;
					for (const track of stream.getTracks()) {
						const existingSender = pc.getSenders().find((s) => s.track?.kind === track.kind && (track.kind === "video" || s.track !== localAudioStream?.getAudioTracks()[0]));
						if (existingSender && track.kind === "video") {
							try {
								await existingSender.replaceTrack(track);
							const transceiver = pc.getTransceivers().find((t) => t.sender === existingSender);
							if (transceiver && transceiver.direction !== "sendrecv" && transceiver.direction !== "sendonly") { transceiver.direction = "sendrecv"; needsRenegotiate = true; }
							} catch {
								pc.addTrack(track, stream);
								needsRenegotiate = true;
							}
						} else {
							pc.addTrack(track, stream);
							needsRenegotiate = true;
						}
					}
					await applySenderQualityParams(pc);
					const peer = participants.find((p) => p.id === peerId);
					if (peer) {
						if (needsRenegotiate) {
							await negotiateWithPeer(peerId, peer.username, peer.avatarUrl);
						}
						await sendSignal(peerId, "screen_state", { sharing: true });
					}
				}
				const labelRes = screenSettings.resolution === "source" ? "Nativa" : screenSettings.resolution;
				const fpsLabel = activeStreamStats?.fps || screenSettings.fps;
				const audioTag = hasAudioTrack ? " · com áudio" : "";
				return;
			} catch (error) {
				const name = error instanceof DOMException ? error.name : "";
				if (!isLinuxWebKit && (name === "AbortError" || name === "NotAllowedError" || name === "PermissionDeniedError")) {
					if (name === "NotAllowedError" || name === "PermissionDeniedError") {
						screenError = "Permissão de captura de tela recusada. Clique em Permitir quando o aviso aparecer.";
						console.warn(screenError);
					}
					return;
				}
				console.warn("getDisplayMedia unavailable, falling back to native capture:", error);
			}
		}

		if (!active) {
			await this.joinOrCreateRoom();
		}

		const [mediaPort, mediaToken] = await Promise.all([getMediaServerPort(), getMediaServerToken()]);
		if (mediaPort && !captureSources.length) {
			await this.refreshCaptureSources();
		}
		const sourceId = explicitSourceId || selectedSourceId || captureSources[0]?.id || "";
		if (mediaPort && sourceId) {
			selectedSourceId = sourceId;
			try {
				const token = ++nativeCaptureToken;
				const sourceInfo = captureSources.find((s) => s.id === sourceId);
				const firstDims = targetCaptureDims(sourceInfo);
				const tokenQuery = mediaToken ? `&token=${encodeURIComponent(mediaToken)}` : "";
				const firstRes = await fetch(
					`http://127.0.0.1:${mediaPort}/screen-frame?id=${encodeURIComponent(sourceId)}&w=${firstDims.w}&h=${firstDims.h}&q=${jpegQualityForBitrate()}${tokenQuery}`,
					{ cache: "no-store" }
				);
				if (!firstRes.ok) throw new Error("Captura nativa indisponível");
				const hasFastBmp = firstRes.headers.get("x-frame-fast") === "1";
				const firstBlob = await firstRes.blob();
				setLocalScreenFrame(firstBlob);
				if (httpRelayActive && hasRelayScreenAudience() && firstBlob.type === "image/jpeg" && firstBlob.size <= 240000) {
					void firstBlob.arrayBuffer().then((buf) => {
						if (httpRelayActive) httpRelayPendingScreen = bytesToBase64(new Uint8Array(buf));
					}).catch(() => {});
				}
				const firstBitmap = await createImageBitmap(firstBlob);
				if (token !== nativeCaptureToken) {
					firstBitmap.close();
					return;
				}
				const canvas = document.createElement("canvas");
				canvas.width = firstBitmap.width;
				canvas.height = firstBitmap.height;
				const ctx = canvas.getContext("2d", { alpha: false, desynchronized: true });
				if (!ctx) {
					firstBitmap.close();
					throw new Error("Contexto 2D indisponível");
				}
				ctx.imageSmoothingEnabled = false;
				ctx.drawImage(firstBitmap, 0, 0);
				firstBitmap.close();
				nativeCanvas = canvas;

				// Use manual requestFrame() (0) so GStreamer only encodes genuinely new frames without duplicate-frame choke.
				const stream = canvas.captureStream(0);
				const canvasTrack = stream.getVideoTracks()[0] as (MediaStreamTrack & { requestFrame?: () => void }) | undefined;
				if (canvasTrack && "contentHint" in canvasTrack) {
					canvasTrack.contentHint = screenSettings.contentHint;
				}
				canvasTrack?.requestFrame?.();

				// Capture native Linux PipeWire/PulseAudio app or desktop audio when requested
				let capturedAudioTrack: MediaStreamTrack | null = null;
				if (screenSettings.includeAudio) {
					capturedAudioTrack = await startNativeScreenAudioCapture(mediaPort, mediaToken, sourceId, token);
					if (capturedAudioTrack) {
						stream.addTrack(capturedAudioTrack);
					}
				}

				nativeScreenActive = true;
				nativeStreamReturnsJpeg = firstBlob.type === "image/jpeg";
				localScreenStream = stream;
				screenSharing = true;
				activeScreenPeerId = "local";
				startRelayScreenPump();
				activeStreamStats = {
					width: canvas.width,
					height: canvas.height,
					fps: 0,
					sourceName: sourceInfo?.name || "Tela",
					turbo: hasFastBmp
				};

				const frameTimes: number[] = [];
				const drawnFrameTimes: number[] = [];
				let lastFrameSeq = 0;
				let relayEncodingInFlight = false;
				let canvasDrawInFlight = false;
				let currentMjpegKey = "";
				let lastStatsEmitAt = 0;

				const syncMjpegPreviewUrl = (activeId: string, w: number, h: number, fps: number) => {
					if (!nativeStreamReturnsJpeg) return;
					if (!localPreviewVisible) {
						if (currentMjpegKey) {
							currentMjpegKey = "";
							clearLocalScreenFrame();
						}
						return;
					}
					const previewFps = Math.min(15, fps);
					const key = `${activeId}:${w}x${h}@${previewFps}`;
					if (key !== currentMjpegKey) {
						currentMjpegKey = key;
						setLocalScreenDirectUrl(
							`http://127.0.0.1:${mediaPort}/screen-mjpeg?id=${encodeURIComponent(activeId)}&w=${w}&h=${h}&fps=${previewFps}${tokenQuery}&v=${token}`
						);
					}
				};
				syncMjpegPreviewUrl(sourceId, firstDims.w, firstDims.h, screenSettings.fps);

				const decodeEngineCode = (code: number): string | undefined => {
					if (code === 1) return "hyprland-toplevel";
					if (code === 2) return "wayland-shm";
					if (code === 3) return "x11-ffmpeg";
					if (code === 4) return "grim";
					return undefined;
				};

				const emitStatsThrottled = (
					width: number,
					height: number,
					fps: number,
					sourceName: string,
					turbo: boolean,
					engine?: string
				) => {
					const now = performance.now();
					if (now - lastStatsEmitAt < 250 && activeStreamStats && activeStreamStats.fps > 0) return;
					lastStatsEmitAt = now;
					activeStreamStats = { width, height, fps, sourceName, turbo, engine };
				};

				const runBinaryStreamLoop = async (): Promise<boolean> => {
					if (!isLinuxWebKit || !nativeStreamReturnsJpeg) return false;
					const desiredKey = () => {
						const activeId = selectedSourceId || sourceId;
						const currentSource = captureSources.find((s) => s.id === activeId) || sourceInfo;
						const hasViewers = peerConnections.size > 0 || relayPeers.size > 0 || localPreviewVisible;
						const capped = effectiveNativeCapture(targetCaptureDims(currentSource), screenSettings.fps, {
							hasP2pPeer: hasAnyP2pConnectedPeer(),
							hasRelayOnlyPeer: hasAnyRelayOnlyPeer()
						});
						const exactDims = { w: capped.w, h: capped.h };
						const effFps = !hasViewers ? 8 : capped.fps;
						const quality = jpegQualityForBitrate();
						return { activeId, currentSource, exactDims, effFps, quality, key: `${activeId}:${exactDims.w}x${exactDims.h}@${effFps}q${quality}` };
					};

					while (token === nativeCaptureToken && nativeCanvas && screenSharing) {
						const cfg = desiredKey();
						syncMjpegPreviewUrl(cfg.activeId, cfg.exactDims.w, cfg.exactDims.h, cfg.effFps);
						const abort = new AbortController();
						nativeVideoStreamAbort = abort;
						const watchTimer = setInterval(() => {
							if (token !== nativeCaptureToken || !screenSharing) {
								abort.abort();
								return;
							}
							const next = desiredKey();
							syncMjpegPreviewUrl(next.activeId, next.exactDims.w, next.exactDims.h, next.effFps);
							if (next.key !== cfg.key) {
								abort.abort();
							}
						}, 250);

						let opened = false;
						try {
							const res = await fetch(
								`http://127.0.0.1:${mediaPort}/screen-stream?id=${encodeURIComponent(cfg.activeId)}&w=${cfg.exactDims.w}&h=${cfg.exactDims.h}&fps=${cfg.effFps}&q=${cfg.quality}${tokenQuery}`,
								{ cache: "no-store", signal: abort.signal }
							);
							if (!res.ok || !res.body) {
								clearInterval(watchTimer);
								return false;
							}
							opened = true;
							const reader = res.body.getReader();
							let acc = new Uint8Array(0);
							try {
								while (token === nativeCaptureToken && screenSharing && !abort.signal.aborted) {
									const { value, done } = await reader.read();
									if (done || !value) break;
									if (acc.byteLength === 0) {
										acc = value;
									} else {
										const merged = new Uint8Array(acc.byteLength + value.byteLength);
										merged.set(acc, 0);
										merged.set(value, acc.byteLength);
										acc = merged;
									}
									let offset = 0;
									let latestJpeg: Uint8Array | null = null;
									let latestEngineHdr: string | undefined;
									while (acc.byteLength - offset >= 12) {
										const hdrView = new DataView(acc.buffer, acc.byteOffset + offset, 12);
										const payloadLen = hdrView.getUint32(0, true);
										if (payloadLen === 0 || payloadLen > 4_000_000) {
											offset = acc.byteLength;
											break;
										}
										if (acc.byteLength - offset < 12 + payloadLen) break;
										latestEngineHdr = decodeEngineCode(hdrView.getUint16(10, true));
										latestJpeg = acc.subarray(offset + 12, offset + 12 + payloadLen);
										offset += 12 + payloadLen;
									}
									if (latestJpeg) {
										const jpegBytes = latestJpeg;
										const engineHdr = latestEngineHdr;
										const relayNeeded = hasRelayScreenAudience();
										if (relayNeeded && jpegBytes.byteLength <= 245000) {
											tryRelayScreenJpeg(jpegBytes);
										} else if (relayNeeded && !relayEncodingInFlight) {
											relayEncodingInFlight = true;
											const oversized = new Uint8Array(jpegBytes.byteLength);
											oversized.set(jpegBytes);
											void createImageBitmap(new Blob([oversized], { type: "image/jpeg" }))
												.then((bmp) => {
													const rw = Math.min(960, bmp.width);
													const rh = Math.max(2, Math.round((bmp.height * rw) / Math.max(1, bmp.width)));
													const rCanvas = relayScreenCanvas ?? (relayScreenCanvas = document.createElement("canvas"));
													if (rCanvas.width !== rw || rCanvas.height !== rh) {
														rCanvas.width = rw;
														rCanvas.height = rh;
													}
													const rCtx = rCanvas.getContext("2d", { alpha: false });
													if (!rCtx) {
														bmp.close();
														relayEncodingInFlight = false;
														return;
													}
													rCtx.drawImage(bmp, 0, 0, rw, rh);
													bmp.close();
													rCanvas.toBlob(
														(rBlob) => {
															if (!rBlob) {
																relayEncodingInFlight = false;
																return;
															}
															void rBlob.arrayBuffer()
																.then((buf) => {
																	tryRelayScreenJpeg(new Uint8Array(buf));
																})
																.catch(() => {})
																.finally(() => {
																	relayEncodingInFlight = false;
																});
														},
														"image/jpeg",
														jpegQualityForBitrate() / 100
													);
												})
												.catch(() => {
													relayEncodingInFlight = false;
												});
										}
										if (peerConnections.size > 0 && !canvasDrawInFlight) {
											canvasDrawInFlight = true;
											const copy = new Uint8Array(jpegBytes.byteLength);
											copy.set(jpegBytes);
											void createImageBitmap(new Blob([copy], { type: "image/jpeg" }))
												.then((bmp) => {
													if (token !== nativeCaptureToken || !screenSharing) {
														bmp.close();
														return;
													}
													if (canvas.width !== bmp.width || canvas.height !== bmp.height) {
														canvas.width = bmp.width;
														canvas.height = bmp.height;
														ctx.imageSmoothingEnabled = false;
													}
													ctx.drawImage(bmp, 0, 0);
													bmp.close();
													canvasTrack?.requestFrame?.();
													const drawnNow = performance.now();
													drawnFrameTimes.push(drawnNow);
													while (drawnFrameTimes.length > 0 && drawnNow - drawnFrameTimes[0] > 1000) {
														drawnFrameTimes.shift();
													}
												})
												.catch(() => {})
												.finally(() => {
													canvasDrawInFlight = false;
												});
										}

										const now = performance.now();
										frameTimes.push(now);
										while (frameTimes.length > 0 && now - frameTimes[0] > 1000) {
											frameTimes.shift();
										}
										while (drawnFrameTimes.length > 0 && now - drawnFrameTimes[0] > 1000) {
											drawnFrameTimes.shift();
										}
										// Always report REAL delivered/encoded FPS, never inflated backend capture FPS.
										const realFps = peerConnections.size > 0 ? drawnFrameTimes.length : frameTimes.length;
										emitStatsThrottled(
											peerConnections.size > 0 ? canvas.width : cfg.exactDims.w,
											peerConnections.size > 0 ? canvas.height : cfg.exactDims.h,
											realFps,
											cfg.currentSource?.name || "Tela",
											true,
											engineHdr
										);
									}
									if (offset > 0) {
										acc = offset >= acc.byteLength ? new Uint8Array(0) : acc.slice(offset);
									}
								}
							} finally {
								try { reader.releaseLock(); } catch {}
							}
						} catch {
							if (!opened && token === nativeCaptureToken && screenSharing && !abort.signal.aborted) {
								clearInterval(watchTimer);
								return false;
							}
						} finally {
							clearInterval(watchTimer);
							if (nativeVideoStreamAbort === abort) nativeVideoStreamAbort = null;
						}
					}
					return true;
				};

				const pump = async () => {
					if (token !== nativeCaptureToken || !nativeCanvas || !screenSharing) return;
					const startedAt = performance.now();
					const hasViewers = peerConnections.size > 0 || relayPeers.size > 0 || localPreviewVisible;
					const capped = effectiveNativeCapture(
						targetCaptureDims(captureSources.find((s) => s.id === (selectedSourceId || sourceId)) || sourceInfo),
						screenSettings.fps,
						{ hasP2pPeer: hasAnyP2pConnectedPeer(), hasRelayOnlyPeer: hasAnyRelayOnlyPeer() }
					);
					const effectiveFps = !hasViewers ? 4 : hasFastBmp ? capped.fps : Math.min(15, capped.fps);
					try {
						const activeId = selectedSourceId || sourceId;
						const currentSource = captureSources.find((s) => s.id === activeId) || sourceInfo;
						const exactDims = { w: capped.w, h: capped.h };
						syncMjpegPreviewUrl(activeId, exactDims.w, exactDims.h, effectiveFps);
						const res = await fetch(
							`http://127.0.0.1:${mediaPort}/screen-frame?id=${encodeURIComponent(activeId)}&w=${exactDims.w}&h=${exactDims.h}&fps=${effectiveFps}&q=${jpegQualityForBitrate()}&seq=${lastFrameSeq}${tokenQuery}`,
							{ cache: "no-store" }
						);
						if (token !== nativeCaptureToken || !screenSharing) return;
						if (res.status === 200) {
							const fastHdr = res.headers.get("x-frame-fast") === "1";
							const engineHdr = res.headers.get("x-capture-engine") || undefined;
							const seqRaw = Number(res.headers.get("x-frame-seq") || "0");
							const isFreshFrame = seqRaw === 0 || seqRaw !== lastFrameSeq;
							if (seqRaw > 0) lastFrameSeq = seqRaw;
							const blob = await res.blob();
							if (isFreshFrame) {
								if (localPreviewVisible && !nativeStreamReturnsJpeg) {
									setLocalScreenFrame(blob);
								}
								const relayNeeded = hasRelayScreenAudience();
								const relayLimit = 245000;
								let relaySentDirect = false;
								if (relayNeeded && blob.type === "image/jpeg" && blob.size <= relayLimit) {
									relaySentDirect = true;
									void blob.arrayBuffer().then((buf) => {
										tryRelayScreenJpeg(new Uint8Array(buf));
									}).catch(() => {});
								}
								const needsCanvasDraw = peerConnections.size > 0 || (relayNeeded && !relaySentDirect);
								if (needsCanvasDraw && !canvasDrawInFlight) {
									canvasDrawInFlight = true;
									void createImageBitmap(blob)
										.then((bmp) => {
											if (token !== nativeCaptureToken || !screenSharing) {
												bmp.close();
												return;
											}
											if (canvas.width !== bmp.width || canvas.height !== bmp.height) {
												canvas.width = bmp.width;
												canvas.height = bmp.height;
												ctx.imageSmoothingEnabled = false;
											}
											ctx.drawImage(bmp, 0, 0);
											if (relayNeeded && !relaySentDirect && !relayEncodingInFlight && (relaySocket?.readyState === WebSocket.OPEN || httpRelayActive)) {
												relayEncodingInFlight = true;
												const rw = Math.min(1280, bmp.width);
												const rh = Math.max(2, Math.round((bmp.height * rw) / Math.max(1, bmp.width)));
												const rCanvas = relayScreenCanvas ?? (relayScreenCanvas = document.createElement("canvas"));
												if (rCanvas.width !== rw || rCanvas.height !== rh) {
													rCanvas.width = rw;
													rCanvas.height = rh;
												}
												const rCtx = rCanvas.getContext("2d", { alpha: false });
												if (rCtx) {
													rCtx.drawImage(bmp, 0, 0, rw, rh);
													rCanvas.toBlob(
														(rBlob) => {
															if (!rBlob || rBlob.size > relayLimit) {
																relayEncodingInFlight = false;
																return;
															}
															void rBlob.arrayBuffer().then((buf) => {
																tryRelayScreenJpeg(new Uint8Array(buf));
															}).catch(() => {}).finally(() => {
																relayEncodingInFlight = false;
															});
														},
														"image/jpeg",
														jpegQualityForBitrate() / 100
													);
												} else {
													relayEncodingInFlight = false;
												}
											}
											bmp.close();
											canvasTrack?.requestFrame?.();
										})
										.catch(() => {})
										.finally(() => {
											canvasDrawInFlight = false;
										});
								}

								const now = performance.now();
								frameTimes.push(now);
								while (frameTimes.length > 0 && now - frameTimes[0] > 1000) {
									frameTimes.shift();
								}
								emitStatsThrottled(
									needsCanvasDraw ? canvas.width : exactDims.w,
									needsCanvasDraw ? canvas.height : exactDims.h,
									frameTimes.length,
									currentSource?.name || "Tela",
									fastHdr,
									engineHdr
								);
							}
						}
					} catch {}
					if (token !== nativeCaptureToken || !screenSharing) return;
					if (effectiveFps >= 60 && hasFastBmp) {
						queueMicrotask(() => void pump());
					} else {
						const elapsed = performance.now() - startedAt;
						const targetInterval = 1000 / Math.max(1, effectiveFps);
						const waitMs = Math.max(0, Math.floor(targetInterval - elapsed));
						if (waitMs <= 1) {
							queueMicrotask(() => void pump());
						} else {
							nativeCaptureTimer = setTimeout(() => void pump(), waitMs);
						}
					}
				};
				void runBinaryStreamLoop().then((usedStream) => {
					if (!usedStream && token === nativeCaptureToken && screenSharing) {
						nativeCaptureTimer = setTimeout(() => void pump(), 2);
					}
				});

				for (const [peerId, pc] of peerConnections.entries()) {
					for (const track of stream.getTracks()) {
						pc.addTrack(track, stream);
					}
					await applySenderQualityParams(pc);
					const peer = participants.find((p) => p.id === peerId);
					if (peer) {
						await negotiateWithPeer(peerId, peer.username, peer.avatarUrl);
						await sendSignal(peerId, "screen_state", { sharing: true });
					}
				}
				const labelRes = screenSettings.resolution === "source" ? "Nativa" : screenSettings.resolution;
				const audioSuffix = capturedAudioTrack
					? localScreenAudioMode === "app"
						? " · áudio do app"
						: " · áudio do sistema"
					: "";
				return;
			} catch (err) {
				console.warn("Luxmc native screen capture fallback:", err);
				screenError = "Não foi possível iniciar a captura de tela nativa. No Linux, instale ffmpeg ou grim/scrot para compartilhar tela caso o navegador interno bloqueie.";
				console.error(screenError);
			}
		} else {
			screenError = "Nenhuma fonte de captura disponível. No Linux, instale ffmpeg ou grim para compartilhar sua tela.";
			console.warn(screenError);
		}
	},

	async toggleScreenShare() {
		if (screenSharing) {
			this.stopScreenShare();
			return;
		}
		await this.startScreenShare();
	},

	stopScreenShare() {
		relayScreenPacer.reset();
		stopRelayScreenPump();
		stopRelayScreenAudioMirror();
		stopNativeScreenAudioCapture();
		if (nativeVideoStreamAbort) {
			try { nativeVideoStreamAbort.abort(); } catch {}
			nativeVideoStreamAbort = null;
		}
		clearLocalScreenFrame();
		httpRelayPendingScreen = null;
		if (httpRelayActive) httpRelayPendingScreenStop = true;
		if (relaySocket?.readyState === WebSocket.OPEN) {
			try { relaySocket.send(JSON.stringify({ type: "screen_stop" })); } catch {}
		}
		nativeCaptureToken++;
		if (nativeCaptureTimer) {
			clearTimeout(nativeCaptureTimer);
			nativeCaptureTimer = undefined;
		}
		nativeScreenActive = false;
		nativeStreamReturnsJpeg = false;
		nativeCanvas = null;
		if (!localScreenStream) {
			screenSharing = false;
			activeStreamStats = null;
			return;
		}
		const stream = localScreenStream;
		for (const track of stream.getTracks()) {
			track.stop();
			for (const pc of peerConnections.values()) {
				const sender = pc.getSenders().find((s) => s.track === track);
				if (sender) {
					try { pc.removeTrack(sender); } catch {}
				}
			}
		}
		localScreenStream = null;
		screenSharing = false;
		activeStreamStats = null;
		if (activeScreenPeerId === "local") {
			activeScreenPeerId = Object.keys(remoteScreenStreams)[0] ?? null;
		}
		for (const peer of participants) {
			void sendSignal(peer.id, "screen_state", { sharing: false });
			if (peerConnections.has(peer.id)) {
				void negotiateWithPeer(peer.id, peer.username, peer.avatarUrl).catch(() => {});
			}
		}
	},

	async leaveCall() {
		const currentRoom = roomId;
		const peers = [...participants];
		this.stopScreenShare();
		disconnectVoiceRelay();
		for (const peer of peers) {
			void sendSignal(peer.id, "leave", { roomId: currentRoom });
			cleanupPeer(peer.id);
		}
		if (friendsState.accountId && currentRoom && remoteSignalingAvailable) {
			try {
				await socialVoiceLeave(friendsState.accountId, currentRoom);
			} catch {}
		}
		if (incomingInvite?.roomId === currentRoom) {
			incomingInvite = null; stopIncomingRingtone();
		}
		stopMicTestInternal();
		pttPressed = false;
		if (localSourceNode) {
			try { localSourceNode.disconnect(); } catch {}
			localSourceNode = null;
		}
		if (krispHandle) {
			krispHandle.dispose();
			krispHandle = null;
		}
		if (rawMicStream) {
			for (const track of rawMicStream.getTracks()) track.stop();
			rawMicStream = null;
		}
		if (localAudioStream) {
			for (const track of localAudioStream.getTracks()) track.stop();
			localAudioStream = null;
		}
		if (audioContext) {
			const ctx = audioContext;
			audioContext = null;
			void ctx.close().catch(() => {});
		}
		if (playbackAudioContext) {
			const pCtx = playbackAudioContext;
			playbackAudioContext = null;
			void pCtx.close().catch(() => {});
		}
		peerReceivingP2PAudio.clear();
	peerReceivingP2PVideo.clear();
	peerSendingP2PVideo.clear();
	peerLastOutboundVideoFrames.clear();
	peerRelayAudioLastRate.clear();
	peerLastInboundVideoFrames.clear();
	peerRelayAudioRates.clear();
		peerLastInboundAudioBytes.clear();
		localAnalyser = null;
		active = false;
		isRoomHost = false;
		screenPickerRequested = false;
		roomId = "";
		muted = false;
		deafened = false;
		localSpeaking = false;
		localAudioLevel = 0;
		participants = [];
		hydratedPeerProfiles.clear();
		remoteScreenStreams = {};
		remoteStreamStats = {};
		remoteScreenHasAudio = {};
		clearAllRemoteScreenFrames();
		clearLocalScreenFrame();
		activeScreenPeerId = null;
		activeStreamStats = null;
		if (meterTimer) {
			clearInterval(meterTimer);
			meterTimer = undefined;
		}
		if (statsTimer) {
			clearInterval(statsTimer);
			statsTimer = undefined;
		}
	}
};
