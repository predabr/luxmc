export const repository = "predabr/luxmc";
export const fallback = `https://github.com/${repository}/releases/latest`;
export function assetFor(assets: any, platform: any) {
    const extensions: Record<string,string> = { linux: ".appimage", appimage: ".appimage", windows: ".exe", exe: ".exe", deb: ".deb", debian: ".deb", ubuntu: ".deb", rpm: ".rpm", fedora: ".rpm", rhel: ".rpm", suse: ".rpm", opensuse: ".rpm", arch: ".pkg.tar.zst", pacman: ".pkg.tar.zst", pkg: ".pkg.tar.zst", zst: ".pkg.tar.zst", tar: ".tar.gz", "tar.gz": ".tar.gz", archive: ".tar.gz", mac: ".dmg", macos: ".dmg", dmg: ".dmg", jar: ".jar", universal: ".jar" };
    const extension = extensions[platform];
    if (!extension || !Array.isArray(assets))
        return null;
    return assets.filter((asset: any) => typeof asset.name === "string" && asset.name.toLowerCase().endsWith(extension)
        && typeof asset.browser_download_url === "string" && safeAssetUrl(asset.browser_download_url))
        .sort((a: any, b: any) => Number(extension === ".exe" && /^lux[.\s]*mc[.\s]+launcher\.exe$/i.test(b.name)) - Number(extension === ".exe" && /^lux[.\s]*mc[.\s]+launcher\.exe$/i.test(a.name)) ||
        Number(isWindowsInstaller(b.name, extension)) - Number(isWindowsInstaller(a.name, extension)) ||
        Number(/(?:x86_64|x64|amd64)/i.test(b.name)) - Number(/(?:x86_64|x64|amd64)/i.test(a.name)))[0] || null;
}
function isWindowsInstaller(name: any, extension: any) {
    return extension === ".exe" && (/setup|install(?:er|ador)?/i.test(name) || /^lux[.\s]*mc[.\s]+launcher\.exe$/i.test(name));
}
export function safeAssetUrl(value: any) {
    try {
        const url = new URL(value);
        return url.protocol === "https:" && url.hostname === "github.com" && !url.username && !url.password && !url.port
            && (url.pathname.startsWith(`/${repository}/releases/download/`) || url.pathname.startsWith(`/${repository}/releases/latest/download/`));
    }
    catch {
        return false;
    }
}
export async function latestRelease() {
    const token = (globalThis as any).process?.env?.GITHUB_TOKEN;
    const response = await fetch(`https://api.github.com/repos/${repository}/releases/latest`, {
        headers: { "User-Agent": "Luxmc-Site/4.1.1", Accept: "application/vnd.github+json", ...(token ? { Authorization: `Bearer ${token}` } : {}) },
        signal: AbortSignal.timeout(10000),
        cf: { cacheTtl: 60, cacheEverything: true }
    });
    if (!response.ok)
        throw new Error("GitHub release unavailable");
    const data = await response.json();
    if (typeof data.tag_name !== "string" || !Array.isArray(data.assets))
        throw new Error("Invalid release metadata");
    return data;
}
