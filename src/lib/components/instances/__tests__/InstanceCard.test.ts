import { beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import InstanceCard from "../InstanceCard.svelte";
import { setActiveLocale } from "$lib/i18n/useTranslation.svelte";
import type { Profile } from "$lib/stores/profiles.svelte";

const mocks = vi.hoisted(() => ({
	instanceSetFavorite: vi.fn(),
	stopGame: vi.fn(),
	toggleFavorite: vi.fn(),
	toast: vi.fn(),
	appState: {
		isGameRunning: false,
		isLaunching: false,
		isStopping: false,
		launchingProfileId: null as string | null,
		launchStatusText: "",
		wasManuallyTerminated: false,
		activeGameDetails: null as { profileId?: string } | null
	}
}));

vi.mock("$app/navigation", () => ({
	preloadCode: vi.fn().mockResolvedValue(undefined)
}));

vi.mock("$lib/api", () => ({
	instanceSetFavorite: mocks.instanceSetFavorite,
	stopGame: mocks.stopGame
}));

vi.mock("$lib/stores/profiles.svelte", () => ({
	profiles: {
		toggleFavorite: mocks.toggleFavorite
	}
}));

vi.mock("$lib/stores/app.svelte", () => ({
	appState: mocks.appState
}));

vi.mock("$lib/stores/gamingStats.svelte", () => ({
	gamingStats: {
		profileMinutes: () => 95,
		onGameExit: vi.fn()
	}
}));

vi.mock("$lib/stores/modpackUpdates.svelte", () => ({
	modpackUpdates: {
		forProfile: () => undefined
	}
}));

vi.mock("$lib/stores/toasts.svelte", () => ({
	toast: mocks.toast
}));

vi.mock("$lib/stores/ticker.svelte", () => ({
	startTicker: vi.fn(),
	stopTicker: vi.fn(),
	tickerNow: () => Date.now()
}));

const sampleProfile: Profile = {
	id: "inst-1",
	name: "Survival Fabric",
	mcVersion: "1.21.1",
	loader: "fabric",
	loaderVersion: "0.16.5",
	ramMb: 4096,
	icon: "grass_block",
	banner: "grass_block",
	modCount: 12,
	lastPlayed: Date.now() - 60_000,
	favorite: false,
	gameDir: "D:/Luxmc/instances/inst-1",
	createdAt: 1700000000000,
	updatedAt: 1700000000000
};

beforeEach(() => {
	setActiveLocale("pt-BR");
	cleanup();
	vi.clearAllMocks();
	mocks.appState.isGameRunning = false;
	mocks.appState.isLaunching = false;
	mocks.appState.isStopping = false;
	mocks.appState.activeGameDetails = null;
	mocks.instanceSetFavorite.mockResolvedValue(undefined);
});

describe("InstanceCard", () => {
	it("renders crisp lazy artwork at full opacity and removes loader watermarks in grid view", () => {
		const { container } = render(InstanceCard, {
			profile: sampleProfile,
			viewMode: "grid",
			formatTimeAgo: () => "1m atrás",
			formatBytes: () => "256 MB",
			onSelect: vi.fn(),
			onQuickPlay: vi.fn(),
			onEdit: vi.fn(),
			onDelete: vi.fn()
		});

		const images = Array.from(container.querySelectorAll("img"));
		expect(images.length).toBeGreaterThan(0);
		for (const img of images) {
			expect(img.getAttribute("loading")).toBe("lazy");
			expect(img.getAttribute("decoding")).toBe("async");
			expect(img.className).not.toContain("[image-rendering:pixelated]");
		}

		const banner = container.querySelector(".instance-card-artwork") as HTMLImageElement;
		expect(banner).toBeTruthy();
		expect(banner.style.opacity).toBe("1");

		const badgeTexts = Array.from(container.querySelectorAll("span")).map((el) =>
			el.textContent?.trim().toLowerCase()
		);
		expect(badgeTexts).not.toContain("1.21.1");
		expect(badgeTexts).not.toContain("fabric");
	});

	it("renders large action buttons and dispatches click handlers in grid and list views", async () => {
		const onSelect = vi.fn();
		const onQuickPlay = vi.fn();
		const onEdit = vi.fn();
		const onDelete = vi.fn();

		const { container } = render(InstanceCard, {
			profile: sampleProfile,
			viewMode: "list",
			formatTimeAgo: () => "1m atrás",
			formatBytes: () => "256 MB",
			onSelect,
			onQuickPlay,
			onEdit,
			onDelete
		});

		const deleteBtn = screen.getByRole("button", { name: "Remover Survival Fabric" });
		const manageBtn = screen.getByRole("button", { name: /Abrir painel da instância: Survival Fabric/ });
		const editBtn = screen.getByRole("button", { name: /Editar versão \/ nome: Survival Fabric/ });
		const playBtn = screen.getByRole("button", { name: /Jogar Survival Fabric/i });
		const menuTrigger = container.querySelector("[data-dropdown-menu-trigger]") as HTMLButtonElement | null;

		expect(deleteBtn.className).toContain("h-9");
		expect(deleteBtn.className).toContain("w-9");
		expect(manageBtn.className).toContain("h-9");
		expect(manageBtn.className).toContain("w-9");
		expect(editBtn.className).toContain("h-9");
		expect(editBtn.className).toContain("w-9");
		expect(playBtn.className).toContain("h-11");
		if (menuTrigger) {
			expect(menuTrigger.className).toContain("h-9");
			expect(menuTrigger.className).toContain("w-9");
		}

		await fireEvent.click(deleteBtn);
		expect(onDelete).toHaveBeenCalledWith(sampleProfile);

		await fireEvent.click(manageBtn);
		expect(onSelect).toHaveBeenCalledWith("inst-1");

		await fireEvent.click(editBtn);
		expect(onEdit).toHaveBeenCalledWith(sampleProfile);

		await fireEvent.click(playBtn);
		expect(onQuickPlay).toHaveBeenCalledWith(sampleProfile);
	});
	it("uses a wide inset banner and keeps only useful meta in grid view", () => {
		const { container } = render(InstanceCard, {
			profile: { ...sampleProfile, diskUsage: 268435456 },
			viewMode: "grid",
			formatTimeAgo: () => "1d atrás",
			formatBytes: () => "256 MB",
			onSelect: vi.fn(),
			onQuickPlay: vi.fn(),
			onEdit: vi.fn(),
			onDelete: vi.fn()
		});

		const banner = container.querySelector(".instance-card-artwork") as HTMLImageElement;
		expect(banner.parentElement?.className).toContain("aspect-[16/10]");
		expect(banner.parentElement?.className).toContain("border");
		expect(container.textContent).toContain("Fabric · 1.21.1");
		expect(container.textContent).toContain("12 mods");
		expect(container.textContent).not.toContain("GB RAM");
		expect(container.textContent).not.toContain("256 MB");
	});

});
