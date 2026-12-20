import { describe, expect, it } from 'vitest';
import { getModBadge, instanceContentEntries, parseModMeta } from './instanceContent';
import type { FileTreeEntry } from '$lib/api/types';

const file = (name: string, isDir = false): FileTreeEntry => ({ name, isDir, path: name, size: 4096 });
describe('instance content listings', () => {
    it('keeps only actual enabled and disabled mods without exposing loader caches as mods', () => {
        const entries = [file('memory_repo', true), file('AccuracyCrosshair.jar'), file('Example.JAR.disabled'), file('readme.txt'), file('.index')];
        expect(instanceContentEntries(entries, 'mods').map(entry => entry.name)).toEqual(['AccuracyCrosshair.jar', 'Example.JAR.disabled']);
        expect(instanceContentEntries(entries, 'config')).toBe(entries);
    });
    it('keeps extracted shaders and archives while leaving settings and hidden files in the file manager', () => {
        const entries = [file('Better MC - High', true), file('Better MC - High.txt'), file('Complementary.zip'), file('.cache', true)];
        expect(instanceContentEntries(entries, 'shaderpacks').map(entry => entry.name)).toEqual(['Better MC - High', 'Complementary.zip']);
        expect(instanceContentEntries(entries, 'saves/World/datapacks').map(entry => entry.name)).toEqual(['Better MC - High', 'Complementary.zip']);
    });
});


describe("mod row metadata", () => {
    it("splits title and version from a mod file name", () => {
        expect(parseModMeta("sodium-fabric-0.5.8.jar")).toEqual({ title: "sodium fabric", version: "0.5.8", author: "Mod Developer" });
        expect(parseModMeta("jei.jar.disabled")).toEqual({ title: "jei", version: "1.0.0", author: "Mod Developer" });
    });
    it("derives stable badge initials and theme from the mod name", () => {
        expect(getModBadge("Just Enough Items").initials).toBe("JE");
        expect(getModBadge("Sodium").initials).toBe("SO");
        expect(getModBadge("").initials).toBe("MD");
        expect(getModBadge("Sodium").theme).toBe(getModBadge("Sodium").theme);
        expect(getModBadge("Sodium").theme).toContain("from-");
    });
});
