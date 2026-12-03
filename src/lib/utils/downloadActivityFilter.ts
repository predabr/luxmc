import type { DownloadProgress } from "$lib/api/types";

const CHAT_MARKERS = [
    "chat-message",
    "chat_message",
    "chat-attachment",
    "chat_attachment",
    "p2p-chat",
    "/chat/",
    "\\chat\\",
    "comprovante.",
    "receipt.",
];

const NON_DOWNLOAD_PHASES = new Set(["chat", "p2p", "receipt", "comprovante"]);

function normalize(value: string): string {
    return value.toLowerCase().replace(/\\/g, "/");
}

export function isTrackableDownloadName(name: string): boolean {
    const normalized = normalize(name);
    if (!normalized) return true;
    if (CHAT_MARKERS.some(marker => normalized.includes(normalize(marker)))) return false;
    return !normalized.endsWith(".chat");
}

export function isTrackableDownload(progress: DownloadProgress): boolean {
    if (NON_DOWNLOAD_PHASES.has(normalize(progress.phase))) return false;
    return isTrackableDownloadName(progress.currentFile || "");
}
