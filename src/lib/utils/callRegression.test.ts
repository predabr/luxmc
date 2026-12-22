import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import {
	advanceRemoteAudioSink,
	isRelaySinkLive,
	initialRemoteAudioSinkMachine,
	resolveRemoteAudioSink
} from "./voicePlayback";

describe("local screen preview CSP", () => {
	it("allows the loopback MJPEG preview image", () => {
		const conf = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8"));
		const csp = conf.app.security.csp as string;
		const imgSrc = csp.split(";").find((part) => part.trim().startsWith("img-src")) ?? "";
		expect(imgSrc).toContain("http://127.0.0.1:*");
	});
});

describe("remote audio sink machine", () => {
	it("only mutes the element for a trial after audible probes, then confirms WebAudio", () => {
		let machine = initialRemoteAudioSinkMachine();
		expect(resolveRemoteAudioSink({ relayLive: false, sinkPhase: machine.phase, deafened: false, desiredGain: 1 }))
			.toEqual({ mode: "element", elementMuted: false, gain: 0 });
		machine = advanceRemoteAudioSink(machine, true);
		expect(machine.phase).toBe("element");
		machine = advanceRemoteAudioSink(machine, true);
		expect(machine.phase).toBe("trial");
		expect(resolveRemoteAudioSink({ relayLive: false, sinkPhase: machine.phase, deafened: false, desiredGain: 1 }))
			.toEqual({ mode: "webaudio", elementMuted: true, gain: 0.5 });
		machine = advanceRemoteAudioSink(machine, true);
		expect(machine.phase).toBe("webaudio");
	});

	it("returns to the element when the trial goes silent and does not retry immediately", () => {
		let machine = initialRemoteAudioSinkMachine();
		machine = advanceRemoteAudioSink(machine, true);
		machine = advanceRemoteAudioSink(machine, true);
		machine = advanceRemoteAudioSink(machine, false, true);
		expect(machine.phase).toBe("element");
		for (let i = 0; i < 5; i++) machine = advanceRemoteAudioSink(machine, true);
		expect(machine.phase).toBe("element");
	});

	it("keeps WebAudio through speech pauses but un-confirms when input is audible and output is silent", () => {
		let machine = initialRemoteAudioSinkMachine();
		machine = advanceRemoteAudioSink(machine, true);
		machine = advanceRemoteAudioSink(machine, true);
		machine = advanceRemoteAudioSink(machine, true);
		expect(machine.phase).toBe("webaudio");
		for (let i = 0; i < 10; i++) machine = advanceRemoteAudioSink(machine, false, false);
		expect(machine.phase).toBe("webaudio");
		machine = advanceRemoteAudioSink(machine, false, true);
		machine = advanceRemoteAudioSink(machine, false, true);
		expect(machine.phase).toBe("element");
	});
});

describe("relay sink liveness", () => {
	it("does not mute the element when relay frames arrive but playback is suspended", () => {
		expect(isRelaySinkLive({ frameAgeMs: 50, playbackState: "suspended" })).toBe(false);
		expect(isRelaySinkLive({ frameAgeMs: 50, playbackState: null })).toBe(false);
		expect(isRelaySinkLive({ frameAgeMs: 50, playbackState: "running" })).toBe(true);
		expect(isRelaySinkLive({ frameAgeMs: 5000, playbackState: "running" })).toBe(false);
	});
});

describe("http relay coverage deadlock", () => {
	it("does not skip HTTP relay when a participant is not P2P connected and relayPeers is empty", async () => {
		const { httpRelayCoveredByP2p } = await import("./voicePlayback");
		expect(httpRelayCoveredByP2p({ selfLinuxWebKit: false, participantCount: 1, hasRelayOnlyPeer: false, hasPeerNeedingRelay: false, allParticipantsP2pConnected: false })).toBe(false);
		expect(httpRelayCoveredByP2p({ selfLinuxWebKit: false, participantCount: 1, hasRelayOnlyPeer: false, hasPeerNeedingRelay: false, allParticipantsP2pConnected: true })).toBe(true);
	});
});
