export type PostLoginPrompt = "onboarding" | "github-star" | "discord-invite";

export interface PostLoginPromptState {
	onboardingPending: boolean;
	githubStarSeen: boolean;
	discordInviteSeen: boolean;
}

export const POST_LOGIN_PROMPT_ORDER: readonly PostLoginPrompt[] = [
	"onboarding",
	"github-star",
	"discord-invite"
];

export function nextPostLoginPrompt(state: PostLoginPromptState): PostLoginPrompt | null {
	if (state.onboardingPending) return "onboarding";
	if (!state.githubStarSeen) return "github-star";
	if (!state.discordInviteSeen) return "discord-invite";
	return null;
}

export function completePostLoginPrompt(
	state: PostLoginPromptState,
	prompt: PostLoginPrompt
): PostLoginPromptState {
	if (prompt === "onboarding") return { ...state, onboardingPending: false };
	if (prompt === "github-star") return { ...state, githubStarSeen: true };
	return { ...state, discordInviteSeen: true };
}
