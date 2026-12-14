import type { SkinViewer } from "skinview3d";
import type { Mesh, MeshStandardMaterial, Texture } from "three";
import { get as idbGet, set as idbSet, del as idbDel, keys as idbKeys } from "idb-keyval";
import { authResolveTexture, invalidateTextureCache } from "$lib/api/auth";
import { loadTextureImage, textureCanvas, inferSkinModelType, classifyTexture } from "$lib/utils/textureImage";

const PORTAL_APPEARANCE_BASE = "https://luxmc-official-3.sldz.shop/api/appearance";
const IDB_RENDER_PREFIX = "luxmc_c3d_v8:";
const IDB_RENDER_TTL_MS = 5 * 60 * 1000;

const renderCache = new Map<string, { at: number; dataUrl: string }>();
const inFlight = new Map<string, Promise<string>>();
const skinDataCache = new Map<string, { at: number; dataUrl: string; slim?: boolean; headDataUrl?: string; capeUrl?: string }>();
const skinDataInFlight = new Map<string, Promise<{ dataUrl: string; slim?: boolean; headDataUrl?: string; capeUrl?: string }>>();

export function invalidatePlayerSkinCache(username?: string): void {
	if (!username) {
		renderCache.clear();
		skinDataCache.clear();
		invalidateTextureCache();
		void idbKeys()
			.then((allKeys) => {
				for (const k of allKeys) {
					if (typeof k === "string" && k.startsWith(IDB_RENDER_PREFIX)) void idbDel(k).catch(() => {});
				}
			})
			.catch(() => {});
	} else {
		const target = username.trim().toLowerCase();
		for (const key of renderCache.keys()) {
			if (key.includes(`|${target}|`)) renderCache.delete(key);
		}
		for (const key of skinDataCache.keys()) {
			if (key.startsWith(`${target}|`)) skinDataCache.delete(key);
		}
		void idbKeys()
			.then((allKeys) => {
				for (const k of allKeys) {
					if (typeof k === "string" && k.startsWith(IDB_RENDER_PREFIX) && k.includes(`|${target}|`)) {
						void idbDel(k).catch(() => {});
					}
				}
			})
			.catch(() => {});
		invalidateTextureCache(target);
	}
	if (typeof window !== "undefined") {
		window.dispatchEvent(new CustomEvent("luxmc-skin-updated", { detail: { username: username?.trim() || "" } }));
	}
}

function extractSkinHeadDataUrl(skinCanvas: HTMLCanvasElement): string | undefined {
	try {
		const scale = skinCanvas.width / 64;
		const head = document.createElement("canvas");
		head.width = 64;
		head.height = 64;
		const ctx = head.getContext("2d");
		if (!ctx) return undefined;
		ctx.imageSmoothingEnabled = false;
		ctx.drawImage(skinCanvas, 8 * scale, 8 * scale, 8 * scale, 8 * scale, 0, 0, 64, 64);
		ctx.drawImage(skinCanvas, 40 * scale, 8 * scale, 8 * scale, 8 * scale, 0, 0, 64, 64);
		return head.toDataURL("image/png");
	} catch {
		return undefined;
	}
}
let sharedViewer: SkinViewer | null = null;
let sharedCanvas: HTMLCanvasElement | null = null;
let queue: Promise<unknown> = Promise.resolve();
let defaultSteveSignature = "";

function applyStudioSkinMaterial(objectRoot: SkinViewer["playerObject"]["skin"]) {
	const texture = objectRoot.map as unknown as Texture | null;
	if (!texture) return;
	// NearestFilter (1003) keeps Minecraft pixels razor-sharp at any avatar size.
	(texture as unknown as { magFilter: number; minFilter: number }).magFilter = 1003;
	(texture as unknown as { magFilter: number; minFilter: number }).minFilter = 1003;
	texture.generateMipmaps = false;
	texture.anisotropy = 1;
	texture.colorSpace = "srgb";
	texture.needsUpdate = true;
	objectRoot.traverse((object) => {
		const mesh = object as unknown as Mesh;
		if (!mesh.isMesh) return;
		for (const material of Array.isArray(mesh.material) ? mesh.material : [mesh.material]) {
			const skinMaterial = material as MeshStandardMaterial;
			if (skinMaterial.type !== "MeshStandardMaterial" || skinMaterial.map !== texture) continue;
			// Linux WebKitGTK renders MeshStandardMaterial black without emissiveMap;
			// balanced emissiveMap + muted diffuse keeps colors true on both Linux and Windows.
			skinMaterial.color.setRGB(0.22, 0.24, 0.28);
			skinMaterial.emissive.setRGB(1, 1, 1);
			skinMaterial.emissiveMap = texture;
			skinMaterial.emissiveIntensity = 0.88;
			skinMaterial.roughness = 0.92;
			skinMaterial.metalness = 0.0;
			skinMaterial.toneMapped = false;
			if (skinMaterial.transparent) {
				skinMaterial.alphaTest = 0.5;
				skinMaterial.depthWrite = true;
			} else {
				skinMaterial.depthWrite = true;
			}
			skinMaterial.needsUpdate = true;
		}
	});
}

