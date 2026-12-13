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
import { toast } from "$lib/stores/toasts.svelte";
import { getMediaServerPort, getMediaServerToken, hideSharingIndicator, listCaptureSources, type CaptureSource } from "$lib/api/screenCapture";
import { createKrispPipeline, type NoiseSuppressionMode, type NoiseSuppressorHandle } from "$lib/utils/noiseSuppressor";
export type { NoiseSuppressionMode };

export const MAX_VOICE_PARTICIPANTS = 10;

export type ScreenFps = 15 | 30 | 60;
export type ScreenResolution = "720p" | "1080p" | "1440p" | "source";
export type ScreenBitratePreset = "auto" | "1500" | "3500" | "6000" | "10000";
export type ScreenContentHint = "motion" | "detail";
export type ScreenQualityPreset = "ultra_fluid" | "hd_balanced" | "sharp_text" | "custom";
export type AudioQualityPreset = "voice" | "studio";

export interface ScreenShareSettings {
	fps: ScreenFps;
	resolution: ScreenResolution;
	bitrate: ScreenBitratePreset;
	contentHint: ScreenContentHint;
	includeAudio: boolean;
}

export interface AudioSettings {
	deviceId: string;
	quality: AudioQualityPreset;
	echoCancellation: boolean;
	noiseSuppression: boolean;
	autoGainControl: boolean;
	krispMode: NoiseSuppressionMode;
}

export interface VoiceParticipant {
	id: string;
	username: string;
	displayName?: string | null;
	avatarUrl: string | null;
	banner?: string | null;
	status: "calling" | "connecting" | "connected";
	muted: boolean;
	speaking: boolean;
	screenSharing: boolean;
	volume: number;
	pingMs: number | null;
}

export interface IncomingVoiceInvite {
	id: string;
	roomId: string;
	senderId: string;
	senderName: string;
	senderAvatar: string | null;
	senderBanner?: string | null;
	receivedAt: number;
}

const DEFAULT_ICE_SERVERS: RTCIceServer[] = [
	{ urls: "stun:stun.l.google.com:19302" },
	{ urls: "stun:stun1.l.google.com:19302" },
	{ urls: "stun:stun2.l.google.com:19302" },
	{ urls: "stun:stun3.l.google.com:19302" },
	{ urls: "stun:stun4.l.google.com:19302" },
	{ urls: "stun:stun.cloudflare.com:3478" },
	{ urls: "stun:global.stun.twilio.com:3478" }
];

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

const RESOLUTION_MAP: Record<Exclude<ScreenResolution, "source">, { width: number; height: number }> = {
	"720p": { width: 1280, height: 720 },
	"1080p": { width: 1920, height: 1080 },
	"1440p": { width: 2560, height: 1440 }
};

function defaultBitrateFor(res: ScreenResolution, fps: ScreenFps): number {
	const base = res === "720p" ? 3000000 : res === "1080p" ? 6000000 : 9000000;
	const factor = fps === 60 ? 1.4 : fps === 30 ? 1.0 : 0.65;
	return Math.round(base * factor);
}

function resolveMaxBitrate(settings: ScreenShareSettings): number {
	if (settings.bitrate === "auto") return defaultBitrateFor(settings.resolution, settings.fps);
	return Number(settings.bitrate) * 1000;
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
let activeStreamStats = $state<{ width: number; height: number; fps: number; sourceName?: string; turbo?: boolean } | null>(null);
let captureSources = $state<CaptureSource[]>([]);
let selectedSourceId = $state("");
let loadingSources = $state(false);
let nativeScreenActive = $state(false);
let nativeCaptureToken = 0;
let nativeCanvas: HTMLCanvasElement | null = null;
let nativeCaptureTimer: ReturnType<typeof setTimeout> | undefined;

export function detectScreenPreset(settings: ScreenShareSettings): ScreenQualityPreset {
	if (settings.fps === 60 && settings.resolution === "720p" && settings.bitrate === "auto" && settings.contentHint === "motion") {
		return "ultra_fluid";
	}
	if (settings.fps === 60 && settings.resolution === "1080p" && settings.bitrate === "auto" && settings.contentHint === "motion") {
		return "hd_balanced";
	}
	if (settings.fps === 30 && settings.resolution === "1080p" && settings.bitrate === "6000" && settings.contentHint === "detail") {
		return "sharp_text";
	}
	return "custom";
}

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
	switch (screenSettings.bitrate) {
		case "1500": return 64;
		case "3500": return 72;
		case "6000": return 80;
		case "10000": return 86;
		default: return screenSettings.contentHint === "detail" ? 82 : 74;
	}
}

