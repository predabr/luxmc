<script lang="ts">
	import { onMount } from "svelte";
	import { goto } from "$app/navigation";
	import { LoaderCircle } from "lucide-svelte";
	import { translateUi as t } from "$lib/i18n/useTranslation.svelte";

	onMount(() => {
		goto("/");
	});
</script>

<div class="flex min-h-[60vh] items-center justify-center text-left" role="status" aria-label={t("common.loading")}>
	<LoaderCircle class="h-8 w-8 animate-spin text-brand-400" aria-hidden="true" />
</div>
