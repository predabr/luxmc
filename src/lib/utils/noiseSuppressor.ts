export type NoiseSuppressionMode = "off" | "mild" | "krisp" | "max";

export interface NoiseSuppressorHandle {
	stream: MediaStream;
	setMode: (mode: NoiseSuppressionMode) => void;
	dispose: () => void;
}

interface ModeParams {
	hpFreq: number;
	lpFreq: number;
	thresholdMultiplier: number;
	minVoiceEnergy: number;
	floorAttenuation: number;
	holdMs: number;
	minVoiceRatio: number;
}

const MODE_PARAMS: Record<Exclude<NoiseSuppressionMode, "off">, ModeParams> = {
	mild: {
		hpFreq: 75,
		lpFreq: 13500,
		thresholdMultiplier: 1.75,
		minVoiceEnergy: 0.008,
		floorAttenuation: 0.08,
		holdMs: 280,
		minVoiceRatio: 0.22
	},
	krisp: {
		hpFreq: 90,
		lpFreq: 11500,
		thresholdMultiplier: 2.45,
		minVoiceEnergy: 0.014,
		floorAttenuation: 0.015,
		holdMs: 230,
		minVoiceRatio: 0.30
	},
	max: {
		hpFreq: 110,
		lpFreq: 9800,
		thresholdMultiplier: 3.3,
		minVoiceEnergy: 0.022,
		floorAttenuation: 0.004,
		holdMs: 190,
		minVoiceRatio: 0.36
	}
};

export function createKrispPipeline(
	ctx: AudioContext,
	rawStream: MediaStream,
	initialMode: NoiseSuppressionMode
): NoiseSuppressorHandle {
	let mode: NoiseSuppressionMode = initialMode;

	const source = ctx.createMediaStreamSource(rawStream);

	const highpass = ctx.createBiquadFilter();
	highpass.type = "highpass";
	highpass.Q.value = 0.707;

	const humNotch = ctx.createBiquadFilter();
	humNotch.type = "notch";
	humNotch.frequency.value = 60;
	humNotch.Q.value = 6;

	const presence = ctx.createBiquadFilter();
	presence.type = "peaking";
	presence.frequency.value = 2600;
	presence.Q.value = 1.1;
	presence.gain.value = 2.0;

	const lowpass = ctx.createBiquadFilter();
	lowpass.type = "lowpass";
	lowpass.Q.value = 0.707;

	const gateGain = ctx.createGain();
	gateGain.gain.value = 1.0;

	const compressor = ctx.createDynamicsCompressor();
	compressor.threshold.value = -22;
	compressor.knee.value = 18;
	compressor.ratio.value = 3.2;
	compressor.attack.value = 0.004;
	compressor.release.value = 0.15;

	const analyser = ctx.createAnalyser();
	analyser.fftSize = 512;
	analyser.smoothingTimeConstant = 0.35;

	const dest = ctx.createMediaStreamDestination();

	source.connect(highpass);
	highpass.connect(humNotch);
	humNotch.connect(presence);
	presence.connect(lowpass);
	lowpass.connect(analyser);
	lowpass.connect(gateGain);
	gateGain.connect(compressor);
	compressor.connect(dest);

	const freqBins = new Uint8Array(analyser.frequencyBinCount);
	const sampleRate = ctx.sampleRate || 48000;
	const binHz = sampleRate / analyser.fftSize;
	const voiceStartBin = Math.max(1, Math.floor(260 / binHz));
	const voiceEndBin = Math.min(freqBins.length - 1, Math.ceil(3600 / binHz));

	let noiseFloor = 0.012;
	let gateOpenUntil = 0;
	let gateState = 1.0;

	function applyFilterTuning(nextMode: NoiseSuppressionMode) {
		if (nextMode === "off") {
			highpass.frequency.setTargetAtTime(20, ctx.currentTime, 0.02);
			lowpass.frequency.setTargetAtTime(20000, ctx.currentTime, 0.02);
			presence.gain.setTargetAtTime(0, ctx.currentTime, 0.02);
			gateGain.gain.setTargetAtTime(1.0, ctx.currentTime, 0.015);
			gateState = 1.0;
			return;
		}
		const p = MODE_PARAMS[nextMode];
		highpass.frequency.setTargetAtTime(p.hpFreq, ctx.currentTime, 0.02);
		lowpass.frequency.setTargetAtTime(p.lpFreq, ctx.currentTime, 0.02);
		presence.gain.setTargetAtTime(2.0, ctx.currentTime, 0.02);
	}

	applyFilterTuning(mode);

	const interval = setInterval(() => {
		if (mode === "off") return;
		const p = MODE_PARAMS[mode];
		analyser.getByteFrequencyData(freqBins);

		let voiceSum = 0;
		for (let i = voiceStartBin; i <= voiceEndBin; i++) {
			voiceSum += freqBins[i] / 255;
		}
		const voiceEnergy = voiceSum / Math.max(1, voiceEndBin - voiceStartBin + 1);

		let totalSum = 0;
		for (let i = 1; i < freqBins.length; i++) {
			totalSum += freqBins[i] / 255;
		}
		const totalEnergy = totalSum / Math.max(1, freqBins.length - 1);
		const voiceRatio = totalEnergy > 0.001 ? voiceEnergy / (totalEnergy * 2.4) : 0;

		const now = performance.now();
		const threshold = Math.max(p.minVoiceEnergy, noiseFloor * p.thresholdMultiplier);
		const isVoice = voiceEnergy >= threshold && voiceRatio >= p.minVoiceRatio;

		if (isVoice) {
			gateOpenUntil = now + p.holdMs;
			if (gateState < 0.99) {
				gateState = 1.0;
				gateGain.gain.setTargetAtTime(1.0, ctx.currentTime, 0.006);
			}
		} else {
			if (voiceEnergy < threshold * 0.95) {
				noiseFloor = noiseFloor * 0.96 + voiceEnergy * 0.04;
				noiseFloor = Math.min(0.09, Math.max(0.003, noiseFloor));
			}
			if (now > gateOpenUntil && gateState > p.floorAttenuation + 0.005) {
				gateState = p.floorAttenuation;
				gateGain.gain.setTargetAtTime(p.floorAttenuation, ctx.currentTime, 0.065);
			}
		}
	}, 20);

	return {
		stream: dest.stream,
		setMode(nextMode: NoiseSuppressionMode) {
			mode = nextMode;
			applyFilterTuning(nextMode);
		},
		dispose() {
			clearInterval(interval);
			try { source.disconnect(); } catch {}
			try { highpass.disconnect(); } catch {}
			try { humNotch.disconnect(); } catch {}
			try { presence.disconnect(); } catch {}
			try { lowpass.disconnect(); } catch {}
			try { analyser.disconnect(); } catch {}
			try { gateGain.disconnect(); } catch {}
			try { compressor.disconnect(); } catch {}
			for (const t of dest.stream.getTracks()) t.stop();
		}
	};
}