function hasVisiblePixels(source: HTMLCanvasElement): boolean {
	try {
		const probe = document.createElement("canvas");
		probe.width = 24;
		probe.height = 32;
		const ctx = probe.getContext("2d", { willReadFrequently: true });
		if (!ctx) return true;
		ctx.drawImage(source, 0, 0, 24, 32);
		const data = ctx.getImageData(0, 0, 24, 32).data;
		for (let i = 3; i < data.length; i += 4) {
			if (data[i] > 16) return true;
		}
		return false;
	} catch {
		return true;
	}
}

function renderFallbackBody2D(img: HTMLImageElement, slim: boolean): string {
	const canvas = document.createElement("canvas");
	const px = 8;
	canvas.width = 16 * px;
	canvas.height = 32 * px;
	const ctx = canvas.getContext("2d");
	if (!ctx) return "";
	ctx.imageSmoothingEnabled = false;
	const armWidth = slim ? 3 : 4;
	const isModern = img.naturalHeight === img.naturalWidth;
	const scale = img.naturalWidth / 64;
	const draw = (sx: number, sy: number, sw: number, sh: number, dx: number, dy: number, dw: number, dh: number) =>
		ctx.drawImage(img, sx * scale, sy * scale, sw * scale, sh * scale, dx * px, dy * px, dw * px, dh * px);
	draw(8, 8, 8, 8, 4, 0, 8, 8);
	draw(40, 8, 8, 8, 4, 0, 8, 8);
	draw(20, 20, 8, 12, 4, 8, 8, 12);
	if (isModern) draw(20, 36, 8, 12, 4, 8, 8, 12);
	const rightArmX = slim ? 1 : 0;
	draw(44, 20, 4, 12, rightArmX, 8, armWidth, 12);
	if (isModern) draw(44, 36, 4, 12, rightArmX, 8, armWidth, 12);
	const leftArmX = 12;
	if (isModern) {
		draw(36, 52, 4, 12, leftArmX, 8, armWidth, 12);
		draw(52, 52, 4, 12, leftArmX, 8, armWidth, 12);
	} else {
		ctx.save();
		ctx.scale(-1, 1);
		draw(44, 20, 4, 12, -(leftArmX + armWidth), 8, armWidth, 12);
		ctx.restore();
	}
	draw(4, 20, 4, 12, 4, 20, 4, 12);
	if (isModern) {
		draw(4, 36, 4, 12, 4, 20, 4, 12);
		draw(20, 52, 4, 12, 8, 20, 4, 12);
		draw(4, 52, 4, 12, 8, 20, 4, 12);
	} else {
		ctx.save();
		ctx.scale(-1, 1);
		draw(4, 20, 4, 12, -12, 20, 4, 12);
		ctx.restore();
	}
	return canvas.toDataURL("image/png");
}

function resetSharedViewer() {
	if (sharedViewer) {
		try { sharedViewer.dispose(); } catch {}
		sharedViewer = null;
	}
	sharedCanvas = null;
}

