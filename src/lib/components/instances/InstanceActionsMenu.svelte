<script lang="ts">
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { DropdownMenu } from "bits-ui";
	import { tick } from "svelte";
	import { MoreVertical, type Icon } from "lucide-svelte";

	interface ActionItem {
		label: string;
		icon?: typeof Icon;
		iconClass?: string;
		variant?: "default" | "danger";
		onClick: () => void;
		divider?: boolean;
	}

	let {
		actions,
		isOpen = $bindable(false)
	}: {
		actions: ActionItem[];
		isOpen?: boolean;
	} = $props();

	async function selectAction(action: ActionItem) {
		isOpen = false;
		await tick();
		action.onClick();
	}
</script>

<DropdownMenu.Root bind:open={isOpen}>
	<DropdownMenu.Trigger
		class="grid h-9 w-9 cursor-pointer place-items-center rounded-sm border border-fg/20 bg-fg/[0.08] text-fg/85 transition-colors hover:border-fg/35 hover:bg-fg/[0.14] hover:text-fg data-[state=open]:border-brand-400/50 data-[state=open]:bg-brand-500/18 data-[state=open]:text-brand-300"
		title={uiText("ui.98a492c508e9c984")}
	>
		<MoreVertical class="h-4 w-4" />
	</DropdownMenu.Trigger>

	<DropdownMenu.Portal>
		<DropdownMenu.Content
			align="end"
			sideOffset={6}
			preventScroll={false}
			strategy="fixed"
			class="lux-floating-menu z-[9500] min-w-52 space-y-0.5 overflow-hidden rounded-xl border border-fg/18 bg-bg-elevated p-1.5 text-xs font-semibold text-fg shadow-2xl backdrop-blur-2xl focus:outline-none"
		>
			{#each actions as action (action.label)}
				{#if action.divider}
					<DropdownMenu.Separator class="my-1 border-t border-fg/[0.08]" />
				{/if}
				<DropdownMenu.Item
					onSelect={() => {
						void selectAction(action);
					}}
					class="flex w-full cursor-pointer items-center gap-2 rounded-sm px-2.5 py-2 text-left outline-none transition-colors {action.variant === 'danger'
						? 'text-danger hover:bg-danger/15 focus:bg-danger/15'
						: 'text-fg-muted hover:bg-fg/[0.06] hover:text-fg focus:bg-fg/[0.06] focus:text-fg'}"
				>
					{#if action.icon}
						{@const IconComponent = action.icon}
						<IconComponent class="h-3.5 w-3.5 {action.iconClass ?? ''}" />
					{/if}
					<span>{action.label}</span>
				</DropdownMenu.Item>
			{/each}
		</DropdownMenu.Content>
	</DropdownMenu.Portal>
</DropdownMenu.Root>
