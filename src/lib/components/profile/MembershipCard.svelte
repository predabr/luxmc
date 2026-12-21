<script lang="ts">
	import { translateUi as uiText, currentUiLocale } from "$lib/i18n/useTranslation.svelte";
	import { account } from "$lib/stores/account.svelte";
	import { membershipState } from "$lib/stores/membership.svelte";
	import { friendsState } from "$lib/stores/friends.svelte";
	import { profileBenefits } from "$lib/utils/profileStyle";
	import { isOwnerRole } from "$lib/utils/owner";
	import { openMembershipPortal } from "$lib/api/membership";
	import { formatPlanPrice, type BillingPeriod } from "$lib/utils/planPricing";
	import SegmentedControl from "$lib/components/ui/SegmentedControl.svelte";
	import { button } from "$lib/components/ui/button";
	import { Sparkles, ExternalLink, Plus, Trash2, Star, Palette, Crown } from "lucide-svelte";

	let { hideOwnerPortal = false }: { hideOwnerPortal?: boolean } = $props();

	let opening = $state(false);
	let billingPeriod = $state<BillingPeriod>("monthly");
	let name = $state("");
	const isOwner = $derived(
		isOwnerRole(
			friendsState.ownProfile?.role ?? friendsState.me?.role,
			friendsState.ownProfile ?? friendsState.me ?? account.value
		)
	);
	const plan = $derived(membershipState.ready ? membershipState.current?.plan : undefined);
	const benefits = $derived(plan ? profileBenefits[plan] : undefined);
	const canManage = $derived(
		Boolean(
			isOwner &&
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
			console.error(String(cause));
		}
	}

	async function portal(owner = false) {
		if (!account.value || opening || (owner && !(isOwner && canManage))) return;
		opening = true;
		try {
			await run(() => openMembershipPortal(account.value!.id, owner, billingPeriod));
		} finally {
			opening = false;
		}
	}
</script>

<section
	class="space-y-4 rounded-xl border border-fg/[0.08] bg-bg-subtle/45 p-4 sm:p-5"
	aria-busy={!plan && membershipState.busy}
