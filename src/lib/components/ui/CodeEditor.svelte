<script lang="ts">
	import { untrack } from "svelte";
	import type { EditorView } from "codemirror";
	import type { Compartment, EditorState } from "@codemirror/state";
	import LoadingSpinner from "./LoadingSpinner.svelte";

	type Props = {
		value: string;
		readOnly?: boolean;
		onChange?: (val: string) => void;
	};

	let { value = $bindable(), readOnly = false, onChange }: Props = $props();

	let container = $state<HTMLDivElement | null>(null);
	let loading = $state(true);
	let failed = $state(false);
	let view: EditorView | null = null;
	let readOnlyCompartment: Compartment | null = null;
	let editorState: typeof EditorState | null = null;
	let isUpdatingFromProp = false;

	$effect(() => {
		const el = container;
		if (!el) return;
		let cancelled = false;
		loading = true;
		failed = false;

		void (async () => {
			try {
				const [{ EditorView: EditorViewCtor, basicSetup }, { Compartment: CompartmentCtor, EditorState: EditorStateCtor }] =
					await Promise.all([import("codemirror"), import("@codemirror/state")]);
				if (cancelled) return;

				const updateListener = EditorViewCtor.updateListener.of((update) => {
					if (update.docChanged && !isUpdatingFromProp) {
						const newVal = update.state.doc.toString();
						value = newVal;
						onChange?.(newVal);
					}
				});

				const theme = EditorViewCtor.theme({
					"&": {
						backgroundColor: "rgb(var(--bg-elevated))",
						color: "rgb(var(--fg))",
						height: "100%",
						fontSize: "12px",
						fontFamily: "monospace"
					},
					".cm-content": {
						caretColor: "rgb(var(--brand-400))"
					},
					"&.cm-focused .cm-cursor": {
						borderLeftColor: "rgb(var(--brand-400))"
					},
					"&.cm-focused .cm-selectionBackground, ::selection": {
						backgroundColor: "rgb(var(--brand-500) / 0.25)"
					},
					".cm-gutters": {
						backgroundColor: "rgb(var(--bg))",
						color: "rgb(var(--fg-subtle))",
						borderRight: "1px solid rgb(var(--fg) / 0.05)"
					}
				});

				readOnlyCompartment = new CompartmentCtor();
				editorState = EditorStateCtor;
				const state = EditorStateCtor.create({
					doc: untrack(() => value),
					extensions: [
						basicSetup,
						updateListener,
						theme,
						readOnlyCompartment.of(EditorStateCtor.readOnly.of(untrack(() => readOnly)))
					]
				});

				view = new EditorViewCtor({
					state,
					parent: el
				});
				loading = false;
			} catch {
				if (!cancelled) {
					loading = false;
					failed = true;
				}
			}
		})();

		return () => {
			cancelled = true;
			if (view) {
				view.destroy();
				view = null;
			}
			readOnlyCompartment = null;
			editorState = null;
		};
	});

	$effect(() => {
		if (view && value !== view.state.doc.toString()) {
			isUpdatingFromProp = true;
			view.dispatch({
				changes: { from: 0, to: view.state.doc.length, insert: value }
			});
			isUpdatingFromProp = false;
		}
	});

	$effect(() => {
		const mode = readOnly;
		if (view && readOnlyCompartment && editorState) {
			view.dispatch({
				effects: readOnlyCompartment.reconfigure(editorState.readOnly.of(mode))
			});
		}
	});
</script>

<div
	bind:this={container}
	class="relative w-full h-full min-h-[280px] rounded-2xl overflow-hidden border border-fg/10"
>
	{#if loading}
		<div class="absolute inset-0 flex items-center justify-center bg-bg-elevated">
			<LoadingSpinner size="sm" />
		</div>
	{:else if failed}
		<textarea
			class="h-full min-h-[280px] w-full resize-none bg-bg-elevated p-3 font-mono text-xs text-fg outline-none"
			bind:value
			readonly={readOnly}
			oninput={() => onChange?.(value)}
		></textarea>
	{/if}
</div>

<style>
	:global(.cm-editor) {
		height: 100% !important;
	}
	:global(.cm-scroller) {
		overflow: auto !important;
	}
</style>
