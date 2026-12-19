<script lang="ts">
import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
    import { button as launcherButton } from "$lib/components/ui/button";
	import { onMount } from "svelte";
	import { fade, scale } from "svelte/transition";
	import { 
		Users, 
		Radio, 
		Share2, 
		Copy, 
		Check, 
		Wifi, 
		Sparkles, 
		ShieldCheck, 
		Globe, 
		RefreshCw,
		Play,
		Server,
		Layers
	} from "lucide-svelte";
	import { p2pGetHostLink, type HostLinkInfo } from "$lib/api/p2p";
	import { account } from "$lib/stores/account.svelte";
	import { activeSkinStore } from "$lib/stores/skin.svelte";
	import { profiles } from "$lib/stores/profiles.svelte";
	import { toast } from "$lib/stores/toasts.svelte";
	import { playSound } from "$lib/utils/sound";
	import Button from "$lib/components/ui/Button.svelte";
	import MeshPanel from "$lib/components/friends/MeshPanel.svelte";
	import { goto } from "$app/navigation";
	import { deepLinks } from "$lib/stores/deepLinks.svelte";
	import { parseDeepLink } from "$lib/utils/deepLink";

	let hostInfo = $state<HostLinkInfo | null>(null);
	let loadingHost = $state(false);
	let hostPort = $state(25565);
	let copiedLink = $state(false);
	let copiedDirect = $state(false);
	let joinInput = $state("");

	type TeamMember = {
		id: string;
		name: string;
		role: string;
		avatar: string;
		ping: number;
		status: "online" | "in-game" | "ready";
		skinVariant: string;
		hasCape: boolean;
	};

	const partyMembers = $derived<TeamMember[]>([
		{
			id: account.value?.uuid || "host",
			name: account.value?.username || uiText("ui.19f3a7d6565fc863"),
			role: uiText("ui.7e8cacdd73b03f5b"),
			avatar: activeSkinStore.current.avatarUrl || "https://mc-heads.net/avatar/steve/100",
			ping: 0,
			status: "online",
			skinVariant: activeSkinStore.current.type,
			hasCape: Boolean(activeSkinStore.current.hasCape)
		},
		{
			id: "squad_2",
			name: "Alex_Builder",
			role: "Jogador Convidado",
			avatar: "https://mc-heads.net/avatar/alex/100",
			ping: 28,
			status: "ready",
			skinVariant: "alex",
			hasCape: true
		},
		{
			id: "squad_3",
			name: "EnderKnight",
			role: "Jogador Convidado",
			avatar: "https://mc-heads.net/avatar/MHF_Enderman/100",
			ping: 42,
			status: "ready",
			skinVariant: "steve",
			hasCape: false
		}
	]);

	async function refreshHost() {
		loadingHost = true;
		try {
			hostInfo = await p2pGetHostLink(hostPort);
		} catch (e) {
			console.warn(uiText("ui.86631a41a8aa68fb"), e);
		} finally {
			loadingHost = false;
		}
	}

	$effect(() => {
		const _p = hostPort;
		refreshHost();
	});

	function copyShareLink() {
		if (!hostInfo) return;
		navigator.clipboard.writeText(hostInfo.shareLink).then(() => {
			copiedLink = true;
			setTimeout(() => copiedLink = false, 2500);
		});
	}

	function copyDirect() {
		if (!hostInfo) return;
		navigator.clipboard.writeText(hostInfo.directAddress).then(() => {
			copiedDirect = true;
			setTimeout(() => copiedDirect = false, 2500);
		});
	}

	async function handleJoin() {
		const raw = joinInput.trim();
		if (!raw) {
			toast(uiText("ui.d0487a3761a7c7a3"), "error");
			return;
		}

		try {
			const action = raw.startsWith("luxmc://") ? parseDeepLink(raw) : null;
			const invitation = action?.kind === "lan" ? action.invitation : raw;
			if (!invitation.startsWith("luxmc-lan:")) throw new Error("Peça um novo convite da rede LAN virtual.");
			deepLinks.lan = invitation;
			await goto("/hosting");
		} catch (error) {
			toast(uiText("ui.1b48018eeccbf815", {arg0: (String(error))}), "error");
		}
	}
</script>

