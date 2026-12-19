import { describe, expect, it, vi } from "vitest";
import { disposeObjectGraph, disposeRenderer } from "./threeDispose";

function disposable(extra: Record<string, unknown> = {}) {
	return { ...extra, dispose: vi.fn() };
}

describe("disposeObjectGraph", () => {
	it("disposes shared geometry, material and textures exactly once", () => {
		const skinTexture = disposable({ isTexture: true });
		const capeTexture = disposable({ isTexture: true });
		const geometry = disposable();
		const material = disposable({
			map: skinTexture,
			emissiveMap: skinTexture,
			uniforms: { cape: { value: capeTexture }, list: { value: [skinTexture] } }
		});
		const objects = [
			{ geometry, material },
			{ geometry, material: [material] },
			{ geometry: disposable(), material: disposable({ map: capeTexture }) },
			{}
		];
		const counts = disposeObjectGraph({ traverse: (callback) => objects.forEach(callback) });
		expect(counts).toEqual({ geometries: 2, materials: 2, textures: 2 });
		expect(skinTexture.dispose).toHaveBeenCalledTimes(1);
		expect(capeTexture.dispose).toHaveBeenCalledTimes(1);
		expect(geometry.dispose).toHaveBeenCalledTimes(1);
		expect(material.dispose).toHaveBeenCalledTimes(1);
	});

	it("keeps disposing after one resource throws and tolerates a missing root", () => {
		const broken = {
			isTexture: true,
			dispose: vi.fn(() => {
				throw new Error("broken");
			})
		};
		const geometry = disposable();
		const counts = disposeObjectGraph({
			traverse: (callback) => callback({ geometry, material: disposable({ map: broken }) })
		});
		expect(counts).toEqual({ geometries: 1, materials: 1, textures: 1 });
		expect(geometry.dispose).toHaveBeenCalledTimes(1);
		expect(disposeObjectGraph(null)).toEqual({ geometries: 0, materials: 0, textures: 0 });
		expect(disposeObjectGraph(undefined)).toEqual({ geometries: 0, materials: 0, textures: 0 });
	});
});

describe("disposeRenderer", () => {
	it("only forces context loss on final disposal", () => {
		const renderer = {
			dispose: vi.fn(),
			forceContextLoss: vi.fn(),
			renderLists: { dispose: vi.fn() }
		};
		disposeRenderer(renderer, false);
		expect(renderer.dispose).toHaveBeenCalledTimes(1);
		expect(renderer.renderLists.dispose).toHaveBeenCalledTimes(1);
		expect(renderer.forceContextLoss).not.toHaveBeenCalled();
		disposeRenderer(renderer, true);
		expect(renderer.forceContextLoss).toHaveBeenCalledTimes(1);
		disposeRenderer(null, true);
	});
});
