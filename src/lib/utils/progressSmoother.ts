export function clampPercent(value: number): number {
    if (!Number.isFinite(value)) return 0;
    return Math.min(100, Math.max(0, value));
}

export function advancePercent(current: number, target: number): number {
    const from = clampPercent(current);
    const to = clampPercent(target);
    if (to <= from) return from;
    const gap = to - from;
    return Math.min(to, from + Math.max(0.35, gap * 0.18));
}
