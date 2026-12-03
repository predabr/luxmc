<script lang="ts">
	import {
		profileShowcaseLayouts,
		profileAccents,
		profileCardBackgrounds,
		profileEffects,
		profileAmbientEffects,
		profileFrameDetails,
		profileFrames,
		profileLayouts,
		profileBenefits,
		defaultProfileStyle,
		type ProfilePlan,
		type ProfileStyle
	} from "$lib/utils/profileStyle";
	import { translateUi as t } from "$lib/i18n/useTranslation.svelte";
	import { button } from "$lib/components/ui/button";
	import ProfileSignature from "$lib/components/ui/ProfileSignature.svelte";
	import { planPrompt } from "$lib/stores/planPrompt.svelte";
	import { Check, LockKeyhole, RotateCcw, Sparkles } from "lucide-svelte";

	let {
		value = $bindable(),
		plan,
		disabled = false,
		previewName = "Luxmc",
		previewImage = "",
		previewBanner = ""
	}: {
		value: ProfileStyle;
		plan: ProfilePlan;
		disabled?: boolean;
		previewName?: string;
		previewImage?: string;
		previewBanner?: string;
	} = $props();

	let activeCategory = $state<"theme" | "effects" | "layout">("theme");

	const allGroups = [
		{ category: "theme", key: "accent", values: profileAccents, benefit: "accents" },
		{ category: "theme", key: "frame", values: profileFrames, benefit: "frames" },
		{ category: "theme", key: "frameDetail", values: profileFrameDetails, benefit: "frameDetails" },
		{ category: "effects", key: "effect", values: profileEffects, benefit: "effects" },
		{ category: "effects", key: "ambientEffect", values: profileAmbientEffects, benefit: "ambientEffects" },
		{ category: "layout", key: "cardBackground", values: profileCardBackgrounds, benefit: "cardBackgrounds" },
		{ category: "layout", key: "layout", values: profileLayouts, benefit: "layouts" },
		{ category: "layout", key: "showcaseLayout", values: profileShowcaseLayouts, benefit: "showcaseLayouts" }
	] as const;

	const visibleGroups = $derived(allGroups.filter((g) => g.category === activeCategory));
	const initials = $derived(Array.from(previewName || "Luxmc").slice(0, 2).join("").toUpperCase());

	function allowed(group: (typeof allGroups)[number], option: string) {
		return (profileBenefits[plan][group.benefit] as readonly string[]).includes(option);
	}

	function fallback(event: Event) {
		const image = event.currentTarget as HTMLImageElement;
		if (!image.src.endsWith("/grass_head.png")) image.src = "/grass_head.png";
	}
</script>

