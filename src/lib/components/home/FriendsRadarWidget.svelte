<script lang="ts">
import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
    import { button as launcherButton } from "$lib/components/ui/button";
    import { parseJoinAddress } from "$lib/utils/directJoin";
	import { 
		Radio, 
		Users, 
		Wifi, 
		Gamepad2, 
		ExternalLink, 
		Plus, 
		Copy, 
		Check, 
		Share2, 
		Play,
		Server,
		ShieldCheck,
		Sparkles
	} from "lucide-svelte";
	import { goto } from "$app/navigation";
	import { toast } from "$lib/stores/toasts.svelte";
	import { profiles } from "$lib/stores/profiles.svelte";
	import { account } from "$lib/stores/account.svelte";
	import { activeSkinStore } from "$lib/stores/skin.svelte";
	import { launchGame, authDevLogin } from "$lib/api";
	import { upnpOpenPort, upnpClosePort, type UpnpPortMappingResult } from "$lib/api/p2p";
	import Modal from "$lib/components/ui/Modal.svelte";
	import Button from "$lib/components/ui/Button.svelte";

	type FriendStatus = {
		id: string;
		name: string;
		skinUrl: string;
		status: "in_game" | "in_server" | "online" | "idle";
		activity: string;
		detail: string;
		pingMs: number;
		serverAddress?: string;
		p2pCode?: string;
	};

	let friends = $state<FriendStatus[]>([]);

	let showDirectJoinModal = $state(false);
	let showHostLanModal = $state(false);
	let directJoinCode = $state("");
	let hostPort = $state(25565);
	let hostResult = $state<UpnpPortMappingResult | null>(null);
	let isHosting = $state(false);
	let hasCopiedCode = $state(false);

	async function launchWithTarget(profile: (typeof profiles.list)[0], serverIp?: string, serverPort?: number) {
		try {
			let accountId = account.value?.uuid;
			if (!accountId) {
				const dev = await authDevLogin().catch(() => null);
				accountId = dev?.uuid || "dev-offline-player";
			}
			return await launchGame({
				versionId: profile.mcVersion || "1.21.4",
				accountId,
				profileId: profile.id,
				enableVulkan: profile.useVulkan === true,
				serverIp: serverIp || null,
				serverPort: serverPort || null,
				skinUrl: activeSkinStore.current.skinUrl || account.value?.skinUrl || null,
				skinVariant: activeSkinStore.current.type === "alex" ? "slim" : "classic",
				capeUrl: activeSkinStore.current.customCapeUrl || account.value?.capeUrl || null
			});
		} catch (e) {
			toast(uiText("ui.ea9a9c9188e1f662") + String(e), "error");
			throw e;
		}
	}

	async function handleQuickJoin(friend: FriendStatus) {
		const targetProfile = profiles.active || profiles.list[0];
		if (!targetProfile) {
			toast(uiText("ui.6c4f3148d4036873"), "error");
			return;
		}

		if (friend.serverAddress) {
			toast(uiText("ui.060a298c5e2119c2", {arg0: (friend.serverAddress)}), "info");
			try {
				await launchWithTarget(targetProfile, friend.serverAddress, 25565);
			} catch (e) {
				toast(uiText("ui.eaf63d5aed7e674e", {arg0: (e)}), "error");
			}
		} else if (friend.p2pCode) {
			toast(uiText("ui.cfe07735c879d2ac", {arg0: (friend.name), arg1: (friend.p2pCode)}), "info");
			try {
				const target = parseJoinAddress(friend.p2pCode);
                await launchWithTarget(targetProfile, target.host, target.port);
			} catch (e) {
				toast(uiText("ui.eaf63d5aed7e674e", {arg0: (e)}), "error");
			}
		}
	}

    async function handleDirectJoinSubmit() {
        try {
            const { host, port } = parseJoinAddress(directJoinCode);
            const targetProfile = profiles.active || profiles.list[0];
            if (!targetProfile) throw new Error(uiText("ui.533d82c485c89647"));
            await launchWithTarget(targetProfile, host, port);
            showDirectJoinModal = false;
        } catch (error) { toast(String(error), "error"); }
    }

	async function handleStartHost() {
		isHosting = true;
		try {
			hostResult = await upnpOpenPort(hostPort);
			if (hostResult.success) {
				toast(uiText("ui.8960ce11b29dc29d"), "success");
			} else {
				toast(hostResult.message, "error");
			}
		} catch (e) {
			toast(uiText("ui.c221f5fe32e4605f", {arg0: (e)}), "error");
		} finally {
			isHosting = false;
		}
	}

	function copyGeneratedLink() {
		if (!hostResult?.externalIp) return;
		const link = `luxmc://join/${hostResult.externalIp}:${hostPort}`;
		navigator.clipboard.writeText(link);
		hasCopiedCode = true;
		setTimeout(() => hasCopiedCode = false, 2500);
	}
