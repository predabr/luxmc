import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
import { convertFileSrc } from "@tauri-apps/api/core";
import { prepareWallpaperPoster } from "$lib/api/wallpaper";

function normalizeLocalPath(path: string): string {
    if (/^\/{2,}/.test(path)) return path.replace(/^\/+/, "/");
    return path;
}

export function wallpaperLocalPath(value: string): string | null {
    if (!value) return null;
    if (value.startsWith("/") || /^[A-Za-z]:[\\/]/.test(value)) return normalizeLocalPath(value);
    try {
        const url = new URL(value);
        if (url.protocol === "file:" && (!url.hostname || url.hostname === "localhost")) {
            const path = decodeURIComponent(url.pathname);
            return /^\/[A-Za-z]:\//.test(path) ? path.slice(1) : normalizeLocalPath(path);
        }
        if (url.protocol === "http:" && url.hostname === "127.0.0.1" && url.port && url.pathname === "/media") return url.searchParams.get("path");
        if (url.protocol === "asset:" || url.hostname === "asset.localhost") {
            const pathname = url.pathname.startsWith("/") ? url.pathname.slice(1) : url.pathname;
            return normalizeLocalPath(decodeURIComponent(pathname));
        }
    } catch {}
    return null;
}

export function resolveWallpaperImageUrl(value: string): string {
	const path = wallpaperLocalPath(value);
	if (!path) return value;
	return convertFileSrc(path);
}

export function resolveWallpaperVideoUrl(value: string): string {
	const path = wallpaperLocalPath(value);
	if (!path) return value;
	return convertFileSrc(path);
}

export function resolveWallpaperStreamUrl(value: string, port: number, token = ""): string {
    const path = wallpaperLocalPath(value);
    if (!path) return value;
    const tokenSuffix = token ? `&token=${encodeURIComponent(token)}` : "";
    return `http://127.0.0.1:${port}/media?path=${encodeURIComponent(path)}${tokenSuffix}`;
}

export const wallpaperPosters = new Map<string, string>();
const pendingPosters = new Map<string, Promise<string>>();

export function loadWallpaperPoster(value: string): Promise<string> {
    const path = wallpaperLocalPath(value);
    if (!path) return Promise.resolve("");
    const cached = wallpaperPosters.get(path);
    if (cached) return Promise.resolve(cached);
    const pending = pendingPosters.get(path);
    if (pending) return pending;
    const request = prepareWallpaperPoster(path).then(poster => {
        if (!poster.startsWith("data:image/png;base64,")) throw new Error(uiText("ui.fd6bd942fee75505"));
        if (wallpaperPosters.size >= 12) wallpaperPosters.delete(wallpaperPosters.keys().next().value!);
        wallpaperPosters.set(path, poster);
        return poster;
    }).finally(() => pendingPosters.delete(path));
    pendingPosters.set(path, request);
    return request;
}
