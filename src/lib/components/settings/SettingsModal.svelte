<script lang="ts">
	import { fade, scale } from "svelte/transition";
	import { cubicOut } from "svelte/easing";
	import { appState } from "$lib/stores/app.svelte";
	import { runtimePlatform } from "$lib/stores/platform.svelte";
	import { useTranslation } from "$lib/i18n/useTranslation.svelte";
	import SettingsPage from "../../../routes/settings/+page.svelte";

	const { t } = useTranslation();

	function handleKeydown(event: KeyboardEvent) {
		if ((event.ctrlKey || event.metaKey) && event.key === ",") {
			event.preventDefault();
			if (appState.showSettingsModal) appState.closeSettings();
			else appState.openSettings();
			return;
		}
		if (event.key === "Escape" && appState.showSettingsModal) {
			event.preventDefault();
			appState.closeSettings();
		}
	}
</script>

<svelte:window onkeydown={handleKeydown} />

{#if appState.showSettingsModal}
	<div
		class="fixed inset-0 z-[90] flex items-center justify-center bg-black/65 p-4 sm:p-6"
		role="dialog"
		aria-modal="true"
		aria-label={t("settings.modalTitle")}
		tabindex="-1"
		transition:fade={{ duration: 110 }}
		onclick={(e) => {
			if (e.target === e.currentTarget) appState.closeSettings();
		}}
		onkeydown={(e) => {
			if (e.key === "Escape") appState.closeSettings();
		}}
	>
		<div
			class="settings-floating-dialog relative h-[min(86vh,720px)] w-full max-w-[980px] overflow-hidden rounded-xl border border-border bg-bg-elevated shadow-elevated"
			transition:scale={{ start: runtimePlatform.isLinux ? 1 : 0.985, duration: runtimePlatform.isLinux ? 90 : 120, easing: cubicOut }}
		>
			<SettingsPage modal={true} onClose={() => appState.closeSettings()} />
		</div>
	</div>
{/if}
