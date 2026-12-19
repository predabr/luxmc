type Confetti = (options: import("canvas-confetti").Options) => Promise<null> | null;

let confettiPromise: Promise<Confetti> | null = null;

function loadConfetti(): Promise<Confetti> {
	confettiPromise ??= import("canvas-confetti")
		.then((module) => module.default as unknown as Confetti)
		.catch((error: unknown) => {
			confettiPromise = null;
			throw error;
		});
	return confettiPromise;
}

function fire(options: Parameters<Confetti>[0]): void {
	void loadConfetti()
		.then((confetti) => confetti(options))
		.catch(() => {});
}

export function fireModpackSuccessConfetti(): void {
	fire({
		particleCount: 45,
		spread: 60,
		origin: { y: 0.8 },
		colors: ["#10b981", "#06b6d4", "#8b5cf6", "#f59e0b"],
		disableForReducedMotion: true,
		zIndex: 9999
	});
}

export function fireAchievementConfetti(): void {
	fire({
		particleCount: 55,
		spread: 80,
		origin: { y: 0.65 },
		colors: ["#fbbf24", "#f59e0b", "#d97706", "#ffffff"],
		disableForReducedMotion: true,
		zIndex: 9999
	});
}
