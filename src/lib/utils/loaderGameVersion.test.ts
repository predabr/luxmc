import { describe, expect, it } from "vitest";
import { resolveLoaderGameVersion } from "./loaderGameVersion";

const gameVersions = [
	{ id: "26.4-pre1", releaseTime: "2026-12-18T10:00:00+00:00" },
	{ id: "26.3", releaseTime: "2026-11-20T10:00:00+00:00" },
	{ id: "1.21.11", releaseTime: "2026-09-01T10:00:00+00:00" },
	{ id: "1.21.1", releaseTime: "2024-08-08T10:00:00+00:00" }
];

describe("resolveLoaderGameVersion", () => {
	it("switches to the newest supported game version when the current one has no loader support", () => {
		expect(resolveLoaderGameVersion("26.4-pre1", ["1.21.1", "26.3", "1.21.11"], gameVersions)).toBe("26.3");
	});

	it("preserves a valid manual choice even when a newer supported version exists", () => {
		expect(resolveLoaderGameVersion("1.21.1", ["1.21.1", "26.3"], gameVersions)).toBeNull();
	});

	it("does nothing while support data is unknown or has no match in the game version list", () => {
		expect(resolveLoaderGameVersion("26.4-pre1", null, gameVersions)).toBeNull();
		expect(resolveLoaderGameVersion("26.4-pre1", [], gameVersions)).toBeNull();
		expect(resolveLoaderGameVersion("26.4-pre1", ["1.20.1"], gameVersions)).toBeNull();
	});
});
