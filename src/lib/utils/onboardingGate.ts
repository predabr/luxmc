export const ONBOARDING_COMPLETED_STORAGE_KEY = "luxmc_onboarding_completed_v1";

export interface OnboardingStorage {
	getItem(key: string): string | null;
	setItem(key: string, value: string): void;
}

export type OnboardingDecision =
	| { action: "show" }
	| { action: "skip"; reason: "already-completed" | "existing-account" | "existing-instance"; markCompleted: boolean };

export function decideOnboarding(input: {
	completedInStorage: boolean;
	completedInSettings: boolean;
	hasAccount: boolean;
	hasInstance: boolean;
}): OnboardingDecision {
	if (input.completedInStorage || input.completedInSettings) {
		return { action: "skip", reason: "already-completed", markCompleted: !(input.completedInStorage && input.completedInSettings) };
	}
	if (input.hasAccount) return { action: "skip", reason: "existing-account", markCompleted: true };
	if (input.hasInstance) return { action: "skip", reason: "existing-instance", markCompleted: true };
	return { action: "show" };
}

function defaultStorage(): OnboardingStorage | null {
	try {
		return typeof localStorage === "undefined" ? null : localStorage;
	} catch {
		return null;
	}
}

export function readOnboardingCompleted(storage: OnboardingStorage | null = defaultStorage()): boolean {
	if (!storage) return false;
	try {
		return storage.getItem(ONBOARDING_COMPLETED_STORAGE_KEY) === "1";
	} catch {
		return false;
	}
}

export function markOnboardingCompleted(storage: OnboardingStorage | null = defaultStorage()): boolean {
	if (!storage) return false;
	try {
		storage.setItem(ONBOARDING_COMPLETED_STORAGE_KEY, "1");
		return true;
	} catch {
		return false;
	}
}
