import { describe, expect, it } from "vitest";
import {
	confirmWebAudioSink,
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
	it("mutes the WebRTC sinks while relay PCM is live", () => {
		expect(
			resolveRemoteAudioSink({ relayLive: true, webAudioConfirmed: true, deafened: false, desiredGain: 1 })
		).toEqual({ mode: "relay", elementMuted: true, gain: 0 });
	});

	it("restores the WebAudio gain when relay stops instead of staying muted forever", () => {
		expect(
			resolveRemoteAudioSink({ relayLive: false, webAudioConfirmed: true, deafened: false, desiredGain: 1.2 })
		).toEqual({ mode: "webaudio", elementMuted: true, gain: 1.2 });
	});

	it("falls back to the native element while WebAudio is unconfirmed and relay is silent", () => {
		expect(
			resolveRemoteAudioSink({ relayLive: false, webAudioConfirmed: false, deafened: false, desiredGain: 1 })
		).toEqual({ mode: "element", elementMuted: false, gain: 0 });
	});

	it("keeps everything muted when deafened, screen-muted or volume is zero", () => {
		expect(
			resolveRemoteAudioSink({ relayLive: false, webAudioConfirmed: true, deafened: true, desiredGain: 1 })
		).toEqual({ mode: "muted", elementMuted: true, gain: 0 });
		expect(
			resolveRemoteAudioSink({
				relayLive: false,
				webAudioConfirmed: false,
				deafened: false,
				screenMuted: true,
				desiredGain: 1
			})
		).toEqual({ mode: "muted", elementMuted: true, gain: 0 });
		expect(
			resolveRemoteAudioSink({ relayLive: false, webAudioConfirmed: true, deafened: false, desiredGain: 0 })
		).toEqual({ mode: "muted", elementMuted: true, gain: 0 });
	});
});

describe("confirmWebAudioSink", () => {
	it("confirms on audible pre-gain signal and never un-confirms", () => {
		expect(confirmWebAudioSink(false, true)).toBe(true);
		expect(confirmWebAudioSink(false, false)).toBe(false);
		expect(confirmWebAudioSink(true, false)).toBe(true);
	});
});
