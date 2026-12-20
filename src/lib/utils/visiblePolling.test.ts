import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { startVisibleInterval, startVisiblePolling } from "./visiblePolling";

function setHidden(hidden: boolean): void {
	Object.defineProperty(document, "hidden", { configurable: true, get: () => hidden });
	document.dispatchEvent(new Event("visibilitychange"));
}

beforeEach(() => {
	vi.useFakeTimers();
	Object.defineProperty(document, "hidden", { configurable: true, get: () => false });
});

afterEach(() => {
	vi.useRealTimers();
	Object.defineProperty(document, "hidden", { configurable: true, get: () => false });
});

describe("startVisibleInterval", () => {
	it("pauses while hidden and catches up immediately on return without duplicating timers", () => {
		const callback = vi.fn();
		const stop = startVisibleInterval(callback, 1000);
		vi.advanceTimersByTime(2000);
		expect(callback).toHaveBeenCalledTimes(2);
		setHidden(true);
		vi.advanceTimersByTime(10000);
		expect(callback).toHaveBeenCalledTimes(2);
		setHidden(false);
		expect(callback).toHaveBeenCalledTimes(3);
		setHidden(false);
		expect(callback).toHaveBeenCalledTimes(3);
		vi.advanceTimersByTime(2000);
		expect(callback).toHaveBeenCalledTimes(5);
		setHidden(true);
		setHidden(false);
		expect(callback).toHaveBeenCalledTimes(6);
		vi.advanceTimersByTime(1000);
		expect(callback).toHaveBeenCalledTimes(7);
		stop();
		setHidden(true);
		setHidden(false);
		vi.advanceTimersByTime(5000);
		expect(callback).toHaveBeenCalledTimes(7);
	});

	it("defers the first run when created hidden and runs it on becoming visible", () => {
		Object.defineProperty(document, "hidden", { configurable: true, get: () => true });
		const callback = vi.fn();
		const stop = startVisibleInterval(callback, 1000, { immediate: true });
		vi.advanceTimersByTime(5000);
		expect(callback).not.toHaveBeenCalled();
		setHidden(false);
		expect(callback).toHaveBeenCalledTimes(1);
		stop();
	});

	it("with catchUp when-due waits for the remaining interval after a short hide", () => {
		const callback = vi.fn();
		const stop = startVisibleInterval(callback, 10000, { catchUp: "when-due" });
		vi.advanceTimersByTime(3000);
		setHidden(true);
		vi.advanceTimersByTime(1000);
		setHidden(false);
		expect(callback).not.toHaveBeenCalled();
		vi.advanceTimersByTime(5999);
		expect(callback).not.toHaveBeenCalled();
		vi.advanceTimersByTime(1);
		expect(callback).toHaveBeenCalledTimes(1);
		setHidden(true);
		vi.advanceTimersByTime(20000);
		setHidden(false);
		expect(callback).toHaveBeenCalledTimes(2);
		stop();
	});
});

describe("startVisiblePolling", () => {
	it("schedules after completion, pauses while waiting and catches up on return", async () => {
		const task = vi.fn(async () => {});
		const stop = startVisiblePolling(task, 1000);
		await vi.advanceTimersByTimeAsync(0);
		expect(task).toHaveBeenCalledTimes(1);
		setHidden(true);
		await vi.advanceTimersByTimeAsync(10000);
		expect(task).toHaveBeenCalledTimes(1);
		setHidden(false);
		await vi.advanceTimersByTimeAsync(0);
		expect(task).toHaveBeenCalledTimes(2);
		setHidden(false);
		await vi.advanceTimersByTimeAsync(0);
		expect(task).toHaveBeenCalledTimes(2);
		await vi.advanceTimersByTimeAsync(1000);
		expect(task).toHaveBeenCalledTimes(3);
		stop();
		setHidden(true);
		setHidden(false);
		await vi.advanceTimersByTimeAsync(5000);
		expect(task).toHaveBeenCalledTimes(3);
	});

	it("does not overlap when visibility flips during a running task", async () => {
		let release: (() => void) | undefined;
		const task = vi.fn(() => new Promise<void>((resolve) => { release = resolve; }));
		const stop = startVisiblePolling(task, () => 1000);
		expect(task).toHaveBeenCalledTimes(1);
		setHidden(true);
		setHidden(false);
		expect(task).toHaveBeenCalledTimes(1);
		release?.();
		await vi.advanceTimersByTimeAsync(999);
		expect(task).toHaveBeenCalledTimes(1);
		await vi.advanceTimersByTimeAsync(1);
		expect(task).toHaveBeenCalledTimes(2);
		stop();
		release?.();
	});

	it("keeps polling after a task failure", async () => {
		const task = vi.fn(async () => { throw new Error("offline"); });
		const stop = startVisiblePolling(task, 500);
		await vi.advanceTimersByTimeAsync(1000);
		expect(task.mock.calls.length).toBeGreaterThanOrEqual(2);
		stop();
	});
});
