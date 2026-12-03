import { describe, expect, it } from "vitest";
import { normalizeModpackSha1, selectModpackFile } from "./modpackFileSelection";
import type { ModFile, ModVersion } from "$lib/api/types";

function file(filename: string, overrides: Partial<ModFile> = {}): ModFile {
    return {
        url: `https://cdn.modrinth.com/${filename}`,
        filename,
        size: 1024,
        sha1: "a".repeat(40),
        ...overrides,
    };
}

function version(id: string, files: ModFile[]): ModVersion {
    return { id, name: id, versionNumber: id, files };
}

describe("modpack file selection", () => {
    it("prefers Modrinth mrpack files and normalizes invalid hashes", () => {
        const selected = selectModpackFile(
            [version("v1", [file("pack.zip", { sha1: "md5-value" }), file("pack.mrpack")])],
            "modrinth",
        );
        expect(selected?.isMrpack).toBe(true);
        expect(selected?.file.filename).toBe("pack.mrpack");
        expect(selected?.file.sha1).toBe("a".repeat(40));
        expect(selected?.version.id).toBe("v1");
    });

    it("prefers CurseForge zip files but accepts mrpack fallback", () => {
        const zip = selectModpackFile(
            [version("v1", [file("pack.mrpack"), file("pack.zip")])],
            "curseforge",
        );
        expect(zip?.file.filename).toBe("pack.zip");
        const fallback = selectModpackFile(
            [version("v1", [file("pack.mrpack")])],
            "curseforge",
        );
        expect(fallback?.isMrpack).toBe(true);
    });

    it("ignores server-only and url-less entries", () => {
        const selected = selectModpackFile(
            [version("v1", [file("server.zip"), file("bad.zip", { url: "" }), file("client.zip")])],
            "other",
        );
        expect(selected?.file.filename).toBe("client.zip");
    });

    it("rejects hashes that are not sha1", () => {
        expect(normalizeModpackSha1(" A".repeat(40) )).toBe("");
        expect(normalizeModpackSha1("ABCDEF0123456789ABCDEF0123456789ABCDEF01")).toBe(
            "abcdef0123456789abcdef0123456789abcdef01",
        );
    });
});
