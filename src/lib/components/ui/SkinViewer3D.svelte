<script lang="ts">
    import { frameLoop } from '$lib/utils/frameLoop';
import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
    import { button as launcherButton } from "$lib/components/ui/button";
	import { onMount } from "svelte";
	import { authResolveTexture } from "$lib/api/auth";
	import type { SkinViewer } from "skinview3d";
	import type { CapeType } from "$lib/stores/skin.svelte";
	import { settings } from "$lib/stores/settings.svelte";
	import { appState } from "$lib/stores/app.svelte";
	import { getFullCapeDataUrl } from "$lib/utils/capeTextures";
	import { loadTextureImage, normalizeCape, classifyTexture, textureCanvas, inferSkinModelType } from "$lib/utils/textureImage";

	import { skinLayerMaterialOptions, skinPreviewFrameRate, skinPreviewPixelRatio } from "$lib/utils/skinPreviewQuality";
	import { createAnimationClock } from "$lib/utils/animationClock";
	import { createCapeCloth } from "$lib/utils/capeCloth";
	import { disposeObjectGraph, disposeRenderer } from "$lib/utils/threeDispose";
	import Skin2DPreview from "./Skin2DPreview.svelte";

	export type AnimationType = "idle" | "walk" | "run" | "fly" | "none";

	let {
		skinUrl = "/steve.png",
		cape = "none",
		customCapeUrl = "",
		slim = false,
		autoRotate = true,
		animation = "walk",
		className = "",
		active = true,
		interactive = false,
		compact = false,
		onReadyChange
	}: {
		skinUrl?: string;
		cape?: CapeType;
		customCapeUrl?: string;
		slim?: boolean;
		autoRotate?: boolean;
		animation?: AnimationType;
		className?: string;
		active?: boolean;
		interactive?: boolean;
		compact?: boolean;
		onReadyChange?: (ready: boolean) => void;
	} = $props();

	let containerEl = $state<HTMLDivElement | null>(null);
	let canvasEl = $state<HTMLCanvasElement | null>(null);
	let viewer = $state.raw<SkinViewer | null>(null);
	let library = $state.raw<typeof import("skinview3d") | null>(null);
	let visible = $state(false);
    let mounted=$state(false);
    let importing=false;
	let foreground = $state(true);
	let windowFocused = $state(true);
	let destroyed = false;
	let ready = $state(false);
	let unavailable = $state(false);
	let textureError = $state(false);
    let capeError = $state(false);
    let capeCloth: ReturnType<typeof createCapeCloth> | null = null;
	let fallbackUsed = $state(false);
	let lastTexture = "";

	let dragPointerId: number | null = null;
	let lastPointerX = 0;
	let lastPointerY = 0;
	let dragRenderFrame = 0;
	let animationLoopActive = false;
	let pointerHovered = $state(false);
	let awakeUntil = $state(0);
	let sleepTimer: ReturnType<typeof setTimeout> | null = null;

	function wakeCompact(durationMs = 2400) {
		if (!compact) return;
		awakeUntil = Date.now() + durationMs;
		if (sleepTimer) clearTimeout(sleepTimer);
		sleepTimer = setTimeout(() => {
			sleepTimer = null;
			if (!pointerHovered && dragPointerId === null) {
				awakeUntil = 0;
			}
		}, durationMs + 50);
	}

	let recoveryAttempts = 0;
	let recoveryTimer: ReturnType<typeof setTimeout> | null = null;

	function scheduleViewerRecovery() {
		if (recoveryTimer || recoveryAttempts >= 4) return;
		recoveryAttempts += 1;
		const attempts = recoveryAttempts;
		recoveryTimer = setTimeout(() => {
			recoveryTimer = null;
			if (!mounted) return;
			disposeViewer();
			createViewer();
		}, 1500 * attempts);
	}

	const running = $derived(
		active &&
			visible &&
			foreground &&
			!(appState.isGameRunning || appState.isLaunching) &&
			(!compact || interactive || windowFocused) &&
			(!compact || interactive || pointerHovered || animation === "run" || awakeUntil > Date.now()) &&
			(interactive || pointerHovered || animation === "run" || !appState.performanceMode)
	);

	$effect(() => {
		onReadyChange?.(ready && !unavailable);
	});

	onMount(() => {
		let disposed = false;
        mounted=true;
		const visibility = () => {
			foreground = !document.hidden;
			if (!foreground) stopDragging();
		};
		visibility();
		windowFocused = document.hasFocus();
		const handleBlur = () => {
			windowFocused = false;
			stopDragging();
		};
		const handleFocus = () => {
			windowFocused = true;
		};
		document.addEventListener("visibilitychange", visibility);
		window.addEventListener("blur", handleBlur);
		window.addEventListener("focus", handleFocus);

		let contextRestoreFrame = 0;
		const contextLost = (event: Event) => {
			event.preventDefault();
			if (destroyed) return;
			unavailable = true;
			ready = false;
		};
		const contextRestored = () => {
			if (contextRestoreFrame) cancelAnimationFrame(contextRestoreFrame);
			contextRestoreFrame = requestAnimationFrame(() => {
				contextRestoreFrame = 0;
				if (!disposed && !destroyed && viewer) {
					unavailable = false;
					ready = renderViewer(viewer);
				}
			});
		};

		canvasEl?.addEventListener("webglcontextlost", contextLost);
		canvasEl?.addEventListener("webglcontextrestored", contextRestored);

		const intersection = new IntersectionObserver((entries) => {
			visible = entries.some((entry) => entry.isIntersecting);
			if (visible) wakeCompact();
		});
		if (containerEl) intersection.observe(containerEl);

		let lastWidth = 0;
		let lastHeight = 0;
		let resizeFrame = 0;
		let pendingWidth = 0;
		let pendingHeight = 0;
		const resize = new ResizeObserver((entries) => {
			const box = entries[0]?.contentRect;
			if (!box || box.width <= 0 || box.height <= 0) return;
			pendingWidth = Math.round(box.width);
			pendingHeight = Math.round(box.height);
			if (resizeFrame) return;
			resizeFrame = requestAnimationFrame(() => {
				resizeFrame = 0;
				if (disposed || !viewer) return;
				if (pendingWidth === lastWidth && pendingHeight === lastHeight) return;
				lastWidth = pendingWidth;
				lastHeight = pendingHeight;
				viewer.setSize(pendingWidth, pendingHeight);
				if (!unavailable && visible && foreground) renderViewer(viewer);
			});
		});
		if (containerEl) resize.observe(containerEl);

		return () => {
			disposed = true;
			destroyed = true;
            mounted=false;
			if (dragRenderFrame) { cancelAnimationFrame(dragRenderFrame); dragRenderFrame = 0; }
			if (contextRestoreFrame) { cancelAnimationFrame(contextRestoreFrame); contextRestoreFrame = 0; }
			if (resizeFrame) { cancelAnimationFrame(resizeFrame); resizeFrame = 0; }
			if (recoveryTimer) { clearTimeout(recoveryTimer); recoveryTimer = null; }
			if (sleepTimer) { clearTimeout(sleepTimer); sleepTimer = null; }
			intersection.disconnect();
			resize.disconnect();
			document.removeEventListener("visibilitychange", visibility);
			window.removeEventListener("blur", handleBlur);
			window.removeEventListener("focus", handleFocus);
			stopDragging();
			canvasEl?.removeEventListener("webglcontextlost", contextLost);
			canvasEl?.removeEventListener("webglcontextrestored", contextRestored);
			disposeViewer(true);
		};
	});

    $effect(()=>{
        if(!mounted || !active || !visible || viewer || unavailable)return;
        if(library){createViewer();return;}
        if(importing)return;
        importing=true;
        void import('skinview3d').then(module=>{if(mounted)library=module;}).catch(()=>{if(mounted)unavailable=true;}).finally(()=>{importing=false;});
    });

	function renderViewer(target: SkinViewer): boolean {
		if (target.disposed || unavailable) return false;
		try {
			target.renderer.render(target.scene, target.camera);
			recoveryAttempts = 0;
			return true;
		} catch (error) {
			if (!unavailable) console.error("Luxmc skin preview:", error);
			unavailable = true;
			scheduleViewerRecovery();
			return false;
		}
	}

	function applyTextureMaterial(objectRoot: SkinViewer["playerObject"]["skin"] | SkinViewer["playerObject"]["cape"], kind: "skin" | "cape" = "skin") {
		const texture = objectRoot.map as unknown as import("three").Texture | null;
		if (!texture) return;
		// NearestFilter (1003) keeps Minecraft pixel art razor sharp with zero bilinear blur.
		// Mutate the materials skinview3d created instead of building new ones from the
		// app-level "three" package: skinview3d bundles its own three version, and a
		// material from the other copy breaks its renderer (preview unavailable).
		(texture as unknown as { magFilter: number; minFilter: number }).magFilter = 1003;
		(texture as unknown as { magFilter: number; minFilter: number }).minFilter = 1003;
		texture.generateMipmaps = false;
		texture.anisotropy = 1;
		texture.colorSpace = "srgb";
		texture.needsUpdate = true;
		objectRoot.traverse(object => {
			const mesh = object as unknown as import("three").Mesh;
			if (!mesh.isMesh) return;
			const materials = Array.isArray(mesh.material) ? mesh.material : [mesh.material];
			let outerLayer = kind === "cape";
			for (const material of materials) {
				const isOuter = kind === "cape" || mesh.name === "outer";
				outerLayer = outerLayer || isOuter;
				const options = skinLayerMaterialOptions(isOuter, kind === "cape");
				material.transparent = options.transparent;
				material.alphaTest = options.alphaTest;
				material.depthWrite = options.depthWrite;
				material.depthTest = options.depthTest;
				material.side = options.side;
				material.toneMapped = false;
				const standard = material as import("three").MeshStandardMaterial;
				if (standard.type === "MeshStandardMaterial") {
					standard.map = texture;
					standard.color.setRGB(0.22, 0.24, 0.28);
					standard.emissive.setRGB(1, 1, 1);
					standard.emissiveMap = texture;
					standard.emissiveIntensity = 0.88;
					standard.roughness = 0.92;
					standard.metalness = 0.0;
				}
				material.needsUpdate = true;
			}
			mesh.renderOrder = kind === "cape" ? 2 : outerLayer ? 1 : 0;
			mesh.frustumCulled = false;
		});
	}

	function disposeViewer(final = false) {
		const target = viewer;
		viewer = null;
		capeCloth = null;
		if (final) lastTexture = "";
		if (!target) return;
		disposeObjectGraph(target.scene);
		try { target.composer?.dispose(); } catch {}
		try { target.controls?.dispose(); } catch {}
		try { target.dispose(); } catch {}
		disposeRenderer(target.renderer, final);
	}

	function createViewer() {
		if (!library || !canvasEl || !containerEl) return;
		stopDragging();
		disposeViewer();
		ready = false;
		unavailable = false;
		try {
			const dpr = typeof window !== "undefined" ? window.devicePixelRatio || 1 : 1;
			const isLinux = typeof document !== "undefined" && document.documentElement.classList.contains("platform-linux");
			const target = new library.SkinViewer({
				canvas: canvasEl,
				width: containerEl.clientWidth || 300,
				height: containerEl.clientHeight || 400,
				renderPaused: true,
				preserveDrawingBuffer: false,
				pixelRatio: compact
					? (appState.performanceMode ? 1 : Math.min(Math.max(dpr, 1), 1.5))
					: skinPreviewPixelRatio(settings.value.skinPreviewQuality, dpr, isLinux),
				enableControls: false
			});
			target.controls.dispose();
			// We render directly via target.renderer.render() (no FXAA postprocessing), so free the unused FBO immediately.
			try { target.composer?.dispose(); } catch {}
            canvasEl.style.touchAction = "pan-y";
			target.renderer.setClearColor(0, 0);
			target.renderer.shadowMap.enabled = false;
			target.renderer.info.autoReset = false;
			target.cameraLight.intensity = 0.45;
			target.globalLight.intensity = 0.75;

			target.fov = 46;
			viewer = target;
			resetCamera();
		} catch (error) {
			console.error("Luxmc skin preview initialization:", error);
			unavailable = true;
			scheduleViewerRecovery();
		}
	}

	function handlePointerDown(e: PointerEvent) {
		if (!viewer || unavailable || e.button !== 0 || dragPointerId !== null || (compact && !interactive)) return;
		try {
			(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
		} catch { return; }
		dragPointerId = e.pointerId;
		lastPointerX = e.clientX;
		lastPointerY = e.clientY;
	}

	function handlePointerMove(e: PointerEvent) {
		if (dragPointerId !== e.pointerId || !viewer || unavailable) return;
		if (e.pointerType === "mouse" && e.buttons === 0) {
			stopDragging();
			return;
		}
		const dx = e.clientX - lastPointerX;
		const dy = e.clientY - lastPointerY;
		lastPointerX = e.clientX;
		lastPointerY = e.clientY;
		if (Number.isFinite(dx)) viewer.playerWrapper.rotation.y += dx * 0.012;
		if (Number.isFinite(dy)) viewer.playerObject.rotation.x = Math.max(-0.5, Math.min(0.5, viewer.playerObject.rotation.x + dy * 0.008));
		if (!animationLoopActive && !dragRenderFrame) {
			dragRenderFrame = requestAnimationFrame(() => {
				dragRenderFrame = 0;
				if (viewer && !unavailable) renderViewer(viewer);
			});
		}
	}

	function stopDragging() {
		const pointerId = dragPointerId;
		dragPointerId = null;
		try {
			if (pointerId !== null && canvasEl?.hasPointerCapture(pointerId)) canvasEl.releasePointerCapture(pointerId);
		} catch {}
	}

	function handlePointerUp(e: PointerEvent) {
		if (dragPointerId === e.pointerId) stopDragging();
	}

	function handleWheel(e: WheelEvent) {
		if (!viewer || unavailable || (compact && !interactive)) return;
		if (!e.ctrlKey && !e.metaKey) return;
        e.preventDefault();
		viewer.zoom = Math.max(0.5, Math.min(2.2, viewer.zoom - e.deltaY * 0.0015));
		if (!animationLoopActive) renderViewer(viewer);
	}

    $effect(() => {
        const target = viewer;
        const quality = settings.value.skinPreviewQuality;
        if (!target || target.disposed || unavailable) return;
        const dpr = window.devicePixelRatio || 1;
        const isLinux = document.documentElement.classList.contains("platform-linux");
        const limited = appState.performanceMode || appState.isLaunching || appState.isGameRunning;
        const ratio = compact
            ? (limited ? 1 : Math.min(Math.max(dpr, 1), 1.5))
            : Math.min(skinPreviewPixelRatio(quality, dpr, isLinux), limited ? (interactive ? 1.5 : 1) : 2);
        if (target.pixelRatio !== ratio) {
            target.pixelRatio = ratio;
            if (visible && foreground) renderViewer(target);
        }
    });

	let isLoadingSkin = $state(false);

	$effect(() => {
		const target = viewer;
		const source = skinUrl || "/steve.png";
		const selectedSlim = slim;
		const model = selectedSlim ? "slim" : "default";
		if (!target) return;
		stopDragging();
		const controller = new AbortController();
		textureError = false;
		fallbackUsed = false;
        isLoadingSkin = true;

		const load = async () => {
			const candidates: Array<() => Promise<string>> = [
				async () => (source.startsWith("https://") ? await authResolveTexture(source) : source),
				async () => source.startsWith("https://") ? source : lastTexture || (selectedSlim ? "/alex.png" : "/steve.png"),
				async () => (selectedSlim ? "/alex.png" : "/steve.png")
			];
			let failure: unknown;
			let renderFailure = false;
			for (let index = 0; index < candidates.length; index++) {
				try {
					const url = await candidates[index]();
					if (controller.signal.aborted) return;
					const image = await loadTextureImage(url, controller.signal, 5000);
					if (controller.signal.aborted) return;
					if (image.naturalWidth > 2048 || image.naturalHeight > 2048) throw new Error("Textura muito grande");
					if (classifyTexture(textureCanvas(image)) !== "skin") throw new Error(uiText("ui.905da204b0bceda1"));
					try {
						await target.loadSkin(image, { model });
						if (controller.signal.aborted) return;
						applyTextureMaterial(target.playerObject.skin);
						target.playerObject.skin.visible = true;
						target.playerObject.visible = true;
						target.playerObject.skin.setOuterLayerVisible(true);
						ready = renderViewer(target);
						if (!ready) { renderFailure = true; throw new Error(uiText("ui.4b64ead299549268")); }
						wakeCompact();
						fallbackUsed = index > 0;
					} finally {
						if (!controller.signal.aborted) isLoadingSkin = false;
					}
					try {
						const scale = Math.min(1, 128 / Math.max(image.naturalWidth, image.naturalHeight));
						const cache = document.createElement("canvas");
						cache.width = Math.max(1, Math.round(image.naturalWidth * scale));
						cache.height = Math.max(1, Math.round(image.naturalHeight * scale));
						cache.getContext("2d")?.drawImage(image, 0, 0, cache.width, cache.height);
						lastTexture = cache.toDataURL("image/png");
						cache.width = 0;
						cache.height = 0;
					} catch {}
					return;
				} catch (error) {
					if (controller.signal.aborted) return;
					failure = error;
					if (renderFailure) break;
				}
			}
			throw failure;
		};

		void load().catch(() => {
			if (!controller.signal.aborted && !unavailable) {
				if (!lastTexture) ready = false;
				textureError = true;
			}
		}).finally(() => { if (!controller.signal.aborted) isLoadingSkin = false; });
		return () => {
			isLoadingSkin = false;
			controller.abort();
		};
	});

	$effect(() => {
		const target = viewer;
		const source = cape === "custom" ? customCapeUrl : cape === "none" ? "" : getFullCapeDataUrl(cape);
		if (!target) return;
		if (!source) {
            capeError = false;
			capeCloth = null;
			target.resetCape();
			try { renderViewer(target); } catch {}
			return;
		}
        const controller = new AbortController();
        capeError = false;
		capeCloth = null;
        target.resetCape();
        const load = async () => {
            const url = source.startsWith("https://") ? await authResolveTexture(source).catch(() => source) : source;
            const image = await loadTextureImage(url, controller.signal);
            if (controller.signal.aborted || target.disposed) return;
            await target.loadCape(normalizeCape(image), { backEquipment: "cape" });
            if (controller.signal.aborted || target.disposed) return;
            capeCloth = createCapeCloth(target.playerObject.cape.cape);
            applyTextureMaterial(target.playerObject.cape, "cape");
            renderViewer(target);
        };
        void load().catch(() => {
            if (controller.signal.aborted || target.disposed) return;
			capeCloth = null;
            target.resetCape();
            capeError = true;
            renderViewer(target);
        });
		return () => controller.abort();
	});

	$effect(() => {
		if (!viewer || !library) return;
		const constructors: Record<string, any> = {
			idle: library.IdleAnimation,
			walk: library.WalkingAnimation,
			run: library.RunningAnimation
		};
		try {
			viewer.playerObject.rotation.set(0, 0, 0);
			viewer.playerObject.position.set(0, 0, 0);
			const skin = viewer.playerObject.skin;
			if (skin) {
				skin.head.rotation.set(0, 0, 0);
				skin.body.rotation.set(0, 0, 0);
				skin.leftArm.rotation.set(0, 0, 0);
				skin.rightArm.rotation.set(0, 0, 0);
				skin.leftLeg.rotation.set(0, 0, 0);
				skin.rightLeg.rotation.set(0, 0, 0);
			}
			const AnimClass = animation !== "none" && animation !== "fly" && animation in constructors ? constructors[animation] : null;
			viewer.animation = AnimClass ? new AnimClass() : null;
			if (viewer.animation) viewer.animation.speed = animation === "run" ? 0.95 : 0.72;
			renderViewer(viewer);
		} catch {}
	});

	$effect(() => {
		const target = viewer;
		if (!target || !running || !ready || isLoadingSkin || unavailable) return;

		const hasAnimation = animation !== "none";
		const canRotate = autoRotate;
		const hasCape = cape !== "none";
		if (!hasAnimation && !canRotate && !hasCape) {
			try { renderViewer(target); } catch {}
			return;
		}

		const limited =
			appState.isLaunching || appState.isGameRunning || appState.performanceMode;
		const fps = skinPreviewFrameRate({
			linux: document.documentElement.classList.contains("platform-linux"),
			compact,
			interactive,
			hovered: pointerHovered,
			runningAnimation: animation === "run",
			limited,
			requestedFps: settings.value.skinPreviewFps
		});
		const clock = createAnimationClock(performance.now(), 0);
		let lastRafNow = 0;
		let pendingDelta = 0;

		let capePitch = 0.18;
		let capeRoll = 0.0;
		let capeYaw = 0.0;
		let lastWrapperRotY = target.playerWrapper.rotation.y;

		const renderLoop = (now: number, directDelta?: number) => {
			if (isLoadingSkin) {
				clock.reset(now);
				lastRafNow = now;
				pendingDelta = 0;
				if (target) lastWrapperRotY = target.playerWrapper.rotation.y;
				return;
			}
			pendingDelta += directDelta !== undefined ? directDelta : clock.take(now);
			const delta = pendingDelta;
			pendingDelta = 0;
			if (delta > 0) {
				try {
					if (animation === "fly") {
						const t = now * 0.003;
						target.playerObject.position.y = -2.4 + Math.sin(t) * 0.85;
						target.playerObject.rotation.x = 0.35 + Math.sin(t * 0.8) * 0.03;
						const skin = target.playerObject.skin;
						if (skin) {
							skin.head.rotation.x = -0.26;
							skin.leftArm.rotation.x = 0.32 + Math.sin(t) * 0.07;
							skin.leftArm.rotation.z = 0.2;
							skin.rightArm.rotation.x = 0.32 + Math.sin(t) * 0.07;
							skin.rightArm.rotation.z = -0.2;
							skin.leftLeg.rotation.x = 0.2 + Math.sin(t * 1.2) * 0.05;
							skin.rightLeg.rotation.x = 0.12 - Math.sin(t * 1.2) * 0.05;
						}
					} else if (hasAnimation) {
						target.animation?.update(target.playerObject, delta);
					}
					if (!Number.isFinite(target.playerWrapper.rotation.y)) target.playerWrapper.rotation.y = 0;
					if (canRotate && dragPointerId === null) {
						target.playerWrapper.rotation.y += delta * 0.45;
					}

					if (hasCape && target.playerObject?.cape && target.playerObject.cape.visible) {
						const currentWrapperRotY = target.playerWrapper.rotation.y;
						let deltaRotY = currentWrapperRotY - lastWrapperRotY;
						lastWrapperRotY = currentWrapperRotY;
						deltaRotY = Number.isFinite(deltaRotY) ? Math.atan2(Math.sin(deltaRotY), Math.cos(deltaRotY)) : 0;
						if (Math.abs(deltaRotY) > 0.6) deltaRotY = Math.sign(deltaRotY) * 0.6;

						const targetPitch = animation === "run"
							? 0.65 + Math.sin(now * 0.014) * 0.08
							: animation === "walk"
							? 0.35 + Math.sin(now * 0.008) * 0.05
							: animation === "fly"
							? 0.85 + Math.sin(now * 0.005) * 0.03
							: 0.18 + Math.sin(now * 0.002) * 0.02;

						const targetRoll = Math.max(-0.4, Math.min(0.4, -deltaRotY * 1.5));
						const targetYaw = Math.max(-0.3, Math.min(0.3, -deltaRotY * 1.2));

						const decayFactor = 1 - Math.exp(-12 * delta);
						capePitch += (targetPitch - capePitch) * decayFactor;
						capeRoll += (targetRoll - capeRoll) * decayFactor;
						capeYaw += (targetYaw - capeYaw) * decayFactor;

						if (!Number.isFinite(capePitch)) capePitch = 0.18;
						if (!Number.isFinite(capeRoll)) capeRoll = 0.0;
						if (!Number.isFinite(capeYaw)) capeYaw = 0.0;

                        capeCloth?.update(now / 1000, animation === "run" ? 1 : animation === "walk" ? .45 : animation === "fly" ? .8 : 0, deltaRotY, Math.max(0,Math.min(1,(settings.value.capeWindStrength ?? 50)/100)), settings.value.capePhysics !== false);
						target.playerObject.cape.rotation.x = Math.max(0.05, Math.min(1.2, capePitch));
						target.playerObject.cape.rotation.z = Math.max(-0.4, Math.min(0.4, capeRoll));
						target.playerObject.cape.rotation.y = Math.PI + Math.max(-0.35, Math.min(0.35, capeYaw));
					}

					renderViewer(target);
				} catch (error) {
					console.error("Luxmc skin animation:", error);
					unavailable = true;
					return;
				}
			}
		};

		animationLoopActive = true;
		if (fps >= 60) {
			let rafId = 0;
			let stopped = false;
			const step = (now: number) => {
				if (stopped) return;
				const dt = lastRafNow > 0 ? Math.min(Math.max((now - lastRafNow) / 1000, 0.001), 0.05) : 1 / 60;
				lastRafNow = now;
				renderLoop(now, dt);
				if (!stopped && !unavailable) {
					rafId = requestAnimationFrame(step);
				}
			};
			rafId = requestAnimationFrame(step);
			return () => {
				stopped = true;
				animationLoopActive = false;
				cancelAnimationFrame(rafId);
			};
		}

		const stopFrameLoop = frameLoop(renderLoop, fps);
		return () => {
			animationLoopActive = false;
			stopFrameLoop();
		};
	});

	export function setAngle(deg: number) {
		if (viewer) {
			viewer.playerWrapper.rotation.y = (deg * Math.PI) / 180;
			renderViewer(viewer);
		}
	}

	export function setFrontView() {
		if (!viewer) return;
		viewer.playerWrapper.rotation.set(0, 0, 0);
		viewer.playerObject.rotation.set(0, 0, 0);
		renderViewer(viewer);
	}

	export function setBackView() {
		if (!viewer) return;
		viewer.playerWrapper.rotation.set(0, Math.PI, 0);
		viewer.playerObject.rotation.set(0, 0, 0);
		renderViewer(viewer);
	}

	export function setIsometricView() {
		if (!viewer) return;
		viewer.playerWrapper.rotation.set(0, Math.PI / 4, 0);
		viewer.playerObject.rotation.set(0.1, 0, 0);
		renderViewer(viewer);
	}

	export function zoomIn() {
		if (viewer) {
			viewer.zoom = Math.min(2.2, viewer.zoom + 0.2);
			renderViewer(viewer);
		}
	}

	export function zoomOut() {
		if (viewer) {
			viewer.zoom = Math.max(0.5, viewer.zoom - 0.2);
			renderViewer(viewer);
		}
	}

	export function resetView() {
		resetCamera();
	}

	export function dispose() {
		destroyed = true;
		stopDragging();
		if (dragRenderFrame) { cancelAnimationFrame(dragRenderFrame); dragRenderFrame = 0; }
		if (sleepTimer) { clearTimeout(sleepTimer); sleepTimer = null; }
		if (recoveryTimer) { clearTimeout(recoveryTimer); recoveryTimer = null; }
		disposeViewer(true);
		ready = false;
	}

	export function resetCamera() {
		if (!viewer) return;
		viewer.camera.position.set(0, 2, 48);
		viewer.camera.lookAt(0, 0, 0);
		viewer.zoom = 0.95;
		viewer.playerObject.position.set(0, 0, 0);
		viewer.playerObject.rotation.set(0, 0, 0);
		viewer.playerWrapper.rotation.set(0, Math.PI / 14, 0);
		renderViewer(viewer);
	}
</script>

<div
	bind:this={containerEl}
	class="relative w-full h-full {compact && !interactive ? 'pointer-events-none' : 'cursor-grab active:cursor-grabbing'} select-none overflow-hidden [contain:layout_paint_style] {className}"
	role="region"
	aria-label={uiText("ui.1c1c2ce7dd2b664c")}
	onpointerenter={() => { pointerHovered = true; wakeCompact(3000); }}
	onpointerleave={() => { pointerHovered = false; wakeCompact(800); }}
>
	<canvas
		bind:this={canvasEl}
		class="w-full h-full block touch-pan-y [transform:translateZ(0)] [backface-visibility:hidden]"
		class:invisible={unavailable || !ready}
		onpointerdown={handlePointerDown}
		onpointermove={handlePointerMove}
		onpointerup={handlePointerUp}
		onpointercancel={handlePointerUp}
		onlostpointercapture={handlePointerUp}
		onwheel={handleWheel}
	></canvas>
    {#if capeError && ready}
        <p role="status" class="absolute bottom-2 left-2 right-2 rounded-xl bg-bg-elevated/95 p-2 text-center text-xs text-fg-muted pointer-events-none">{uiText("ui.5740e1169dfb725f")}</p>
    {/if}
	{#if fallbackUsed && ready}
		<p class="absolute bottom-2 left-2 right-2 text-center text-xs text-fg-muted pointer-events-none">
			{uiText("ui.4fd46e83f5b3b346")}
		</p>
	{/if}
	{#if !compact && (unavailable || !ready)}
		<div class="absolute inset-0 flex flex-col items-center justify-center gap-4 p-6 text-center pointer-events-none" role="status">
			<Skin2DPreview src={skinUrl || (slim ? "/alex.png" : "/steve.png")} model={slim ? "alex" : "steve"} className="h-48" />
			<p class="text-sm text-fg-muted">
				{textureError
					? uiText("ui.d655ffb0cdb020b7")
					: unavailable
						? uiText("ui.b4cbcb90151637bd")
						: uiText("ui.8dcfa22d22226499")}
			</p>
			{#if unavailable}<button type="button" class={launcherButton({ variant: "ghost", size: "sm", class: "luxmc-control pointer-events-auto" })} onclick={createViewer}>{uiText("ui.17d7b742f087ae47")}</button>{/if}
		</div>
	{/if}
</div>
