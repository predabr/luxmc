<script lang="ts">
	import { translateUi as uiText, currentUiLocale } from "$lib/i18n/useTranslation.svelte";
	import { account } from "$lib/stores/account.svelte";
	import { membershipState } from "$lib/stores/membership.svelte";
	import { friendsState } from "$lib/stores/friends.svelte";
	import { profileBenefits } from "$lib/utils/profileStyle";
	import { isOwnerRole } from "$lib/utils/owner";
	import { openMembershipPortal } from "$lib/api/membership";
	import { button } from "$lib/components/ui/button";
	import { toast } from "$lib/stores/toasts.svelte";
	import { Sparkles, ExternalLink, Plus, Trash2, Star, Palette, Crown } from "lucide-svelte";

	let opening = $state(false);
	let name = $state("");
	const isOwner = $derived(isOwnerRole(friendsState.ownProfile?.role ?? friendsState.me?.role));
	const plan = $derived(membershipState.ready ? membershipState.current?.plan : undefined);
	const benefits = $derived(plan ? profileBenefits[plan] : undefined);
	const canManage = $derived(
		Boolean(
			account.value &&
				membershipState.ownerFor(account.value.id) &&
				friendsState.accountId === account.value.id &&
				friendsState.me?.id === membershipState.socialId &&
				friendsState.me?.role === "owner"
		)
	);

	async function run(action: () => Promise<unknown>) {
		try {
			await action();
		} catch (cause) {
			toast(String(cause), "error");
		}
	}

	async function portal(owner = false) {
		if (!account.value || opening || (owner && !canManage)) return;
		opening = true;
		try {
			await run(() => openMembershipPortal(account.value!.id, owner));
		} finally {
			opening = false;
		}
	}
</script>

<section
	class="space-y-4 rounded-md border border-fg/10 bg-bg-subtle/45 p-4 sm:p-5"
	aria-busy={!plan && membershipState.busy}
