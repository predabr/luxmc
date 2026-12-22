import { describe, expect, it } from "vitest";
import { detectScreenPreset, RESOLUTION_MAP, type ScreenShareSettings } from "./voiceChatModel";

const base: ScreenShareSettings = { fps: 60, resolution: "720p", bitrate: "auto", contentHint: "motion", includeAudio: true };

describe("screen share preset detection", () => {
    it("recognizes the four built-in presets", () => {
        expect(detectScreenPreset({ ...base, fps: 120 })).toBe("ultra_120");
        expect(detectScreenPreset({ ...base, fps: 144 })).toBe("ultra_120");
        expect(detectScreenPreset({ ...base, fps: 240 })).toBe("ultra_120");
        expect(detectScreenPreset(base)).toBe("ultra_fluid");
        expect(detectScreenPreset({ ...base, resolution: "1080p" })).toBe("hd_balanced");
        expect(detectScreenPreset({ ...base, fps: 30, resolution: "1080p", bitrate: "6000", contentHint: "detail" })).toBe("sharp_text");
    });
    it("falls back to custom for any other combination", () => {
        expect(detectScreenPreset({ ...base, bitrate: "3500" })).toBe("custom");
        expect(detectScreenPreset({ ...base, resolution: "source" })).toBe("custom");
        expect(detectScreenPreset({ ...base, fps: 240, resolution: "1080p" })).toBe("custom");
    });
    it("keeps the capture resolution table", () => {
        expect(RESOLUTION_MAP["720p"]).toEqual({ width: 1280, height: 720 });
        expect(RESOLUTION_MAP["1440p"]).toEqual({ width: 2560, height: 1440 });
    });
});
