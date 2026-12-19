import { api } from "$lib/api/client";
import { BoundedCache, urlKey } from "./accentCache";

const accentCache = new BoundedCache<string>(16);
let lastKey = "";
let appliedAccent = "";
let generation = 0;
let pendingIdle: number | null = null;
let pendingTimeout: number | null = null;
let wakeOnVisible: (() => void) | null = null;

function cancelPending() {
	if (pendingIdle !== null && typeof window !== "undefined" && typeof window.cancelIdleCallback === "function") {
		window.cancelIdleCallback(pendingIdle);
	}
	if (pendingTimeout !== null) clearTimeout(pendingTimeout);
	if (wakeOnVisible) document.removeEventListener("visibilitychange", wakeOnVisible);
	pendingIdle = null;
	pendingTimeout = null;
	wakeOnVisible = null;
}

function runLater(fn: () => void) {
	cancelPending();
	if (typeof window.requestIdleCallback === "function") {
		pendingIdle = window.requestIdleCallback(
			() => {
				pendingIdle = null;
				fn();
			},
			{ timeout: 2000 },
		);
		return;
	}
	pendingTimeout = window.setTimeout(() => {
		pendingTimeout = null;
		fn();
	}, 120);
}

function applyAccent(accent: string) {
	if (accent === appliedAccent) return;
	appliedAccent = accent;
	document.documentElement.style.setProperty("--ambient-accent", accent);
}

export async function applyAdaptivePalette(imageUrl: string | null | undefined) {
	if (typeof window === "undefined") return;
	if (!imageUrl) {
		generation += 1;
		lastKey = "";
		cancelPending();
		if (appliedAccent) {
			appliedAccent = "";
			document.documentElement.style.removeProperty("--ambient-accent");
		}
		return;
	}

	const key = urlKey(imageUrl);
	if (key === lastKey) return;
	lastKey = key;
	const run = ++generation;
	const target = imageUrl;

	const cached = accentCache.get(key);
	if (cached) {
		cancelPending();
		applyAccent(cached);
		return;
	}

	const extract = () => {
		if (run !== generation) return;
		if (document.hidden) {
			wakeOnVisible = () => {
				if (document.hidden) return;
				cancelPending();
				extract();
			};
			document.addEventListener("visibilitychange", wakeOnVisible);
			return;
		}
		void (async () => {
			const fail = () => {
				if (run === generation) lastKey = "";
			};
			try {
				let source = target;
				if (target.startsWith("http://") || target.startsWith("https://")) {
					const dataUrl = await api.invoke<string | null>("util_image_data_url", { url: target });
					if (run !== generation) return;
					if (!dataUrl) { fail(); return; }
					source = dataUrl;
				}
				const { Vibrant } = await import("./vibrant");
				if (run !== generation) return;
				const palette = await new Vibrant(source).getPalette();
				if (run !== generation) return;
				const swatch = palette.Vibrant || palette.LightVibrant || palette.DarkVibrant;
				if (!swatch) { fail(); return; }
				const accent = swatch.rgb.map(Math.round).join(" ");
				accentCache.set(key, accent);
				applyAccent(accent);
			} catch {
				fail();
			}
		})();
	};

	runLater(extract);
}
