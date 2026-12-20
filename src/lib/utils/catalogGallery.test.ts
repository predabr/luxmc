import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ModProjectDetails } from "$lib/api/types";
import { catalogGallery, latestMinecraftVersion, descriptionArtwork, galleryThumbnailUrl, galleryLoading, preloadGalleryImages } from "./catalogGallery";

const mocks = vi.hoisted(() => ({ details: vi.fn() }));
vi.mock("$lib/api/mods", () => ({ modsProjectDetails: mocks.details }));
const details = (id: string): ModProjectDetails => ({ id, source:"modrinth", slug:id, title:id, description:"", body:"", bodyType:"markdown", downloads:0, iconUrl:null, categories:[], loaders:[], gameVersions:[], gallery:[{url:`https://cdn.modrinth.com/data/${id}/landscape.png`}] });

describe("catalog gallery recovery", () => {
    beforeEach(() => {
        mocks.details.mockReset();
        vi.stubGlobal('Image', class {
            naturalWidth = 960;
            naturalHeight = 540;
            onload: (() => void) | null = null;
            onerror: (() => void) | null = null;
            set src(value: string) { if (value) queueMicrotask(() => this.onload?.()); }
        });
    });
    afterEach(() => vi.unstubAllGlobals());
    it('ignores sponsor images hosted on the project CDN through HTML and Markdown links', () => {
        expect(descriptionArtwork('<a href="https://nodecraft.com/r/skyfactory"><img src="https://media.forgecdn.net/attachments/100/200/banner.png"></a><img src="https://example.com/scene.png" alt="SkyFactory landscape"> [![Partner](https://example.com/advert.png)](https://bisecthosting.com/code)')).toEqual(['https://example.com/scene.png']);
    });
    it('selects project scenery instead of gallery advertisements', async () => {
        mocks.details.mockResolvedValueOnce({ ...details('sponsored'), gallery: [{ url: 'https://example.com/promo.png', title: 'Nodecraft Partner' }, { url: 'https://example.com/scene.png', title: 'SkyFactory island' }] });
        expect(await catalogGallery('modrinth', 'sponsored')).toEqual(['https://example.com/scene.png']);
    });
    it('recovers author cover images from descriptions without sponsor cards or unsafe URLs', () => {
        expect(descriptionArtwork('<img src="https://bisecthosting.com/images/CF/RLCraft/BH_RL_Header.webp"><img src="https://example.com/PromoCard.png"><img src="javascript:alert(1)"> ![Scene](https://cdn.modrinth.com/scene.png)')).toEqual(['https://bisecthosting.com/images/CF/RLCraft/BH_RL_Header.webp', 'https://cdn.modrinth.com/scene.png']);
    });
    it('keeps the full resolution project icon available when no gallery exists', async () => {
        mocks.details.mockResolvedValueOnce({ ...details('original-icon'), gallery: [], iconUrl: 'https://cdn.modrinth.com/data/original-icon/original.png' });
        expect(await catalogGallery('modrinth', 'original-icon')).toEqual(['https://cdn.modrinth.com/data/original-icon/original.png']);
    });
	it("deduplicates pending requests and caches the gallery of the same project", async () => {
		mocks.details.mockResolvedValueOnce(details("cache-pack"));
		const results = await Promise.all([catalogGallery("modrinth","cache-pack"),catalogGallery("modrinth","cache-pack")]);
		expect(results[0]).toEqual(["https://cdn.modrinth.com/data/cache-pack/landscape.png"]);
		expect(await catalogGallery("modrinth","cache-pack")).toEqual(results[0]);
		expect(mocks.details).toHaveBeenCalledTimes(1);
	});
	it("returns artwork without waiting for image dimension probes", async () => {
		mocks.details.mockResolvedValueOnce(details("fast-gallery"));
		vi.stubGlobal('Image', class {
			set src(_value: string) {}
		});
		await expect(catalogGallery("modrinth", "fast-gallery")).resolves.toEqual([
			"https://cdn.modrinth.com/data/fast-gallery/landscape.png"
		]);
	});
	it("does not use a fallback response belonging to another project", async () => {
		mocks.details.mockResolvedValueOnce(details("another-pack"));
		expect(await catalogGallery("modrinth","requested-pack")).toEqual([]);
	});
	it("limits gallery requests to three at a time", async () => {
		let running=0;
		let maximum=0;
		mocks.details.mockImplementation(async (id:string) => {
			running+=1;
			maximum=Math.max(maximum,running);
			await new Promise(resolve=>setTimeout(resolve,10));
			running-=1;
			return details(id);
		});
		await Promise.all(Array.from({length:9},(_,index)=>catalogGallery("modrinth",`bounded-${index}`)));
		expect(maximum).toBe(3);
	});
	it("keeps a failed gallery lookup from interrupting the catalog", async () => {
		mocks.details.mockRejectedValueOnce(new Error("offline"));
		expect(await catalogGallery("modrinth","offline-pack")).toEqual([]);
	});
	it("uses the lightweight thumbnail for gallery grids and cards, keeping the full image for the lightbox", async () => {
		const image = { url: "https://cdn.modrinth.com/data/pack/images/scene.png", thumbnailUrl: "https://cdn.modrinth.com/data/pack/images/scene_350.webp" };
		expect(galleryThumbnailUrl(image)).toBe(image.thumbnailUrl);
		expect(galleryThumbnailUrl({ url: image.url })).toBe(image.url);
		mocks.details.mockResolvedValueOnce({ ...details("thumb-pack"), gallery: [image] });
		expect(await catalogGallery("modrinth", "thumb-pack")).toEqual([image.thumbnailUrl]);
	});
	it("loads only the first gallery row eagerly and preloads thumbnails once", () => {
		expect(galleryLoading(0)).toEqual({ loading: "eager", fetchPriority: "high" });
		expect(galleryLoading(3)).toEqual({ loading: "eager", fetchPriority: "high" });
		expect(galleryLoading(4)).toEqual({ loading: "lazy", fetchPriority: "low" });
		const requested: string[] = [];
		vi.stubGlobal('Image', class {
			decoding = ""; fetchPriority = ""; referrerPolicy = "";
			set src(value: string) { requested.push(value); }
		});
		const images = Array.from({ length: 8 }, (_, i) => ({ url: `https://example.com/full-${i}.png`, thumbnailUrl: `https://example.com/thumb-${i}.webp` }));
		preloadGalleryImages(images);
		preloadGalleryImages(images);
		expect(requested).toEqual(images.slice(0, 6).map(image => image.thumbnailUrl));
	});
	it("never displays loader names as Minecraft versions", () => {
		expect(latestMinecraftVersion(["Forge","Fabric","Java 17","1.20.1","1.12.2"])).toBe("1.20.1");
		expect(latestMinecraftVersion(["NeoForge","26.3","26.2"])).toBe("26.3");
		expect(latestMinecraftVersion(["Forge"])).toBeUndefined();
		expect(latestMinecraftVersion(["24w40a"])).toBe("24w40a");
	});
});
