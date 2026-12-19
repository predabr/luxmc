import { api } from "./client";

export interface WorldBackupEntry {
	fileName: string;
	filePath: string;
	sizeBytes: number;
	createdAt: string;
	worldName: string;
}

export async function instanceBackupWorld(
	profileId: string,
	worldFolder: string
): Promise<WorldBackupEntry> {
	return api.invoke<WorldBackupEntry>("instance_backup_world", {
		profileId,
		worldFolder
	});
}

export async function instanceListWorldBackups(
	profileId: string
): Promise<WorldBackupEntry[]> {
	return api.invoke<WorldBackupEntry[]>("instance_list_world_backups", {
		profileId
	});
}

export interface WorldBackupSettings {
	enabled: boolean;
	retentionCount: number;
}

export interface WorldRestoreResult {
	worldName: string;
	restoredFileName: string;
	safetyBackup: WorldBackupEntry | null;
}

export async function worldBackupSettingsGet(): Promise<WorldBackupSettings> {
	return api.invoke<WorldBackupSettings>("world_backup_settings_get");
}

export async function worldBackupSettingsSet(
	enabled: boolean,
	retentionCount: number
): Promise<WorldBackupSettings> {
	return api.invoke<WorldBackupSettings>("world_backup_settings_set", {
		enabled,
		retentionCount
	});
}

export async function instanceBackupAllWorlds(
	profileId: string
): Promise<WorldBackupEntry[]> {
	return api.invoke<WorldBackupEntry[]>("instance_backup_all_worlds", {
		profileId
	});
}

export async function instanceRestoreWorldBackup(
	profileId: string,
	fileName: string
): Promise<WorldRestoreResult> {
	return api.invoke<WorldRestoreResult>("world_restore", {
		profileId,
		fileName
	});
}

export async function instanceDeleteWorldBackup(
	profileId: string,
	fileName: string
): Promise<void> {
	return api.invoke<void>("world_backup_delete", {
		profileId,
		fileName
	});
}
