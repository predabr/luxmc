type Disposable = { dispose: () => void };
type TextureLike = Disposable & { isTexture?: boolean };
type MaterialLike = Disposable & Record<string, unknown>;
type ObjectLike = {
	name?: string;
	geometry?: Disposable | null;
	material?: MaterialLike | MaterialLike[] | null;
};
type RootLike = { traverse: (callback: (object: ObjectLike) => void) => void };

export type DisposeCounts = { geometries: number; materials: number; textures: number };

function isTexture(value: unknown): value is TextureLike {
	return (
		typeof value === "object" &&
		value !== null &&
		(value as TextureLike).isTexture === true &&
		typeof (value as TextureLike).dispose === "function"
	);
}

function collectMaterialTextures(material: MaterialLike, textures: Set<TextureLike>) {
	for (const value of Object.values(material)) {
		if (isTexture(value)) {
			textures.add(value);
		} else if (typeof value === "object" && value !== null) {
			for (const entry of Object.values(value as Record<string, unknown>)) {
				if (isTexture(entry)) textures.add(entry);
				else if (typeof entry === "object" && entry !== null) {
					const uniformValue = (entry as { value?: unknown }).value;
					if (isTexture(uniformValue)) textures.add(uniformValue);
					else if (Array.isArray(uniformValue)) {
						for (const item of uniformValue) if (isTexture(item)) textures.add(item);
					}
				}
			}
		}
	}
}

function disposeAll(items: Iterable<Disposable>) {
	for (const item of items) {
		try {
			item.dispose();
		} catch {}
	}
}

export function disposeObjectGraph(root: RootLike | null | undefined): DisposeCounts {
	const geometries = new Set<Disposable>();
	const materials = new Set<MaterialLike>();
	const textures = new Set<TextureLike>();
	if (root) {
		try {
			root.traverse((object) => {
				if (object.geometry) geometries.add(object.geometry);
				if (!object.material) return;
				for (const material of Array.isArray(object.material) ? object.material : [object.material]) {
					if (!material || materials.has(material)) continue;
					materials.add(material);
					collectMaterialTextures(material, textures);
				}
			});
		} catch {}
	}
	disposeAll(textures);
	disposeAll(materials);
	disposeAll(geometries);
	return { geometries: geometries.size, materials: materials.size, textures: textures.size };
}

export function disposeRenderer(
	renderer:
		| {
				dispose?: () => void;
				forceContextLoss?: () => void;
				renderLists?: { dispose?: () => void } | null;
		  }
		| null
		| undefined,
	final: boolean
) {
	if (!renderer) return;
	try {
		renderer.renderLists?.dispose?.();
	} catch {}
	try {
		renderer.dispose?.();
	} catch {}
	if (final) {
		try {
			renderer.forceContextLoss?.();
		} catch {}
	}
}
