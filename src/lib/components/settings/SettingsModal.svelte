<script lang="ts">
	import { fade, scale } from "svelte/transition";
	import { cubicOut } from "svelte/easing";
	import { appState } from "$lib/stores/app.svelte";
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
		transition:fade={{ duration: 140 }}
		onclick={(e) => {
			if (e.target === e.currentTarget) appState.closeSettings();
		}}
		onkeydown={(e) => {
			if (e.key === "Escape") appState.closeSettings();
		}}
	>
		<div
			class="settings-floating-dialog relative h-[min(82vh,680px)] w-full max-w-[940px] overflow-hidden rounded-2xl border border-fg/[0.14] bg-bg-elevated shadow-[0_28px_80px_rgb(0_0_0/0.65)]"
			transition:scale={{ start: 0.96, duration: 170, easing: cubicOut }}
		>
			<SettingsPage modal={true} onClose={() => appState.closeSettings()} />
		</div>
	</div>
{/if}
