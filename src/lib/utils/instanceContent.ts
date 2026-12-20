import type { FileTreeEntry } from '$lib/api/types';

export function instanceContentEntries(entries: FileTreeEntry[], folder: string): FileTreeEntry[] {
    if (folder === 'mods') return entries.filter(entry => !entry.isDir && /\.jar(?:\.disabled)?$/i.test(entry.name));
    if (folder === 'resourcepacks' || folder === 'shaderpacks' || /^saves\/[^/]+\/datapacks$/.test(folder)) {
        return entries.filter(entry => !entry.name.startsWith('.') && (entry.isDir || /\.zip(?:\.disabled)?$/i.test(entry.name)));
    }
    return entries;
}

export function getModBadge(name: string) {
	const clean = name.replace(/[^a-zA-Z0-9]/g, " ").trim();
	const parts = clean.split(/\s+/).filter(Boolean);
	let initials = "";
	if (parts.length >= 2) {
		initials = (parts[0][0] + parts[1][0]).toUpperCase();
	} else if (parts.length === 1) {
		initials = parts[0].slice(0, 2).toUpperCase();
	} else {
		initials = "MD";
	}
	let hash = 0;
	for (let i = 0; i < name.length; i++) {
		hash = name.charCodeAt(i) + ((hash << 5) - hash);
	}
	const gradients = [
		"from-violet-600 via-indigo-600 to-purple-800 text-violet-100 border-violet-400/30",
		"from-emerald-600 via-teal-600 to-cyan-800 text-emerald-100 border-emerald-400/30",
		"from-zinc-600 via-neutral-600 to-stone-800 text-zinc-100 border-zinc-400/30",
		"from-rose-600 via-pink-600 to-purple-800 text-rose-100 border-rose-400/30",
		"from-blue-600 via-cyan-600 to-sky-800 text-blue-100 border-blue-400/30",
		"from-fuchsia-600 via-pink-600 to-rose-800 text-fuchsia-100 border-fuchsia-400/30"
	];
	const theme = gradients[Math.abs(hash) % gradients.length];
	return { initials, theme };
}

export function parseModMeta(fileName: string) {
	const clean = fileName.replace(/\.disabled$/, '').replace(/\.(jar|zip|mrpack)$/, '');
	const match = clean.match(/^(.*?)[-_+vV]?((\d+\.[\d.]+[a-zA-Z0-9_-]*))$/);
	if (match && match[1] && match[2]) {
		const title = match[1].replace(/[-_]/g, ' ').trim() || clean;
		return {
			title,
			version: match[2],
			author: "Mod Developer"
		};
	}
	return {
		title: clean.replace(/[-_]/g, ' '),
		version: "1.0.0",
		author: "Mod Developer"
	};
}