let screenSettings = $state<ScreenShareSettings>({
	fps: 60,
	resolution: "1080p",
	bitrate: "auto",
	contentHint: "motion",
	includeAudio: true
});

let audioSettings = $state<AudioSettings>({
	deviceId: "",
	quality: "studio",
	echoCancellation: true,
	noiseSuppression: true,
	autoGainControl: true,
	krispMode: "off"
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

const RELAY_SAMPLE_RATE = 16000;
let relaySocket: WebSocket | null = null;
let relayReconnectTimer: ReturnType<typeof setTimeout> | undefined;
let relayProcessor: ScriptProcessorNode | null = null;
let relayMuteGain: GainNode | null = null;
let relayScreenTimer: ReturnType<typeof setInterval> | undefined;
let relayScreenVideo: HTMLVideoElement | null = null;
let relayScreenCanvas: HTMLCanvasElement | null = null;
const relayPeers = new Set<string>();
const relayPlaybackCursor = new Map<string, number>();
const relaySpeakingTimers = new Map<string, ReturnType<typeof setTimeout>>();
const relayRemoteCanvases = new Map<string, { canvas: HTMLCanvasElement; ctx: CanvasRenderingContext2D; stream: MediaStream }>();
let httpRelayActive = false;
let httpRelayTimer: ReturnType<typeof setTimeout> | undefined;
let httpRelaySeq = 0;
let httpRelayInFlight = false;
let httpRelayAudioChunks: Uint8Array[] = [];
let httpRelayPendingScreen: string | null = null;
let httpRelayPendingScreenStop = false;
let httpRelayFailures = 0;
let relayLastSpeechAt = 0;

function setLocalScreenFrame(blob: Blob) {
	const nextUrl = URL.createObjectURL(blob);
	const prev = localScreenFrameUrl;
	localScreenFrameUrl = nextUrl;
	if (prev) {
		try { URL.revokeObjectURL(prev); } catch {}
	}
}

function clearLocalScreenFrame() {
	if (localScreenFrameUrl) {
		try { URL.revokeObjectURL(localScreenFrameUrl); } catch {}
		localScreenFrameUrl = null;
	}
}

function setRemoteScreenFrame(peerId: string, blob: Blob) {
	const nextUrl = URL.createObjectURL(blob);
	const prev = remoteScreenFrameUrls[peerId];
	remoteScreenFrameUrls = { ...remoteScreenFrameUrls, [peerId]: nextUrl };
	if (prev) {
		try { URL.revokeObjectURL(prev); } catch {}
	}
}

function clearRemoteScreenFrame(peerId: string) {
	const prev = remoteScreenFrameUrls[peerId];
	if (prev) {
		try { URL.revokeObjectURL(prev); } catch {}
		const next = { ...remoteScreenFrameUrls };
		delete next[peerId];
		remoteScreenFrameUrls = next;
	}
}

function clearAllRemoteScreenFrames() {
	for (const url of Object.values(remoteScreenFrameUrls)) {
		try { URL.revokeObjectURL(url); } catch {}
	}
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

function downsampleToInt16(input: Float32Array, fromRate: number, toRate: number): Int16Array {
	if (fromRate === toRate) {
		const out = new Int16Array(input.length);
		for (let i = 0; i < input.length; i++) {
			const s = Math.max(-1, Math.min(1, input[i]));
			out[i] = s < 0 ? s * 0x8000 : s * 0x7fff;
		}
		return out;
	}
	const ratio = fromRate / toRate;
	const newLen = Math.max(1, Math.round(input.length / ratio));
	const out = new Int16Array(newLen);
	for (let i = 0; i < newLen; i++) {
		const start = Math.floor(i * ratio);
		const end = Math.min(input.length, Math.floor((i + 1) * ratio));
		let sum = 0;
		let count = 0;
		for (let j = start; j < end; j++) {
			sum += input[j];
			count++;
		}
		const avg = count > 0 ? sum / count : 0;
		const s = Math.max(-1, Math.min(1, avg));
		out[i] = s < 0 ? s * 0x8000 : s * 0x7fff;
	}
	return out;
}

function startRelayAudioCapture() {
	const captureStream = rawMicStream || localAudioStream;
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
			if (
				!active ||
				muted ||
				deafened ||
				(!wsOpen && !httpRelayActive) ||
				!hasAnyRelayOnlyPeer() ||
				(wsOpen && relaySocket!.bufferedAmount > 65536)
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
			if (peak >= 0.002) {
				relayLastSpeechAt = nowMs;
			} else if (nowMs - relayLastSpeechAt > 400) {
				return;
			}
			const pcm = downsampleToInt16(input, ctx.sampleRate, RELAY_SAMPLE_RATE);
			if (wsOpen && relaySocket) {
				const frame = new Uint8Array(1 + pcm.byteLength);
				frame[0] = 1;
				frame.set(new Uint8Array(pcm.buffer), 1);
				try {
					relaySocket.send(frame);
				} catch {}
			} else if (httpRelayActive) {
				const copy = new Uint8Array(pcm.byteLength);
				copy.set(new Uint8Array(pcm.buffer));
				httpRelayAudioChunks.push(copy);
				if (httpRelayAudioChunks.length > 24) httpRelayAudioChunks.shift();
			}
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

function playRelayAudio(peerId: string, pcmBytes: Uint8Array) {
	if (deafened || (isPeerP2PConnected(peerId) && peerReceivingP2PAudio.has(peerId))) return;
	const ctx = ensurePlaybackAudioContext();
	if (!ctx) return;
	if (ctx.state === "suspended") void ctx.resume().catch(() => {});
	const sampleCount = Math.floor(pcmBytes.byteLength / 2);
	if (sampleCount <= 0) return;
	const view = new DataView(pcmBytes.buffer, pcmBytes.byteOffset, sampleCount * 2);
	const targetRate = ctx.sampleRate || 48000;
	const ratio = targetRate / RELAY_SAMPLE_RATE;
	const outCount = Math.max(1, Math.round(sampleCount * ratio));
	const audioBuffer = ctx.createBuffer(1, outCount, targetRate);
	const channel = audioBuffer.getChannelData(0);
	let sumSq = 0;
	if (targetRate === RELAY_SAMPLE_RATE) {
		for (let i = 0; i < sampleCount; i++) {
			const sample = view.getInt16(i * 2, true) / 32768;
			channel[i] = sample;
			sumSq += sample * sample;
		}
	} else {
		const invRatio = RELAY_SAMPLE_RATE / targetRate;
		for (let i = 0; i < outCount; i++) {
			const srcPos = i * invRatio;
			const idx0 = Math.min(sampleCount - 1, Math.floor(srcPos));
			const idx1 = Math.min(sampleCount - 1, idx0 + 1);
			const frac = srcPos - idx0;
			const s0 = view.getInt16(idx0 * 2, true) / 32768;
			const s1 = view.getInt16(idx1 * 2, true) / 32768;
			const sample = s0 + (s1 - s0) * frac;
			channel[i] = sample;
			sumSq += sample * sample;
		}
	}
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
	gain.gain.value = deafened ? 0 : Math.min(2, vol / 100);
	source.connect(gain);
	source.onended = () => {
		try { source.disconnect(); } catch {}
	};
	const schedulePlay = () => {
		const now = ctx.currentTime;
		const prevEnd = relayPlaybackCursor.get(peerId) ?? 0;
		const isGap = prevEnd <= now + 0.004 || prevEnd > now + 0.9;
		const startAt = isGap ? now + 0.05 : prevEnd;
		if (isGap && outCount > 64) {
			const fadeLen = Math.min(Math.round(targetRate * 0.003), outCount);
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
	if (isPeerP2PConnected(peerId)) return;
	const copy = new Uint8Array(jpegBytes.byteLength);
	copy.set(jpegBytes);
	const blob = new Blob([copy], { type: "image/jpeg" });
	setRemoteScreenFrame(peerId, blob);
	void createImageBitmap(blob)
		.then((bmp) => {
			if (!active) {
				bmp.close();
				return;
			}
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
		.catch(() => {});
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
	relayScreenTimer = setInterval(() => {
		const wsOpen = Boolean(relaySocket && relaySocket.readyState === WebSocket.OPEN);
		if (
			encoding ||
			!active ||
			!screenSharing ||
			(nativeScreenActive && nativeStreamReturnsJpeg) ||
			(!wsOpen && !httpRelayActive) ||
			!hasAnyRelayOnlyPeer() ||
			(wsOpen && relaySocket!.bufferedAmount > 262144) ||
			video.videoWidth === 0
		) {
			return;
		}
		encoding = true;
		const maxW = wsOpen ? 1600 : 1280;
		const maxH = wsOpen ? 900 : 720;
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
		const maxBytes = wsOpen ? 380000 : 250000;
		canvas.toBlob(
			(blob) => {
				if (!blob || (!wsOpen && !httpRelayActive)) {
					encoding = false;
					return;
				}
				void blob
					.arrayBuffer()
					.then((buf) => {
						if (buf.byteLength > 0 && buf.byteLength <= maxBytes) {
							if (relaySocket?.readyState === WebSocket.OPEN) {
								const frame = new Uint8Array(1 + buf.byteLength);
								frame[0] = 2;
								frame.set(new Uint8Array(buf), 1);
								try { relaySocket.send(frame); } catch {}
							} else if (httpRelayActive) {
								httpRelayPendingScreen = bytesToBase64(new Uint8Array(buf));
							}
						}
					})
					.finally(() => {
						encoding = false;
					});
			},
			"image/jpeg",
			wsOpen ? 0.76 : 0.72
		);
	}, 33);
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
	httpRelayInFlight = true;
	try {
		let audioB64: string | undefined;
		if (httpRelayAudioChunks.length > 0 && hasAnyRelayOnlyPeer()) {
			const total = httpRelayAudioChunks.reduce((sum, c) => sum + c.byteLength, 0);
			const merged = new Uint8Array(total);
			let offset = 0;
			for (const chunk of httpRelayAudioChunks) {
				merged.set(chunk, offset);
				offset += chunk.byteLength;
			}
			httpRelayAudioChunks = [];
			audioB64 = bytesToBase64(merged);
		} else {
			httpRelayAudioChunks = [];
		}
		const screenB64 = hasAnyRelayOnlyPeer() && httpRelayPendingScreen ? httpRelayPendingScreen : undefined;
		httpRelayPendingScreen = null;
		const screenStop = httpRelayPendingScreenStop || undefined;
		httpRelayPendingScreenStop = false;

		const res = await socialVoiceRelay(friendsState.accountId, {
			roomId,
			seq: httpRelaySeq,
			audio: audioB64,
			screen: screenB64,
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
			const nextDelay = screenSharing || httpRelayPendingScreen || httpRelayAudioChunks.length > 0 ? 35 : 70;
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
	stopRelayScreenPump();
	if (relaySocket) {
		try { relaySocket.close(); } catch {}
		relaySocket = null;
	}
	relayPeers.clear();
	relayPlaybackCursor.clear();
	for (const g of relayPeerGainNodes.values()) {
		try { g.disconnect(); } catch {}
	}
	relayPeerGainNodes.clear();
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
						relayRemoteCanvases.delete(msg.userId);
					} else if (msg.type === "screen_stop" && msg.from) {
						relayRemoteCanvases.delete(msg.from);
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
	};
	window.addEventListener("pointerdown", unlock, { passive: true });
	window.addEventListener("keydown", unlock, { passive: true });
}
const remoteAudioElements = new Map<string, HTMLAudioElement>();
const remoteSourceNodes = new Map<string, MediaStreamAudioSourceNode>();
const remoteGainNodes = new Map<string, GainNode>();
const remoteAnalysers = new Map<string, { analyser: AnalyserNode; data: Uint8Array }>();
let localSourceNode: MediaStreamAudioSourceNode | null = null;
let localAnalyser: { analyser: AnalyserNode; data: Uint8Array } | null = null;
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
	}
	if (playbackAudioContext && playbackAudioContext.state === "suspended") {
		void playbackAudioContext.resume().catch(() => {});
	}
	return playbackAudioContext;
}

function tuneOpusSdp(sdp: string): string {
	if (isLinuxWebKitEnv()) return sdp;
	const bitrate = audioSettings.quality === "studio" ? 128000 : 64000;
	const stereo = audioSettings.quality === "studio" ? 1 : 0;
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
	if (isLinuxWebKitEnv()) return;
	try {
		if (typeof RTCRtpSender === "undefined" || typeof RTCRtpSender.getCapabilities !== "function") return;
		const caps = RTCRtpSender.getCapabilities("video");
		if (!caps?.codecs?.length) return;
		const isLinuxWebKit =
			typeof navigator !== "undefined" &&
			/linux/i.test(navigator.userAgent || "") &&
			!/chrome|chromium|edg/i.test(navigator.userAgent || "");
		const vp8 = caps.codecs.filter((c) => c.mimeType.toLowerCase() === "video/vp8");
		const h264 = caps.codecs.filter((c) => c.mimeType.toLowerCase() === "video/h264");
		const vp9 = caps.codecs.filter((c) => c.mimeType.toLowerCase() === "video/vp9");
		const rest = caps.codecs.filter(
			(c) =>
				c.mimeType.toLowerCase() !== "video/vp8" &&
				c.mimeType.toLowerCase() !== "video/h264" &&
				c.mimeType.toLowerCase() !== "video/vp9"
		);
		const ordered = isLinuxWebKit ? [...vp8, ...h264, ...vp9, ...rest] : [...h264, ...vp8, ...vp9, ...rest];
		for (const transceiver of pc.getTransceivers()) {
			if (transceiver.sender.track?.kind === "video" && typeof transceiver.setCodecPreferences === "function") {
				transceiver.setCodecPreferences(ordered);
			}
		}
	} catch {}
}

async function applySenderQualityParams(pc: RTCPeerConnection) {
	const maxVideoBitrate = resolveMaxBitrate(screenSettings);
	const maxAudioBitrate = audioSettings.quality === "studio" ? 128000 : 64000;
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
					screenSettings.resolution === "1080p" || screenSettings.resolution === "1440p" || screenSettings.resolution === "source" || screenSettings.contentHint === "detail"
						? "maintain-resolution"
						: "maintain-framerate";
			} else if (sender.track.kind === "audio") {
				params.encodings[0].maxBitrate = maxAudioBitrate;
			}
			await sender.setParameters(params);
		} catch {}
	}
}

async function refreshAudioDevices() {
	if (typeof navigator === "undefined" || !navigator.mediaDevices?.enumerateDevices) return;
	try {
		const list = await navigator.mediaDevices.enumerateDevices();
		audioDevices = list
			.filter((d) => d.kind === "audioinput")
			.map((d, idx) => ({
				deviceId: d.deviceId,
				label: d.label || `Microfone ${idx + 1}`
			}));
	} catch {}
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
			if (Math.abs(nextLevel - localAudioLevel) >= 5 || (nextLevel === 0 && localAudioLevel !== 0)) {
				localAudioLevel = nextLevel;
			}
			const nextSpeaking = avg > 12;
			if (nextSpeaking !== localSpeaking) localSpeaking = nextSpeaking;
		} else {
			if (localAudioLevel !== 0) localAudioLevel = 0;
			if (localSpeaking) localSpeaking = false;
		}

		let changed = false;
		const linuxWebKit = isLinuxWebKitEnv();
		const updated = participants.map((p) => {
			if (deafened) {
				if (p.speaking) {
					changed = true;
					return { ...p, speaking: false };
				}
				return p;
			}
			if (relaySpeakingTimers.has(p.id) || linuxWebKit) {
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
					report.forEach((stat) => {
						if (stat.type === "candidate-pair" && stat.state === "succeeded") {
							hasSucceededPair = true;
							if (typeof stat.currentRoundTripTime === "number") {
								rttMs = Math.round(stat.currentRoundTripTime * 1000);
							}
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
					for (const [key, audioEl] of remoteAudioElements.entries()) {
						if ((key === peerId || key.startsWith(`${peerId}:`)) && audioEl.paused && audioEl.srcObject && !deafened) {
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
		for (const track of outgoingStream.getAudioTracks()) {
			track.enabled = !muted && !deafened;
		}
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
		toast(micError, "error");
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
	const enrichedPayload =
		["invite", "accept", "room_peers"].includes(kind) && !payload.profile
			? { ...payload, profile: ownProfileMetadata() }
			: payload;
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
	clearPeerWatchdog(peerId);
	peerIceRestarts.delete(peerId);
	peerReceivingP2PAudio.delete(peerId);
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
			audio.srcObject = null;
			audio.remove();
			remoteAudioElements.delete(key);
		}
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
			const trackStream = event.streams?.[0] ?? new MediaStream([event.track]);
			let audio = remoteAudioElements.get(trackKey);
			if (!audio) {
				audio = document.createElement("audio");
				audio.autoplay = true;
				audio.setAttribute("playsinline", "true");
				audio.style.cssText = "position:fixed;width:1px;height:1px;opacity:0;pointer-events:none;left:-9999px;top:-9999px;";
				document.body.appendChild(audio);
				remoteAudioElements.set(trackKey, audio);
			}
			const currentPeer = participants.find((p) => p.id === peerId);
			const desiredGain = deafened ? 0 : Math.min(1, (currentPeer?.volume ?? 100) / 100);
			audio.srcObject = trackStream;
			audio.muted = deafened;
			audio.volume = desiredGain;
			audio.oncanplay = () => {
				void audio?.play().catch(() => {});
			};
			event.track.onunmute = () => {
				void audio?.play().catch(() => {});
			};
			ensureAudioUnlockListener();
			void audio.play().catch(() => {});
			const ctx = !isLinuxWebKitEnv() ? ensureAudioContext() : null;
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
			event.track.onended = () => {
				const el = remoteAudioElements.get(trackKey);
				if (el) {
					el.srcObject = null;
					el.remove();
					remoteAudioElements.delete(trackKey);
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
		} else if (event.track.kind === "video") {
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
				toast(`Conectado à call com ${senderProf.displayName || event.senderName}!`, "success");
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
		toast(`${senderProf.displayName || event.senderName} está chamando você para o chat de voz!`, "info");
		return;
	}

	if (!active || event.roomId !== roomId) return;

	if (event.kind === "accept") {
		const senderProf = extractSenderProfile(event);
		const senderAvatar = senderProf.avatarUrl ?? event.senderAvatar;
		toast(`${senderProf.displayName || event.senderName} entrou no chat de voz!`, "success");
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
				id: p.id,
				username: p.username,
				displayName: p.displayName ?? null,
				avatarUrl: p.avatarUrl && p.avatarUrl.length <= 16384 ? p.avatarUrl : null,
				banner: p.banner && p.banner.length <= 16384 ? p.banner : null
			}));
			await sendSignal(event.senderId, "room_peers", { peers: peersPayload });
			const newPeerPayload = [{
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
		toast(`${event.senderName} recusou o convite de voz.`, "info");
		cleanupPeer(event.senderId);
		return;
	}

	if (event.kind === "leave") {
		toast(`${event.senderName} saiu do chat de voz.`, "info");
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
		const backoff = pollFailures > 0 ? Math.min(12000, 2500 * Math.min(pollFailures, 4)) : 0;
		const delay = backoff || (active ? 1100 : hidden ? 6000 : 2500);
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
	get activeStreamStats() { return activeStreamStats; },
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
			toast("Aguarde a conexão com a rede social antes de chamar por voz.", "warning");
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
			toast(`${friend.username} já está na call com você.`, "info");
			return;
		}
		if (participants.length + 1 >= MAX_VOICE_PARTICIPANTS) {
			toast(`A call atingiu o limite máximo de ${MAX_VOICE_PARTICIPANTS} jogadores.`, "warning");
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
			toast(`Convite de voz enviado para ${friend.username}!`, "success");
		} catch (error) {
			cleanupPeer(friend.id);
			toast(String(error), "error");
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
		toast(`Conectado à call com ${invite.senderName}!`, "success");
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
				audio.muted = deafened;
				audio.volume = deafened ? 0 : Math.min(1, clamped / 100);
			}
		}
		const relayGain = relayPeerGainNodes.get(peerId);
		if (relayGain) {
			relayGain.gain.value = deafened ? 0 : Math.min(2, clamped / 100);
		}
	},

	async updateAudioSettings(patch: Partial<AudioSettings>) {
		const deviceChanged = patch.deviceId !== undefined && patch.deviceId !== audioSettings.deviceId;
		const qualityChanged = patch.quality !== undefined && patch.quality !== audioSettings.quality;
		const prevKrisp = audioSettings.krispMode;
		const krispChanged = patch.krispMode !== undefined && patch.krispMode !== prevKrisp;
		const krispToggledOnOff = krispChanged && (prevKrisp === "off" || patch.krispMode === "off");
		audioSettings = { ...audioSettings, ...patch };
		if (krispChanged && !krispToggledOnOff && krispHandle) {
			krispHandle.setMode(audioSettings.krispMode);
		}
		if (!active) return;
		if (deviceChanged || qualityChanged || krispToggledOnOff) {
			await acquireMicrophone(true);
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
		if (preset === "ultra_fluid") {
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
				toast(`Transmitindo agora: ${src.name}`, "info");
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
				audio.muted = false;
				audio.volume = Math.min(1, (peer?.volume ?? 100) / 100);
			}
		}
		if (localAudioStream) {
			for (const track of localAudioStream.getAudioTracks()) {
				track.enabled = !muted && !deafened;
			}
		}
	},

	toggleDeafen() {
		deafened = !deafened;
		if (deafened) muted = true;
		if (localAudioStream) {
			for (const track of localAudioStream.getAudioTracks()) {
				track.enabled = !muted && !deafened;
			}
		}
		for (const [key, audio] of remoteAudioElements.entries()) {
			const peerId = key.split(":")[0];
			const peer = participants.find((p) => p.id === peerId);
			audio.muted = deafened;
			audio.volume = deafened ? 0 : Math.min(1, (peer?.volume ?? 100) / 100);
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
								toast(screenError, "warning");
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
				const hasAudioTrack = stream.getAudioTracks().length > 0;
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
				toast(`Transmitindo tela (${labelRes} · ${fpsLabel} FPS${audioTag})!`, "success");
				return;
			} catch (error) {
				const name = error instanceof DOMException ? error.name : "";
				if (!isLinuxWebKit && (name === "AbortError" || name === "NotAllowedError" || name === "PermissionDeniedError")) {
					if (name === "NotAllowedError" || name === "PermissionDeniedError") {
						screenError = "Permissão de captura de tela recusada. Clique em Permitir quando o aviso aparecer.";
						toast(screenError, "warning");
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
					`http://127.0.0.1:${mediaPort}/screen-frame?id=${encodeURIComponent(sourceId)}&w=${firstDims.w}&h=${firstDims.h}${tokenQuery}`,
					{ cache: "no-store" }
				);
				if (!firstRes.ok) throw new Error("Captura nativa indisponível");
				const hasFastBmp = firstRes.headers.get("x-frame-fast") === "1";
				const firstBlob = await firstRes.blob();
				setLocalScreenFrame(firstBlob);
				if (httpRelayActive && hasAnyRelayOnlyPeer() && firstBlob.type === "image/jpeg" && firstBlob.size <= 240000) {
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

				const captureFps = isLinuxWebKit ? Math.min(60, screenSettings.fps) : 0;
				const stream = canvas.captureStream(captureFps);
				const canvasTrack = stream.getVideoTracks()[0] as (MediaStreamTrack & { requestFrame?: () => void }) | undefined;
				if (canvasTrack && "contentHint" in canvasTrack) {
					canvasTrack.contentHint = screenSettings.contentHint;
				}
				canvasTrack?.requestFrame?.();

				nativeScreenActive = true;
				nativeStreamReturnsJpeg = firstBlob.type === "image/jpeg";
				localScreenStream = stream;
				screenSharing = true;
				activeScreenPeerId = "local";
				startRelayScreenPump();
				activeStreamStats = {
					width: canvas.width,
					height: canvas.height,
					fps: screenSettings.fps,
					sourceName: sourceInfo?.name || "Tela",
					turbo: hasFastBmp
				};

				const frameTimes: number[] = [performance.now()];

				const pump = async () => {
					if (token !== nativeCaptureToken || !nativeCanvas || !screenSharing) return;
					const startedAt = performance.now();
					const hasViewers = peerConnections.size > 0 || relayPeers.size > 0 || localPreviewVisible;
					const effectiveFps = !hasViewers ? 4 : hasFastBmp ? screenSettings.fps : Math.min(15, screenSettings.fps);
					try {
						const activeId = selectedSourceId || sourceId;
						const currentSource = captureSources.find((s) => s.id === activeId) || sourceInfo;
						const exactDims = targetCaptureDims(currentSource);
						const res = await fetch(
							`http://127.0.0.1:${mediaPort}/screen-frame?id=${encodeURIComponent(activeId)}&w=${exactDims.w}&h=${exactDims.h}${tokenQuery}`,
							{ cache: "no-store" }
						);
						if (token !== nativeCaptureToken || !screenSharing) return;
						if (res.status === 200) {
							const fastHdr = res.headers.get("x-frame-fast") === "1";
							const blob = await res.blob();
							if (localPreviewVisible) {
								setLocalScreenFrame(blob);
							}
							const relayNeeded = hasAnyRelayOnlyPeer();
							const wsReady = relaySocket?.readyState === WebSocket.OPEN && relaySocket.bufferedAmount <= 393216;
							const relayLimit = wsReady ? 380000 : 250000;
							let relaySentDirect = false;
							if (relayNeeded && blob.type === "image/jpeg" && blob.size <= relayLimit) {
								relaySentDirect = true;
								if (wsReady) {
									void blob.arrayBuffer().then((buf) => {
										if (relaySocket?.readyState === WebSocket.OPEN) {
											const frame = new Uint8Array(1 + buf.byteLength);
											frame[0] = 2;
											frame.set(new Uint8Array(buf), 1);
											try { relaySocket.send(frame); } catch {}
										}
									}).catch(() => {});
								} else if (httpRelayActive) {
									void blob.arrayBuffer().then((buf) => {
										if (httpRelayActive) httpRelayPendingScreen = bytesToBase64(new Uint8Array(buf));
									}).catch(() => {});
								}
							}
							const needsCanvasDraw = peerConnections.size > 0 || (relayNeeded && !relaySentDirect);
							if (needsCanvasDraw) {
								const bmp = await createImageBitmap(blob);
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
								// If a crisp 1080p JPEG exceeded the HTTP relay cap, downscale a relay copy cleanly instead of dropping frames.
								if (relayNeeded && !relaySentDirect && (wsReady || httpRelayActive)) {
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
												if (!rBlob || rBlob.size > relayLimit) return;
												void rBlob.arrayBuffer().then((buf) => {
													if (relaySocket?.readyState === WebSocket.OPEN) {
														const frame = new Uint8Array(1 + buf.byteLength);
														frame[0] = 2;
														frame.set(new Uint8Array(buf), 1);
														try { relaySocket.send(frame); } catch {}
													} else if (httpRelayActive) {
														httpRelayPendingScreen = bytesToBase64(new Uint8Array(buf));
													}
												}).catch(() => {});
											},
											"image/jpeg",
											0.72
										);
									}
								}
								bmp.close();
								canvasTrack?.requestFrame?.();
							}

							const now = performance.now();
							frameTimes.push(now);
							while (frameTimes.length > 1 && now - frameTimes[0] > 1000) {
								frameTimes.shift();
							}
							const measuredFps = Math.min(screenSettings.fps, Math.max(1, frameTimes.length));
							activeStreamStats = {
								width: needsCanvasDraw ? canvas.width : exactDims.w,
								height: needsCanvasDraw ? canvas.height : exactDims.h,
								fps: hasViewers ? measuredFps : screenSettings.fps,
								sourceName: currentSource?.name || "Tela",
								turbo: fastHdr
							};
						}
					} catch {}
					if (token !== nativeCaptureToken || !screenSharing) return;
					const elapsed = performance.now() - startedAt;
					const targetInterval = 1000 / Math.max(1, effectiveFps);
					const waitMs = Math.max(1, Math.round(targetInterval - elapsed));
					nativeCaptureTimer = setTimeout(() => void pump(), waitMs);
				};
				nativeCaptureTimer = setTimeout(() => void pump(), 16);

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
				toast(`Transmitindo ${sourceInfo?.name || "tela"} (${labelRes} · ${screenSettings.fps} FPS)!`, "success");
				return;
			} catch (err) {
				console.warn("Luxmc native screen capture fallback:", err);
				screenError = "Não foi possível iniciar a captura de tela nativa. No Linux, instale ffmpeg ou grim/scrot para compartilhar tela caso o navegador interno bloqueie.";
				toast(screenError, "error");
			}
		} else {
			screenError = "Nenhuma fonte de captura disponível. No Linux, instale ffmpeg ou grim para compartilhar sua tela.";
			toast(screenError, "warning");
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
		stopRelayScreenPump();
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
