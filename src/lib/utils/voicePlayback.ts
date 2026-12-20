export interface RelayVoiceDecision {
	selfLinuxWebKit: boolean;
	wsOpen: boolean;
	relayPeerCount: number;
	hasRelayOnlyPeer: boolean;
	hasPeerNeedingRelay: boolean;
}

export function shouldRelayVoiceAudio(decision: RelayVoiceDecision): boolean {
	if (decision.hasPeerNeedingRelay) return true;
	if (decision.selfLinuxWebKit) return decision.relayPeerCount > 0;
	if (decision.wsOpen) return decision.relayPeerCount > 0;
	return decision.hasRelayOnlyPeer;
}

export interface HttpRelayCoverage {
	selfLinuxWebKit: boolean;
	participantCount: number;
	hasRelayOnlyPeer: boolean;
	hasPeerNeedingRelay: boolean;
}

export function httpRelayCoveredByP2p(coverage: HttpRelayCoverage): boolean {
	return (
		!coverage.selfLinuxWebKit &&
		coverage.participantCount > 0 &&
		!coverage.hasRelayOnlyPeer &&
		!coverage.hasPeerNeedingRelay
	);
}

export type RemoteAudioSinkMode = "relay" | "webaudio" | "element" | "muted";

export interface RemoteAudioSinkState {
	relayLive: boolean;
	webAudioConfirmed: boolean;
	deafened: boolean;
	screenMuted?: boolean;
	desiredGain: number;
}

export interface RemoteAudioSinkResolution {
	mode: RemoteAudioSinkMode;
	elementMuted: boolean;
	gain: number;
}

export function resolveRemoteAudioSink(state: RemoteAudioSinkState): RemoteAudioSinkResolution {
	if (state.deafened || state.screenMuted || state.desiredGain <= 0) {
		return { mode: "muted", elementMuted: true, gain: 0 };
	}
	if (state.relayLive) {
		return { mode: "relay", elementMuted: true, gain: 0 };
	}
	if (state.webAudioConfirmed) {
		return { mode: "webaudio", elementMuted: true, gain: state.desiredGain };
	}
	return { mode: "element", elementMuted: false, gain: 0 };
}

export function confirmWebAudioSink(confirmed: boolean, probeAudible: boolean): boolean {
	return confirmed || probeAudible;
}
