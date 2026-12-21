import { describe, expect, it } from "vitest";
import {
	PLAN_ANNUAL_PERIOD_DAYS,
	PLAN_DISPLAY_PRICE_BRL,
	PLAN_PERIOD_DAYS,
	PLAN_PRICING,
	formatPlanPrice,
	planOffer
} from "./planPricing";

describe("plan display pricing", () => {
	it("shows Plus and Pro for a 30-day period", () => {
		expect(PLAN_DISPLAY_PRICE_BRL).toEqual({ plus: 14.9, pro: 24.9 });
		expect(PLAN_PERIOD_DAYS).toBe(30);
	});
	it("shows annual Plus and Pro for 365 days at ten monthly payments", () => {
		expect(PLAN_PRICING.plus.annual).toEqual({ amountCents: 14900, days: 365, priceBRL: 149 });
		expect(PLAN_PRICING.pro.annual).toEqual({ amountCents: 24900, days: 365, priceBRL: 249 });
		expect(PLAN_ANNUAL_PERIOD_DAYS).toBe(365);
		expect(planOffer("plus", "annual").amountCents).toBe(14900);
		expect(planOffer("pro", "monthly").amountCents).toBe(2490);
	});
	it("formats prices as BRL in each launcher locale", () => {
		expect(formatPlanPrice("plus", "pt-BR")).toContain("14,90");
		expect(formatPlanPrice("pro", "pt-BR")).toContain("24,90");
		expect(formatPlanPrice("plus", "en")).toContain("14.90");
		expect(formatPlanPrice("pro", "es")).toContain("24,90");
		expect(formatPlanPrice("plus", "pt-BR", "annual")).toContain("149,00");
		expect(formatPlanPrice("pro", "pt-BR", "annual")).toContain("249,00");
		expect(formatPlanPrice("pro", "en", "annual")).toContain("249.00");
	});
});