>
	<div class="flex items-center justify-between gap-2">
		<div class="flex items-center gap-2">
			<Sparkles class="h-4 w-4 text-brand-400" />
			<h3 class="text-base font-bold tracking-tight text-fg">
				{plan
					? `Luxmc ${plan === "pro" ? "Pro" : plan === "plus" ? "Plus" : "Free"}`
					: uiText(membershipState.error ? "refinement.planUnavailable" : "refinement.planLoading")}
			</h3>
		</div>
		{#if isOwner}
			<span class="inline-flex items-center gap-1 rounded-xs border border-warning/35 bg-warning/15 px-2.5 py-0.5 text-[10px] font-bold uppercase tracking-wider text-warning">
				<Crown class="h-3 w-3" />
				Owner
			</span>
		{/if}
	</div>

	{#if plan && benefits}
		{#if membershipState.paid && membershipState.current?.expiresAt}
			<p class="text-xs leading-relaxed text-fg-muted">
				{uiText("membershipPanel.activeUntil", {
					date: new Date(membershipState.current.expiresAt * 1000).toLocaleDateString(currentUiLocale()),
					collections: membershipState.current.collections,
					presets: membershipState.current.presets
				})}
			</p>
		{:else}
			<p class="text-xs leading-relaxed text-fg-muted">{uiText("membershipPanel.free")}</p>
		{/if}

		<div class="grid grid-cols-2 gap-2.5">
			<div class="relative rounded-sm border border-fg/[0.09] bg-bg/60 p-3.5">
				<Star class="absolute right-3 top-3 h-4 w-4 text-fg-subtle/70" />
				<strong class="block text-lg font-bold tabular-nums text-brand-400">{benefits.favourites}</strong>
				<span class="mt-0.5 block text-[11px] text-fg-muted">{uiText("membershipPanel.favourites")}</span>
			</div>
			<div class="relative rounded-sm border border-fg/[0.09] bg-bg/60 p-3.5">
				<Palette class="absolute right-3 top-3 h-4 w-4 text-fg-subtle/70" />
				<strong class="block text-lg font-bold tabular-nums text-brand-400">{benefits.accents.length}</strong>
				<span class="mt-0.5 block text-[11px] text-fg-muted">{uiText("membershipPanel.palettes")}</span>
			</div>
		</div>

		<p class="text-[11px] leading-relaxed text-fg-muted">
			{plan === "pro"
				? uiText("proCards.benefits")
				: plan === "plus"
					? uiText("membershipPanel.plus")
					: uiText("refinement.freePlan")}
		</p>
	{:else}
		<p class="text-xs leading-5 text-fg-muted" role="status">
			{uiText(membershipState.error ? "refinement.planRetryHint" : "refinement.planLoadingHint")}
		</p>
	{/if}

	<div class="space-y-2">
		<button
			type="button"
			class="flex h-10 w-full cursor-pointer items-center justify-center gap-2 rounded-sm border border-fg/14 bg-fg/[0.06] px-4 text-xs font-semibold text-fg transition-colors hover:border-fg/25 hover:bg-fg/[0.11] disabled:opacity-50"
			disabled={opening}
			onclick={() => portal()}
		>
			<ExternalLink class="h-3.5 w-3.5 text-fg-muted" />
			{uiText(opening ? "membershipPanel.opening" : "membershipPanel.portal")}
		</button>
		{#if canManage}
			<button
				type="button"
				class={button({ variant: "primary", block: true, class: "h-10" })}
				disabled={opening}
				onclick={() => portal(true)}
			>
				{uiText("membershipPanel.owner")}
			</button>
		{/if}
	</div>

	{#if membershipState.error}
		<div class="flex items-center justify-between gap-2">
			<p class="text-xs text-danger" role="status">{membershipState.error}</p>
			<button type="button" class={button({ variant: "ghost", size: "sm" })} onclick={() => membershipState.refresh()}>
				{uiText("membershipPanel.refresh")}
			</button>
		</div>
	{/if}

	{#if membershipState.paid}
		<div class="space-y-2 border-t border-fg/[0.08] pt-3">
			<p class="text-xs text-fg-muted">
				{uiText("membershipPanel.synced")} · {membershipState.presets.length}/{membershipState.current?.presets}
			</p>
			<div class="flex gap-2">
				<input
					aria-label={uiText("membershipPanel.presetName")}
					bind:value={name}
					maxlength="40"
					placeholder={uiText("membershipPanel.presetPlaceholder")}
					class="min-w-0 flex-1 rounded-sm border border-border bg-bg-elevated px-3 py-2 text-xs text-fg"
				/>
				<button
					type="button"
					aria-label={uiText("membershipPanel.savePreset")}
					class={button({ variant: "secondary", size: "icon" })}
					disabled={membershipState.busy || !name.trim() || membershipState.presets.length >= (membershipState.current?.presets || 0)}
					onclick={() =>
						run(async () => {
							await membershipState.savePreset(name);
							name = "";
						})}
				>
					<Plus class="h-4 w-4" />
				</button>
			</div>
			{#each membershipState.presets as preset (preset.id)}
				<div class="flex items-center gap-2 rounded-sm border border-border p-2">
					<button
						type="button"
						class="min-w-0 flex-1 truncate px-2 text-left text-xs text-fg hover:text-brand-400"
						disabled={membershipState.busy}
						onclick={() => run(() => membershipState.applyPreset(preset.id))}
					>
						{preset.name}
					</button>
					<button
						type="button"
						class={button({ variant: "ghostDanger", size: "icon" })}
						aria-label={uiText("membershipPanel.delete", { name: preset.name })}
						disabled={membershipState.busy}
						onclick={() => run(() => membershipState.deletePreset(preset.id))}
					>
						<Trash2 class="h-3.5 w-3.5" />
					</button>
				</div>
			{/each}
		</div>
	{/if}
</section>
