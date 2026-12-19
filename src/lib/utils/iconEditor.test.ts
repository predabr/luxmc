import { afterEach, describe, expect, it, vi } from "vitest";
import {
	ICON_CANVAS_SIZE,
	ICON_GRADIENTS,
	composeIconDataUrl,
	iconCornerRadius,
	iconSymbolBox
} from "./iconEditor";

describe("icon geometry", () => {
	it("keeps the corner radius proportional to the home tile sizes", () => {
		expect(iconCornerRadius(ICON_CANVAS_SIZE)).toBe(56);
		expect(iconCornerRadius(64)).toBe(14);
		expect(iconCornerRadius(56)).toBeCloseTo(12.25);
		expect(iconCornerRadius(36)).toBeCloseTo(7.875);
	});

	it("gives the symbol a proportional breathing box on whole pixel cells", () => {
		expect(iconSymbolBox(ICON_CANVAS_SIZE)).toBe(176);
		expect(iconSymbolBox(ICON_CANVAS_SIZE) % 16).toBe(0);
		expect(iconSymbolBox(152)).toBeCloseTo(104.5);
		expect(iconSymbolBox(36)).toBeCloseTo(24.75);
	});
});

describe("composeIconDataUrl", () => {
	afterEach(() => {
		vi.restoreAllMocks();
		vi.unstubAllGlobals();
	});

	it("clips the tile to rounded corners and downscales to 256", async () => {
		const calls: string[] = [];
		const gradientStub = { addColorStop: vi.fn() };
		const makeContext = () =>
			({
				save: () => calls.push("save"),
				restore: () => calls.push("restore"),
				beginPath: () => calls.push("beginPath"),
				moveTo: vi.fn(),
				lineTo: vi.fn(),
				arcTo: () => calls.push("arcTo"),
				closePath: vi.fn(),
				clip: () => calls.push("clip"),
				createLinearGradient: () => gradientStub,
				createRadialGradient: () => gradientStub,
				fillRect: () => calls.push("fillRect"),
				drawImage: (_img: unknown, ...rest: number[]) =>
					calls.push(`drawImage:${rest.join(",")}`),
				stroke: () => calls.push("stroke")
			}) as unknown as CanvasRenderingContext2D;
		const canvases: { width: number; height: number }[] = [];
		vi.spyOn(document, "createElement").mockImplementation(((tag: string) => {
			if (tag !== "canvas") throw new Error(`unexpected element ${tag}`);
			const canvas = {
				width: 0,
				height: 0,
				getContext: () => makeContext(),
				toDataURL: () => "data:image/png;base64,stub"
			};
			canvases.push(canvas);
			return canvas;
		}) as typeof document.createElement);
		class ImageStub {
			naturalWidth = 256;
			naturalHeight = 256;
			onload: (() => void) | null = null;
			onerror: (() => void) | null = null;
			set src(_value: string) {
				queueMicrotask(() => this.onload?.());
			}
		}
		vi.stubGlobal("Image", ImageStub);

		const result = await composeIconDataUrl(ICON_GRADIENTS[0], "data:image/svg+xml,stub");

		expect(result).toBe("data:image/png;base64,stub");
		expect(canvases).toEqual([
			{ width: 512, height: 512, getContext: expect.any(Function), toDataURL: expect.any(Function) },
			{ width: 256, height: 256, getContext: expect.any(Function), toDataURL: expect.any(Function) }
		]);
		expect(calls.indexOf("clip")).toBeGreaterThan(-1);
		expect(calls.indexOf("clip")).toBeLessThan(calls.indexOf("fillRect"));
		expect(calls.filter((call) => call === "arcTo")).toHaveLength(8);
		expect(calls).toContain("drawImage:80,80,352,352");
		expect(calls).toContain("drawImage:0,0,256,256");
	});
});
