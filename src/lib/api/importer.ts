import { open } from '@tauri-apps/plugin-dialog';
import { api } from './client';

export interface ExternalInstance {
    launcher: string;
    name: string;
    path: string;
    mcVersion: string;
    loader: string;
    modCount: number;
    hasSaves: boolean;
    icon?: string | null;
    ramMb?: number | null;
}

export type DropClassification =
    | { kind: 'empty' }
    | { kind: 'single'; path: string }
    | { kind: 'multiple'; count: number };

export function classifyDropPaths(paths: string[]): DropClassification {
    const cleaned = paths.map((path) => path.trim()).filter(Boolean);
    if (cleaned.length === 0) return { kind: 'empty' };
    if (cleaned.length > 1) return { kind: 'multiple', count: cleaned.length };
    return { kind: 'single', path: cleaned[0] };
}

export function isDropImportRoute(pathname: string): boolean {
    return pathname === '/' || pathname === '/instances' || pathname === '/instances/';
}

export function uniqueInstanceName(name: string, existingNames: string[]): string {
    const base = name.trim() || 'Instância importada';
    const taken = new Set(existingNames.map((existing) => existing.trim().toLowerCase()));
    if (!taken.has(base.toLowerCase())) return base;
    for (let suffix = 2; ; suffix += 1) {
        const candidate = `${base} (${suffix})`;
        if (!taken.has(candidate.toLowerCase())) return candidate;
    }
}

export function importErrorMessage(cause: unknown): string {
    const raw = cause instanceof Error ? cause.message : String(cause ?? '');
    return raw.replace(/^(invalid input|invalid state|not found|internal|io error):\s*/i, '').trim();
}

export async function inspectImportDirectory(path: string): Promise<ExternalInstance> {
    return api.invoke<ExternalInstance>('importer_inspect_directory', { path });
}

export async function chooseImportDirectory(): Promise<ExternalInstance | null> {
    const path = await open({ directory: true, multiple: false });
    if (typeof path !== 'string') return null;
    return inspectImportDirectory(path);
}