>
	<div class="flex items-center justify-between gap-2">
		<div class="flex items-center gap-2.5 min-w-0">
			<span class="grid h-8 w-8 shrink-0 place-items-center rounded-lg bg-brand-500/12 text-brand-400">
				<Sparkles class="h-4 w-4" />
			</span>
			<div class="min-w-0">
				<h3 class="truncate text-sm font-bold tracking-tight text-fg">
					{plan
						? `Luxmc ${plan === "pro" ? "Pro" : plan === "plus" ? "Plus" : "Free"}`
						: uiText(membershipState.error ? "refinement.planUnavailable" : "refinement.planLoading")}
				</h3>
				{#if plan && benefits}
					<p class="truncate text-[11px] text-fg-muted">
						{#if membershipState.paid && membershipState.current?.expiresAt}
							{uiText("membershipPanel.activeUntil", {
								date: new Date(membershipState.current.expiresAt * 1000).toLocaleDateString(currentUiLocale()),
								collections: membershipState.current.collections,
								presets: membershipState.current.presets
							})}
						{:else}
							{uiText("membershipPanel.free")}
						{/if}
					</p>
				{/if}
			</div>
		</div>
		{#if isOwner}
			<span class="inline-flex shrink-0 items-center gap-1 rounded-lg border border-warning/30 bg-warning/10 px-2.5 py-0.5 text-[10px] font-bold uppercase tracking-wider text-warning">
				<Crown class="h-3 w-3" />
				Owner
			</span>
		{/if}
	</div>

	{#if plan && benefits}
		<div class="grid grid-cols-2 gap-2.5">
			<div class="relative rounded-xl border border-fg/[0.08] bg-bg/55 p-3.5">
				<Star class="absolute right-3 top-3 h-4 w-4 text-fg-subtle/70" />
				<strong class="block text-xl font-extrabold leading-none tabular-nums text-brand-400">{benefits.favourites}</strong>
				<span class="mt-1.5 block text-[11px] font-medium text-fg-muted">{uiText("membershipPanel.favourites")}</span>
			</div>
			<div class="relative rounded-xl border border-fg/[0.08] bg-bg/55 p-3.5">
				<Palette class="absolute right-3 top-3 h-4 w-4 text-fg-subtle/70" />
				<strong class="block text-xl font-extrabold leading-none tabular-nums text-brand-400">{benefits.accents.length}</strong>
				<span class="mt-1.5 block text-[11px] font-medium text-fg-muted">{uiText("membershipPanel.palettes")}</span>
			</div>
		</div>

		<p class="text-[11px] leading-relaxed text-fg-muted">
			{plan === "pro"
				? uiText("proCards.benefits")
				: plan === "plus"
					? uiText("membershipPanel.plus")
					: uiText("refinement.freePlan")}
		</p>
		{#if !isOwner}
			<SegmentedControl
				options={[
					{ value: "monthly", label: uiText("membershipPanel.periodMonthly") },
					{ value: "annual", label: uiText("membershipPanel.periodAnnual") }
				]}
				value={billingPeriod}
				onChange={(value) => (billingPeriod = value as BillingPeriod)}
				ariaLabel={uiText("membershipPanel.periodLabel")}
			/>
			<p class="text-[11px] font-medium text-fg-muted">
				{uiText(billingPeriod === "annual" ? "membershipPanel.pricesAnnual" : "membershipPanel.prices", {
					plus: formatPlanPrice("plus", currentUiLocale(), billingPeriod),
					pro: formatPlanPrice("pro", currentUiLocale(), billingPeriod)
				})}
			</p>
		{/if}
	{:else}
		<p class="text-xs leading-5 text-fg-muted" role="status">
			{uiText(membershipState.error ? "refinement.planRetryHint" : "refinement.planLoadingHint")}
		</p>
	{/if}

	<div class="space-y-2">
		<button
			type="button"
			class="flex h-10 w-full cursor-pointer items-center justify-center gap-2 rounded-xl border border-fg/[0.12] bg-bg-elevated/90 px-4 text-xs font-semibold text-fg transition-colors hover:border-brand-400/45 hover:bg-bg-subtle disabled:opacity-50"
			disabled={opening}
			onclick={() => portal()}
		>
			<ExternalLink class="h-3.5 w-3.5 text-fg-muted" />
			{uiText(opening ? "membershipPanel.opening" : "membershipPanel.portal")}
		</button>
		{#if isOwner && canManage && !hideOwnerPortal}
			<button
				type="button"
				class="flex h-10 w-full cursor-pointer items-center justify-center gap-2 rounded-xl bg-brand-500 px-4 text-xs font-semibold text-brand-foreground transition-colors hover:bg-brand-400 disabled:opacity-50"
				disabled={opening}
				onclick={() => portal(true)}
			>
				{uiText("membershipPanel.owner")}
			</button>
		{/if}
	</div>

	{#if membershipState.error}
		<div class="flex items-center justify-between gap-2 rounded-xl border border-danger/25 bg-danger/10 px-3 py-2">
			<p class="text-xs text-danger" role="status">{membershipState.error}</p>
			<button type="button" class={button({ variant: "ghost", size: "sm" })} onclick={() => membershipState.refresh()}>
				{uiText("membershipPanel.refresh")}
			</button>
		</div>
	{/if}

	{#if membershipState.paid}
		<div class="space-y-2.5 border-t border-fg/[0.08] pt-3.5">
			<div class="flex items-center justify-between gap-2">
				<p class="text-xs font-medium text-fg-muted">{uiText("membershipPanel.synced")}</p>
				<span class="rounded-lg border border-fg/[0.08] bg-bg/55 px-2 py-0.5 font-mono text-[10px] font-semibold text-fg-muted tabular-nums">
					{membershipState.presets.length}/{membershipState.current?.presets}
				</span>
			</div>
			<div class="flex gap-2">
				<input
					aria-label={uiText("membershipPanel.presetName")}
					bind:value={name}
					maxlength="40"
					placeholder={uiText("membershipPanel.presetPlaceholder")}
					class="h-9 min-w-0 flex-1 rounded-xl border border-fg/[0.1] bg-bg-elevated px-3 text-xs text-fg outline-none placeholder:text-fg-subtle transition-colors focus:border-brand-500/70"
				/>
				<button
					type="button"
					aria-label={uiText("membershipPanel.savePreset")}
					class="grid h-9 w-9 shrink-0 cursor-pointer place-items-center rounded-xl border border-fg/[0.1] bg-bg-elevated text-fg transition-colors hover:border-brand-400/45 hover:bg-bg-subtle disabled:opacity-45"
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
			{#if membershipState.presets.length > 0}
				<div class="space-y-1.5">
					{#each membershipState.presets as preset (preset.id)}
						<div class="flex items-center gap-2 rounded-xl border border-fg/[0.08] bg-bg/50 px-2 py-1.5">
							<button
								type="button"
								class="min-w-0 flex-1 cursor-pointer truncate px-2 text-left text-xs font-medium text-fg transition-colors hover:text-brand-400"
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
		</div>
	{/if}
</section>