async function ensureSharedViewer(): Promise<SkinViewer> {
	if (sharedViewer && !sharedViewer.disposed) {
		try {
			if (!sharedViewer.renderer.getContext().isContextLost()) {
				return sharedViewer;
			}
		} catch {}
		resetSharedViewer();
	}
	const mod = await import("skinview3d");
	sharedCanvas = document.createElement("canvas");
	sharedCanvas.width = 240;
	sharedCanvas.height = 320;
	const viewer = new mod.SkinViewer({
		canvas: sharedCanvas,
		width: 240,
		height: 320,
		renderPaused: true,
		preserveDrawingBuffer: true,
		pixelRatio: 2,
		enableControls: false
	});
	try { viewer.controls?.dispose(); } catch {}
	try { viewer.composer?.dispose(); } catch {}
	viewer.renderer.setClearColor(0, 0);
	viewer.renderer.shadowMap.enabled = false;
	viewer.cameraLight.intensity = 0.45;
	viewer.globalLight.intensity = 0.75;
	viewer.fov = 40;
	viewer.zoom = 1;
	viewer.camera.position.set(0, 0.5, 47);
	viewer.camera.lookAt(0, 0, 0);
	viewer.camera.updateProjectionMatrix();
	sharedViewer = viewer;
	return viewer;
}

function bytesToBase64DataUrl(bytes: Uint8Array): string {
	let binary = "";
	const chunk = 0x8000;
	for (let i = 0; i < bytes.length; i += chunk) {
		binary += String.fromCharCode(...bytes.subarray(i, i + chunk));
	}
	return `data:image/png;base64,${btoa(binary)}`;
}

function faceSignature(canvas: HTMLCanvasElement): string {
	const ctx = canvas.getContext("2d");
	if (!ctx) return "";
	const data = ctx.getImageData(8, 8, 8, 8).data;
	let out = "";
	for (let i = 0; i < data.length; i += 16) {
		out += `${data[i]},${data[i + 1]},${data[i + 2]};`;
	}
	return out;
}

async function getSteveFaceSignature(signal: AbortSignal): Promise<string> {
	if (defaultSteveSignature) return defaultSteveSignature;
	try {
		const steve = await loadTextureImage("/steve.png", signal, 3000);
		defaultSteveSignature = faceSignature(textureCanvas(steve));
	} catch {}
	return defaultSteveSignature;
}

function shortKey(value?: string | null): string {
	if (!value) return "";
	if (value.length <= 80) return value;
	let hash = 0x811c9dc5;
	for (let i = 0; i < value.length; i++) {
		hash ^= value.charCodeAt(i);
		hash = Math.imul(hash, 0x01000193);
	}
	return `${value.length}:${(hash >>> 0).toString(16)}`;
}

function storeSkinCache(key: string, entry: { dataUrl: string; slim?: boolean; headDataUrl?: string; capeUrl?: string }) {
	if (skinDataCache.size >= 160) {
		const oldest = skinDataCache.keys().next().value;
		if (oldest) skinDataCache.delete(oldest);
	}
	skinDataCache.set(key, { at: Date.now(), ...entry });
}

async function fetchPortalCape(username: string, parentSignal: AbortSignal): Promise<string | undefined> {
	const bucket = Math.floor(Date.now() / 15000);
	const url = `${PORTAL_APPEARANCE_BASE}/${encodeURIComponent(username)}?asset=cape&_t=${bucket}`;
	const timeoutCtrl = new AbortController();
	const onParentAbort = () => timeoutCtrl.abort();
	parentSignal.addEventListener("abort", onParentAbort, { once: true });
	const timer = setTimeout(() => timeoutCtrl.abort(), 3500);
	try {
		const res = await fetch(url, { method: "GET", mode: "cors", cache: "no-store", signal: timeoutCtrl.signal });
		if (res.ok) {
			const buffer = await res.arrayBuffer();
			if (buffer.byteLength && buffer.byteLength <= 1024 * 1024) {
				const bytes = new Uint8Array(buffer);
				if (bytes.length >= 8 && bytes[0] === 0x89 && bytes[1] === 0x50) {
					return bytesToBase64DataUrl(bytes);
				}
			}
		}
	} catch {
	} finally {
		clearTimeout(timer);
		parentSignal.removeEventListener("abort", onParentAbort);
	}
	return undefined;
}

