import { describe, expect, it } from "vitest";
import { advancePercent, clampPercent } from "./progressSmoother";

describe("progress smoother", () => {
    it("never moves backwards on coarse backend steps", () => {
        expect(advancePercent(55, 55)).toBe(55);
        expect(advancePercent(55, 50)).toBe(55);
        expect(advancePercent(55, 100)).toBeGreaterThan(55);
        expect(advancePercent(55, 100)).toBeLessThan(100);
    });

    it("reaches the target and clamps invalid input", () => {
        let value = 0;
        for (let index = 0; index < 60; index += 1) value = advancePercent(value, 99.5);
        expect(value).toBe(99.5);
        expect(clampPercent(-4)).toBe(0);
        expect(clampPercent(Number.NaN)).toBe(0);
        expect(clampPercent(480)).toBe(100);
    });
});
