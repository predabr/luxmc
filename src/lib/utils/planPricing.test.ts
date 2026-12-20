import { describe, expect, it } from "vitest";
import { PLAN_DISPLAY_PRICE_BRL, PLAN_PERIOD_DAYS, formatPlanPrice } from "./planPricing";

describe("plan display pricing", () => {
	it("shows Plus and Pro for a 30-day period", () => {
		expect(PLAN_DISPLAY_PRICE_BRL).toEqual({ plus: 14.9, pro: 24.9 });
		expect(PLAN_PERIOD_DAYS).toBe(30);
	});
	it("formats prices as BRL in each launcher locale", () => {
		expect(formatPlanPrice("plus", "pt-BR")).toContain("14,90");
		expect(formatPlanPrice("pro", "pt-BR")).toContain("24,90");
		expect(formatPlanPrice("plus", "en")).toContain("14.90");
		expect(formatPlanPrice("pro", "es")).toContain("24,90");
	});
});
