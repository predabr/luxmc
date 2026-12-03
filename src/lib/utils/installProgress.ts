import type { DownloadProgress } from '$lib/api/types';

const PHASE_BANDS: Record<string, readonly [number, number]> = {
    package: [0, 16],
    preparing: [16, 24],
    downloading: [24, 76],
    files: [24, 76],
    mods: [24, 76],
    overrides: [24, 76],
    extracting: [76, 84],
    validation: [84, 95],
    indexing: [95, 99.5],
    complete: [100, 100],
};

export type ModpackProgressEvent = {
    operationId?: string;
    profileId?: string;
    phase?: string;
    current?: number;
    total?: number;
    percent?: number;
    status?: string;
};

export type NormalizedProgress = {
    percent: number;
    phase: string;
    status: string;
    current: number;
    total: number;
    cancelling: boolean;
    cancelled: boolean;
};

export function transferComplete(progress: DownloadProgress): boolean {
    return progress.phase === 'done' || (progress.phase === 'java' && progress.total > 0 && progress.completed >= progress.total);
}

export function installationStep(phase: string, completed = false): number {
    if (completed || phase === 'complete') return 3;
    if (phase === 'indexing') return 3;
    if (phase === 'validation') return 2;
    if (['extracting', 'downloading', 'mods', 'files', 'overrides', 'preparing'].includes(phase)) return 1;
    return 0;
}

export function installationPhaseCeiling(phase: string): number {
    return (PHASE_BANDS[phase] ?? PHASE_BANDS.package)[1];
}

export function installationProgressPercent(phase: string, progress: number, packageProgress = -1): number {
    if (phase === 'complete') return 100;
    const [start, end] = PHASE_BANDS[phase] ?? PHASE_BANDS.package;
    const clamp = (value: number) => Math.min(100, Math.max(0, value));
    const raw = phase === 'package'
        ? clamp(packageProgress >= 0 ? packageProgress : progress)
        : clamp(progress);
    return Math.round((start + (raw / 100) * (end - start)) * 10) / 10;
}

export function normalizeModpackProgress(
    event: ModpackProgressEvent,
    previous = 0,
    packageProgress = -1,
): NormalizedProgress {
    const phase = typeof event.phase === 'string' && event.phase.length > 0 ? event.phase : 'package';
    const status = typeof event.status === 'string' ? event.status : '';
    const finite = (value: number | undefined): number =>
        typeof value === 'number' && Number.isFinite(value) ? value : 0;
    const current = Math.max(0, finite(event.current));
    const total = Math.max(0, finite(event.total));
    const cancelling = phase === 'cancelling';
    const cancelled = phase === 'cancelled';
    const clamp = (value: number) => Math.min(100, Math.max(0, value));
    const from = clamp(previous);

    let percent: number;
    if (phase === 'complete') {
        percent = 100;
    } else if (cancelling || cancelled) {
        percent = from;
    } else {
        const rawPercent = typeof event.percent === 'number' && Number.isFinite(event.percent)
            ? clamp(event.percent)
            : null;
        const derivedPercent = total > 0 ? clamp((current * 100) / total) : null;
        const raw = rawPercent ?? derivedPercent ?? (packageProgress >= 0 ? clamp(packageProgress) : from);
        percent = Math.max(from, installationProgressPercent(phase, raw, packageProgress));
    }

    return { percent, phase, status, current, total, cancelling, cancelled };
}

export function elapsedTime(startedAt: number, now: number): string {
    const seconds = Math.max(0, Math.floor((now - startedAt) / 1000));
    return seconds < 60 ? `${seconds}s` : `${Math.floor(seconds / 60)}m ${String(seconds % 60).padStart(2, '0')}s`;
}