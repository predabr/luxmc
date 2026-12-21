import { describe, expect, it } from "vitest";
import type { PublicServer } from "$lib/api/catalogServers";
import {
	compatibleInstances,
	obviousInstance,
	needsMicrosoftAccountNotice,
	rankInstances,
	type ServerInstanceCandidate,
	type ServerPlayContext
} from "../serverPlayChoice";

function server(patch: Partial<PublicServer> = {}): PublicServer {
	return {
		projectId: "srv-1",
		slug: "srv",
		name: "Srv",
		summary: "",
		author: null,
		iconUrl: null,
		categories: [],
		displayCategories: [],
		downloads: 0,
		follows: 0,
		gameVersions: ["1.21.1", "1.20.1"],
		address: "play.example.com",
		region: null,
		country: null,
		languages: [],
		contentKind: "vanilla",
		modpackProjectId: null,
		modpackVersionId: null,
		modpackName: null,
		recommendedGameVersion: "1.21.1",
		playersOnline: null,
		playersMax: null,
		latencyMs: null,
		verifiedPlays2w: null,
		pingAt: null,
		...patch
	};
}

const profiles: ServerInstanceCandidate[] = [
	{ id: "a", name: "A", mcVersion: "1.21.1", loader: "fabric" },
	{ id: "b", name: "B", mcVersion: "1.20.1", loader: "vanilla" },
	{ id: "c", name: "C", mcVersion: "1.21.1", loader: "forge" },
	{ id: "d", name: "D", mcVersion: "1.19.2", loader: "vanilla" }
];

function context(patch: Partial<ServerPlayContext> = {}): ServerPlayContext {
	return { activeId: null, lastInstanceId: null, modpackProjectByProfile: new Map(), ...patch };
}

describe("compatibleInstances", () => {
	it("filters vanilla servers by game version", () => {
		expect(compatibleInstances(server(), profiles, context()).map((profile) => profile.id)).toEqual(["a", "b", "c"]);
	});

	it("matches modpack servers only to profiles with that modpack installed", () => {
		const modpack = server({ contentKind: "modpack", modpackProjectId: "pack-1" });
		const ctx = context({ modpackProjectByProfile: new Map([["a", "pack-1"], ["c", "other"]]) });
		expect(compatibleInstances(modpack, profiles, ctx).map((profile) => profile.id)).toEqual(["a"]);
	});
});

describe("obviousInstance", () => {
	it("picks the only compatible instance", () => {
		expect(obviousInstance(server(), [profiles[0]], context())?.id).toBe("a");
	});

	it("prefers the instance used last time on this server", () => {
		const candidates = compatibleInstances(server(), profiles, context());
		expect(obviousInstance(server(), candidates, context({ activeId: "a", lastInstanceId: "b" }))?.id).toBe("b");
	});

	it("picks the active instance when it matches the recommended version", () => {
		const candidates = compatibleInstances(server(), profiles, context());
		expect(obviousInstance(server(), candidates, context({ activeId: "c" }))?.id).toBe("c");
	});

	it("asks when the active instance conflicts with the recommended version", () => {
		const candidates = compatibleInstances(server(), profiles, context());
		expect(obviousInstance(server(), candidates, context({ activeId: "b" }))).toBeNull();
	});

	it("asks when several instances match the recommended version and none is active", () => {
		const candidates = compatibleInstances(server(), profiles, context());
		expect(obviousInstance(server(), candidates, context())).toBeNull();
	});

	it("picks a unique recommended instance when the active one is incompatible", () => {
		const fabricServer = server({ categories: ["fabric"] });
		const candidates = compatibleInstances(fabricServer, profiles, context());
		expect(obviousInstance(fabricServer, candidates, context({ activeId: "d" }))?.id).toBe("a");
	});

	it("returns null with no candidates", () => {
		expect(obviousInstance(server(), [], context())).toBeNull();
	});
});

describe("rankInstances", () => {
	it("orders last used, then active, then recommended", () => {
		const candidates = compatibleInstances(server(), profiles, context());
		const ranked = rankInstances(server(), candidates, context({ activeId: "b", lastInstanceId: "c" }));
		expect(ranked.map((profile) => profile.id)).toEqual(["c", "b", "a"]);
	});
});

describe("needsMicrosoftAccountNotice", () => {
	const offline = { id: "offline_1", minecraftToken: "" };
	const microsoft = { id: "ms-1", minecraftToken: "x".repeat(120) };
	it("warns offline account on a regular public server", () => {
		expect(needsMicrosoftAccountNotice(server(), offline)).toBe(true);
		expect(needsMicrosoftAccountNotice(server(), null)).toBe(true);
	});
	it("does not warn Microsoft account", () => {
		expect(needsMicrosoftAccountNotice(server(), microsoft)).toBe(false);
	});
	it("does not warn on offline-mode or LAN servers", () => {
		expect(needsMicrosoftAccountNotice(server({ categories: ["offline-mode"] }), offline)).toBe(false);
		expect(needsMicrosoftAccountNotice(server({ address: "192.168.0.10:25565" }), offline)).toBe(false);
		expect(needsMicrosoftAccountNotice(server({ address: "localhost" }), offline)).toBe(false);
	});
});
