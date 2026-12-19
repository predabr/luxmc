import { describe, expect, it } from "vitest";
import type { ChangelogEntry } from "$lib/api/types";
import {
	WHATS_NEW_STORAGE_KEY,
	decideWhatsNew,
	markWhatsNewSeen,
	normalizeWhatsNewVersion,
	readLastSeenWhatsNewVersion,
	selectRecentWhatsNewEntries,
	selectWhatsNewEntries,
	type WhatsNewStorage
} from "./whatsNew";

function entry(version: string, overrides: Partial<ChangelogEntry> = {}): ChangelogEntry {
	return { version, date: "", title: `Luxmc ${version}`, highlights: [`Novidade da ${version}`], ...overrides };
}

const entries = [entry("4.2.4"), entry("4.2.3"), entry("4.2.0"), entry("4.1.0"), entry("4.0.0"), entry("3.9.5")];

function memoryStorage(initial: Record<string, string> = {}): WhatsNewStorage & { data: Map<string, string> } {
	const data = new Map(Object.entries(initial));
	return {
		data,
		getItem: (key) => data.get(key) ?? null,
		setItem: (key, value) => void data.set(key, value)
	};
}

describe("whats new decision", () => {
	it("shows only the current version on first sight, without dumping the whole history", () => {
		const decision = decideWhatsNew({ currentVersion: "4.2.4", lastSeenVersion: null, entries });
		expect(decision.action).toBe("show");
		if (decision.action === "show") {
			expect(decision.entries.map((item) => item.version)).toEqual(["4.2.4"]);
			expect(decision.omittedCount).toBe(0);
		}
	});

	it("shows every version newer than the last seen one, newest first", () => {
		const decision = decideWhatsNew({ currentVersion: "4.2.4", lastSeenVersion: "4.1.0", entries });
		expect(decision.action).toBe("show");
		if (decision.action === "show") {
			expect(decision.entries.map((item) => item.version)).toEqual(["4.2.4", "4.2.3", "4.2.0"]);
		}
	});

	it("caps a long jump and reports how many versions were omitted", () => {
		const decision = decideWhatsNew({ currentVersion: "4.2.4", lastSeenVersion: "3.9.0", entries, maxEntries: 2 });
		expect(decision.action).toBe("show");
		if (decision.action === "show") {
			expect(decision.entries.map((item) => item.version)).toEqual(["4.2.4", "4.2.3"]);
			expect(decision.omittedCount).toBe(4);
		}
	});

	it("does not repeat for a version already seen", () => {
		expect(decideWhatsNew({ currentVersion: "4.2.4", lastSeenVersion: "4.2.4", entries })).toEqual({
			action: "skip",
			reason: "already-seen"
		});
		expect(decideWhatsNew({ currentVersion: "v4.2.4", lastSeenVersion: "4.2.4", entries })).toEqual({
			action: "skip",
			reason: "already-seen"
		});
	});

	it("stays quiet on downgrade so re-upgrading does not reshow", () => {
		expect(decideWhatsNew({ currentVersion: "4.2.0", lastSeenVersion: "4.2.4", entries })).toEqual({
			action: "skip",
			reason: "downgrade"
		});
	});

	it("skips honestly when the backend has no entry for the current version yet", () => {
		expect(decideWhatsNew({ currentVersion: "4.3.0", lastSeenVersion: "4.2.4", entries })).toEqual({
			action: "skip",
			reason: "no-entry"
		});
		expect(decideWhatsNew({ currentVersion: "4.2.4", lastSeenVersion: null, entries: [] })).toEqual({
			action: "skip",
			reason: "no-entry"
		});
	});

	it("still shows skipped versions when the current one has no entry of its own", () => {
		const decision = decideWhatsNew({ currentVersion: "4.3.0", lastSeenVersion: "4.2.0", entries });
		expect(decision.action).toBe("show");
		if (decision.action === "show") {
			expect(decision.entries.map((item) => item.version)).toEqual(["4.2.4", "4.2.3"]);
		}
	});

	it("rejects an invalid current version and treats a corrupt stored value as first sight", () => {
		expect(decideWhatsNew({ currentVersion: "dev", lastSeenVersion: null, entries })).toEqual({
			action: "skip",
			reason: "invalid-version"
		});
		const decision = decideWhatsNew({ currentVersion: "4.2.4", lastSeenVersion: "lixo", entries });
		expect(decision.action).toBe("show");
	});
});