{#snippet avatar(size: string)}
	<span data-profile-avatar class="flex shrink-0 items-center justify-center rounded-sm bg-bg-elevated font-semibold text-fg {size}">
		{#if previewImage}
			<img src={previewImage} alt="" decoding="async" onerror={fallback} class="h-full w-full rounded-[inherit] object-cover" />
		{:else}
			{initials}
		{/if}
	</span>
{/snippet}

<section class="signature-studio space-y-4 rounded-md border border-fg/10 bg-bg-subtle/35 p-4 sm:p-5">
	<header class="flex flex-wrap items-center justify-between gap-2 border-b border-fg/[0.08] pb-3">
		<div>
			<p class="flex items-center gap-1.5 text-[10px] font-bold uppercase tracking-[0.18em] text-brand-400">
				<Sparkles class="h-3.5 w-3.5" />
				{t("planProfile.title")}
			</p>
			<p class="mt-0.5 text-xs text-fg-muted">Personalize molduras, cores de destaque, auras e fundo do cartão.</p>
		</div>
		<span class="rounded-xs border border-brand-400/30 bg-brand-500/12 px-2.5 py-1 text-[10px] font-bold uppercase tracking-wider text-brand-300">
			Luxmc {plan === "free" ? "Free" : plan === "plus" ? "Plus" : "Pro"}
		</span>
	</header>

	<div class="grid grid-cols-3 gap-1 rounded-sm border border-fg/10 bg-bg/50 p-1">
		<button
			type="button"
			onclick={() => (activeCategory = "theme")}
			class="cursor-pointer rounded-xs px-2.5 py-1.5 text-xs font-semibold transition-colors {activeCategory === 'theme'
				? 'bg-brand-500/18 text-fg'
				: 'text-fg-muted hover:text-fg'}"
		>
			Cores & Molduras
		</button>
		<button
			type="button"
			onclick={() => (activeCategory = "effects")}
			class="cursor-pointer rounded-xs px-2.5 py-1.5 text-xs font-semibold transition-colors {activeCategory === 'effects'
				? 'bg-brand-500/18 text-fg'
				: 'text-fg-muted hover:text-fg'}"
		>
			Efeitos & Auras
		</button>
		<button
			type="button"
			onclick={() => (activeCategory = "layout")}
			class="cursor-pointer rounded-xs px-2.5 py-1.5 text-xs font-semibold transition-colors {activeCategory === 'layout'
				? 'bg-brand-500/18 text-fg'
				: 'text-fg-muted hover:text-fg'}"
		>
			Cartão & Vitrine
		</button>
	</div>

	{#each visibleGroups as group (group.key)}
		<fieldset class="min-w-0 space-y-2">
			<legend class="text-[11px] font-bold uppercase tracking-wider text-fg-subtle">{t(`planProfile.${group.key}`)}</legend>
			<div class="grid grid-cols-3 gap-2 sm:grid-cols-4">
				{#each group.values as option}
					{@const enabled = allowed(group, option)}
					{@const proOnly = !(profileBenefits.plus[group.benefit] as readonly string[]).includes(option)}
					{@const selected =
						(value[group.key] ??
							(group.key === "showcaseLayout"
								? "grid"
								: ["cardBackground", "frameDetail", "ambientEffect"].includes(group.key)
									? "none"
									: undefined)) === option}
					<button
						type="button"
						aria-label={`${t(`planProfile.${group.key}`)}: ${t(`planProfile.${group.key}_${option}`)}`}
						aria-pressed={selected}
						disabled={disabled}
						title={enabled ? t("planProfile.available") : t(proOnly ? "planProfile.requiresPro" : "planProfile.requiresPlus")}
						class="signature-option relative cursor-pointer overflow-hidden rounded-sm border p-1.5 text-left text-xs transition-colors disabled:opacity-55 {selected
							? 'border-brand-400/65 bg-brand-500/14'
							: 'border-fg/12 bg-bg/60 hover:border-brand-400/40'}"
						onclick={() => {
							if (disabled) return;
							if (enabled) {
								value = {
									...value,
									[group.key]: option,
									...(group.key === "ambientEffect" && option !== "none"
										? { effect: "none" as const }
										: group.key === "effect" && option !== "none"
											? { ambientEffect: "none" as const }
											: {})
								};
							} else {
								planPrompt.open(t(proOnly ? "planProfile.requiresPro" : "planPrompt.style"), proOnly ? "pro" : "plus");
							}
						}}
					>
						{#if group.key === "showcaseLayout"}
							<div class="showcase-layout-mini showcase-layout-mini--{option}" aria-hidden="true">
								{#each [1, 2, 3] as number}
									<span><img src="/grass_block.png" alt="" /><span>0{number}</span></span>
								{/each}
							</div>
						{:else}
							<ProfileSignature signature={{ ...defaultProfileStyle, accent: value.accent, [group.key]: option }} class="signature-mini block">
								<div class="signature-sample mb-2 overflow-hidden rounded-lg border border-fg/12 bg-bg-elevated shadow-sm">
									<div data-profile-banner class="h-6 overflow-hidden">
										{#if previewBanner}
											<img src={previewBanner} alt="" loading="lazy" class="h-full w-full object-cover" />
										{:else}
											<div class="signature-cover-lines" aria-hidden="true"></div>
										{/if}
									</div>
									<div data-profile-heading class="relative isolate flex min-h-14 items-center gap-2.5 overflow-visible px-2.5 py-2">
										{#if group.key === "cardBackground" && option === "cover"}
											<div class="pointer-events-none absolute inset-0 -z-10 bg-gradient-to-br from-brand-500/25 via-transparent to-info/20">
												{#if previewBanner}
													<img src={previewBanner} alt="" loading="lazy" class="h-full w-full object-cover opacity-40" />
												{/if}
											</div>
										{/if}
										{@render avatar("h-8 w-8 text-[10px]")}
										<div class="min-w-0 flex-1">
											<span data-profile-name class="block truncate text-[10px] font-bold">{previewName || "Luxmc"}</span>
											<span class="mt-0.5 block h-1.5 w-10 rounded-full bg-fg/12"></span>
										</div>
									</div>
									{#if group.key === "accent"}
										<span class="signature-swatch block h-1.5" aria-hidden="true"></span>
									{/if}
								</div>
							</ProfileSignature>
						{/if}
						<span class="flex w-full items-center gap-1 px-0.5">
							<span class="min-w-0 flex-1 truncate text-[10px] font-semibold">{t(`planProfile.${group.key}_${option}`)}</span>
							{#if !enabled}
								<LockKeyhole class="h-2.5 w-2.5 shrink-0 text-fg-subtle" />
							{:else if selected}
								<Check class="h-2.5 w-2.5 shrink-0 text-brand-400" />
							{/if}
						</span>
					</button>
				{/each}
			</div>
		</fieldset>
	{/each}

	<footer class="flex flex-wrap items-center justify-between gap-3 border-t border-fg/[0.08] pt-3">
		<p class="max-w-md text-[11px] text-fg-muted">{t("planProfile.expiry")}</p>
		<button
			type="button"
			disabled={disabled}
			class={button({ variant: "ghost", size: "sm" })}
			onclick={() => (value = { ...defaultProfileStyle, frameDetail: "none", cardBackground: "none" })}
		>
			<RotateCcw class="h-3.5 w-3.5" />
			{t("planProfile.reset")}
		</button>
	</footer>
</section>

<style>
	.showcase-layout-mini {
		display: grid;
		grid-template-columns: repeat(3, minmax(0, 1fr));
		gap: 3px;
		min-height: 48px;
		margin-bottom: 6px;
		padding: 5px;
		border: 1px solid rgb(var(--fg) / 0.1);
		border-radius: 6px;
		background: rgb(var(--bg-elevated));
	}
	.showcase-layout-mini > span {
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 3px;
		min-width: 0;
		border-radius: 4px;
		background: rgb(var(--brand-500) / 0.12);
		font-size: 8px;
	}
	.showcase-layout-mini img {
		width: 13px;
		height: 13px;
		object-fit: contain;
	}
	.showcase-layout-mini--spotlight {
		grid-template-columns: repeat(2, minmax(0, 1fr));
	}
	.showcase-layout-mini--spotlight > span:first-child {
		grid-column: 1 / -1;
	}
	.showcase-layout-mini--poster > span {
		flex-direction: column;
	}
	.signature-cover-lines {
		position: absolute;
		pointer-events: none;
		inset: -50%;
		background: repeating-linear-gradient(135deg, transparent 0 24px, color-mix(in srgb, var(--profile-accent), transparent 84%) 24px 25px);
		transform: rotate(-12deg);
	}
	.signature-swatch {
		background: linear-gradient(135deg, var(--profile-accent), color-mix(in oklab, var(--profile-accent), rgb(var(--bg-elevated)) 60%));
	}
</style>
