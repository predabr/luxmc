export interface IndicatorRect {
    x: number;
    y: number;
    width: number;
    height: number;
}

export function wormKeyframes(from: IndicatorRect, to: IndicatorRect): Keyframe[] {
    const scaleX = to.width > 0 ? from.width / to.width : 1;
    const scaleY = to.height > 0 ? from.height / to.height : 1;
    return [
        { transform: `translate3d(${from.x}px, ${from.y}px, 0) scale(${scaleX}, ${scaleY})` },
        { transform: `translate3d(${to.x}px, ${to.y}px, 0) scale(1, 1)` }
    ];
}

export function wormDuration(from: IndicatorRect, to: IndicatorRect): number {
    const distance = Math.hypot(to.x - from.x, to.y - from.y);
    const sizeDelta = Math.abs(to.width - from.width) + Math.abs(to.height - from.height);
    return Math.round(Math.min(360, Math.max(240, 240 + distance * 0.35 + sizeDelta * 0.2)));
}

export function wormMotionAllowed(): boolean {
    const root = document.documentElement;
    if (root.classList.contains("no-anim") || root.classList.contains("no-ui-motion")) return false;
    if (root.classList.contains("force-ui-motion")) return true;
    return !window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

export function flipWormIndicator(
    element: HTMLElement | undefined,
    from: IndicatorRect | null,
    to: IndicatorRect,
    previous: Animation | null
): Animation | null {
    previous?.cancel();
    if (!element || !from || !wormMotionAllowed()) return null;
    if (from.x === to.x && from.y === to.y && from.width === to.width && from.height === to.height) return null;
    const animation = element.animate(wormKeyframes(from, to), {
        duration: wormDuration(from, to),
        easing: "cubic-bezier(0.3, 1.18, 0.42, 1)"
    });
    animation.onfinish = () => animation.cancel();
    return animation;
}
