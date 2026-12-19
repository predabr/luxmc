<script lang="ts">
	import { Switch } from "bits-ui";

	let {
		checked = $bindable(false),
		disabled = false,
		id = "",
		class: klass = "",
		onchange
	}: {
		checked?: boolean;
		disabled?: boolean;
		id?: string;
		class?: string;
		onchange?: (val: boolean) => void;
	} = $props();

	function handleChange(val: boolean) {
		checked = val;
		onchange?.(val);
	}
</script>

<Switch.Root
	{id}
	{checked}
	{disabled}
	onCheckedChange={handleChange}
	class="peer inline-flex h-7 w-12 shrink-0 cursor-pointer items-center rounded-full border border-fg/[0.16] transition-colors duration-[180ms] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-500/70 focus-visible:ring-offset-2 focus-visible:ring-offset-[rgb(var(--surface-content))] disabled:cursor-not-allowed disabled:opacity-45 data-[state=checked]:bg-brand-500 data-[state=unchecked]:bg-fg/[0.14] {klass}"
>
	<Switch.Thumb
		class="pointer-events-none block h-[22px] w-[22px] rounded-full bg-white ring-0 transition-transform duration-[180ms] ease-[cubic-bezier(0.34,1.3,0.64,1)] data-[state=checked]:translate-x-[22px] data-[state=unchecked]:translate-x-0.5"
	/>
</Switch.Root>
