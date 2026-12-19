import { expect, it, vi } from 'vitest';
import { createLaunchTiming, launchStageProgress, LAUNCH_STAGES } from './launchTiming';

it('reports honest stage progress from the real stage order', () => {
    expect(launchStageProgress('preparing')).toEqual({ step: 1, total: LAUNCH_STAGES.length, fraction: 0 });
    expect(launchStageProgress('spawning').step).toBe(7);
    expect(launchStageProgress('running').fraction).toBe(1);
    expect(launchStageProgress('unknown')).toEqual({ step: 0, total: LAUNCH_STAGES.length, fraction: 0 });
});

it('summarizes per-stage durations in one discreet log line', () => {
    let at = 1000;
    const sink = vi.fn();
    const timing = createLaunchTiming(() => at, sink);
    timing.begin();
    at += 120;
    timing.mark('invoke');
    at += 30;
    timing.markStage('preparing');
    at += 400;
    timing.markStage('checkingJava');
    at += 250;
    timing.markStage('checkingJava');
    at += 5000;
    timing.markStage('waitingForWindow');
    at += 8000;
    timing.markStage('running');
    expect(sink).toHaveBeenCalledOnce();
    expect(sink.mock.calls[0][0]).toContain('[launch-timing] outcome=running total=13800ms');
    expect(sink.mock.calls[0][0]).toContain('click=120ms');
    expect(sink.mock.calls[0][0]).toContain('preparing=400ms');
    expect(sink.mock.calls[0][0]).toContain('checkingJava=5250ms');
    expect(sink.mock.calls[0][0]).toContain('waitingForWindow=8000ms');
    expect(timing.lastSummary?.totalMs).toBe(13800);
});

it('finishes once on failure and ignores late stage events', () => {
    let at = 0;
    const sink = vi.fn();
    const timing = createLaunchTiming(() => at, sink);
    timing.begin();
    at += 50;
    timing.markStage('failed');
    at += 50;
    timing.markStage('running');
    expect(sink).toHaveBeenCalledOnce();
    expect(timing.lastSummary?.outcome).toBe('failed');
});

it('starts a fresh attempt when a mark arrives after finishing', () => {
    let at = 0;
    const sink = vi.fn();
    const timing = createLaunchTiming(() => at, sink);
    timing.mark('invoke');
    at += 10;
    timing.finish('spawned');
    at += 100;
    timing.mark('invoke');
    at += 20;
    timing.finish('spawned');
    expect(sink).toHaveBeenCalledTimes(2);
    expect(timing.lastSummary?.totalMs).toBe(20);
});