async function fetchPortalAppearance(
	username: string,
	parentSignal: AbortSignal
): Promise<{ dataUrl: string; slim?: boolean; headDataUrl?: string; capeUrl?: string } | null> {
	const bucket = Math.floor(Date.now() / 15000);
	const url = `${PORTAL_APPEARANCE_BASE}/${encodeURIComponent(username)}?asset=skin&_t=${bucket}`;
	const timeoutCtrl = new AbortController();
	const onParentAbort = () => timeoutCtrl.abort();
	parentSignal.addEventListener("abort", onParentAbort, { once: true });
	const timer = setTimeout(() => timeoutCtrl.abort(), 4500);
	try {
		const res = await fetch(url, {
			method: "GET",
			mode: "cors",
			cache: "no-store",
			signal: timeoutCtrl.signal
		});
		if (res.ok) {
			const modelHeader = res.headers.get("X-Luxmc-Model");
			const buffer = await res.arrayBuffer();
			if (buffer.byteLength && buffer.byteLength <= 2 * 1024 * 1024) {
				const bytes = new Uint8Array(buffer);
				if (bytes.length >= 8 && bytes[0] === 0x89 && bytes[1] === 0x50) {
					const dataUrl = bytesToBase64DataUrl(bytes);
					const img = await loadTextureImage(dataUrl, timeoutCtrl.signal, 3500);
					const canvas = textureCanvas(img);
					if (classifyTexture(canvas) === "skin") {
						const slim = modelHeader === "slim" ? true : modelHeader === "classic" ? false : inferSkinModelType(canvas) === "alex";
						return { dataUrl, slim, headDataUrl: extractSkinHeadDataUrl(canvas) };
					}
				}
			}
		}
	} catch {
	} finally {
		clearTimeout(timer);
		parentSignal.removeEventListener("abort", onParentAbort);
	}

	try {
		const resolved = await authResolveTexture(url);
		if (resolved) {
			const img = await loadTextureImage(resolved, parentSignal, 4000);
			const canvas = textureCanvas(img);
			if (classifyTexture(canvas) === "skin") {
				const slim = inferSkinModelType(canvas) === "alex";
				return { dataUrl: canvas.toDataURL("image/png"), slim, headDataUrl: extractSkinHeadDataUrl(canvas) };
			}
		}
	} catch {}
	return null;
}

async function buildAvatarCompositedSkin(
	avatarUrl: string,
	baseSkinImg: HTMLImageElement,
	signal: AbortSignal
): Promise<string | null> {
	try {
		const avatarImg = await loadTextureImage(avatarUrl, signal, 3500);
		const faceCanvas = document.createElement("canvas");
		faceCanvas.width = 8;
		faceCanvas.height = 8;
		const faceCtx = faceCanvas.getContext("2d");
		if (!faceCtx) return null;
		faceCtx.imageSmoothingEnabled = false;
		faceCtx.drawImage(avatarImg, 0, 0, 8, 8);
		const facePixels = faceCtx.getImageData(0, 0, 8, 8).data;

		let rSum = 0;
		let gSum = 0;
		let bSum = 0;
		let count = 0;
		for (let i = 0; i < facePixels.length; i += 4) {
			if (facePixels[i + 3] > 128) {
				rSum += facePixels[i];
				gSum += facePixels[i + 1];
				bSum += facePixels[i + 2];
				count++;
			}
		}
		const baseR = count ? Math.round(rSum / count) : 52;
		const baseG = count ? Math.round(gSum / count) : 58;
		const baseB = count ? Math.round(bSum / count) : 70;
		const headTone = `rgb(${Math.max(24, Math.round(baseR * 0.78))}, ${Math.max(24, Math.round(baseG * 0.78))}, ${Math.max(28, Math.round(baseB * 0.78))})`;
		const torsoTone = `rgb(${Math.max(18, Math.round(baseR * 0.34))}, ${Math.max(20, Math.round(baseG * 0.36))}, ${Math.max(26, Math.round(baseB * 0.42))})`;
		const limbTone = `rgb(${Math.max(14, Math.round(baseR * 0.24))}, ${Math.max(16, Math.round(baseG * 0.26))}, ${Math.max(22, Math.round(baseB * 0.32))})`;

		const skinCanvas = document.createElement("canvas");
		skinCanvas.width = 64;
		skinCanvas.height = 64;
		const ctx = skinCanvas.getContext("2d");
		if (!ctx) return null;
		ctx.imageSmoothingEnabled = false;
		ctx.drawImage(baseSkinImg, 0, 0, 64, 64);

		ctx.fillStyle = headTone;
		ctx.fillRect(8, 0, 16, 8);
		ctx.fillRect(0, 8, 32, 8);
		ctx.drawImage(faceCanvas, 8, 8, 8, 8);

		ctx.fillStyle = torsoTone;
		ctx.fillRect(20, 16, 16, 4);
		ctx.fillRect(16, 20, 24, 12);
		ctx.fillRect(44, 16, 8, 4);
		ctx.fillRect(40, 20, 16, 12);
		ctx.fillRect(36, 48, 8, 4);
		ctx.fillRect(32, 52, 16, 12);

		ctx.fillStyle = limbTone;
		ctx.fillRect(4, 16, 8, 4);
		ctx.fillRect(0, 20, 16, 12);
		ctx.fillRect(20, 48, 8, 4);
		ctx.fillRect(16, 52, 16, 12);

		return skinCanvas.toDataURL("image/png");
	} catch {
		return null;
	}
}

