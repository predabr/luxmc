import { describe, expect, it } from "vitest";
import { skinLayerMaterialOptions, skinPreviewFrameRate, skinPreviewPixelRatio } from "./skinPreviewQuality";

describe("skin preview pixel ratio", () => {
    it("restores original high quality supersampling on every platform, including Linux", () => {
        expect(skinPreviewPixelRatio("high", 1)).toBe(2);
        expect(skinPreviewPixelRatio("high", 1, true)).toBe(2);
        expect(skinPreviewPixelRatio("high", 2, true)).toBe(2);
    });
    it("keeps economy and balanced caps", () => {
        expect(skinPreviewPixelRatio("economy", 2, true)).toBe(1);
        expect(skinPreviewPixelRatio("balanced", 2, true)).toBe(1.25);
        expect(skinPreviewPixelRatio(undefined, Number.NaN)).toBe(2);
    });
});

describe("skin preview frame rate", () => {
    it("runs at 60 fps on Linux, including interactive and limited modes", () => {
        expect(skinPreviewFrameRate({ linux: true, requestedFps: 60 })).toBe(60);
        expect(skinPreviewFrameRate({ linux: true, interactive: true, requestedFps: 60 })).toBe(60);
        expect(skinPreviewFrameRate({ linux: true, limited: true, requestedFps: 60 })).toBe(60);
        expect(skinPreviewFrameRate({ linux: true })).toBe(60);
    });
    it("keeps compact idle previews at 15 fps and desktop interactive at 60", () => {
        expect(skinPreviewFrameRate({ compact: true })).toBe(15);
        expect(skinPreviewFrameRate({ interactive: true, requestedFps: 60 })).toBe(60);
        expect(skinPreviewFrameRate({ requestedFps: 30 })).toBe(30);
    });
});


describe("skin layer material", () => {
    it("renders the outer layer as opaque alpha cutout so back faces cannot leak through arms", () => {
        expect(skinLayerMaterialOptions(true)).toEqual({
            transparent: false,
            alphaTest: 0.5,
            depthWrite: true,
            depthTest: true,
            side: 0
        });
        expect(skinLayerMaterialOptions(false).alphaTest).toBe(0);
        expect(skinLayerMaterialOptions(true, true).side).toBe(2);
    });
});