describe("whats new entry selection", () => {
	it("ignores entries newer than the installed version, duplicates and empty entries", () => {
		const selected = selectWhatsNewEntries(
			[
				entry("9.9.9"),
				entry("4.2.4"),
				entry("4.2.4", { title: "Duplicada" }),
				entry("4.2.3", { title: "  ", highlights: [" ", ""] }),
				entry("4.2.0", { highlights: ["  Destaque com espaços  "] })
			],
			"4.1.0",
			"4.2.4"
		);
		expect(selected.entries.map((item) => item.version)).toEqual(["4.2.4", "4.2.0"]);
		expect(selected.entries[1].highlights).toEqual(["Destaque com espaços"]);
	});

	it("orders prerelease and revision versions below their release", () => {
		const selected = selectWhatsNewEntries(
			[entry("3.6.0"), entry("3.6.1-revision.4"), entry("3.7.0-beta")],
			"3.5.0",
			"3.7.0-beta"
		);
		expect(selected.entries.map((item) => item.version)).toEqual(["3.7.0-beta", "3.6.1-revision.4", "3.6.0"]);
	});

	it("lists the most recent versions up to the installed one for manual reopening", () => {
		expect(selectRecentWhatsNewEntries(entries, "4.2.4", 3).map((item) => item.version)).toEqual([
			"4.2.4",
			"4.2.3",
			"4.2.0"
		]);
		expect(selectRecentWhatsNewEntries(entries, "4.1.0").map((item) => item.version)).toEqual([
			"4.1.0",
			"4.0.0",
			"3.9.5"
		]);
		expect(selectRecentWhatsNewEntries(entries, "dev")).toEqual([]);
	});
});

describe("whats new persistence", () => {
	it("round-trips the last seen version through local storage", () => {
		const storage = memoryStorage();
		expect(readLastSeenWhatsNewVersion(storage)).toBeNull();
		expect(markWhatsNewSeen("v4.2.4", storage)).toBe(true);
		expect(storage.data.get(WHATS_NEW_STORAGE_KEY)).toBe("4.2.4");
		expect(readLastSeenWhatsNewVersion(storage)).toBe("4.2.4");
	});

	it("never throws when storage is unavailable or corrupt", () => {
		const broken: WhatsNewStorage = {
			getItem: () => {
				throw new Error("blocked");
			},
			setItem: () => {
				throw new Error("blocked");
			}
		};
		expect(readLastSeenWhatsNewVersion(broken)).toBeNull();
		expect(markWhatsNewSeen("4.2.4", broken)).toBe(false);
		expect(markWhatsNewSeen("dev", memoryStorage())).toBe(false);
		expect(readLastSeenWhatsNewVersion(null)).toBeNull();
		expect(readLastSeenWhatsNewVersion(memoryStorage({ [WHATS_NEW_STORAGE_KEY]: "lixo" }))).toBeNull();
	});

	it("normalizes version strings", () => {
		expect(normalizeWhatsNewVersion(" v4.2.4 ")).toBe("4.2.4");
		expect(normalizeWhatsNewVersion("4.2.4+build.7")).toBe("4.2.4");
		expect(normalizeWhatsNewVersion("4.2")).toBeNull();
		expect(normalizeWhatsNewVersion(null)).toBeNull();
		expect(normalizeWhatsNewVersion(undefined)).toBeNull();
	});
});