<div class="lux-page-enter mx-auto w-full max-w-7xl space-y-6 pb-10 text-left">
	<div data-solid-surface class="product-header rounded-2xl border border-border bg-surface-card p-6 shadow-soft">
		<div class="flex flex-col justify-between gap-5 md:flex-row md:items-center">
			<div class="flex items-center gap-4">
				<div class="grid h-14 w-14 shrink-0 place-items-center rounded-2xl border border-brand-500/30 bg-brand-500/15 text-brand-400">
					<Users class="h-7 w-7" />
				</div>
				<div>
					<div class="flex items-center gap-2">
						<h1 class="text-2xl font-semibold tracking-tight text-fg">{uiText("ui.4cab082a07901725")}</h1>
						<span class="rounded-full bg-brand-500 px-2.5 py-1 text-[10px] font-bold uppercase tracking-wider text-brand-foreground">
							{uiText("ui.cda824134ee7ed5e")}
						</span>
					</div>
					<p class="mt-1 text-sm text-fg-muted">{uiText("ui.fbebe4027edb17bb")}</p>
				</div>
			</div>

			<div class="flex items-center gap-3">
				<button
					type="button"
					class={launcherButton({ variant: "secondary", size: "md" })}
					onclick={refreshHost}
					aria-busy={loadingHost} disabled={loadingHost}
				>
					<RefreshCw class="h-5 w-5 shrink-0 {loadingHost ? 'animate-spin' : ''}" />
					<span>{uiText("ui.072e169baabac208")}</span>
				</button>
			</div>
		</div>
	</div>

	<MeshPanel />

	<div data-solid-surface class="rounded-2xl border border-border bg-surface-card px-5 py-4 text-left text-sm leading-relaxed text-fg-muted shadow-soft">
		<strong class="block text-fg">{uiText("ui.22675b735d524075")}</strong>
		{uiText("ui.ad53c0bd58247fbc")}
	</div>

	<div class="grid grid-cols-1 lg:grid-cols-3 gap-6">
		<div data-solid-surface class="space-y-5 rounded-2xl border border-border bg-surface-card p-6 shadow-soft lg:col-span-2">
			<div class="flex items-center justify-between">
				<div class="flex items-center gap-3">
					<div class="grid h-11 w-11 shrink-0 place-items-center rounded-xl border border-brand-500/30 bg-brand-500/15 text-brand-400">
						<Radio class="h-5 w-5" />
					</div>
					<div>
						<h3 class="text-base font-semibold text-fg">{uiText("ui.e124368c29024961")}</h3>
						<p class="text-xs text-fg-muted">{uiText("ui.7219fd14d83b7dcf")}</p>
					</div>
				</div>

				<div class="flex items-center gap-2">
					<span class="text-xs text-fg-muted">{uiText("ui.9e9ef900bf86a821")}</span>
					<input
						type="number"
						bind:value={hostPort}
						aria-label={uiText("ui.9e9ef900bf86a821")}
						data-solid-surface class="h-[42px] w-24 rounded-[11px] border border-border bg-surface-input px-3 text-left font-mono text-sm text-fg outline-none transition-colors hover:border-border-strong focus:border-brand-400 focus-visible:ring-2 focus-visible:ring-brand-400/70"
						onchange={refreshHost}
					/>
				</div>
			</div>

			{#if !hostInfo}
				<p role="status" data-solid-surface class="rounded-xl border border-dashed border-border bg-surface-raised p-4 text-left text-sm leading-relaxed text-fg-muted">{uiText("teamworkPreview.noHost")}</p>
			{/if}
			{#if hostInfo}
				<div class="space-y-3">
					<div data-solid-surface class="flex flex-wrap items-center justify-between gap-4 rounded-xl border border-border bg-surface-raised p-4">
						<div class="min-w-0 flex-1">
						<span class="text-[10px] font-bold text-fg-muted uppercase tracking-wider block">{uiText("ui.b37575889e526098")}</span>
							<span class="font-mono text-xs text-success font-semibold truncate block mt-0.5">
								{hostInfo.shareLink}
							</span>
						</div>
						<button
							type="button"
							class={launcherButton({ variant: "secondary", size: "md", class: "shrink-0" })}
							onclick={copyShareLink}
						>
							{#if copiedLink}
								<Check class="h-5 w-5 shrink-0 text-success" />
								<span class="text-success">{uiText("ui.a8fe0fc805d5fd50")}</span>
							{:else}
								<Copy class="h-5 w-5 shrink-0" />
								<span>{uiText("ui.b9cfc7837360c373")}</span>
							{/if}
						</button>
					</div>

					<div data-solid-surface class="flex flex-wrap items-center justify-between gap-4 rounded-xl border border-border bg-surface-raised p-4">
						<div class="min-w-0 flex-1">
							<span class="text-[10px] font-bold text-fg-muted uppercase tracking-wider block">{uiText("ui.4b2013b503df1f22")}</span>
							<span class="font-mono text-xs text-fg truncate block mt-0.5">
								{hostInfo.directAddress}
							</span>
						</div>
						<button
							type="button"
							class={launcherButton({ variant: "secondary", size: "md", class: "shrink-0" })}
							onclick={copyDirect}
						>
							{#if copiedDirect}
								<Check class="h-5 w-5 shrink-0 text-success" />
								<span class="text-success">{uiText("ui.a8fe0fc805d5fd50")}</span>
							{:else}
								<Copy class="h-5 w-5 shrink-0" />
								<span>{uiText("ui.50dbccc70acc7869")}</span>
							{/if}
						</button>
					</div>
				</div>
			{/if}

			<div class="flex flex-wrap items-center gap-3 border-t border-border pt-4">
				<input
					type="text"
					bind:value={joinInput}
					placeholder={uiText("ui.012834d3e4bff99a")}
					data-solid-surface class="h-[42px] min-w-56 flex-1 rounded-[11px] border border-border bg-surface-input px-3.5 text-left text-sm text-fg placeholder:text-fg-subtle outline-none transition-colors hover:border-border-strong focus:border-brand-400 focus-visible:ring-2 focus-visible:ring-brand-400/70"
				/>
				<Button
					variant="primary"
					size="lg"
					onclick={handleJoin}
					class="shrink-0"
				>
					<Play class="h-5 w-5 shrink-0 fill-current" />
					{uiText("ui.ad207d12bdc1c355")}
				</Button>
			</div>
		</div>

		<div data-solid-surface class="flex flex-col justify-between gap-4 rounded-2xl border border-border bg-surface-card p-6 shadow-soft">
			<div>
				<div class="flex items-center gap-2.5 text-brand-400">
					<ShieldCheck class="h-5 w-5 shrink-0" />
					<h4 class="text-xs font-bold uppercase tracking-wider">{uiText("ui.3a2892c63bd3fc0d")}</h4>
				</div>
				<p class="text-xs text-fg-muted mt-2 leading-relaxed">
					{uiText("ui.45017772f9cbcdcb")}
				</p>
			</div>

			<div class="space-y-2 pt-4 border-t border-border">
				<div class="flex items-center justify-between text-xs">
						<span class="text-fg-muted">{uiText("ui.82ea13edaad37d9f")}</span>
						<span class="font-bold text-fg">{uiText("ui.a5c15b4d05994fa7")}</span>
				</div>
				<div class="flex items-center justify-between text-xs">
					<span class="text-fg-muted">{uiText("ui.0913b2aef52380be")}</span>
					<span class="font-bold text-fg">{uiText("ui.aa594a6fd26ab113")}</span>
				</div>
				<div class="flex items-center justify-between text-xs">
					<span class="text-fg-muted">{uiText("ui.9913d324e033bf70")}</span>
						<span class="font-mono font-bold text-fg">{uiText("ui.77addb4041653398")}</span>
				</div>
			</div>
		</div>
	</div>

	<div class="space-y-4">
		<div class="flex items-center justify-between">
			<div>
				<h3 class="text-sm font-bold text-fg flex items-center gap-2">
					<Users class="h-5 w-5 shrink-0 text-brand-400" />
					{uiText("ui.8f50edd328881020")}
				</h3>
				<p class="text-xs text-fg-muted mt-0.5">{uiText("ui.c6a33d7aed2b7bc7")}</p>
			</div>
			<span class="text-xs font-bold text-success bg-success/10 px-3 py-1 rounded-full border border-success/25">
				{uiText("ui.7d9aaa875a9e6516")}
			</span>
		</div>

		<div class="lux-list-stagger grid grid-cols-1 gap-4 md:grid-cols-3">
			{#each partyMembers as member}
				<div data-solid-surface class="lux-card-interactive group flex items-center justify-between gap-3 rounded-2xl border border-border bg-surface-card p-4 shadow-soft">
					<div class="flex items-center gap-3.5 min-w-0">
						<div data-solid-surface class="grid h-12 w-12 shrink-0 place-items-center overflow-hidden rounded-xl border border-border bg-surface-raised p-1">
							<img loading="lazy" decoding="async" src={member.avatar} alt={member.name} class="h-full w-full rounded-lg object-cover [image-rendering:pixelated]" />
						</div>
						<div class="min-w-0">
							<div class="flex items-center gap-2">
								<h5 class="text-xs font-bold text-fg truncate">{member.name}</h5>
							</div>
							<div class="text-[10px] text-fg-muted mt-0.5 flex items-center gap-1.5">
								<span class="text-brand-500 font-semibold">{member.role}</span>
								<span>·</span>
								<span class="font-mono text-success">{member.ping === 0 ? 'Host' : `${member.ping}ms`}</span>
							</div>
						</div>
					</div>

					<div class="flex flex-col items-end gap-1 shrink-0">
						<span class="rounded-full border border-success/30 bg-success/15 px-2.5 py-1 text-[10px] font-bold uppercase tracking-wider text-success">
							{member.status}
						</span>
						{#if member.hasCape}
							<span class="text-[9px] text-amethyst-300 font-semibold">{uiText("ui.09e80776bd815caf")}</span>
						{/if}
					</div>
				</div>
			{/each}
		</div>
	</div>
</div>
