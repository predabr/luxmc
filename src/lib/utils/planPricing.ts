export type PaidPlan = "plus" | "pro";
export type BillingPeriod = "monthly" | "annual";

export interface PlanOffer {
	amountCents: number;
	days: number;
	priceBRL: number;
}

export const PLAN_PRICING: Record<PaidPlan, Record<BillingPeriod, PlanOffer>> = {
	plus: {
		monthly: { amountCents: 1490, days: 30, priceBRL: 14.9 },
		annual: { amountCents: 14900, days: 365, priceBRL: 149 }
	},
	pro: {
		monthly: { amountCents: 2490, days: 30, priceBRL: 24.9 },
		annual: { amountCents: 24900, days: 365, priceBRL: 249 }
	}
};

export const PLAN_DISPLAY_PRICE_BRL: Record<PaidPlan, number> = {
	plus: PLAN_PRICING.plus.monthly.priceBRL,
	pro: PLAN_PRICING.pro.monthly.priceBRL
};

export const PLAN_PERIOD_DAYS = PLAN_PRICING.plus.monthly.days;
export const PLAN_ANNUAL_PERIOD_DAYS = PLAN_PRICING.plus.annual.days;

export function planOffer(plan: PaidPlan, period: BillingPeriod): PlanOffer {
	return PLAN_PRICING[plan][period];
}

export function formatPlanPrice(plan: PaidPlan, locale: string, period: BillingPeriod = "monthly"): string {
	return new Intl.NumberFormat(locale, { style: "currency", currency: "BRL" }).format(
		PLAN_PRICING[plan][period].priceBRL
	);
}
