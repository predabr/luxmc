import { startVisibleInterval } from "$lib/utils/visiblePolling";

const TICK_MS = 60_000;

let now = $state(Date.now());
let stopTimer: (() => void) | null = null;
let subscribers = 0;

export function startTicker() {
	subscribers += 1;
	if (stopTimer) return;
	now = Date.now();
	stopTimer = startVisibleInterval(() => {
		now = Date.now();
	}, TICK_MS);
}

export function stopTicker() {
	if (subscribers === 0) return;
	subscribers -= 1;
	if (subscribers > 0 || !stopTimer) return;
	stopTimer();
	stopTimer = null;
}

export function tickerNow(): number {
	return now;
}
