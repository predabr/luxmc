export interface DropPoint {
	x: number;
	y: number;
}

export interface DropRect {
	left: number;
	top: number;
	right: number;
	bottom: number;
}

export function cssDropPosition(position: DropPoint, isWindows: boolean, devicePixelRatio: number): DropPoint {
	if (!isWindows || !Number.isFinite(devicePixelRatio) || devicePixelRatio <= 0) return { x: position.x, y: position.y };
	return { x: position.x / devicePixelRatio, y: position.y / devicePixelRatio };
}

export function isPointInRect(point: DropPoint, rect: DropRect): boolean {
	return point.x >= rect.left && point.x <= rect.right && point.y >= rect.top && point.y <= rect.bottom;
}

export function jarDropPaths(paths: string[]): string[] {
	return paths.map((path) => path.trim()).filter((path) => path.toLowerCase().endsWith(".jar"));
}

export function dropSignature(names: string[]): string {
	return names
		.map((name) => name.split(/[\\/]/).pop()?.trim().toLowerCase() ?? "")
		.filter(Boolean)
		.sort()
		.join("\n");
}

export function isDuplicateDrop(previous: { signature: string; at: number } | null, signature: string, now: number): boolean {
	return previous !== null && signature.length > 0 && previous.signature === signature && now - previous.at < 2000;
}
