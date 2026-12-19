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
		isOpen = $bindable(false),
		triggerClass = "h-10 w-10"
	}: {
		actions: ActionItem[];
		isOpen?: boolean;
		triggerClass?: string;
	} = $props();

	async function selectAction(action: ActionItem) {
		isOpen = false;
		await tick();
		action.onClick();
	}
</script>

<DropdownMenu.Root bind:open={isOpen}>
	<DropdownMenu.Trigger
		class="grid cursor-pointer place-items-center rounded-[10px] border border-border bg-bg-subtle text-fg-muted transition-[background-color,border-color,color,transform] duration-150 hover:border-border-strong hover:bg-bg-elevated hover:text-fg active:scale-[0.97] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 motion-reduce:transition-none data-[state=open]:border-brand-500/50 data-[state=open]:bg-brand-500/15 data-[state=open]:text-brand-300 {triggerClass}"
		title={uiText("ui.98a492c508e9c984")}
	>
		<MoreVertical class="h-[18px] w-[18px]" />
	</DropdownMenu.Trigger>

	<DropdownMenu.Portal>
		<DropdownMenu.Content
			data-solid-surface
			align="end"
			sideOffset={6}
			preventScroll={false}
			strategy="fixed"
			class="lux-floating-menu z-[9500] min-w-60 space-y-0.5 overflow-hidden rounded-xl border border-border bg-bg-elevated p-1.5 text-[13px] font-medium text-fg shadow-elevated focus:outline-none"
		>
			{#each actions as action (action.label)}
				{#if action.divider}
					<DropdownMenu.Separator class="my-1 border-t border-fg/[0.08]" />
				{/if}
				<DropdownMenu.Item
					onSelect={() => {
						void selectAction(action);
					}}
					class="flex w-full cursor-pointer items-center gap-3 rounded-lg px-3 py-2.5 text-left outline-none transition-colors duration-150 {action.variant === 'danger'
						? 'text-danger hover:bg-danger/15 focus:bg-danger/15'
						: 'text-fg-muted hover:bg-fg/[0.07] hover:text-fg focus:bg-fg/[0.07] focus:text-fg'}"
				>
					{#if action.icon}
						{@const IconComponent = action.icon}
						<IconComponent class="h-4 w-4 shrink-0 {action.iconClass ?? ''}" />
					{/if}
					<span>{action.label}</span>
				</DropdownMenu.Item>
			{/each}
		</DropdownMenu.Content>
	</DropdownMenu.Portal>
</DropdownMenu.Root>
