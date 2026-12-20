export interface LaunchPrewarmDeps {
	enabled: () => boolean;
	busy: () => boolean;
	tasks: Array<() => Promise<unknown>>;
	idle?: (callback: () => void) => void;
	delayMs?: number;
	retryMs?: number;
	maxAttempts?: number;
}

function defaultIdle(callback: () => void) {
	if (typeof window !== "undefined" && typeof window.requestIdleCallback === "function") {
		window.requestIdleCallback(() => callback(), { timeout: 8000 });
		return;
	}
	setTimeout(callback, 1500);
}

export function createLaunchPrewarm() {
	let scheduled = false;
	return function scheduleLaunchPrewarm(deps: LaunchPrewarmDeps): () => void {
		if (scheduled) return () => {};
		scheduled = true;
		const idle = deps.idle ?? defaultIdle;
		const delayMs = deps.delayMs ?? 4000;
		const retryMs = deps.retryMs ?? 10000;
		const maxAttempts = deps.maxAttempts ?? 3;
		let cancelled = false;
		let timer: ReturnType<typeof setTimeout> | undefined;

		async function run(attempt: number) {
			if (cancelled) return;
			if (!deps.enabled()) return;
			if (deps.busy()) {
				if (attempt < maxAttempts) timer = setTimeout(() => idle(() => void run(attempt + 1)), retryMs);
				return;
			}
			for (const task of deps.tasks) {
				if (cancelled || !deps.enabled() || deps.busy()) return;
				try {
					await task();
				} catch {}
				if (cancelled) return;
				await new Promise<void>((resolve) => idle(resolve));
			}
		}

		timer = setTimeout(() => idle(() => void run(1)), delayMs);
		return () => {
			cancelled = true;
			if (timer) clearTimeout(timer);
		};
	};
}

export const scheduleLaunchPrewarm = createLaunchPrewarm();