</script>

<section class="space-y-3">
	<div class="flex flex-wrap items-center justify-between gap-2">
		<div class="flex flex-wrap items-center gap-2">
			<h2 class="text-xs font-semibold uppercase tracking-wide text-fg-subtle">{uiText("ui.f37d700f4d9eca09")}</h2>
			<span class="inline-flex items-center gap-1 rounded-full border border-border bg-bg-subtle px-2 py-0.5 text-[11px] font-medium text-fg-muted">
				{friends.filter(f => f.status !== 'idle').length} {uiText("ui.f6fc84c9f21c2490")}
			</span>
		</div>

		<div class="flex items-center gap-2">
			<button
				type="button"
				class={launcherButton({ variant: "ghost", size: "sm" })}
				onclick={() => showDirectJoinModal = true}
			>
				<ExternalLink class="h-3 w-3" />
				{uiText("ui.ce76754cde6723ce")}
			</button>

			<button
				type="button"
				class={launcherButton({ variant: "secondary", size: "sm" })}
				onclick={() => showHostLanModal = true}
			>
				<Share2 class="h-3 w-3" />
				{uiText("ui.2bbdf2aae9d64f7a")}
			</button>
		</div>
	</div>

	{#if friends.length === 0}
		<div class="flex flex-col items-center gap-3 rounded-lg border border-border bg-bg-elevated px-6 py-16 text-center">
			<Users class="h-10 w-10 text-fg-subtle" />
			<p class="text-sm font-semibold text-fg">{uiText("ui.a6612dce72867a0d")}</p>
			<p class="text-xs text-fg-muted">{uiText("ui.2a71a371672ac10a")}</p>
			<button
				type="button"
				onclick={() => goto("/friends")}
				class={launcherButton({ variant: "primary", size: "sm" })}
			>
				{uiText("ui.8343992ed5c76b01")}
			</button>
		</div>
	{:else}
		<div class="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
			{#each friends as friend (friend.id)}
				<div class="flex flex-col justify-between gap-3 rounded-lg border border-border bg-bg-elevated p-3 transition-colors hover:border-border-strong">
					<div class="flex items-start justify-between gap-2">
						<div class="flex min-w-0 items-center gap-2.5">
							<div class="relative h-10 w-10 shrink-0 overflow-hidden rounded-md border border-border bg-bg-subtle">
								<img loading="lazy" decoding="async" src={friend.skinUrl} alt={friend.name} class="h-full w-full object-cover" />
								<span class="absolute bottom-0.5 right-0.5 h-2 w-2 rounded-full border border-bg-elevated {friend.status === 'in_game' || friend.status === 'in_server' ? 'bg-success' : 'bg-info'}"></span>
							</div>
							<div class="min-w-0">
								<h3 class="truncate text-[13px] font-semibold text-fg">{friend.name}</h3>
								<p class="mt-0.5 truncate text-[11px] text-fg-muted">{friend.activity}</p>
							</div>
						</div>

						<span class="inline-flex shrink-0 items-center gap-1 rounded-full border border-border bg-bg-subtle px-2 py-0.5 font-mono text-[10px] font-medium text-fg-muted">
							<Wifi class="h-2.5 w-2.5" />
							{friend.pingMs}ms
						</span>
					</div>

					<div class="flex items-center justify-between gap-2 border-t border-border pt-2">
						<span class="max-w-[150px] truncate text-[11px] text-fg-subtle">{friend.detail}</span>

						{#if friend.serverAddress || friend.p2pCode}
							<button
								type="button"
								class={launcherButton({ variant: "secondary", size: "sm" })}
								onclick={() => handleQuickJoin(friend)}
							>
								<Play class="h-2.5 w-2.5 fill-current" />
								{uiText("home.loginTab")}
							</button>
						{:else}
							<span class="text-[11px] font-medium text-fg-subtle">{uiText("statusBanner.online")}</span>
						{/if}
					</div>
				</div>
			{/each}
		</div>
	{/if}
</section>

<!-- Modal: Entrar com Código Direct Join -->
<Modal isOpen={showDirectJoinModal} onClose={() => showDirectJoinModal = false} title={uiText("ui.b3b9347132ed1591")}>
	<div class="flex flex-col gap-4 text-xs">
		<p class="leading-relaxed text-fg-muted">
			{uiText("ui.62da8a4f5eb7248a")} <code class="font-mono text-fg">192.168.1.100:25565</code>{uiText("ui.c0d80d7ff231b165")}
		</p>

		<div class="flex flex-col gap-1.5">
			<label for="direct-join-code-input" class="font-semibold text-fg-muted">{uiText("ui.5088f15c10d00ecf")}</label>
			<input
				id="direct-join-code-input"
				type="text"
				bind:value={directJoinCode}
				placeholder={uiText("ui.05bac35dd2233d86")}
				class="w-full rounded-md border border-border bg-bg-subtle px-3 py-2 font-mono text-fg placeholder:text-fg-subtle outline-none transition-colors focus:border-brand-500"
			/>
		</div>

		<div class="flex items-center justify-end gap-2 border-t border-border pt-2">
			<Button variant="secondary" size="sm" onclick={() => showDirectJoinModal = false}>
				{uiText("common.cancel")}
			</Button>
			<Button variant="primary" size="sm" onclick={handleDirectJoinSubmit}>
				<Play class="w-3.5 h-3.5 fill-current" />
				{uiText("ui.15a89e5fb2ad184b")}
			</Button>
		</div>
	</div>
</Modal>

<!-- Modal: Abrir Mundo LAN via UPnP -->
<Modal isOpen={showHostLanModal} onClose={() => showHostLanModal = false} title={uiText("ui.6b112e00ff910480")}>
	<div class="flex flex-col gap-4 text-xs">
		<p class="leading-relaxed text-fg-muted">
			{uiText("ui.4651d9e01a9e6880")}
		</p>

		<div class="flex items-center gap-3">
			<div class="flex flex-1 flex-col gap-1.5">
				<label for="host-port-input" class="font-semibold text-fg-muted">{uiText("ui.9bb50d7aeb7eb8be")}</label>
				<input
					id="host-port-input"
					type="number"
					bind:value={hostPort}
					class="w-full rounded-md border border-border bg-bg-subtle px-3 py-2 font-mono text-fg outline-none transition-colors focus:border-brand-500"
				/>
			</div>

			<div class="self-end">
				<Button variant="primary" size="sm" disabled={isHosting} onclick={handleStartHost}>
					{isHosting ? "Abrindo..." : uiText("ui.6bafe2ace76df9b7")}
				</Button>
			</div>
		</div>

		{#if hostResult?.success}
			<div class="flex flex-col gap-2 rounded-md border border-border bg-bg-subtle p-3">
				<div class="flex items-center gap-1.5 text-xs font-semibold text-success">
					<Check class="w-4 h-4" />
					{uiText("servers.port")} {hostPort} {uiText("ui.876d1041e2983499")}
				</div>
				<p class="text-fg-muted">{uiText("ui.9fb1c0a3add1d247")}</p>
				<div class="flex items-center gap-2">
					<input
						type="text"
						readonly
						aria-label={uiText("ui.d4cb44ccb0d25924")}
						value={`luxmc://join/${hostResult.externalIp || 'meu-ip'}:${hostPort}`}
						class="flex-1 rounded-md border border-border bg-bg px-2.5 py-1.5 font-mono text-[11px] text-fg"
					/>
					<Button variant="secondary" size="sm" onclick={copyGeneratedLink}>
						{#if hasCopiedCode}
							<Check class="w-3.5 h-3.5 text-success" />
							{uiText("ui.a8fe0fc805d5fd50")}
						{:else}
							<Copy class="w-3.5 h-3.5" />
							{uiText("common.copy")}
						{/if}
					</Button>
				</div>
			</div>
		{/if}

		<div class="flex items-center justify-end border-t border-border pt-2">
			<Button variant="secondary" size="sm" onclick={() => showHostLanModal = false}>
				{uiText("statusBanner.dismiss")}
			</Button>
		</div>
	</div>
</Modal>
