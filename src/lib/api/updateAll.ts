import { api, listen, type UnlistenFn } from "./client";
import type { ModpackUpdateInfo } from "./types";

export type InstanceUpdateKind = "modpack" | "mods" | "unknown";
export type InstanceUpdateApplyStatus = "updated" | "partial" | "failed" | "skipped";
export type InstanceUpdateBackupKind = "modpackAtomic" | "modsSnapshot" | "none";
export type InstancesUpdatePhase =
	| "checking"
	| "backup"
	| "updating"
	| "updated"
	| "partial"
	| "failed"
	| "skipped";

export interface InstanceDiffSummary {
	addedCount: number;
	added: string[];
	removedCount: number;
	removed: string[];
	updatedCount: number;
	updated: string[];
	configurationCount: number;
	configuration: string[];
	risks: string[];
	dependencies: string[];
	targetMinecraft: string | null;
	targetLoader: string | null;
	worlds: number;
}

export interface InstanceModUpdate {
	projectId: string;
	projectName: string;
	source: string;
	currentVersionId: string;
	latestVersionId: string;
	latestVersionNumber: string;
	contentType: string;
	worldName: string | null;
	fileName: string | null;
}

export interface InstanceUpdateScan {
	profileId: string;
	name: string;
	icon: string;
	mcVersion: string;
	loader: string;
	kind: InstanceUpdateKind;
	hasUpdate: boolean;
	applicable: boolean;
	modpack: ModpackUpdateInfo | null;
	diff: InstanceDiffSummary | null;
	diffError: string | null;
	modUpdates: InstanceModUpdate[];
	error: string | null;
}

export interface InstancesUpdateScanReport {
	instances: InstanceUpdateScan[];
	totalInstances: number;
	instancesWithUpdates: number;
	applicableInstances: number;
	modpackUpdates: number;
	modUpdateItems: number;
	instancesWithErrors: number;
}

export interface InstanceUpdateExclusion {
	profileId: string;
	projectId: string;
}

export interface InstanceExpectedModpackVersion {
	profileId: string;
	versionId: string;
}

export interface InstancesUpdateApplyOptions {
	exclusions?: InstanceUpdateExclusion[];
	expectedModpackVersions?: InstanceExpectedModpackVersion[];
}

export interface InstanceUpdateFailure {
	projectId: string | null;
	name: string;
	error: string;
}

export interface InstanceUpdateApplyResult {
	profileId: string;
	name: string;
	kind: InstanceUpdateKind;
	status: InstanceUpdateApplyStatus;
	updatedCount: number;
	failedCount: number;
	skippedCount: number;
	failures: InstanceUpdateFailure[];
	backupKind: InstanceUpdateBackupKind;
	backupCreated: boolean | null;
	backupModCount: number | null;
	backupCoversAll: boolean;
	error: string | null;
}

export interface InstancesUpdateApplyReport {
	results: InstanceUpdateApplyResult[];
	totalInstances: number;
	updatedInstances: number;
	partialInstances: number;
	failedInstances: number;
	skippedInstances: number;
	updatedItems: number;
	failedItems: number;
}

export interface InstancesUpdateProgress {
	profileId: string;
	name: string;
	index: number;
	total: number;
	phase: InstancesUpdatePhase;
	current: number;
	itemTotal: number;
	itemName: string | null;
	percent: number;
}

export async function instancesUpdateScan(includeDiff = true): Promise<InstancesUpdateScanReport> {
	return api.invoke<InstancesUpdateScanReport>("instances_update_scan", { includeDiff });
}

export async function instancesUpdateApply(
	profileIds?: string[] | null,
	options: InstancesUpdateApplyOptions = {}
): Promise<InstancesUpdateApplyReport> {
	return api.invoke<InstancesUpdateApplyReport>("instances_update_apply", {
		profileIds: profileIds ?? null,
		exclusions: options.exclusions ?? [],
		expectedModpackVersions: options.expectedModpackVersions ?? []
	});
}

export async function listenInstancesUpdateProgress(
	callback: (progress: InstancesUpdateProgress) => void
): Promise<UnlistenFn> {
	return listen<InstancesUpdateProgress>("instances-update-progress", (event) => {
		callback(event.payload);
	});
}

export function instancesWithUpdates(report: InstancesUpdateScanReport): InstanceUpdateScan[] {
	return report.instances.filter((instance) => instance.applicable);
}

export function exclusionsForFrozenNames(
	report: InstancesUpdateScanReport,
	frozenNamesByProfile: Record<string, readonly string[]>
): InstanceUpdateExclusion[] {
	const exclusions: InstanceUpdateExclusion[] = [];
	for (const instance of report.instances) {
		const frozen = new Set(frozenNamesByProfile[instance.profileId] ?? []);
		if (frozen.size === 0) continue;
		for (const update of instance.modUpdates) {
			const fileName = update.fileName?.replace(/\.disabled$/, "");
			if (fileName && frozen.has(fileName)) {
				exclusions.push({ profileId: instance.profileId, projectId: update.projectId });
			}
		}
	}
	return exclusions;
}

export function expectedModpackVersionsFromScan(
	report: InstancesUpdateScanReport
): InstanceExpectedModpackVersion[] {
	return report.instances.flatMap((instance) =>
		instance.applicable && instance.kind === "modpack" && instance.modpack?.versionId
			? [{ profileId: instance.profileId, versionId: instance.modpack.versionId }]
			: []
	);
}
