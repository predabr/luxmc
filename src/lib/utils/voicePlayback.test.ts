import { describe, expect, it } from "vitest";
import {
	httpRelayCoveredByP2p,
	resolveRemoteAudioSink,
	shouldRelayVoiceAudio
} from "./voicePlayback";

describe("shouldRelayVoiceAudio", () => {
	it("relays from a Windows sender to a peer that needs relay even when P2P is connected and WS is down", () => {
		expect(
			shouldRelayVoiceAudio({
				selfLinuxWebKit: false,
				wsOpen: false,
				relayPeerCount: 0,
				hasRelayOnlyPeer: false,
				hasPeerNeedingRelay: true
			})
		).toBe(true);
	});

	it("keeps HTTP relay silent for a Windows sender whose peers hear WebRTC fine", () => {
		expect(
			shouldRelayVoiceAudio({
				selfLinuxWebKit: false,
				wsOpen: false,
				relayPeerCount: 1,
				hasRelayOnlyPeer: false,
				hasPeerNeedingRelay: false
			})
		).toBe(false);
	});

	it("relays when the WebSocket relay is open or a peer has no P2P path", () => {
		expect(
			shouldRelayVoiceAudio({
				selfLinuxWebKit: false,
				wsOpen: true,
				relayPeerCount: 1,
				hasRelayOnlyPeer: false,
				hasPeerNeedingRelay: false
			})
		).toBe(true);
		expect(
			shouldRelayVoiceAudio({
				selfLinuxWebKit: false,
				wsOpen: false,
				relayPeerCount: 1,
				hasRelayOnlyPeer: true,
				hasPeerNeedingRelay: false
			})
		).toBe(true);
	});

	it("relays from Linux whenever a relay peer is present", () => {
		expect(
			shouldRelayVoiceAudio({
				selfLinuxWebKit: true,
				wsOpen: false,
				relayPeerCount: 1,
				hasRelayOnlyPeer: false,
				hasPeerNeedingRelay: false
			})
		).toBe(true);
		expect(
			shouldRelayVoiceAudio({
				selfLinuxWebKit: true,
				wsOpen: false,
				relayPeerCount: 0,
				hasRelayOnlyPeer: false,
				hasPeerNeedingRelay: false
			})
		).toBe(false);
	});
});

describe("httpRelayCoveredByP2p", () => {
	it("does not let a Windows sender skip HTTP relay when a peer needs relay audio", () => {
		expect(
			httpRelayCoveredByP2p({
				selfLinuxWebKit: false,
				participantCount: 1,
				hasRelayOnlyPeer: false,
				hasPeerNeedingRelay: true
			})
		).toBe(false);
	});

	it("still skips HTTP relay when every peer hears WebRTC", () => {
		expect(
			httpRelayCoveredByP2p({
				selfLinuxWebKit: false,
				participantCount: 1,
				hasRelayOnlyPeer: false,
				hasPeerNeedingRelay: false
			})
		).toBe(true);
	});
});

describe("resolveRemoteAudioSink", () => {
	it("promotes proven P2P Opus over live relay PCM", () => {
		expect(
			resolveRemoteAudioSink({ relayLive: true, sinkPhase: "webaudio", deafened: false, desiredGain: 1 })
		).toEqual({ mode: "webaudio", elementMuted: true, gain: 1 });
	});

	it("keeps relay as fallback while the P2P sink is unproven", () => {
		expect(
			resolveRemoteAudioSink({ relayLive: true, sinkPhase: "element", deafened: false, desiredGain: 1 })
		).toEqual({ mode: "relay", elementMuted: true, gain: 0 });
	});

	it("probes the P2P sink at half gain during trial", () => {
		expect(
			resolveRemoteAudioSink({ relayLive: true, sinkPhase: "trial", deafened: false, desiredGain: 1 })
		).toEqual({ mode: "webaudio", elementMuted: true, gain: 0.5 });
	});

	it("restores the WebAudio gain when relay stops instead of staying muted forever", () => {
		expect(
			resolveRemoteAudioSink({ relayLive: false, sinkPhase: "webaudio", deafened: false, desiredGain: 1.2 })
		).toEqual({ mode: "webaudio", elementMuted: true, gain: 1.2 });
	});

	it("falls back to the native element while WebAudio is unproven and relay is silent", () => {
		expect(
			resolveRemoteAudioSink({ relayLive: false, sinkPhase: "element", deafened: false, desiredGain: 1 })
		).toEqual({ mode: "element", elementMuted: false, gain: 0 });
	});

	it("keeps everything muted when deafened, screen-muted or volume is zero", () => {
		expect(
			resolveRemoteAudioSink({ relayLive: false, sinkPhase: "webaudio", deafened: true, desiredGain: 1 })
		).toEqual({ mode: "muted", elementMuted: true, gain: 0 });
		expect(
			resolveRemoteAudioSink({
				relayLive: false,
				sinkPhase: "element",
				deafened: false,
				screenMuted: true,
				desiredGain: 1
			})
		).toEqual({ mode: "muted", elementMuted: true, gain: 0 });
		expect(
			resolveRemoteAudioSink({ relayLive: false, sinkPhase: "webaudio", deafened: false, desiredGain: 0 })
		).toEqual({ mode: "muted", elementMuted: true, gain: 0 });
	});
});

