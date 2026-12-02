import type { ModFile, ModVersion } from "$lib/api/types";

export interface SelectedModpackFile {
    file: ModFile;
    version: ModVersion;
    isMrpack: boolean;
}

const SHA1_PATTERN = /^[a-f0-9]{40}$/i;

export function normalizeModpackSha1(value: string | null | undefined): string {
    const hash = (value ?? "").trim();
    return SHA1_PATTERN.test(hash) ? hash.toLowerCase() : "";
}

function rank(file: ModFile, source: string): number {
    const name = file.filename.toLowerCase();
    const isMrpack = name.endsWith(".mrpack");
    const isZip = name.endsWith(".zip");
    if (!file.url || (!isMrpack && !isZip)) return Number.MAX_SAFE_INTEGER;
    if (name.includes("server")) return 80;
    const preferred = source === "curseforge" ? isZip : source === "modrinth" ? isMrpack : false;
    return (preferred ? 0 : 20) + (isMrpack ? 1 : 2);
}

export function selectModpackFile(versions: ModVersion[], source: string): SelectedModpackFile | null {
    const state: { best: SelectedModpackFile | null; rank: number } = {
        best: null,
        rank: Number.MAX_SAFE_INTEGER,
    };

    versions.forEach((version) => {
        version.files.forEach((file) => {
            const currentRank = rank(file, source);
            if (currentRank >= state.rank) return;
            state.rank = currentRank;
            state.best = {
                file: {
                    ...file,
                    sha1: normalizeModpackSha1(file.sha1),
                    filename: file.filename || (file.url.split("/").pop() ?? "package.zip"),
                },
                version,
                isMrpack: file.filename.toLowerCase().endsWith(".mrpack"),
            };
        });
    });

    return state.best;
}