export async function resolveRemotePlayerSkin(
	username: string,
	explicitSkinUrl?: string | null,
	avatarUrl?: string | null
): Promise<{ dataUrl: string; slim?: boolean; headDataUrl?: string; capeUrl?: string }> {
	const avatarKey = shortKey(avatarUrl);
	const skinKey = shortKey(explicitSkinUrl);
	const cacheKey = `${username.toLowerCase()}|${skinKey}|${avatarKey}`;
	const cached = skinDataCache.get(cacheKey);
	const ttl = cached?.dataUrl === "/steve.png" ? 20000 : 30000;
	if (cached && Date.now() - cached.at < ttl) {
		return { dataUrl: cached.dataUrl, slim: cached.slim, headDataUrl: cached.headDataUrl, capeUrl: cached.capeUrl };
	}
	const inflight = skinDataInFlight.get(cacheKey);
	if (inflight) return inflight;

	const task = (async (): Promise<{ dataUrl: string; slim?: boolean; headDataUrl?: string; capeUrl?: string }> => {
		const controller = new AbortController();
		if (explicitSkinUrl) {
			try {
				const resolved = explicitSkinUrl.startsWith("https://")
					? await authResolveTexture(explicitSkinUrl).catch(() => explicitSkinUrl)
					: explicitSkinUrl;
				const img = await loadTextureImage(resolved, controller.signal, 4500);
				const canvas = textureCanvas(img);
				if (classifyTexture(canvas) === "skin") {
					const slim = inferSkinModelType(canvas) === "alex";
					const result = { dataUrl: canvas.toDataURL("image/png"), slim, headDataUrl: extractSkinHeadDataUrl(canvas) };
					storeSkinCache(cacheKey, result);
					return result;
				}
			} catch {}
		}

		if (username && /^[A-Za-z0-9_]{3,16}$/.test(username)) {
			const [portalSkin, portalCape] = await Promise.all([
				fetchPortalAppearance(username, controller.signal),
				fetchPortalCape(username, controller.signal)
			]);
			if (portalSkin) {
				const withCape = portalCape ? { ...portalSkin, capeUrl: portalCape } : portalSkin;
				storeSkinCache(cacheKey, withCape);
				return withCape;
			}

			const encoded = encodeURIComponent(username);
			const steveSig = avatarUrl ? await getSteveFaceSignature(controller.signal) : "";
			for (const remoteUrl of [
				`https://mc-heads.net/skin/${encoded}`,
				`https://mineskin.eu/skin/${encoded}`,
				`https://minotar.net/skin/${encoded}`
			]) {
				try {
					const resolved = await authResolveTexture(remoteUrl);
					const img = await loadTextureImage(resolved, controller.signal, 4500);
					const canvas = textureCanvas(img);
					if (classifyTexture(canvas) === "skin") {
						const sig = avatarUrl ? faceSignature(canvas) : "";
						if (avatarUrl && steveSig && sig === steveSig) {
							const composited = await buildAvatarCompositedSkin(avatarUrl, img, controller.signal);
							if (composited) {
								const result = { dataUrl: composited, slim: false, capeUrl: portalCape };
								storeSkinCache(cacheKey, result);
								return result;
							}
						}
						const slim = inferSkinModelType(canvas) === "alex";
						const result = { dataUrl: canvas.toDataURL("image/png"), slim, headDataUrl: extractSkinHeadDataUrl(canvas), capeUrl: portalCape };
						storeSkinCache(cacheKey, result);
						return result;
					}
				} catch {}
			}
		}

		try {
			const steveImg = await loadTextureImage("/steve.png", controller.signal, 3000);
			if (avatarUrl) {
				const composited = await buildAvatarCompositedSkin(avatarUrl, steveImg, controller.signal);
				if (composited) {
					const result = { dataUrl: composited, slim: false };
					storeSkinCache(cacheKey, result);
					return result;
				}
			}
		} catch {}

		const fallback = { dataUrl: "/steve.png", slim: false };
		storeSkinCache(cacheKey, fallback);
		return fallback;
	})();

	skinDataInFlight.set(cacheKey, task);
	void task.finally(() => {
		if (skinDataInFlight.get(cacheKey) === task) skinDataInFlight.delete(cacheKey);
	});
	return task;
}

