import { describe, expect, it } from "vitest";
import {
	ONBOARDING_COMPLETED_STORAGE_KEY,
	decideOnboarding,
	markOnboardingCompleted,
	readOnboardingCompleted,
	type OnboardingStorage
} from "./onboardingGate";

const fresh = { completedInStorage: false, completedInSettings: false, hasAccount: false, hasInstance: false };

describe("decideOnboarding", () => {
	it("mostra só para pessoa nova, sem conta e sem instância", () => {
		expect(decideOnboarding(fresh)).toEqual({ action: "show" });
	});

	it("não reabre depois de concluído, mesmo sem nenhuma instância", () => {
		expect(decideOnboarding({ ...fresh, completedInStorage: true })).toMatchObject({ action: "skip", reason: "already-completed" });
		expect(decideOnboarding({ ...fresh, completedInSettings: true })).toMatchObject({ action: "skip", reason: "already-completed" });
	});

	it("usuário existente com conta conectada nunca vê e fica marcado", () => {
		expect(decideOnboarding({ ...fresh, hasAccount: true })).toEqual({ action: "skip", reason: "existing-account", markCompleted: true });
	});

	it("usuário existente com instância nunca vê e fica marcado", () => {
		expect(decideOnboarding({ ...fresh, hasInstance: true })).toEqual({ action: "skip", reason: "existing-instance", markCompleted: true });
	});
});

describe("persistência da flag", () => {
	it("grava e lê a flag de concluído", () => {
		const data = new Map<string, string>();
		const storage: OnboardingStorage = {
			getItem: (key) => data.get(key) ?? null,
			setItem: (key, value) => void data.set(key, value)
		};
		expect(readOnboardingCompleted(storage)).toBe(false);
		expect(markOnboardingCompleted(storage)).toBe(true);
		expect(data.get(ONBOARDING_COMPLETED_STORAGE_KEY)).toBe("1");
		expect(readOnboardingCompleted(storage)).toBe(true);
	});
});
