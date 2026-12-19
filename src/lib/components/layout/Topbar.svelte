<script lang="ts">
import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
    import { button as launcherButton } from "$lib/components/ui/button";
    import { toast } from "$lib/stores/toasts.svelte";
    import { openPortal } from "$lib/api/deepLinks";
	import { Sun, Moon, Globe, Gauge, Zap, ExternalLink, Sparkles } from "lucide-svelte";
	import { account } from "$lib/stores/account.svelte";
	import { themeStore } from "$lib/stores/theme.svelte";
	import { settings } from "$lib/stores/settings.svelte";
	import { setLocale } from "$lib/stores/persistence.svelte";
	import { appState } from "$lib/stores/app.svelte";
	import { updaterStore } from "$lib/stores/updater.svelte";
	import { useTranslation } from "$lib/i18n/useTranslation.svelte";
	import AccountIndicator from "$lib/components/ui/AccountIndicator.svelte";

	const { t } = useTranslation();

	function cycleTheme() {
		const next = settings.value.theme === "default-light" ? "default-dark" : "default-light";
		settings.patch({ theme: next });
		themeStore.setTheme(next === "default-light" ? "light" : "dark");
	}

	function toggleLanguage() {
		const current = settings.value.language;
		const next = current === "en" ? "pt-BR" : current === "pt-BR" ? "es" : "en";
		void setLocale(next);
	}

	function togglePerformance() {
		appState.performanceMode = !appState.performanceMode;
		settings.patch({ performanceMode: appState.performanceMode });
	}
</script>

<header class="flex h-16 shrink-0 items-center justify-between gap-4 border-b border-border/60 bg-surface-content px-6">
	<div class="flex min-w-0 items-center gap-3">
		{#if account.value}
			<div class="flex min-w-0 items-center gap-2 text-sm">
				<span class="text-fg-muted">{t("home.playingAs") || "Logged in as"}</span>
				<span class="truncate font-semibold text-fg">{account.value.username}</span>
			</div>
		{:else}
			<div class="flex flex-col gap-0.5">
				<span class="text-sm font-bold tracking-tight text-fg">Luxmc</span>
				<span class="text-[10px] font-semibold uppercase tracking-wide text-fg-subtle">{uiText("ui.d04180ac10dfe21c")}</span>
			</div>
		{/if}
	</div>

	<div class="ml-auto flex items-center gap-2">
		{#if updaterStore.updateAvailable}
			<button
				type="button"
				onclick={() => {
					updaterStore.showModal = true;
				}}
				class={launcherButton({ variant: "secondary", size: "sm", class: "flex items-center gap-2" })}
				title={uiText("ui.1192fb8d62671020", {arg0: (updaterStore.latestVersion)})}
			>
				<Sparkles class="h-[18px] w-[18px] text-brand-500" />
				<span>{uiText("ui.5b6c369bff15e1a8")}{updaterStore.latestVersion} {uiText("ui.113b928fd873626a")}</span>
			</button>
		{/if}

		<button
			onclick={togglePerformance}
			class={launcherButton({ variant: appState.performanceMode ? "danger" : "secondary", size: "sm", class: "flex items-center gap-2" })}
			title={uiText("ui.9edb965dc1f0e59e")}
		>
			{#if appState.performanceMode}
				<Zap class="h-[18px] w-[18px]" />
				{uiText("ui.dc440f158581aa5e")}
			{:else}
				<Gauge class="h-[18px] w-[18px]" />
				{uiText("ui.c89982e1ed8c1a97")}
			{/if}
		</button>

		<button
			type="button"
			onclick={() => { void openPortal().catch(error => toast(String(error), "error")); }}
			class={launcherButton({ variant: "secondary", size: "sm", class: "flex items-center gap-1.5" })}
			title={uiText("ui.701927621c7b7dbf")}
		>
			<Globe class="h-[18px] w-[18px] text-fg-muted" />
			<span>{uiText("ui.58acfa2d9f26f747")}</span>
			<ExternalLink class="h-3 w-3 text-fg-subtle" />
		</button>

		<div class="mx-1 h-5 w-px bg-border"></div>

		<button
			onclick={toggleLanguage}
			class={launcherButton({ variant: "secondary", size: "sm", class: "flex items-center gap-1.5" })}
			title={settings.value.language === "en" ? "English" : settings.value.language === "es" ? "Español" : uiText("ui.d4ada8ec276411a1")}
		>
			<Globe class="h-[18px] w-[18px]" />
			<span>{settings.value.language === "en" ? "EN" : settings.value.language === "es" ? "ES" : "PT"}</span>
		</button>

		<button
			type="button"
			onclick={cycleTheme}
			aria-label={uiText("settings.appearanceOptions.toggleTheme")}
			title={uiText("settings.appearanceOptions.toggleTheme")}
			class={launcherButton({ variant: "secondary", size: "sm", class: "flex items-center justify-center" })}
		>
			{#if settings.value.theme !== "default-light"}
				<Moon class="h-[18px] w-[18px]" />
			{:else}
				<Sun class="h-[18px] w-[18px]" />
			{/if}
		</button>

		<div class="mx-1 h-5 w-px bg-border"></div>

		<div class="ml-1">
			<AccountIndicator />
		</div>
	</div>
</header>
