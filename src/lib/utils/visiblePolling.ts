type VisibilitySubscriber = {
	onHidden: () => void;
	onVisible: () => void;
};

const subscribers = new Set<VisibilitySubscriber>();
let listening = false;

function dispatchVisibility(): void {
	const hidden = document.hidden;
	for (const subscriber of [...subscribers]) {
		if (hidden) subscriber.onHidden();
		else subscriber.onVisible();
	}
}

function subscribeVisibility(subscriber: VisibilitySubscriber): () => void {
	if (typeof document === "undefined") return () => {};
	subscribers.add(subscriber);
	if (!listening) {
		document.addEventListener("visibilitychange", dispatchVisibility);
		listening = true;
	}
	return () => {
		subscribers.delete(subscriber);
		if (subscribers.size === 0 && listening) {
			document.removeEventListener("visibilitychange", dispatchVisibility);
			listening = false;
		}
	};
}

function isHidden(): boolean {
	return typeof document !== "undefined" && document.hidden;
}

export interface VisibleIntervalOptions {
	immediate?: boolean;
	catchUp?: "always" | "when-due";
}

export function startVisibleInterval(
	callback: () => unknown,
	intervalMs: number,
	options: VisibleIntervalOptions = {}
): () => void {
	let disposed = false;
	let timer: ReturnType<typeof setInterval> | null = null;
	let resumeTimer: ReturnType<typeof setTimeout> | null = null;
	let paused = isHidden();
	let lastRunAt = Date.now();

	const run = (): void => {
		lastRunAt = Date.now();
		void callback();
	};
	const clearTimers = (): void => {
		if (timer !== null) clearInterval(timer);
		if (resumeTimer !== null) clearTimeout(resumeTimer);
		timer = null;
		resumeTimer = null;
	};
	const start = (catchUp: boolean): void => {
		if (disposed || timer !== null || resumeTimer !== null || isHidden()) return;
		const dueIn = catchUp && options.catchUp === "when-due"
			? Math.max(0, intervalMs - (Date.now() - lastRunAt))
			: 0;
		if (dueIn > 0) {
			resumeTimer = setTimeout(() => {
				resumeTimer = null;
				start(true);
			}, dueIn);
			return;
		}
		timer = setInterval(run, intervalMs);
		if (catchUp) run();
	};
	const unsubscribe = subscribeVisibility({
		onHidden: () => {
			paused = true;
			clearTimers();
		},
		onVisible: () => {
			if (!paused) return;
			paused = false;
			start(true);
		}
	});

	start(false);
	if (options.immediate && !isHidden()) run();

	return () => {
		if (disposed) return;
		disposed = true;
		clearTimers();
		unsubscribe();
	};
}

export interface VisiblePollingOptions {
	immediate?: boolean;
}

export function startVisiblePolling(
	task: () => unknown,
	delayMs: number | (() => number),
	options: VisiblePollingOptions = {}
): () => void {
	let disposed = false;
	let timer: ReturnType<typeof setTimeout> | null = null;
	let running = false;
	let waitingVisible = false;

	const schedule = (): void => {
		if (disposed || timer !== null || running) return;
		if (isHidden()) {
			waitingVisible = true;
			return;
		}
		waitingVisible = false;
		const delay = typeof delayMs === "function" ? delayMs() : delayMs;
		timer = setTimeout(() => {
			timer = null;
			void run();
		}, Math.max(0, delay));
	};
	const run = async (): Promise<void> => {
		if (disposed || running) return;
		if (isHidden()) {
			waitingVisible = true;
			return;
		}
		running = true;
		waitingVisible = false;
		try {
			await task();
		} catch {
		} finally {
			running = false;
			schedule();
		}
	};
	const unsubscribe = subscribeVisibility({
		onHidden: () => {
			if (timer !== null) {
				clearTimeout(timer);
				timer = null;
				waitingVisible = true;
			}
		},
		onVisible: () => {
			if (waitingVisible && !running) void run();
		}
	});

	if (options.immediate === false) schedule();
	else void run();

	return () => {
		if (disposed) return;
		disposed = true;
		if (timer !== null) clearTimeout(timer);
		timer = null;
		unsubscribe();
	};
}
