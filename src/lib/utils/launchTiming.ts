export const LAUNCH_STAGES = [
	"preparing",
	"checkingJava",
	"resolvingClasspath",
	"extractingNatives",
	"resolvingArgs",
	"validatingArgs",
	"spawning",
	"waitingForWindow",
	"running",
] as const;

export const LAUNCH_STAGE_LABEL_KEYS: Record<string, string> = {
	preparing: "ui.21e7c4817452bf68",
	checkingJava: "instanceSettingsNav.preparingRuntime",
	resolvingClasspath: "ui.4a2bda9086a2b484",
	extractingNatives: "ui.7aaa8c5b3528ffea",
	resolvingArgs: "ui.45eb67dd71456de2",
	validatingArgs: "instanceSettingsNav.validatingArguments",
	spawning: "instanceSettingsNav.startingGame",
	waitingForWindow: "instanceSettingsNav.waitingWindow",
	running: "ui.10096bc49ab1ac37",
	failed: "ui.48a319d9cbd85a5a",
};

export interface LaunchStageProgress {
	step: number;
	total: number;
	fraction: number;
}

export function launchStageProgress(stage: string): LaunchStageProgress {
	const total = LAUNCH_STAGES.length;
	const index = (LAUNCH_STAGES as readonly string[]).indexOf(stage);
	if (index < 0) return { step: 0, total, fraction: 0 };
	return { step: index + 1, total, fraction: index / (total - 1) };
}

export interface LaunchTimingSegment {
	name: string;
	ms: number;
}

export interface LaunchTimingSummary {
	outcome: string;
	totalMs: number;
	segments: LaunchTimingSegment[];
	line: string;
}

const TERMINAL_STAGES = new Set(["running", "failed", "finished", "cancelled"]);

export function createLaunchTiming(
	now: () => number = () => performance.now(),
	sink: (line: string) => void = (line) => console.info(line),
) {
	let marks: Array<{ name: string; at: number }> = [];
	let finished = true;
	let lastSummary: LaunchTimingSummary | null = null;
	let currentSink = sink;

	function begin() {
		marks = [{ name: "click", at: now() }];
		finished = false;
	}

	function finish(outcome: string): LaunchTimingSummary | null {
		if (finished || marks.length === 0) return lastSummary;
		finished = true;
		const end = now();
		const segments: LaunchTimingSegment[] = [];
		for (let i = 0; i < marks.length; i += 1) {
			const next = i + 1 < marks.length ? marks[i + 1].at : end;
			segments.push({ name: marks[i].name, ms: Math.max(0, Math.round(next - marks[i].at)) });
		}
		const totalMs = Math.max(0, Math.round(end - marks[0].at));
		const detail = segments.map((segment) => `${segment.name}=${segment.ms}ms`).join(" ");
		const line = `[launch-timing] outcome=${outcome} total=${totalMs}ms ${detail}`;
		lastSummary = { outcome, totalMs, segments, line };
		try {
			currentSink(line);
		} catch {}
		return lastSummary;
	}

	function mark(name: string) {
		if (finished) begin();
		if (marks[marks.length - 1]?.name === name) return;
		marks.push({ name, at: now() });
	}

	function markStage(stage: string) {
		if (!stage) return;
		if (TERMINAL_STAGES.has(stage)) {
			if (finished) return;
			mark(stage);
			finish(stage);
			return;
		}
		mark(stage);
	}

	return {
		begin,
		mark,
		markStage,
		finish,
		setSink(next: (line: string) => void) {
			currentSink = next;
		},
		get active() {
			return !finished;
		},
		get lastSummary() {
			return lastSummary;
		},
	};
}

export const launchTiming = createLaunchTiming();
