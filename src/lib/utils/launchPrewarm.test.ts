import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { createLaunchPrewarm } from './launchPrewarm';

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

const immediateIdle = (callback: () => void) => callback();

it('runs light tasks sequentially in idle time, once per session', async () => {
    const order: string[] = [];
    const schedule = createLaunchPrewarm();
    const deps = {
        enabled: () => true,
        busy: () => false,
        idle: immediateIdle,
        delayMs: 4000,
        tasks: [
            async () => { order.push('manifest'); },
            async () => { order.push('java'); },
        ],
    };
    schedule(deps);
    schedule(deps);
    await vi.advanceTimersByTimeAsync(3999);
    expect(order).toEqual([]);
    await vi.advanceTimersByTimeAsync(1);
    expect(order).toEqual(['manifest', 'java']);
});

it('respects the setting and never runs while launching or playing', async () => {
    const task = vi.fn(async () => {});
    const disabled = createLaunchPrewarm();
    disabled({ enabled: () => false, busy: () => false, idle: immediateIdle, delayMs: 10, tasks: [task] });
    await vi.advanceTimersByTimeAsync(20);
    expect(task).not.toHaveBeenCalled();

    let busy = true;
    const schedule = createLaunchPrewarm();
    schedule({ enabled: () => true, busy: () => busy, idle: immediateIdle, delayMs: 10, retryMs: 100, tasks: [task] });
    await vi.advanceTimersByTimeAsync(50);
    expect(task).not.toHaveBeenCalled();
    busy = false;
    await vi.advanceTimersByTimeAsync(100);
    expect(task).toHaveBeenCalledOnce();
});

it('stops between tasks when a launch starts and swallows task failures', async () => {
    let busy = false;
    const second = vi.fn(async () => {});
    const schedule = createLaunchPrewarm();
    schedule({
        enabled: () => true,
        busy: () => busy,
        idle: immediateIdle,
        delayMs: 10,
        tasks: [
            async () => { busy = true; throw new Error('offline'); },
            second,
        ],
    });
    await vi.advanceTimersByTimeAsync(20);
    expect(second).not.toHaveBeenCalled();
});
