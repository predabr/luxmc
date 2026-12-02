import { describe, expect, it } from "vitest";
import { isTrackableDownload, isTrackableDownloadName } from "./downloadActivityFilter";
import type { DownloadProgress } from "$lib/api/types";

function progress(currentFile: string, phase = "downloading"): DownloadProgress {
    return { phase, total: 1, completed: 0, currentFile, bytesDownloaded: 0, totalBytes: 0, speed: null };
}

describe("download activity scope", () => {
    it("tracks modpacks, mods and game files", () => {
        for (const name of ["package.mrpack", "package.zip", "fabric-api.jar", "1.21.1.jar", "java-runtime.tar.gz", "assets/index.json"]) {
            expect(isTrackableDownload(progress(name))).toBe(true);
        }
        expect(isTrackableDownload(progress("client.jar", "client"))).toBe(true);
        expect(isTrackableDownload(progress("libraries", "libraries"))).toBe(true);
    });

    it("ignores chat transfers and receipts", () => {
        for (const name of ["p2p-chat-message", "chat_attachment.png", "C:/Luxmc/chat/file.txt", "notes.chat", "comprovante.pdf", "receipt.pdf"]) {
            expect(isTrackableDownload(progress(name))).toBe(false);
            expect(isTrackableDownloadName(name)).toBe(false);
        }
        expect(isTrackableDownload(progress("avatar.png", "chat"))).toBe(false);
    });
});
