import { beforeEach, describe, expect, it, vi } from "vitest";

const mock = vi.hoisted(() => ({ invoke: vi.fn(), listen: vi.fn() }));
vi.mock("./client", () => ({ api: { invoke: mock.invoke }, listen: mock.listen }));

import {
	exclusionsForFrozenNames,
	expectedModpackVersionsFromScan,
	instancesUpdateApply,
	instancesUpdateScan,
	instancesWithUpdates,
	listenInstancesUpdateProgress,
	type InstancesUpdateScanReport
} from "./updateAll";

function report(): InstancesUpdateScanReport {
	return {
		totalInstances: 3,
		instancesWithUpdates: 2,
		applicableInstances: 2,
		modpackUpdates: 1,
		modUpdateItems: 2,
		instancesWithErrors: 1,
		instances: [
			{
				profileId: "pack",
				name: "Pack",
				icon: "",
				mcVersion: "1.21.1",
				loader: "fabric",
				kind: "modpack",
				hasUpdate: true,
				applicable: true,
				modpack: {
					hasUpdate: true,
					currentVersion: "1.0",
					currentVersionId: "v1",
					latestVersion: "2.0",
					changelog: null,
					source: "modrinth",
					projectId: "project",
					versionId: "v2"
				},
				diff: null,
				diffError: null,
				modUpdates: [],
				error: null
			},
			{
				profileId: "plain",
				name: "Plain",
				icon: "",
				mcVersion: "1.21.1",
				loader: "fabric",
				kind: "mods",
				hasUpdate: true,
				applicable: true,
				modpack: null,
				diff: null,
				diffError: null,
				modUpdates: [
					{
						projectId: "sodium",
						projectName: "Sodium",
						source: "modrinth",
						currentVersionId: "old",
						latestVersionId: "new",
						latestVersionNumber: "0.6",
						contentType: "mod",
						worldName: null,
						fileName: "sodium.jar"
					},
					{
						projectId: "iris",
						projectName: "Iris",
						source: "modrinth",
						currentVersionId: "old",
						latestVersionId: "new",
						latestVersionNumber: "1.8",
						contentType: "mod",
						worldName: null,
						fileName: "iris.jar.disabled"
					}
				],
				error: null
			},
			{
				profileId: "broken",
				name: "Broken",
				icon: "",
				mcVersion: "1.21.1",
				loader: "fabric",
				kind: "unknown",
				hasUpdate: false,
				applicable: false,
				modpack: null,
				diff: null,
				diffError: null,
				modUpdates: [],
				error: "offline"
			}
		]
	};
}

beforeEach(() => {
	mock.invoke.mockReset();
	mock.listen.mockReset();
});

describe("instances update scan and apply wrappers", () => {
	it("scans all instances with diff by default and can skip the diff", async () => {
		mock.invoke.mockResolvedValue(report());
		await instancesUpdateScan();
		expect(mock.invoke).toHaveBeenCalledWith("instances_update_scan", { includeDiff: true });
		await instancesUpdateScan(false);
		expect(mock.invoke).toHaveBeenLastCalledWith("instances_update_scan", { includeDiff: false });
	});

	it("applies all instances when no selection is given", async () => {
		mock.invoke.mockResolvedValue({ results: [] });
		await instancesUpdateApply();
		expect(mock.invoke).toHaveBeenCalledWith("instances_update_apply", {
			profileIds: null,
			exclusions: [],
			expectedModpackVersions: []
		});
	});

	it("applies only the selected instances with exclusions", async () => {
		mock.invoke.mockResolvedValue({ results: [] });
		await instancesUpdateApply(["plain"], {
			exclusions: [{ profileId: "plain", projectId: "sodium" }],
			expectedModpackVersions: [{ profileId: "pack", versionId: "v2" }]
		});
		expect(mock.invoke).toHaveBeenCalledWith("instances_update_apply", {
			profileIds: ["plain"],
			exclusions: [{ profileId: "plain", projectId: "sodium" }],
			expectedModpackVersions: [{ profileId: "pack", versionId: "v2" }]
		});
	});

	it("forwards progress events from the backend channel", async () => {
		const stop = vi.fn();
		mock.listen.mockResolvedValue(stop);
		const seen: string[] = [];
		const unlisten = await listenInstancesUpdateProgress((progress) => seen.push(progress.phase));
		expect(mock.listen).toHaveBeenCalledWith("instances-update-progress", expect.any(Function));
		const handler = mock.listen.mock.calls[0][1] as (event: { payload: { phase: string } }) => void;
		handler({ payload: { phase: "updating" } });
		expect(seen).toEqual(["updating"]);
		expect(unlisten).toBe(stop);
	});
});

describe("instances update helpers", () => {
	it("keeps only applicable instances for the apply action", () => {
		expect(instancesWithUpdates(report()).map((instance) => instance.profileId)).toEqual(["pack", "plain"]);
	});

	it("pins the scanned modpack version so apply cannot install an unreviewed one", () => {
		expect(expectedModpackVersionsFromScan(report())).toEqual([{ profileId: "pack", versionId: "v2" }]);
	});

	it("turns frozen file names into per-instance project exclusions", () => {
		expect(
			exclusionsForFrozenNames(report(), { plain: ["sodium.jar", "iris.jar", "missing.jar"], pack: ["sodium.jar"] })
		).toEqual([
			{ profileId: "plain", projectId: "sodium" },
			{ profileId: "plain", projectId: "iris" }
		]);
	});
});
