<script lang="ts">
    import { button as launcherButton } from "$lib/components/ui/button";
    import { portal } from "$lib/actions/portal";
    import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { X } from "lucide-svelte";

	let {
		imageUrl,
		title = null,
		description = null,
		onClose
	}: {
		imageUrl: string;
		title?: string | null;
		description?: string | null;
		onClose: () => void;
	} = $props();
    let closing = $state(false);
    function requestClose() {
        if (closing) return;
        closing = true;
        const reduced = typeof matchMedia !== "undefined" && matchMedia("(prefers-reduced-motion: reduce)").matches;
        setTimeout(onClose, reduced ? 0 : 150);
    }

</script>

<svelte:window onkeydown={(e) => { if (e.key === 'Escape') requestClose(); }} />

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
	use:portal
	class="modal-backdrop fixed inset-0 z-[999999] bg-bg-overlay/90 flex flex-col items-center justify-center p-4 sm:p-6 cursor-pointer {closing ? 'modal-closing' : ''}"
	onclick={requestClose}
>
	<div role="dialog" aria-modal="true" aria-label={title || uiText("modDetail.screenshot")} tabindex="-1" class="modal-panel relative max-w-5xl max-h-[92dvh] flex flex-col items-center cursor-default" onclick={(e) => e.stopPropagation()}>
		<button
			type="button"
			class={launcherButton({ variant: "secondary", size: "icon", class: "absolute -top-14 right-0 h-11 w-11" })}
			aria-label={uiText("common.close")}
			onclick={requestClose}
		>
			<X class="w-6 h-6" />
		</button>
		<img loading="lazy" decoding="async"
			src={imageUrl}
			alt={title || uiText("modDetail.screenshot")}
			class="max-w-full max-h-[76dvh] object-contain rounded-2xl shadow-2xl border border-fg/15 bg-bg-elevated"
			onerror={(e) => { (e.currentTarget as HTMLImageElement).src = '/cinema/forest.webp'; }}
		/>
		{#if title}
			<div class="mt-4 text-center">
				<h3 class="text-base font-bold text-fg">{title}</h3>
				{#if description}
					<p class="text-[13px] leading-relaxed text-fg/65 mt-1.5 max-w-xl">{description}</p>
				{/if}
			</div>
		{/if}
	</div>
</div>

<style>
    .modal-backdrop { animation: detail-backdrop-in 160ms ease-out; }
    .modal-panel { animation: detail-panel-in 180ms cubic-bezier(0.22, 1, 0.36, 1); }
    .modal-closing.modal-backdrop { animation: detail-backdrop-out 150ms ease-in forwards; }
    .modal-closing .modal-panel { animation: detail-panel-out 150ms ease-in forwards; }
    @keyframes detail-backdrop-in { from { opacity: 0; } to { opacity: 1; } }
    @keyframes detail-backdrop-out { from { opacity: 1; } to { opacity: 0; } }
    @keyframes detail-panel-in { from { opacity: 0; transform: translateY(8px) scale(0.97); } to { opacity: 1; transform: translateY(0) scale(1); } }
    @keyframes detail-panel-out { from { opacity: 1; transform: translateY(0) scale(1); } to { opacity: 0; transform: translateY(6px) scale(0.97); } }
    @media (prefers-reduced-motion: reduce) { .modal-backdrop, .modal-panel, .modal-closing.modal-backdrop, .modal-closing .modal-panel { animation: none; } }
</style>
