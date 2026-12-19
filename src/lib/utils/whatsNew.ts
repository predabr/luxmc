import type { ChangelogEntry } from "$lib/api/types";
import { isNewerVersion } from "./updateVersion";

export const WHATS_NEW_STORAGE_KEY = "luxmc_whats_new_last_seen_version";
export const WHATS_NEW_OPEN_EVENT = "luxmc:whats-new-open";
export const WHATS_NEW_MAX_ENTRIES = 4;

export interface WhatsNewStorage {
	getItem(key: string): string | null;
	setItem(key: string, value: string): void;
}

export type WhatsNewDecision =
	| { action: "show"; entries: ChangelogEntry[]; omittedCount: number }
	| { action: "skip"; reason: "already-seen" | "downgrade" | "no-entry" | "invalid-version" };

const VERSION_PATTERN = /^v?\d+\.\d+\.\d+(?:-[\da-zA-Z.-]+)?(?:\+[\da-zA-Z.-]+)?$/;

export function normalizeWhatsNewVersion(value: string | null | undefined): string | null {
	if (!value) return null;
	const normalized = value.trim().replace(/^v/, "").split("+")[0];
	return VERSION_PATTERN.test(normalized) ? normalized : null;
}

export function compareWhatsNewVersions(a: string, b: string): number {
	if (isNewerVersion(a, b)) return -1;
	if (isNewerVersion(b, a)) return 1;
	return 0;
}

function cleanEntry(entry: ChangelogEntry): ChangelogEntry | null {
	const version = normalizeWhatsNewVersion(entry.version);
	if (!version) return null;
	const title = entry.title?.trim() ?? "";
	const highlights = (entry.highlights ?? []).map((highlight) => highlight.trim()).filter(Boolean);
	if (!title && highlights.length === 0) return null;
	return { version, date: entry.date?.trim() ?? "", title, highlights };
}

export function selectWhatsNewEntries(
	entries: ChangelogEntry[],
	lastSeenVersion: string | null,
	currentVersion: string,
	maxEntries: number = WHATS_NEW_MAX_ENTRIES
): { entries: ChangelogEntry[]; omittedCount: number } {
	const current = normalizeWhatsNewVersion(currentVersion);
	if (!current) return { entries: [], omittedCount: 0 };
	const lastSeen = normalizeWhatsNewVersion(lastSeenVersion);
	const seenVersions = new Set<string>();
	const relevant: ChangelogEntry[] = [];
	for (const raw of entries ?? []) {
		const entry = cleanEntry(raw);
		if (!entry || seenVersions.has(entry.version)) continue;
		if (isNewerVersion(current, entry.version)) continue;
		if (lastSeen && !isNewerVersion(lastSeen, entry.version)) continue;
		if (!lastSeen && entry.version !== current) continue;
		seenVersions.add(entry.version);
		relevant.push(entry);
	}
	relevant.sort((a, b) => compareWhatsNewVersions(b.version, a.version));
	const limit = Math.max(1, Math.floor(maxEntries) || 1);
	return { entries: relevant.slice(0, limit), omittedCount: Math.max(0, relevant.length - limit) };
}

export function selectRecentWhatsNewEntries(
	entries: ChangelogEntry[],
	currentVersion: string,
	maxEntries: number = WHATS_NEW_MAX_ENTRIES
): ChangelogEntry[] {
	return selectWhatsNewEntries(entries, "0.0.0", currentVersion, maxEntries).entries;
}

export function decideWhatsNew(input: {
	currentVersion: string;
	lastSeenVersion: string | null;
	entries: ChangelogEntry[];
	maxEntries?: number;
}): WhatsNewDecision {
	const current = normalizeWhatsNewVersion(input.currentVersion);
	if (!current) return { action: "skip", reason: "invalid-version" };
	const lastSeen = normalizeWhatsNewVersion(input.lastSeenVersion);
	if (lastSeen === current) return { action: "skip", reason: "already-seen" };
	if (lastSeen && isNewerVersion(current, lastSeen)) return { action: "skip", reason: "downgrade" };
	const selected = selectWhatsNewEntries(input.entries, lastSeen, current, input.maxEntries);
	if (selected.entries.length === 0) return { action: "skip", reason: "no-entry" };
	return { action: "show", entries: selected.entries, omittedCount: selected.omittedCount };
}

function defaultStorage(): WhatsNewStorage | null {
	try {
		return typeof localStorage === "undefined" ? null : localStorage;
	} catch {
		return null;
	}
}

export function readLastSeenWhatsNewVersion(storage: WhatsNewStorage | null = defaultStorage()): string | null {
	if (!storage) return null;
	try {
		return normalizeWhatsNewVersion(storage.getItem(WHATS_NEW_STORAGE_KEY));
	} catch {
		return null;
	}
}

export function markWhatsNewSeen(version: string, storage: WhatsNewStorage | null = defaultStorage()): boolean {
	const normalized = normalizeWhatsNewVersion(version);
	if (!normalized || !storage) return false;
	try {
		storage.setItem(WHATS_NEW_STORAGE_KEY, normalized);
		return true;
	} catch {
		return false;
	}
}

export function openWhatsNew(): void {
	if (typeof window === "undefined") return;
	window.dispatchEvent(new CustomEvent(WHATS_NEW_OPEN_EVENT));
}
