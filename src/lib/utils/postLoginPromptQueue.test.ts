import { describe, expect, it } from "vitest";
import {
	POST_LOGIN_PROMPT_ORDER,
	completePostLoginPrompt,
	nextPostLoginPrompt,
	type PostLoginPromptState
} from "./postLoginPromptQueue";

const fresh: PostLoginPromptState = {
	onboardingPending: true,
	githubStarSeen: false,
	discordInviteSeen: false
};

describe("fila pós-login", () => {
	it("mostra onboarding, estrela e Discord nessa ordem, um de cada vez", () => {
		expect(POST_LOGIN_PROMPT_ORDER).toEqual(["onboarding", "github-star", "discord-invite"]);
		let state = fresh;
		expect(nextPostLoginPrompt(state)).toBe("onboarding");
		state = completePostLoginPrompt(state, "onboarding");
		expect(nextPostLoginPrompt(state)).toBe("github-star");
		state = completePostLoginPrompt(state, "github-star");
		expect(nextPostLoginPrompt(state)).toBe("discord-invite");
		state = completePostLoginPrompt(state, "discord-invite");
		expect(nextPostLoginPrompt(state)).toBeNull();
	});

	it("usuário existente pula onboarding e ainda recebe estrela e Discord uma vez", () => {
		const existing = { ...fresh, onboardingPending: false };
		expect(nextPostLoginPrompt(existing)).toBe("github-star");
		expect(nextPostLoginPrompt({ ...existing, githubStarSeen: true })).toBe("discord-invite");
	});

	it("não repete mensagem já vista nem volta para uma anterior", () => {
		expect(nextPostLoginPrompt({ onboardingPending: false, githubStarSeen: true, discordInviteSeen: true })).toBeNull();
		expect(nextPostLoginPrompt({ onboardingPending: false, githubStarSeen: false, discordInviteSeen: true })).toBe("github-star");
	});
});
