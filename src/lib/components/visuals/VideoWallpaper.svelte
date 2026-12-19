<script lang="ts">
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { onMount } from "svelte";
	import { settings } from "$lib/stores/settings.svelte";
	import { appState } from "$lib/stores/app.svelte";
	import { mediaServerPort, mediaServerToken } from "$lib/api";
	import {
		loadWallpaperPoster,
		resolveWallpaperStreamUrl,
		resolveWallpaperVideoUrl,
		wallpaperLocalPath
	} from "$lib/utils/wallpaperSource";

	let { src, preview = false }: { src: string; preview?: boolean } = $props();
	let video = $state<HTMLVideoElement | null>(null);
	let backdropCanvas = $state<HTMLCanvasElement | null>(null);
	let poster = $state("");
	let posterReady = $state(false);
	let backdropReady = $state(false);
	let visible = $state(true);
	let focused = $state(true);
	let failed = $state(false);
	let source = $state("");
	let fallbackSource = $state("");
	let triedFallback = $state(false);

	const hasBackdrop = $derived(backdropReady || posterReady);

	const paused = $derived(
		preview ||
			!visible ||
			(settings.value.pauseWallpaperOnBlur !== false && !focused) ||
			appState.isLaunching ||
			appState.isGameRunning ||
			appState.performanceMode
	);

	function snapshotFrame(el: HTMLVideoElement) {
		const canvas = backdropCanvas;
		if (!canvas || el.readyState < HTMLMediaElement.HAVE_CURRENT_DATA || el.videoWidth <= 0 || el.videoHeight <= 0) {
			return;
		}
		const ratio = Math.min(1920 / el.videoWidth, 1080 / el.videoHeight, 1);
		const targetW = Math.max(2, Math.round(el.videoWidth * ratio));
		const targetH = Math.max(2, Math.round(el.videoHeight * ratio));
		if (canvas.width !== targetW) canvas.width = targetW;
		if (canvas.height !== targetH) canvas.height = targetH;
		const ctx = canvas.getContext("2d");
		if (!ctx) return;
		try {
			ctx.drawImage(el, 0, 0, targetW, targetH);
			backdropReady = true;
		} catch {}
	}

	onMount(() => {
		let blurTimer: ReturnType<typeof setTimeout> | null = null;
		const onVisibility = () => {
			visible = !document.hidden;
		};
		const onFocus = () => {
			if (blurTimer) clearTimeout(blurTimer);
			blurTimer = null;
			focused = true;
		};
		const onBlur = () => {
			if (blurTimer) clearTimeout(blurTimer);
			blurTimer = setTimeout(() => {
				focused = document.hasFocus();
			}, 250);
		};
		onVisibility();
		focused = document.hasFocus();
		document.addEventListener("visibilitychange", onVisibility);
		window.addEventListener("focus", onFocus);
		window.addEventListener("blur", onBlur);
		return () => {
			if (blurTimer) clearTimeout(blurTimer);
			document.removeEventListener("visibilitychange", onVisibility);
			window.removeEventListener("focus", onFocus);
			window.removeEventListener("blur", onBlur);
		};
	});

	$effect(() => {
		const currentSource = src;
		const localPath = wallpaperLocalPath(currentSource);
		fallbackSource = resolveWallpaperVideoUrl(currentSource);
		source = localPath ? "" : fallbackSource;
		triedFallback = false;
		failed = false;
		poster = "";
		posterReady = false;
		backdropReady = false;
		if (!currentSource) return;
		let disposed = false;
		if (localPath) {
			void (async () => {
				for (let attempt = 0; attempt < 12 && !disposed; attempt++) {
					const [port, token] = await Promise.all([mediaServerPort(), mediaServerToken()]);
					if (port) return { port, token };
					await new Promise((resolve) => setTimeout(resolve, 250));
				}
				return null;
			})()
				.then((info) => {
					if (disposed) return;
					source = info ? resolveWallpaperStreamUrl(currentSource, info.port, info.token) : fallbackSource;
				})
				.catch(() => {
					if (!disposed) source = fallbackSource;
				});
		}
		void loadWallpaperPoster(currentSource)
			.then((image) => {
				if (!disposed) poster = image;
			})
			.catch(() => {});
		return () => {
			disposed = true;
		};
	});

	$effect(() => {
		const el = video;
		const currentSource = source;
		if (!el || !currentSource) return;

		let disposed = false;
		let previousTime = 0;
		let frameCallback: number | null = null;
		let monitorCallback: number | null = null;
		let revealFrame: number | null = null;
		let recoveryTimer: ReturnType<typeof setTimeout> | null = null;
		failed = false;
		el.style.opacity = "1";

		const cover = () => {
			snapshotFrame(el);
			if (!preview && (backdropReady || posterReady)) {
				el.style.opacity = "0";
			}
		};
		const reveal = () => {
			if (disposed) return;
			el.style.opacity = "1";
		};
		const revealAfterFrame = () => {
			if (frameCallback !== null || revealFrame !== null) return;
			if (el.requestVideoFrameCallback) {
				frameCallback = el.requestVideoFrameCallback(() => {
					frameCallback = null;
					reveal();
				});
			} else {
				revealFrame = requestAnimationFrame(() => {
					revealFrame = requestAnimationFrame(() => {
						revealFrame = null;
						if (el.readyState >= HTMLMediaElement.HAVE_CURRENT_DATA && !el.seeking) reveal();
					});
				});
			}
		};
		const monitorFrame: VideoFrameRequestCallback = (_now, metadata) => {
			monitorCallback = null;
			if (disposed) return;
			if (Number.isFinite(el.duration) && el.duration > 0.25 && el.duration - metadata.mediaTime < 0.08) {
				cover();
			} else if (
				el.style.opacity === "0" &&
				!el.seeking &&
				el.readyState >= HTMLMediaElement.HAVE_CURRENT_DATA &&
				(!Number.isFinite(el.duration) || el.duration - metadata.mediaTime > 0.14)
			) {
				reveal();
			}
			monitorCallback = el.requestVideoFrameCallback(monitorFrame);
		};
		if (el.requestVideoFrameCallback && !preview) {
			monitorCallback = el.requestVideoFrameCallback(monitorFrame);
		}
		const onLoadedData = () => {
			if (!disposed) {
				snapshotFrame(el);
				reveal();
			}
		};
		const onTimeUpdate = () => {
			if (disposed) return;
			if (el.currentTime + 0.2 < previousTime) revealAfterFrame();
			if (Number.isFinite(el.duration) && el.duration > 0.25 && el.duration - el.currentTime < 0.12) {
				cover();
			}
			previousTime = el.currentTime;
		};
		const onSeeking = () => {
			if (!disposed) cover();
		};
		const onSeeked = () => {
			if (!disposed) revealAfterFrame();
		};
		const onWaiting = () => {
			if (!disposed) cover();
		};
		const onPlaying = () => {
			if (!disposed && el.style.opacity === "0" && !el.seeking) revealAfterFrame();
		};
		const onCanPlay = () => {
			if (!disposed && !paused) void el.play().catch(() => {});
		};
		const onPause = () => {
			if (disposed || paused || el.ended || preview) return;
			if (recoveryTimer) clearTimeout(recoveryTimer);
			recoveryTimer = setTimeout(() => {
				if (!disposed && !paused && el.paused && !el.ended) void el.play().catch(() => {});
			}, 200);
		};
		const onStalled = () => {
			if (disposed || paused || preview) return;
			cover();
			void el.play().catch(() => {});
		};
		const onEnded = () => {
			if (disposed || preview) return;
			cover();
			try {
				el.currentTime = 0;
				void el.play().catch(() => {});
			} catch {}
		};
		const onError = () => {
			if (disposed) return;
			if (!triedFallback && fallbackSource && source !== fallbackSource) {
				triedFallback = true;
				source = fallbackSource;
				return;
			}
			failed = true;
			cover();
		};

		el.addEventListener("loadeddata", onLoadedData);
		el.addEventListener("timeupdate", onTimeUpdate);
		el.addEventListener("seeking", onSeeking);
		el.addEventListener("seeked", onSeeked);
		el.addEventListener("waiting", onWaiting);
		el.addEventListener("playing", onPlaying);
		el.addEventListener("canplay", onCanPlay);
		el.addEventListener("pause", onPause);
		el.addEventListener("stalled", onStalled);
		el.addEventListener("ended", onEnded);
		el.addEventListener("error", onError);
		return () => {
			disposed = true;
			if (frameCallback !== null) el.cancelVideoFrameCallback?.(frameCallback);
			if (monitorCallback !== null) el.cancelVideoFrameCallback?.(monitorCallback);
			if (revealFrame !== null) cancelAnimationFrame(revealFrame);
			if (recoveryTimer) clearTimeout(recoveryTimer);
			el.removeEventListener("loadeddata", onLoadedData);
			el.removeEventListener("timeupdate", onTimeUpdate);
			el.removeEventListener("seeking", onSeeking);
			el.removeEventListener("seeked", onSeeked);
			el.removeEventListener("waiting", onWaiting);
			el.removeEventListener("playing", onPlaying);
			el.removeEventListener("canplay", onCanPlay);
			el.removeEventListener("pause", onPause);
			el.removeEventListener("stalled", onStalled);
			el.removeEventListener("ended", onEnded);
			el.removeEventListener("error", onError);
		};
	});

	$effect(() => {
		const el = video;
		const currentSource = source;
		if (!el || !currentSource) return;
		if (paused) {
			snapshotFrame(el);
			el.pause();
		} else {
			void el.play().catch(() => {});
		}
	});
</script>

<div class="absolute inset-0 overflow-hidden bg-bg" aria-hidden="true">
	{#if poster}
		<img
			loading="lazy"
			decoding="async"
			src={poster}
			alt=""
			class="pointer-events-none absolute inset-0 h-full w-full object-cover"
			onload={() => (posterReady = true)}
			onerror={() => (posterReady = false)}
		/>
	{/if}
	<canvas
		bind:this={backdropCanvas}
		class="pointer-events-none absolute inset-0 h-full w-full object-cover {hasBackdrop ? 'opacity-100' : 'opacity-0'}"
		aria-hidden="true"
	></canvas>
	{#if !failed}
		<video
			bind:this={video}
			src={source}
			autoplay={!paused}
			loop
			muted
			playsinline
			preload={preview ? "metadata" : "auto"}
			class="pointer-events-none absolute inset-0 h-full w-full object-cover"
			style="transform: translate3d(0, 0, 0); backface-visibility: hidden; will-change: opacity;"
		></video>
	{/if}
	{#if failed && preview}
		<span class="absolute inset-0 flex items-center justify-center text-xs text-fg-muted">{uiText("ui.03d8e08e0311b042")}</span>
	{/if}
</div>
