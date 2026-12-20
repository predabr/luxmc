import { cleanup, fireEvent, render } from "@testing-library/svelte";
import { readFileSync } from "node:fs";
import { afterEach, describe, expect, it } from "vitest";
import ProfileBanner from "./ProfileBanner.svelte";

describe("ProfileBanner", () => {
	afterEach(() => cleanup());

	it.each(["card", "tile", "header", "panel"] as const)(
		"renders the %s banner sharp and full-bleed",
		(variant) => {
			const { container } = render(ProfileBanner, {
				props: { src: "https://example.com/banner.webp", variant }
			});

			const root = container.querySelector("[data-profile-banner]");
			const image = container.querySelector("img");

			expect(root?.className).toContain(`profile-banner--${variant}`);
			expect(root?.getAttribute("data-profile-banner-variant")).toBe(variant);
			expect(root?.getAttribute("data-profile-banner-state")).toBe("image");
			expect(image?.getAttribute("src")).toBe("https://example.com/banner.webp");
			expect(image?.className).not.toMatch(/blur|scale-|saturate|opacity-/);
			expect(container.querySelector(".profile-banner-veil")).not.toBeNull();
		}
	);

	it("keeps the canonical crop centered unless a focal point is given", () => {
		const centered = render(ProfileBanner, {
			props: { src: "https://example.com/banner.webp", variant: "header" }
		});
		expect(
			centered.container
				.querySelector("[data-profile-banner]")
				?.getAttribute("style")
		).toContain("--profile-banner-position: 50% 50%");
		cleanup();

		const focal = render(ProfileBanner, {
			props: {
				src: "https://example.com/banner.webp",
				variant: "card",
				focal: "50% 32%"
			}
		});
		expect(
			focal.container.querySelector("[data-profile-banner]")?.getAttribute("style")
		).toContain("--profile-banner-position: 50% 32%");
	});

	it("renders the solid fallback without an image when src is empty", () => {
		const { container } = render(ProfileBanner, {
			props: { src: "", variant: "header" }
		});

		const root = container.querySelector("[data-profile-banner]");
		expect(root?.getAttribute("data-profile-banner-state")).toBe("fallback");
		expect(container.querySelector("img")).toBeNull();
		expect(container.querySelector(".profile-banner-veil")).not.toBeNull();
	});

	it("falls back instead of leaving a broken image when loading fails", async () => {
		const { container } = render(ProfileBanner, {
			props: { src: "https://example.com/missing.webp", variant: "panel" }
		});

		const image = container.querySelector("img");
		expect(image).not.toBeNull();
		await fireEvent.error(image!);

		expect(container.querySelector("img")).toBeNull();
		expect(
			container
				.querySelector("[data-profile-banner]")
				?.getAttribute("data-profile-banner-state")
		).toBe("fallback");
	});

	it("keeps the banner full-bleed inside a profile signature and treats the owner as Pro", () => {
		const signatureCss = readFileSync("src/lib/styles/profileSignature.css", "utf8");
		const profileModal = readFileSync("src/lib/components/profile/ProfileModal.svelte", "utf8");

		expect(signatureCss).toMatch(
			/\.profile-signature \.profile-banner\[data-profile-banner\]\s*\{[^}]*position:\s*absolute;[^}]*inset:\s*0;/s
		);
		expect(profileModal).toMatch(/isOwner\s*\?\s*"pro"/);
	});
});
