type Animation = { render: (now: number) => void; interval: number; next?: number };
const animations = new Set<Animation>();
let frame = 0;
let ticking = false;

function schedule() {
	cancelAnimationFrame(frame);
	frame = 0;
	if (!animations.size) return;
	frame = requestAnimationFrame(tick);
}

function tick(now: number) {
	frame = 0;
	ticking = true;
	try {
		for (const animation of [...animations]) {
			if (!animations.has(animation)) continue;
			if (animation.interval > 0 && animation.next !== undefined && now < animation.next - 0.5) continue;
			try {
				animation.render(now);
			} catch (error) {
				animations.delete(animation);
				queueMicrotask(() => {
					throw error;
				});
				continue;
			}
			if (!animations.has(animation) || animation.interval <= 0) continue;
			animation.next = (animation.next ?? now) + animation.interval;
			if (animation.next <= now) animation.next = now + animation.interval;
		}
	} finally {
		ticking = false;
		schedule();
	}
}

export function frameLoop(render: (now: number) => void, fps: number): () => void {
	const clampedFps = Math.max(1, Math.min(120, fps));
	// Run natively on every rAF VSync tick for >= 58 FPS targets so 60Hz displays never skip every other frame.
	const interval = clampedFps >= 58 ? 0 : 1000 / clampedFps;
	const animation: Animation = { render, interval };
	animations.add(animation);
	if (!ticking && !frame) schedule();
	return () => {
		animations.delete(animation);
		if (!ticking && !animations.size) schedule();
	};
}
