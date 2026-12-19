<script module lang="ts">
	import { BoundedCache, urlKey } from "$lib/utils/accentCache";

	type Rgb = { r: number; g: number; b: number };

	const colorCache = new BoundedCache<Rgb>(12);
	const ACCENT_VARS = ["--vibrant-r", "--vibrant-g", "--vibrant-b", "--vibrant-glow", "--vibrant-border", "--vibrant-bg"];
	let ownerSequence = 0;
	let appliedOwner = 0;
	let appliedColor = "";

	function nextOwner(): number {
		ownerSequence += 1;
		return ownerSequence;
	}

	function applyAccent(owner: number, color: Rgb) {
		const signature = `${color.r},${color.g},${color.b}`;
		if (signature === appliedColor) {
			appliedOwner = owner;
			return;
		}
		appliedColor = signature;
		appliedOwner = owner;
		const root = document.documentElement;
		root.style.setProperty("--vibrant-r", String(color.r));
		root.style.setProperty("--vibrant-g", String(color.g));
		root.style.setProperty("--vibrant-b", String(color.b));
		root.style.setProperty("--vibrant-glow", `rgba(${signature},0.35)`);
		root.style.setProperty("--vibrant-border", `rgba(${signature},0.25)`);
		root.style.setProperty("--vibrant-bg", `rgba(${signature},0.07)`);
	}

	function resetAccent(owner: number) {
		if (appliedOwner !== owner || !appliedColor) return;
		appliedColor = "";
		appliedOwner = 0;
		const root = document.documentElement;
		ACCENT_VARS.forEach((name) => root.style.removeProperty(name));
	}
</script>

<script lang="ts">
	import { onDestroy } from "svelte";

	type Props = { src?: string | null };
	let { src }: Props = $props();

	const owner = nextOwner();
	let generation = 0;
	let debounceHandle: ReturnType<typeof setTimeout> | null = null;
	let wakeOnVisible: (() => void) | null = null;

	function clearPending() {
		if (debounceHandle !== null) clearTimeout(debounceHandle);
		if (wakeOnVisible) document.removeEventListener("visibilitychange", wakeOnVisible);
		debounceHandle = null;
		wakeOnVisible = null;
	}

	async function extractColor(url: string, run: number) {
		const key = urlKey(url);
		const cached = colorCache.get(key);
		if (cached) {
			applyAccent(owner, cached);
			return;
		}
		try {
			const { Vibrant } = await import("$lib/utils/vibrant");
			if (run !== generation) return;
			const palette = await Vibrant.from(url).getPalette();
			if (run !== generation) return;
			const swatch = palette["Vibrant"] ?? palette["Muted"] ?? palette["DarkVibrant"];
			if (!swatch) {
				resetAccent(owner);
				return;
			}
			const [r, g, b] = swatch.rgb;
			const color = { r: Math.round(r), g: Math.round(g), b: Math.round(b) };
			colorCache.set(key, color);
			applyAccent(owner, color);
		} catch {
			if (run === generation) resetAccent(owner);
		}
	}

	$effect(() => {
		const currentSrc = src?.trim() ? src : "";
		const run = ++generation;
		clearPending();
		const cleanup = () => {
			if (generation === run) generation += 1;
			clearPending();
		};
		if (!currentSrc) {
			resetAccent(owner);
			return cleanup;
		}
		const cached = colorCache.get(urlKey(currentSrc));
		if (cached) {
			applyAccent(owner, cached);
			return cleanup;
		}
		const schedule = () => {
			if (run !== generation) return;
			if (document.hidden) {
				wakeOnVisible = () => {
					if (document.hidden) return;
					clearPending();
					schedule();
				};
				document.addEventListener("visibilitychange", wakeOnVisible);
				return;
			}
			debounceHandle = setTimeout(() => {
				debounceHandle = null;
				if (document.hidden) {
					schedule();
					return;
				}
				void extractColor(currentSrc, run);
			}, 300);
		};
		schedule();
		return cleanup;
	});

	onDestroy(() => {
		generation += 1;
		clearPending();
		resetAccent(owner);
	});
</script>

<span class="sr-only" aria-hidden="true"></span>
