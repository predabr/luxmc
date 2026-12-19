<script lang="ts">
	import Heading from "$lib/components/ui/Heading.svelte";
	import Card from "$lib/components/ui/Card.svelte";
	import LogsViewer from "$lib/components/ui/LogsViewer.svelte";
	import { History } from "lucide-svelte";
	import { useTranslation } from "$lib/i18n/useTranslation.svelte";

	const { t } = useTranslation();
</script>

<div class="lux-page-enter mx-auto flex h-full w-full max-w-6xl flex-col gap-4 text-left">
	<header data-solid-surface class="product-header flex items-center gap-4 rounded-2xl border border-border bg-surface-card p-5 shadow-soft">
		<span class="grid h-12 w-12 shrink-0 place-items-center rounded-xl border border-brand-500/30 bg-brand-500/15 text-brand-400"><History class="h-6 w-6" /></span>
		<div class="min-w-0">
			<Heading>{t("logs.historyTitle")}</Heading>
			<p class="mt-1 text-sm leading-relaxed text-fg-muted">{t("logs.historyDesc")}</p>
		</div>
	</header>
	<Card data-solid-surface class="min-h-0 flex-1 rounded-2xl border-border bg-surface-card shadow-soft">
		<LogsViewer />
	</Card>
</div>
