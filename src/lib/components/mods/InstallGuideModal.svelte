<script lang="ts">
import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
    import { button as launcherButton } from "$lib/components/ui/button";
    import { portal } from "$lib/actions/portal";
    import { focusTrap } from "$lib/utils/focusTrap";
	import { X, HelpCircle } from "lucide-svelte";

	let { onClose }: { onClose: () => void } = $props();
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
	class="modal-backdrop fixed inset-0 z-[999999] bg-bg-overlay/80 flex items-center justify-center p-4 sm:p-6 cursor-pointer {closing ? 'modal-closing' : ''}"
	onclick={requestClose}
>
	<div role="dialog" aria-modal="true" aria-label={uiText("ui.655fb2b73364e8cf")} tabindex="-1" use:focusTrap class="modal-panel max-h-[calc(100dvh-2rem)] overflow-y-auto custom-scrollbar bg-bg-elevated border border-fg/10 rounded-3xl p-6 sm:p-7 max-w-lg w-full shadow-2xl space-y-5 cursor-default" onclick={(e) => e.stopPropagation()}>
		<div class="flex items-center justify-between border-b border-fg/5 pb-3">
			<div class="flex items-center gap-3 text-fg font-bold text-lg">
				<span class="grid h-11 w-11 shrink-0 place-items-center rounded-xl bg-brand-500/10"><HelpCircle class="w-6 h-6 text-brand-400" /></span>
				<span>{uiText("ui.655fb2b73364e8cf")}</span>
			</div>
			<button type="button" class={launcherButton({ variant: "ghost", size: "icon", class: "h-11 w-11 shrink-0" })} aria-label={uiText("common.close")} onclick={requestClose}>
				<X class="w-6 h-6" />
			</button>
		</div>
		<div class="text-sm text-fg/75 space-y-4 leading-relaxed">
			<p>{uiText("ui.64a83f7b3227dcdf")} <strong>{uiText("ui.e80f086fb0ca1156")}</strong> {uiText("ui.499561d0651881b0")}</p>
			<p>{uiText("ui.8208e3b6eb7b3c5a")} <strong>{uiText("mods.install")}</strong> {uiText("ui.dfbf3a14b058d399")} <strong>{uiText("settings.catVersions")}</strong>.</p>
			<p>{uiText("ui.fb48432b1f8a7b07")}</p>
			<p>{uiText("ui.d9dc783e81c1d42e")}</p>
		</div>
		<button
			type="button"
			class={launcherButton({ variant: "primary", size: "xl", class: "h-12 w-full text-[15px] rounded-xl" })}
			onclick={requestClose}
		>
			{uiText("ui.3f3f7d88e05abb17")}
		</button>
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
