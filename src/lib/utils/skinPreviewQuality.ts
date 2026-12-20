export type SkinPreviewQuality = "economy" | "balanced" | "high";

export function skinPreviewPixelRatio(quality: SkinPreviewQuality | undefined, devicePixelRatio: number, linux = false): number {
    const ratio = Number.isFinite(devicePixelRatio) && devicePixelRatio > 0 ? devicePixelRatio : 1;
    if (quality === "economy") return 1;
    if (quality === "balanced") return Math.min(Math.max(ratio, 1), 1.25);
    return 2;
}

export function skinPreviewFrameRate(options: {
    linux?: boolean;
    compact?: boolean;
    interactive?: boolean;
    hovered?: boolean;
    runningAnimation?: boolean;
    limited?: boolean;
    requestedFps?: number;
}): number {
    if (options.compact && !options.interactive && !options.hovered && !options.runningAnimation) return 15;
    if (options.requestedFps === 30) return 30;
    return 60;
}

export function skinLayerMaterialOptions(outerLayer: boolean, cape = false): {
    transparent: false;
    alphaTest: number;
    depthWrite: true;
    depthTest: true;
    side: 0 | 2;
} {
    return {
        transparent: false,
        alphaTest: outerLayer ? 0.5 : 0,
        depthWrite: true,
        depthTest: true,
        side: cape ? 2 : 0
    };
}

