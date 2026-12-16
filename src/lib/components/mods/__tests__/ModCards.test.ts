import { beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import ModCard from "../ModCard.svelte";
import ModCardList from "../ModCardList.svelte";
import { setActiveLocale } from "$lib/i18n/useTranslation.svelte";
import type { ModSearchResultItem } from "$lib/api";

const sampleModpack: ModSearchResultItem = {
	slug: "fabulously-optimized",
	title: "Fabulously Optimized",
	description: "A simple modpack focusing on performance and graphics enhancements.",
	downloads: 5400000,
	iconUrl: "/modpack_fo_icon.png",
	bannerUrl: "/modpack_fo.webp",
	author: "robotkoer",
	categories: ["fabric", "optimization"],
	versions: ["1.21.1"],
	source: "modrinth",
	sourceId: "1KVo5zza"
};

const sampleMod: ModSearchResultItem = {
	slug: "sodium",
	title: "Sodium",
	description: "Modern rendering engine for Minecraft.",
	downloads: 22000000,
	iconUrl: "/modpack_fo_icon.png",
	bannerUrl: null,
	author: "jellysquid3",
	categories: ["fabric", "neoforge"],
	versions: ["1.21.1"],
	source: "modrinth",
	sourceId: "AANobbMI"
};

beforeEach(() => {
	setActiveLocale("pt-BR");
	cleanup();
	vi.clearAllMocks();
	Object.defineProperty(window, "matchMedia", {
		writable: true,
		value: vi.fn().mockImplementation((query: string) => ({
			matches: true,
			media: query,
			onchange: null,
			addListener: vi.fn(),
			removeListener: vi.fn(),
			addEventListener: vi.fn(),
			removeEventListener: vi.fn(),
			dispatchEvent: vi.fn()
		}))
	});
	if (typeof globalThis.IntersectionObserver === "undefined") {
		Object.defineProperty(globalThis, "IntersectionObserver", {
			writable: true,
			value: class {
				observe = vi.fn();
				unobserve = vi.fn();
				disconnect = vi.fn();
			}
		});
	}
});

describe("ModCard & ModCardList", () => {
	it("renders polished primary Install CTA without external arrow icon on modpack cards", async () => {
		const onInstall = vi.fn();
		const onOpenDetails = vi.fn();

		const { container } = render(ModCard, {
			item: sampleModpack,
			contentType: "Modpack",
			presentation: "square",
			onOpenDetails,
			onInstall
		});

		const installBtn = container.querySelector(".catalog-install") as HTMLButtonElement;
		expect(installBtn).toBeTruthy();
		expect(installBtn.getAttribute("aria-label")).toBe("Instalar: Fabulously Optimized");
		expect(installBtn.className).toContain("launcher-button--primary");
		expect(installBtn.textContent?.trim()).toBe("Instalar");
		expect(installBtn.querySelector("svg.lucide-arrow-up-right")).toBeNull();
		expect(installBtn.querySelector("svg.lucide-package-plus")).toBeTruthy();

		await fireEvent.click(installBtn);
		expect(onInstall).toHaveBeenCalledOnce();
		expect(onOpenDetails).not.toHaveBeenCalled();
	});

	it("renders ModCardList as a compact horizontal row matching Instances list view with visible Install CTA", async () => {
		const onInstall = vi.fn();
		const onOpenDetails = vi.fn();

		const { container } = render(ModCardList, {
			item: sampleMod,
			contentType: "Mod",
			onOpenDetails,
			onInstall
		});

		const card = container.querySelector(".catalog-card.catalog-list-card");
		expect(card).toBeTruthy();
		expect(card?.className).not.toContain("flex-wrap");

		const iconImg = card?.querySelector("img");
		expect(iconImg).toBeTruthy();
		expect(iconImg?.getAttribute("loading")).toBe("eager");

		expect(screen.getByText("Sodium")).toBeTruthy();
		expect(screen.getByText("Modern rendering engine for Minecraft.")).toBeTruthy();

		const installBtn = container.querySelector(".catalog-install") as HTMLButtonElement;
		expect(installBtn).toBeTruthy();
		expect(installBtn.getAttribute("aria-label")).toBe("Instalar: Sodium");
		expect(installBtn.className).toContain("launcher-button--primary");
		expect(installBtn.querySelector("svg.lucide-download")).toBeTruthy();

		await fireEvent.click(installBtn);
		expect(onInstall).toHaveBeenCalledWith(sampleMod);
		expect(onOpenDetails).not.toHaveBeenCalled();
	});

	it("keeps the install action available for another destination when item is already installed", async () => {
		const onInstall = vi.fn();
		const { container } = render(ModCardList, {
			item: sampleModpack,
			contentType: "Modpack",
			isInstalled: true,
			onOpenDetails: vi.fn(),
			onInstall
		});

		const installBtn = container.querySelector(".catalog-install") as HTMLButtonElement;
		expect(installBtn.disabled).toBe(false);
		expect(installBtn.className).toContain("launcher-button--secondary");
		expect(installBtn.getAttribute("aria-label")).toBe("Instalado aqui · escolher outro destino: Fabulously Optimized");
		await fireEvent.click(installBtn);
		expect(onInstall).toHaveBeenCalledWith(sampleModpack);
	});
});
