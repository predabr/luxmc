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

export async function instanceRestoreWorldBackup(
	profileId: string,
	fileName: string
): Promise<void> {
	return api.invoke<void>("world_restore", {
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
