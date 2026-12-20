import { describe, expect, it } from "vitest";
import { wormDuration, wormKeyframes } from "./wormIndicator";

describe("wormKeyframes", () => {
    it("starts at the previous rect scaled to the new size and ends at identity", () => {
        const frames = wormKeyframes(
            { x: 4, y: 4, width: 80, height: 36 },
            { x: 120, y: 4, width: 100, height: 36 }
        );
        expect(frames[0].transform).toBe("translate3d(4px, 4px, 0) scale(0.8, 1)");
        expect(frames[1].transform).toBe("translate3d(120px, 4px, 0) scale(1, 1)");
    });

    it("never divides by a zero-sized target", () => {
        const frames = wormKeyframes(
            { x: 0, y: 0, width: 80, height: 2 },
            { x: 40, y: 0, width: 0, height: 0 }
        );
        expect(frames[0].transform).toBe("translate3d(0px, 0px, 0) scale(1, 1)");
    });
    it("scales duration with travel distance within a snappy range", () => {
        const rect = (x: number, width = 80) => ({ x, y: 4, width, height: 36 });
        expect(wormDuration(rect(4), rect(4))).toBe(240);
        expect(wormDuration(rect(4), rect(104))).toBe(275);
        expect(wormDuration(rect(4), rect(604))).toBe(360);
        expect(wormDuration(rect(4), rect(104, 180))).toBe(295);
    });
});
