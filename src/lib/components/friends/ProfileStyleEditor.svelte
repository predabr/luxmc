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
	import ProfileSignature from "$lib/components/ui/ProfileSignature.svelte";
	import ProfileBanner from "$lib/components/friends/ProfileBanner.svelte";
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
	const tierLabel = $derived(
		plan === "pro" ? t("planProfile.tierPro") : plan === "plus" ? t("planProfile.tierPlus") : t("planProfile.tierFree")
	);

	function allowed(group: (typeof allGroups)[number], option: string) {
		return (profileBenefits[plan][group.benefit] as readonly string[]).includes(option);
	}

	function fallback(event: Event) {
		const image = event.currentTarget as HTMLImageElement;
		if (!image.src.endsWith("/grass_head.png")) image.src = "/grass_head.png";
	}
</script>

{#snippet avatar(size: string)}
	<span data-profile-avatar class="flex shrink-0 items-center justify-center rounded-[8px] bg-bg-elevated font-semibold text-fg {size}">
		{#if previewImage}
			<img src={previewImage} alt="" decoding="async" onerror={fallback} class="h-full w-full rounded-[inherit] object-cover" />
		{:else}
			{initials}
		{/if}
	</span>
{/snippet}

<section class="signature-studio space-y-4 rounded-[12px] border border-fg/[0.07] bg-fg/[0.025] p-4 sm:p-5">
	<header class="flex flex-wrap items-center justify-between gap-2 pb-1">
		<div>
			<h3 class="flex items-center gap-2 text-sm font-semibold tracking-tight text-fg">
				<Sparkles class="h-4 w-4 text-brand-400" />
				{t("planProfile.title")}
			</h3>
			<p class="mt-0.5 text-xs text-fg-muted">{t("planProfile.studioSubtitle")}</p>
		</div>
		<span class="rounded-[8px] bg-brand-500/15 px-2.5 py-1 text-[11px] font-medium text-brand-300">
			Luxmc {tierLabel}
		</span>
	</header>

	<div class="grid grid-cols-3 gap-1 rounded-[10px] border border-fg/[0.07] bg-bg/70 p-1">
		<button
			type="button"
			onclick={() => (activeCategory = "theme")}
			class="cursor-pointer !rounded-[8px] px-2.5 py-1.5 text-xs font-medium transition-colors {activeCategory === 'theme'
				? 'bg-bg-elevated text-fg shadow-sm'
				: 'text-fg-muted hover:bg-fg/[0.04] hover:text-fg'}"
		>
			{t("planProfile.tabTheme")}
		</button>
		<button
			type="button"
			onclick={() => (activeCategory = "effects")}
			class="cursor-pointer !rounded-[8px] px-2.5 py-1.5 text-xs font-medium transition-colors {activeCategory === 'effects'
				? 'bg-bg-elevated text-fg shadow-sm'
				: 'text-fg-muted hover:bg-fg/[0.04] hover:text-fg'}"
		>
			{t("planProfile.tabEffects")}
		</button>
		<button
			type="button"
			onclick={() => (activeCategory = "layout")}
			class="cursor-pointer !rounded-[8px] px-2.5 py-1.5 text-xs font-medium transition-colors {activeCategory === 'layout'
				? 'bg-bg-elevated text-fg shadow-sm'
				: 'text-fg-muted hover:bg-fg/[0.04] hover:text-fg'}"
		>
			{t("planProfile.tabLayout")}
		</button>
	</div>

	{#each visibleGroups as group (group.key)}
		<fieldset class="min-w-0 space-y-2.5">
			<legend class="text-xs font-medium text-fg-muted">{t(`planProfile.${group.key}`)}</legend>
			<div class="grid grid-cols-2 gap-2 sm:grid-cols-4">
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
						class="signature-option relative cursor-pointer overflow-hidden rounded-[10px] border p-1.5 text-left text-xs transition-all duration-200 hover:-translate-y-0.5 hover:shadow-[0_14px_34px_rgb(var(--bg-overlay)/0.5)] disabled:opacity-55 {selected
							? 'border-brand-400/60 bg-brand-500/15 ring-1 ring-brand-400/25'
							: 'border-fg/[0.08] bg-bg/65 hover:border-fg/20 hover:bg-bg/85'}"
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
								{#each [0, 1, 2] as tileIndex (tileIndex)}
									<span class="showcase-layout-tile">
										<span class="showcase-layout-icon"></span>
										<span class="showcase-layout-line"></span>
									</span>
								{/each}
							</div>
						{:else}
							<ProfileSignature signature={{ ...defaultProfileStyle, accent: value.accent, [group.key]: option }} class="signature-mini block">
								<div data-profile-banner class="signature-sample relative isolate mb-2 overflow-hidden rounded-[8px] border border-fg/[0.1] bg-bg-elevated shadow-[inset_0_1px_0_rgb(var(--fg)/0.08),0_10px_24px_rgb(var(--bg-overlay)/0.42)]">
									{#if previewBanner}
										<ProfileBanner src={previewBanner} variant="card" />
									{:else}
										<div data-profile-banner class="pointer-events-none absolute inset-0 -z-10 overflow-hidden">
											<div class="signature-cover-lines" aria-hidden="true"></div>
										</div>
									{/if}
									<div data-profile-heading class="relative z-10 isolate flex min-h-14 items-center gap-2.5 overflow-visible px-2.5 py-2.5">
										{@render avatar("h-9 w-9 text-[10px]")}
										<div class="min-w-0 flex-1">
											<span data-profile-name class="block truncate text-[10px] font-semibold">{previewName || "Luxmc"}</span>
											<span data-profile-skeleton class="mt-1 block h-1.5 w-10 rounded-full bg-fg/10"></span>
										</div>
									</div>
									{#if group.key === "accent"}
										<span class="signature-swatch relative z-10 block h-1.5" aria-hidden="true"></span>
									{/if}
								</div>
							</ProfileSignature>
						{/if}
						<span class="flex w-full items-center gap-1 px-0.5">
							<span class="min-w-0 flex-1 truncate text-[11px] font-medium text-fg">{t(`planProfile.${group.key}_${option}`)}</span>
							{#if !enabled}
								<LockKeyhole class="h-3 w-3 shrink-0 text-fg-subtle" />
							{:else if selected}
								<Check class="h-3 w-3 shrink-0 text-brand-400" />
							{/if}
						</span>
					</button>
				{/each}
			</div>
		</fieldset>
	{/each}

	<footer class="flex flex-wrap items-center justify-between gap-3 border-t border-fg/[0.07] pt-3">
		<p class="max-w-md text-[11px] leading-relaxed text-fg-muted">{t("planProfile.expiry")}</p>
		<button
			type="button"
			disabled={disabled}
			class="inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-[10px] px-2.5 text-xs font-medium text-fg-muted transition-colors hover:bg-fg/[0.06] hover:text-fg disabled:opacity-45"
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
		gap: 4px;
		min-height: 52px;
		margin-bottom: 6px;
		padding: 6px;
		border: 1px solid rgb(var(--fg) / 0.08);
		border-radius: 8px;
		background: rgb(var(--bg-elevated));
	}
	.showcase-layout-tile {
		display: flex;
		align-items: center;
		gap: 4px;
		min-width: 0;
		padding: 4px;
		border-radius: 5px;
		background: rgb(var(--fg) / 0.05);
	}
	.showcase-layout-icon {
		width: 10px;
		height: 10px;
		flex-shrink: 0;
		border-radius: 3px;
		background: rgb(var(--brand-400) / 0.55);
	}
	.showcase-layout-line {
		height: 4px;
		flex: 1;
		min-width: 0;
		border-radius: 999px;
		background: rgb(var(--fg) / 0.18);
	}
	.showcase-layout-mini--spotlight {
		grid-template-columns: repeat(2, minmax(0, 1fr));
	}
	.showcase-layout-mini--spotlight > .showcase-layout-tile:first-child {
		grid-column: 1 / -1;
		background: rgb(var(--brand-500) / 0.14);
	}
	.showcase-layout-mini--poster > .showcase-layout-tile {
		flex-direction: column;
		align-items: flex-start;
		justify-content: space-between;
	}
	.showcase-layout-mini--poster .showcase-layout-icon {
		width: 100%;
		height: 16px;
	}
	.showcase-layout-mini--poster .showcase-layout-line {
		width: 72%;
		flex: none;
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

	.signature-studio {
		background:
			radial-gradient(ellipse 70% 46% at 12% 0%, rgb(var(--brand-500) / 0.1), transparent 66%),
			radial-gradient(ellipse 60% 40% at 92% 100%, rgb(var(--amethyst-500) / 0.07), transparent 64%),
			rgb(var(--fg) / 0.025);
	}
	.signature-sample {
		background:
			radial-gradient(ellipse 90% 110% at 16% 0%, color-mix(in srgb, var(--profile-accent), transparent 58%), transparent 68%),
			radial-gradient(ellipse 80% 100% at 88% 100%, color-mix(in srgb, var(--profile-accent-2), transparent 64%), transparent 70%),
			linear-gradient(145deg, rgb(var(--bg-elevated)), rgb(var(--bg-overlay)));
	}
	.signature-sample::after {
		content: "";
		position: absolute;
		inset: 0;
		pointer-events: none;
		background:
			linear-gradient(180deg, rgb(var(--fg) / 0.08), transparent 38%, rgb(var(--bg-overlay) / 0.3)),
			repeating-linear-gradient(115deg, transparent 0 22px, rgb(var(--fg) / 0.02) 22px 23px);
	}
	.signature-cover-lines {
		background:
			linear-gradient(118deg, transparent 18%, color-mix(in srgb, var(--profile-accent), transparent 72%) 42%, transparent 62%),
			repeating-linear-gradient(135deg, transparent 0 24px, color-mix(in srgb, var(--profile-accent), transparent 86%) 24px 25px);
	}
	.signature-swatch {
		background: linear-gradient(96deg, var(--profile-accent-deep, var(--profile-accent)), var(--profile-accent) 38%, color-mix(in srgb, var(--profile-accent), white 48%) 52%, var(--profile-accent-2));
		box-shadow: 0 -6px 18px color-mix(in srgb, var(--profile-accent), transparent 62%);
	}
	.showcase-layout-mini {
		background:
			radial-gradient(ellipse 90% 110% at 14% 0%, rgb(var(--brand-500) / 0.16), transparent 66%),
			linear-gradient(150deg, rgb(var(--bg-elevated)), rgb(var(--bg-overlay)));
		box-shadow: inset 0 1px 0 rgb(var(--fg) / 0.07), 0 10px 24px rgb(var(--bg-overlay) / 0.4);
	}
	.showcase-layout-tile {
		background: linear-gradient(150deg, rgb(var(--fg) / 0.09), rgb(var(--fg) / 0.035));
		border: 1px solid rgb(var(--fg) / 0.07);
	}
	.showcase-layout-icon {
		background: linear-gradient(145deg, rgb(var(--brand-200)), rgb(var(--brand-500)) 58%, rgb(var(--amethyst-400)));
		box-shadow: 0 4px 12px rgb(var(--brand-500) / 0.42);
	}
	@media (prefers-reduced-motion: reduce) {
		.signature-option { transition: none; }
		.signature-option:hover { transform: none; }
	}
</style>
