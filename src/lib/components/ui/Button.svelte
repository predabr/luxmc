<script lang="ts">
	import type { HTMLButtonAttributes, HTMLAnchorAttributes } from "svelte/elements";
	import { button, type ButtonVariant, type ButtonSize } from "./button";
	import type { Snippet } from "svelte";
	import { Loader2 } from "lucide-svelte";

	type Props = {
		variant?: ButtonVariant;
		size?: ButtonSize;
		block?: boolean;
		href?: string;
		loading?: boolean;
		children?: Snippet;
		class?: string;
	} & Omit<HTMLButtonAttributes & HTMLAnchorAttributes, "class" | "children">;

	let {
        type = "button",
		variant = "secondary",
		size = "md",
		block = false,
		href,
		loading = false,
		disabled = false,
		children,
		class: klass = "",
		...rest
	}: Props = $props();

	const classes = $derived(button({ variant, size, block, class: klass }));
</script>

{#if href}
	<a
        {...rest as HTMLAnchorAttributes}
        href={disabled || loading ? undefined : href}
        class={classes}
        aria-disabled={disabled || loading}
        aria-busy={loading}
        tabindex={disabled || loading ? -1 : rest.tabindex}
        onclick={(event) => {
            if (disabled || loading) { event.preventDefault(); event.stopImmediatePropagation(); return; }
            (rest as HTMLAnchorAttributes).onclick?.(event);
        }}
    >
		{#if loading}<Loader2 class="h-[18px] w-[18px] shrink-0 animate-spin" aria-hidden="true" />{/if}
        {#if children}{@render children()}{/if}
	</a>
{:else}
	<button
		class={classes}
        {type}
		{...rest as HTMLButtonAttributes}
        disabled={loading || disabled}
        aria-busy={loading}
	>
		{#if loading}
			<Loader2 class="h-[18px] w-[18px] shrink-0 animate-spin" aria-hidden="true" />
		{/if}
		{#if children}{@render children()}{/if}
	</button>
{/if}
