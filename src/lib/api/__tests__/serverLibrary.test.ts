import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { PublicServer } from "../catalogServers";
import {
	serverLibraryClear,
	serverLibraryClearHistory,
	serverLibraryList,
	serverLibraryRecordPlay,
	serverLibraryRemove,
	serverLibrarySetFavorite
} from "../serverLibrary";

function server(patch: Partial<PublicServer> = {}): PublicServer {
	return {
		projectId: "server-1",
		slug: "alpha",
		name: "Alpha",
		summary: "Survival",
		author: null,
		iconUrl: "https://example.com/icon.png",
		categories: ["survival"],
		displayCategories: ["survival"],
		downloads: 10,
		follows: 2,
		gameVersions: ["1.21"],
		address: "play.alpha.example",
		region: null,
		country: null,
		languages: [],
		contentKind: "vanilla",
		modpackProjectId: null,
		modpackVersionId: null,
		modpackName: null,
		recommendedGameVersion: "1.21",
		playersOnline: null,
		playersMax: null,
		latencyMs: null,
		verifiedPlays2w: null,
		pingAt: null,
		...patch
	};
}

beforeEach(() => {
	localStorage.clear();
	vi.useFakeTimers();
	vi.setSystemTime(new Date("2026-12-19T12:00:00.000Z"));
});

afterEach(() => {
	vi.useRealTimers();
});

