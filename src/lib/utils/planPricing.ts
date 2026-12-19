export type PaidPlan = "plus" | "pro";

export const PLAN_DISPLAY_PRICE_BRL: Record<PaidPlan, number> = {
	plus: 14.9,
	pro: 24.9
};

export const PLAN_PERIOD_DAYS = 30;

export function formatPlanPrice(plan: PaidPlan, locale: string): string {
	return new Intl.NumberFormat(locale, { style: "currency", currency: "BRL" }).format(
		PLAN_DISPLAY_PRICE_BRL[plan]
	);
}
