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
	allParticipantsP2pConnected?: boolean;
}

export function httpRelayCoveredByP2p(coverage: HttpRelayCoverage): boolean {
	return (
		!coverage.selfLinuxWebKit &&
		coverage.participantCount > 0 &&
		!coverage.hasRelayOnlyPeer &&
		!coverage.hasPeerNeedingRelay &&
		coverage.allParticipantsP2pConnected !== false
	);
}

export type RemoteAudioSinkMode = "relay" | "webaudio" | "element" | "muted";

export type RemoteAudioSinkPhase = "element" | "trial" | "webaudio";

export interface RemoteAudioSinkMachine {
	phase: RemoteAudioSinkPhase;
	audibleProbes: number;
	silentProbes: number;
	trialCooldownProbes: number;
}

export function initialRemoteAudioSinkMachine(): RemoteAudioSinkMachine {
	return { phase: "element", audibleProbes: 0, silentProbes: 0, trialCooldownProbes: 0 };
}

export function advanceRemoteAudioSink(
	machine: RemoteAudioSinkMachine,
	probeAudible: boolean,
	inputAudible: boolean = probeAudible
): RemoteAudioSinkMachine {
	if (machine.phase === "trial") {
		if (probeAudible) {
			return { phase: "webaudio", audibleProbes: 0, silentProbes: 0, trialCooldownProbes: 0 };
		}
		if (!inputAudible) return machine;
		return { phase: "element", audibleProbes: 0, silentProbes: 0, trialCooldownProbes: 5 };
	}
	if (machine.phase === "webaudio") {
		if (probeAudible) return { ...machine, silentProbes: 0 };
		if (!inputAudible) return { ...machine, silentProbes: 0 };
		const silentProbes = machine.silentProbes + 1;
		return silentProbes >= 2
			? { phase: "element", audibleProbes: 0, silentProbes: 0, trialCooldownProbes: 5 }
			: { ...machine, silentProbes };
	}
	if (!inputAudible) return { ...machine, audibleProbes: 0 };
	if (machine.trialCooldownProbes > 0) {
		return { ...machine, audibleProbes: 0, trialCooldownProbes: machine.trialCooldownProbes - 1 };
	}
	const audibleProbes = machine.audibleProbes + 1;
	return audibleProbes >= 2
		? { phase: "trial", audibleProbes: 0, silentProbes: 0, trialCooldownProbes: 0 }
		: { ...machine, audibleProbes };
}

export interface RemoteAudioSinkState {
	relayLive: boolean;
	sinkPhase: RemoteAudioSinkPhase;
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
	if (state.sinkPhase === "webaudio") {
		return { mode: "webaudio", elementMuted: true, gain: state.desiredGain };
	}
	if (state.sinkPhase === "trial") {
		return { mode: "webaudio", elementMuted: true, gain: state.desiredGain * 0.5 };
	}
	if (state.relayLive) {
		return { mode: "relay", elementMuted: true, gain: 0 };
	}
	return { mode: "element", elementMuted: false, gain: 0 };
}


export interface RelaySinkLiveness {
	frameAgeMs: number | null;
	playbackState: string | null;
	windowMs?: number;
}

export function isRelaySinkLive(liveness: RelaySinkLiveness): boolean {
	if (liveness.playbackState !== "running") return false;
	if (liveness.frameAgeMs === null || liveness.frameAgeMs < 0) return false;
	return liveness.frameAgeMs < (liveness.windowMs ?? 1400);
}
