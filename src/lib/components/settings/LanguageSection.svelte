<script lang="ts">
import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { Globe } from "lucide-svelte";
	import { setLocale } from "$lib/stores/persistence.svelte";

	type Props = {
		selectedLanguage: string;
		onLanguageChange: (lang: string) => void;
	};

	let { selectedLanguage, onLanguageChange }: Props = $props();

	function handleChange() {
		setLocale(selectedLanguage === 'pt-BR' ? 'pt-BR' : selectedLanguage === 'es' ? 'es' : 'en');
		onLanguageChange(selectedLanguage);
	}
</script>

<div>
	<div class="mb-2 text-[13px] font-semibold text-fg">{uiText("settings.language")}</div>
	<div class="flex items-center justify-between gap-6 border-t border-border/60 py-4 text-left">
		<div class="flex items-center gap-3">
			<div class="flex h-9 w-9 shrink-0 items-center justify-center rounded-md border border-border bg-bg-subtle text-fg-muted">
				<Globe class="w-4 h-4" />
			</div>
			<div>
				<div class="text-[13px] font-semibold text-fg">{uiText("settings.language")}</div>
				<div class="mt-0.5 text-xs text-fg-muted">{uiText("ui.473da15829a892f3")}</div>
			</div>
		</div>
		<select
			bind:value={selectedLanguage}
			onchange={handleChange}
			class="h-9 shrink-0 cursor-pointer rounded-md border border-border bg-bg-subtle px-2.5 text-left text-[13px] font-medium text-fg outline-none transition-colors focus:border-brand-500"
		>
			<option value="pt-BR">Português (Brasil)</option>
			<option value="en">{uiText("ui.1448ee070f465dc3")}</option>
			<option value="es">{uiText("ui.94b382b61b9dde0f")}</option>
		</select>
	</div>
</div>
