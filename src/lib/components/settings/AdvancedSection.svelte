<script lang="ts">
import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { runtimePlatform } from "$lib/stores/platform.svelte";
	import { Zap, Gamepad2 } from "lucide-svelte";
	import { discordSetActivity } from "$lib/api";
	import { toast } from "$lib/stores/toasts.svelte";

	type Props = {
		performanceMode: boolean;
		discordRpc: boolean;
		onPerformanceModeChange: (val: boolean) => void;
		onDiscordRpcChange: (val: boolean) => void;
	};

	let {
		performanceMode,
		discordRpc,
		onPerformanceModeChange,
		onDiscordRpcChange,
	}: Props = $props();

	async function toggleDiscordRpc() {
		const next = !discordRpc;
		onDiscordRpcChange(next);
		if (next) {
			const ok = await discordSetActivity({
				details: uiText("ui.7cccac6544c65648"),
				state: runtimePlatform.label,
				largeText: "Luxmc Launcher",
				largeImage: "https://luxmc-official-3.sldz.shop/assets/logo.png?v=4.1.8",
				smallImage: "grass",
				smallText: `Minecraft · ${runtimePlatform.label}`
			});
			if (ok) {
				toast(uiText("ui.3bbe0b4ae4fb2b8d"), "success");
			} else {
			}
		} else {
		}
	}
</script>

<div class="divide-y divide-border/60">
	<!-- Performance Mode -->
	<div class="flex items-center justify-between gap-6 py-4 text-left">
		<div class="flex items-center gap-3">
			<div class="flex h-9 w-9 shrink-0 items-center justify-center rounded-md border border-border bg-bg-subtle text-fg-muted">
				<Zap class="w-4 h-4" />
			</div>
			<div>
				<div class="text-[13px] font-semibold text-fg">{uiText("ui.7cf5d0f1963a5634")}</div>
				<div class="mt-0.5 text-xs text-fg-muted">{uiText("ui.192a4a5f179f5e06")}</div>
			</div>
		</div>
		<button
			type="button"
			role="switch"
			aria-label={uiText("ui.4e4fd99bf0431ab4")}
			aria-checked={performanceMode}
			class="w-11 h-6 rounded-full transition-colors duration-200 relative flex items-center px-0.5 cursor-pointer shrink-0 {performanceMode ? 'bg-brand-500' : 'bg-fg/15'}"
			onclick={() => onPerformanceModeChange(!performanceMode)}
		>
			<span class="w-5 h-5 rounded-full transition-transform duration-200 shadow-md {performanceMode ? 'translate-x-5 bg-bg-subtle' : 'translate-x-0 bg-fg'}"></span>
		</button>
	</div>

	<!-- Discord RPC -->
	<div class="flex items-center justify-between gap-6 py-4 text-left">
		<div class="flex items-center gap-3">
			<div class="flex h-9 w-9 shrink-0 items-center justify-center rounded-md border border-border bg-bg-subtle text-fg-muted">
				<Gamepad2 class="w-4 h-4" />
			</div>
			<div>
				<div class="text-[13px] font-semibold text-fg">{uiText("settings.discordRpcTitle")}</div>
				<div class="mt-0.5 text-xs text-fg-muted">{uiText("ui.097c7496deda1697")}</div>
			</div>
		</div>
		<button
			type="button"
			role="switch"
			aria-label={uiText("settings.discordRpcTitle")}
			aria-checked={discordRpc}
			class="w-11 h-6 rounded-full transition-colors duration-200 relative flex items-center px-0.5 cursor-pointer shrink-0 {discordRpc ? 'bg-brand-500' : 'bg-fg/15'}"
			onclick={toggleDiscordRpc}
		>
			<span class="w-5 h-5 rounded-full transition-transform duration-200 shadow-md {discordRpc ? 'translate-x-5 bg-bg-subtle' : 'translate-x-0 bg-fg'}"></span>
		</button>
	</div>
</div>