export function renderCharacter3D(
	username: string,
	explicitSkinUrl?: string | null,
	slim?: boolean,
	avatarUrl?: string | null
): Promise<string> {
	const avatarKey = shortKey(avatarUrl);
	const skinKey = shortKey(explicitSkinUrl);
	const key = `v15|${username.toLowerCase()}|${skinKey}|${slim === undefined ? "auto" : slim ? "slim" : "classic"}|${avatarKey}`;
	const cached = renderCache.get(key);
	if (cached && Date.now() - cached.at < 30000) return Promise.resolve(cached.dataUrl);
	const existing = inFlight.get(key);
	if (existing) return existing;

	const task: Promise<string> = (async (): Promise<string> => {
		try {
			const persisted = await idbGet<{ at: number; dataUrl: string }>(`${IDB_RENDER_PREFIX}${key}`);
			if (persisted?.dataUrl && Date.now() - persisted.at < IDB_RENDER_TTL_MS) {
				renderCache.set(key, persisted);
				return persisted.dataUrl;
			}
		} catch {}
		const controller = new AbortController();
		const resolved = await resolveRemotePlayerSkin(username, explicitSkinUrl, avatarUrl);
		const img = await loadTextureImage(resolved.dataUrl, controller.signal, 4000);
		const useSlim = slim !== undefined ? slim : (resolved.slim ?? inferSkinModelType(textureCanvas(img)) === "alex");

		const renderStep = queue
			.catch(() => {})
			.then(async (): Promise<string> => {
				const attemptRender = async (): Promise<string> => {
					const viewer = await ensureSharedViewer();
					viewer.resetCape();
					await viewer.loadSkin(img, { model: useSlim ? "slim" : "default" });
					viewer.playerObject.visible = true;
					viewer.playerObject.skin.visible = true;
					viewer.playerObject.skin.setOuterLayerVisible(true);
					applyStudioSkinMaterial(viewer.playerObject.skin);
					viewer.playerWrapper.rotation.set(0, 0.34, 0);
					viewer.playerObject.rotation.set(0.05, 0, 0);
					viewer.playerObject.skin.head.rotation.set(-0.04, -0.14, 0);
					viewer.playerObject.skin.leftArm.rotation.set(0.32, 0, 0.08);
					viewer.playerObject.skin.rightArm.rotation.set(-0.28, 0, -0.08);
					viewer.playerObject.skin.leftLeg.rotation.set(-0.24, 0, 0);
					viewer.playerObject.skin.rightLeg.rotation.set(0.24, 0, 0);
					viewer.camera.updateMatrixWorld();
					viewer.scene.updateMatrixWorld(true);
					viewer.renderer.setRenderTarget(null);
					viewer.renderer.render(viewer.scene, viewer.camera);
					if (!sharedCanvas || !hasVisiblePixels(sharedCanvas)) {
						return "";
					}
					return sharedCanvas.toDataURL("image/png");
				};

				let dataUrl = "";
				try {
					dataUrl = await attemptRender();
					if (!dataUrl) {
						resetSharedViewer();
						dataUrl = await attemptRender();
					}
				} catch {
					resetSharedViewer();
					try {
						dataUrl = await attemptRender();
					} catch {}
				}

				if (!dataUrl) {
					dataUrl = renderFallbackBody2D(img, useSlim);
				}
				if (dataUrl) {
					if (renderCache.size >= 140) {
						const firstKey = renderCache.keys().next().value;
						if (firstKey) renderCache.delete(firstKey);
					}
					const entry = { at: Date.now(), dataUrl };
					renderCache.set(key, entry);
					void idbSet(`${IDB_RENDER_PREFIX}${key}`, entry).catch(() => {});
				}
				return dataUrl;
			});
		queue = renderStep;
		return renderStep;
	})();

	inFlight.set(key, task);
	void task.finally(() => {
		if (inFlight.get(key) === task) inFlight.delete(key);
	});
	return task;
}
