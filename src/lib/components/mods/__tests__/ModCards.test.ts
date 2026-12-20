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
	categories: ["fabric", "neoforge", "optimization"],
	versions: ["1.21.1"],
	source: "modrinth",
	sourceId: "AANobbMI",
	followers: 123456,
	updatedAt: new Date(Date.now() - 86_400_000).toISOString(),
	clientSide: "required",
	serverSide: "optional"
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
		expect(installBtn.className).toContain("launcher-button--brand-outline");
		expect(installBtn.querySelector("svg.lucide-plus")).toBeTruthy();
		expect(screen.getByText("Cliente e servidor")).toBeTruthy();
		expect(screen.getByText("Desempenho")).toBeTruthy();
		expect(screen.getByText("Fabric")).toBeTruthy();
		expect(container.querySelector("[aria-label='Favoritar: Sodium']")).toBeTruthy();
		expect(container.querySelector("[aria-label='Detalhes: Sodium']")).toBeTruthy();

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

	it("renders the featured list row as a solid card without banner artwork, keeping tag overflow", () => {
		const { container } = render(ModCardList, {
			item: { ...sampleMod, bannerUrl: "/modpack_fo.webp", categories: ["fabric", "neoforge", "optimization", "utility", "magic", "adventure"] },
			contentType: "Mod",
			featured: true,
			onOpenDetails: vi.fn(),
			onInstall: vi.fn()
		});

		expect(container.querySelector(".catalog-list-featured")).toBeTruthy();
		expect(container.querySelector(".catalog-list-banner")).toBeNull();
		expect(container.querySelector(".catalog-list-card")?.hasAttribute("data-solid-surface")).toBe(true);
		expect(screen.getByText("+2")).toBeTruthy();
		expect(screen.getByText("123.456")).toBeTruthy();
	});
});

describe("CurseForge likes", () => {
	it("shows the real thumbs-up count with a heart labelled as likes", () => {
		const { container } = render(ModCardList, {
			item: { ...sampleMod, source: "curseforge", sourceId: "238222", followers: 5195 },
			contentType: "Mod",
			onOpenDetails: vi.fn(),
			onInstall: vi.fn()
		});
		const likes = container.querySelector('[title="Curtidas"]');
		expect(likes).toBeTruthy();
		expect(likes?.textContent).toContain("5.195");
		expect(likes?.querySelector("svg.lucide-heart")).toBeTruthy();
	});
});
