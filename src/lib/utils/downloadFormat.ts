export function formatSpeed(bytesPerSecond: number): string {
	if (!Number.isFinite(bytesPerSecond) || bytesPerSecond <= 0) return "0 KB/s";
	if (bytesPerSecond >= 1024 * 1024) return `${(bytesPerSecond / (1024 * 1024)).toFixed(1)} MB/s`;
	return `${Math.round(bytesPerSecond / 1024)} KB/s`;
}

export function formatBytes(bytes: number): string {
	if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
	const units = ["B", "KB", "MB", "GB", "TB"];
	const index = Math.min(units.length - 1, Math.floor(Math.log(bytes) / Math.log(1024)));
	const value = bytes / Math.pow(1024, index);
	return `${value >= 100 || index === 0 ? Math.round(value) : value.toFixed(1)} ${units[index]}`;
}

export function formatEta(remainingBytes: number, bytesPerSecond: number): string {
	if (!Number.isFinite(remainingBytes) || remainingBytes <= 0) return "0s";
	if (!Number.isFinite(bytesPerSecond) || bytesPerSecond <= 0) return "—";
	const seconds = Math.round(remainingBytes / bytesPerSecond);
	if (seconds <= 0) return "0s";
	if (seconds > 3600) return ">1h";
	const minutes = Math.floor(seconds / 60);
	const rest = seconds % 60;
	return minutes > 0 ? `${minutes}m ${String(rest).padStart(2, "0")}s` : `${rest}s`;
}
