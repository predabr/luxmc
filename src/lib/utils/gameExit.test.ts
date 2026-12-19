import { describe, expect, it } from "vitest";
import { isCleanGameExit } from "./gameExit";

describe("isCleanGameExit", () => {
	it("treats watchdog post-main shutdown as clean", () => {
		expect(
			isCleanGameExit(
				"Client shutdown from post-main: java.lang.Error: Watchdog (Client shutdown from post-main)"
			)
		).toBe(true);
	});

	it("does not hide real crashes", () => {
		expect(isCleanGameExit("java.lang.OutOfMemoryError: Java heap space")).toBe(false);
		expect(isCleanGameExit(null)).toBe(false);
		expect(isCleanGameExit(undefined)).toBe(false);
	});
});