describe("serverLibrary", () => {
	it("starts empty and persists a favorite with the full entry contract", async () => {
		expect(await serverLibraryList()).toEqual([]);
		const entry = await serverLibrarySetFavorite(server(), true);
		expect(entry).toMatchObject({
			projectId: "server-1",
			slug: "alpha",
			name: "Alpha",
			iconUrl: "https://example.com/icon.png",
			address: "play.alpha.example",
			categories: ["survival"],
			gameVersions: ["1.21"],
			contentKind: "vanilla",
			modpackProjectId: null,
			favorite: true,
			lastPlayedAt: null,
			playCount: 0,
			lastInstanceId: null,
			addedAt: "2026-12-19T12:00:00.000Z"
		});
		expect(await serverLibraryList()).toEqual([entry]);
	});

	it("records plays, increments the count and remembers the last instance", async () => {
		await serverLibrarySetFavorite(server(), true);
		vi.setSystemTime(new Date("2026-12-19T13:00:00.000Z"));
		const first = await serverLibraryRecordPlay(server(), "instance-a");
		expect(first).toMatchObject({
			favorite: true,
			lastPlayedAt: "2026-12-19T13:00:00.000Z",
			playCount: 1,
			lastInstanceId: "instance-a",
			addedAt: "2026-12-19T12:00:00.000Z"
		});
		vi.setSystemTime(new Date("2026-12-19T14:00:00.000Z"));
		const second = await serverLibraryRecordPlay(server({ name: "Alpha Renamed" }), null);
		expect(second).toMatchObject({
			name: "Alpha Renamed",
			lastPlayedAt: "2026-12-19T14:00:00.000Z",
			playCount: 2,
			lastInstanceId: "instance-a"
		});
		expect(await serverLibraryList()).toHaveLength(1);
	});

	it("deduplicates by projectId and by normalized address, merging play data", async () => {
		await serverLibraryRecordPlay(server(), "instance-a");
		const byAddress = await serverLibrarySetFavorite(
			server({ projectId: "server-2", address: "PLAY.ALPHA.EXAMPLE:25565" }),
			true
		);
		expect(byAddress).toMatchObject({ projectId: "server-2", favorite: true, playCount: 1, lastInstanceId: "instance-a" });
		const byProject = await serverLibraryRecordPlay(
			server({ projectId: "server-2", address: "new.alpha.example" }),
			"instance-b"
		);
		expect(byProject).toMatchObject({ address: "new.alpha.example", favorite: true, playCount: 2, lastInstanceId: "instance-b" });
		expect(await serverLibraryList()).toHaveLength(1);
	});

	it("keeps history when unfavoriting a played server and drops an unplayed one", async () => {
		await serverLibraryRecordPlay(server(), "instance-a");
		await serverLibrarySetFavorite(server(), true);
		const unfavorited = await serverLibrarySetFavorite(server(), false);
		expect(unfavorited.favorite).toBe(false);
		expect(await serverLibraryList()).toHaveLength(1);

		await serverLibrarySetFavorite(server({ projectId: "server-2", address: "beta.example" }), true);
		await serverLibrarySetFavorite(server({ projectId: "server-2", address: "beta.example" }), false);
		const entries = await serverLibraryList();
		expect(entries.map((entry) => entry.projectId)).toEqual(["server-1"]);
	});

	it("caps non-favorite history at 100 while keeping older favorites", async () => {
		await serverLibrarySetFavorite(server({ projectId: "favorite", address: "favorite.example" }), true);
		for (let index = 0; index < 105; index += 1) {
			vi.setSystemTime(new Date(Date.UTC(2026, 11, 19, 12, 0, index)));
			await serverLibraryRecordPlay(
				server({ projectId: `history-${index}`, address: `history-${index}.example` }),
				null
			);
		}
		const entries = await serverLibraryList();
		expect(entries.filter((entry) => !entry.favorite)).toHaveLength(100);
		expect(entries.some((entry) => entry.projectId === "favorite")).toBe(true);
		expect(entries.some((entry) => entry.projectId === "history-0")).toBe(false);
		expect(entries.some((entry) => entry.projectId === "history-104")).toBe(true);
	});

	it("sanitizes corrupt storage and merges stored duplicates", async () => {
		localStorage.setItem("luxmc_server_library_v1", "{not json");
		expect(await serverLibraryList()).toEqual([]);

		localStorage.setItem("luxmc_server_library_v1", JSON.stringify({
			version: 1,
			entries: [
				{ projectId: "a", address: "play.example", name: "A", favorite: true, playCount: 2, lastPlayedAt: "2026-12-18T10:00:00.000Z", categories: ["pvp", 3, "pvp"], addedAt: "2026-12-17T10:00:00.000Z" },
				{ projectId: "b", address: "PLAY.example:25565", name: "B", favorite: false, playCount: 3, lastPlayedAt: "2026-12-19T10:00:00.000Z", lastInstanceId: "instance-b", addedAt: "2026-12-16T10:00:00.000Z" },
				{ projectId: "", address: "broken.example" },
				"garbage"
			]
		}));
		const entries = await serverLibraryList();
		expect(entries).toHaveLength(1);
		expect(entries[0]).toMatchObject({
			projectId: "b",
			favorite: true,
			playCount: 5,
			lastPlayedAt: "2026-12-19T10:00:00.000Z",
			lastInstanceId: "instance-b",
			addedAt: "2026-12-16T10:00:00.000Z"
		});
	});

	it("removes by projectId or address, clears history keeping favorites, and clears all", async () => {
		await serverLibraryRecordPlay(server(), "instance-a");
		await serverLibrarySetFavorite(server({ projectId: "server-2", address: "beta.example" }), true);
		await serverLibraryRecordPlay(server({ projectId: "server-2", address: "beta.example" }), "instance-b");

		await serverLibraryClearHistory();
		let entries = await serverLibraryList();
		expect(entries).toHaveLength(1);
		expect(entries[0]).toMatchObject({
			projectId: "server-2",
			favorite: true,
			lastPlayedAt: null,
			playCount: 0,
			lastInstanceId: null
		});

		expect(await serverLibraryRemove("BETA.example:25565")).toBe(true);
		expect(await serverLibraryRemove("missing")).toBe(false);
		expect(await serverLibraryList()).toEqual([]);

		await serverLibrarySetFavorite(server(), true);
		await serverLibraryClear();
		entries = await serverLibraryList();
		expect(entries).toEqual([]);
		expect(localStorage.getItem("luxmc_server_library_v1")).toBeNull();
	});

	it("rejects a server without projectId or address", async () => {
		await expect(serverLibrarySetFavorite(server({ projectId: " " }), true)).rejects.toThrow();
		await expect(serverLibraryRecordPlay(server({ address: "" }), null)).rejects.toThrow();
		expect(await serverLibraryList()).toEqual([]);
	});
});
