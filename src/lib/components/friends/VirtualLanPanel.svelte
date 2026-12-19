<script lang="ts">
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { onMount } from "svelte";
	import { Network, Copy, LogOut, ShieldCheck, Link2, LoaderCircle, Check, Users, ArrowRight } from "lucide-svelte";
	import { button } from "$lib/components/ui/button";
	import { account } from "$lib/stores/account.svelte";
	import { virtualLanConnect, virtualLanStatus, virtualLanStop, virtualLanWorlds, virtualLanWorldPort, virtualLanPrepareWorld, type VirtualLanStatus, type VirtualLanWorlds } from "$lib/api/virtualLan";
	import { RELEASE_REVISION } from "$lib/utils/updateVersion";
	import { profiles } from "$lib/stores/profiles.svelte";
	import { appState } from "$lib/stores/app.svelte";
	import { joinWorld } from "$lib/utils/directJoin";

	import { deepLinks } from "$lib/stores/deepLinks.svelte";
	import { parseDeepLink } from "$lib/utils/deepLink";
	let status = $state<VirtualLanStatus | null>(null);
	let invitation = $state("");
	let name = $state(account.value?.username ?? uiText("lanRoom.defaultPlayer"));
	let busy = $state(false);
	let failure = $state("");
	let worlds = $state<VirtualLanWorlds>({ worlds: [], localWorld: null, error: null });
	let manualPort = $state("");
	let selectedProfile = $state(profiles.active?.id ?? "");
	let showPort = $state(false);
	let advanced = $state(false);
	let joining = $state(false);
	const preparing = $derived((busy && !status?.invitation) || !!status?.preparation);
	const stage = $derived(status?.preparation?.stage ?? "checking");
	const steps = $derived([
		uiText("lanRoom.vlanStepCheck"),
		uiText("lanRoom.vlanStepPrepare"),
		uiText("lanRoom.vlanStepTest"),
		uiText("lanRoom.vlanStepConnect")
	]);
	const stepIndex = $derived(stage === "checking" ? 0 : ["downloading", "verifying", "installing"].includes(stage) ? 1 : stage === "testing" ? 2 : 3);
	const stageLabel = $derived(
		({
			checking: uiText("lanRoom.vlanStageChecking"),
			downloading: uiText("lanRoom.vlanStageDownloading"),
			verifying: uiText("lanRoom.vlanStageVerifying"),
			installing: uiText("lanRoom.vlanStageInstalling"),
			testing: uiText("lanRoom.vlanStageTesting"),
			authorizing: uiText("lanRoom.vlanStageAuthorizing")
		})[stage]
	);
	const percentage = $derived(status?.preparation?.totalBytes ? Math.min(100, Math.round(status.preparation.downloadedBytes / status.preparation.totalBytes * 100)) : null);
	let disposed = false;
	let timer: ReturnType<typeof setTimeout>;
	$effect(() => { if (deepLinks.lan) { invitation = deepLinks.lan; deepLinks.lan = null; } });

	onMount(() => {
		async function refresh() {
			try { const next = await virtualLanStatus(); if (!disposed) status = next; if (next.active) { const found = await virtualLanWorlds(); if (!disposed && found) worlds = found; } }
			catch (error) { if (!disposed) failure = String(error); }
			if (!disposed) timer = setTimeout(refresh, document.hidden ? 10000 : busy ? 750 : 3000);
		}
		void refresh();
		return () => { disposed = true; clearTimeout(timer); };
	});
	async function run(action: () => Promise<void>) {
		if (busy) return;
		busy = true; failure = "";
		try { await action(); const next = await virtualLanStatus(); if (!disposed) status = next; }
		catch (error) { if (!disposed) failure = String(error); }
		finally { if (!disposed) busy = false; }
	}
	async function copy(value: string) { try { await navigator.clipboard.writeText(value); } catch (error) { failure = String(error); } }
	async function enterWorld(id: string) {
		if (joining) return;
		joining = true; failure = "";
		try { const address = await virtualLanPrepareWorld(id); if (appState.isGameRunning) await copy(address); else await joinWorld(address, undefined, selectedProfile); }
		catch (error) { failure = String(error); }
		finally { joining = false; }
	}
	function inviteValue() {
		const value = invitation.trim();
		if (/^\d+$/.test(value)) throw new Error(uiText("lanRoom.vlanPortError"));
		if (!value.startsWith("luxmc://")) return value;
		const parsed = parseDeepLink(value);
		if (parsed.kind !== "lan") throw new Error(uiText("lanRoom.vlanInvalidInvite"));
		return parsed.invitation;
	}
</script>

<section class="mx-auto max-w-5xl space-y-6" aria-label={uiText("lanRoom.vlanAriaLabel")} aria-busy={preparing}>
	<p class="text-right font-mono text-xs text-fg-muted">{uiText("lanRoom.vlanRevision", { version: uiText("app.version"), revision: RELEASE_REVISION })}</p>
	<header class="rounded-3xl border border-border bg-bg-elevated/95 shadow-soft relative overflow-hidden p-6 sm:p-8"><div class="pointer-events-none absolute -right-12 -top-16 h-64 w-64 rounded-full bg-brand-500/10 blur-3xl"></div><div class="relative space-y-4"><span class="inline-flex items-center gap-2 text-xs font-semibold uppercase tracking-widest text-brand-500"><Network class="h-4 w-4" />{uiText("lanRoom.vlanBadge")}</span><h1 class="text-3xl font-semibold tracking-tight text-fg sm:text-4xl">{uiText("lanRoom.vlanHeroTitle")}</h1><p class="max-w-2xl text-sm leading-relaxed text-fg-muted">{uiText("lanRoom.vlanHeroSubtitle")}</p><span class="inline-flex items-center gap-2 rounded-full border border-border bg-bg/40 px-4 py-2 text-xs text-fg-muted"><ShieldCheck class="h-4 w-4 text-success" />{uiText("lanRoom.vlanPrivateInvite")}</span></div></header>
	{#if failure}<p role="alert" class="rounded-xl border border-danger/30 bg-danger/5 p-4 text-sm text-danger">{failure}</p>{/if}
	{#if status && !status.supported}
		<p class="rounded-3xl border border-border bg-bg-elevated/95 shadow-soft p-6 text-sm text-fg-muted">{uiText("lanRoom.vlanUnsupported")}</p>
	{:else if !status}
		<p role="status" class="p-6 text-sm text-fg-muted">{uiText("lanRoom.vlanCheckingComponents")}</p>
	{:else if preparing}
		<div class="rounded-3xl border border-border bg-bg-elevated/95 shadow-soft space-y-6 p-6 sm:p-8" role="status" aria-live="polite">
			<div class="flex items-center gap-4"><div class="rounded-2xl bg-brand-500/10 p-4"><LoaderCircle class="h-7 w-7 animate-spin text-brand-500 motion-reduce:animate-none" /></div><div><h2 class="text-xl font-semibold text-fg">{stageLabel}</h2><p class="mt-1 text-sm text-fg-muted">{uiText("lanRoom.vlanFirstConnectionHint")}</p></div></div>
			{#if stage === "downloading"}<div class="space-y-2"><div class="flex justify-between text-xs text-fg-muted"><span>{uiText("lanRoom.vlanMbReceived", { mb: ((status.preparation?.downloadedBytes ?? 0) / 1048576).toFixed(1) })}</span><span>{percentage === null ? uiText("lanRoom.vlanPreparingDownload") : `${percentage}%`}</span></div><div role="progressbar" aria-label={uiText("lanRoom.vlanDownloadProgressAria")} aria-valuemin="0" aria-valuemax="100" aria-valuenow={percentage ?? undefined} class="h-2 overflow-hidden rounded-full bg-bg-subtle"><div class="h-full rounded-full bg-brand-500 transition-[width] duration-300 motion-reduce:transition-none" style:width={percentage === null ? "8%" : `${percentage}%`}></div></div></div>{/if}
			<ol class="grid gap-3 sm:grid-cols-4">{#each steps as step, index}<li class="flex items-center gap-2 rounded-xl border p-3 text-xs {index <= stepIndex ? 'border-brand-500/30 bg-brand-500/5 text-fg' : 'border-border text-fg-muted'}">{#if index < stepIndex}<Check class="h-4 w-4 text-success" />{:else}<span class="flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-bg/50 font-mono">{index + 1}</span>{/if}{step}</li>{/each}</ol>
			<p class="text-xs leading-relaxed text-fg-muted">{uiText("lanRoom.vlanWindowsAuthHint")}</p>
		</div>
	{:else if status.invitation}
		<div class="rounded-3xl border border-border bg-bg-elevated/95 shadow-soft space-y-5 p-6">
			<div class="flex flex-wrap items-center justify-between gap-4"><div><h2 class="font-semibold text-fg">{status.active ? uiText("lanRoom.vlanRoomReady") : status.error ? uiText("lanRoom.vlanConnectionAttention") : uiText("lanRoom.connectingRoom")}</h2><p class="mt-2 text-sm text-fg-muted">{status.peers.length ? uiText("lanRoom.vlanPeersInRoom", { count: status.peers.length }) : uiText("lanRoom.vlanInviteToStart")}</p></div><button class={button({ variant: "secondary" })} disabled={busy} onclick={() => run(virtualLanStop)}><LogOut class="h-4 w-4" />{uiText("lanRoom.leaveRoom")}</button></div>
			{#if status.error}<p role="status" class="text-sm text-warning">{status.error}</p>{/if}
			<button class={button({ variant: "primary" })} disabled={busy || !status.active} onclick={() => copy(`luxmc://join/lan?${new URLSearchParams({ invitation: status!.invitation! })}`)}><Copy class="h-4 w-4" />{uiText("lanRoom.vlanInviteFriend")}</button>
			<p class="text-xs text-fg-muted">{uiText("lanRoom.vlanShareWarning")}</p>
			{#if status.invitation}
				<div class="space-y-4 rounded-2xl border border-brand-500/20 bg-brand-500/5 p-5">
					<h3 class="text-lg font-semibold text-fg">{uiText("lanRoom.vlanWorldsTitle")}</h3>
					{#if worlds.localWorld}<p class="text-sm text-success">{uiText("lanRoom.vlanLocalWorldOpen", { motd: worlds.localWorld.motd })}</p>{:else}<p class="text-sm leading-relaxed text-fg-muted">{uiText("lanRoom.waitingWorldBefore")}<strong class="text-fg">{uiText("lanRoom.openToLan")}</strong>{uiText("lanRoom.vlanAutoPortAfter")}</p>{/if}
					{#if worlds.error}<p role="status" class="text-sm text-warning">{worlds.error}</p>{/if}
					{#if !worlds.worlds.length}<p class="text-sm text-fg-muted">{uiText("lanRoom.vlanWaitingWorld")}</p>{/if}
					{#if worlds.worlds.length && !appState.isGameRunning}<label class="block space-y-2 text-sm text-fg">{uiText("lanRoom.vlanInstanceLabel")}<select class="w-full rounded-xl border border-border bg-bg-elevated p-3" bind:value={selectedProfile}><option value="">{uiText("lanRoom.vlanChooseInstance")}</option>{#each profiles.list as profile (profile.id)}<option value={profile.id}>{profile.name} · {profile.mcVersion} · {profile.loader}</option>{/each}</select></label>{/if}
					{#each worlds.worlds as world (world.id)}<div class="flex flex-wrap items-center justify-between gap-4 rounded-xl border border-border bg-bg/30 p-4"><div><p class="font-medium text-fg">{world.name}</p><p class="mt-1 text-xs text-fg-muted">{world.owner} · Minecraft {world.version}{world.available === false ? ` · ${uiText("lanRoom.vlanReconnecting")}` : ""}{world.latencyMs === null ? "" : ` · ${world.latencyMs} ms`}</p></div>{#if appState.isGameRunning}<button class={button({ variant: "secondary" })} onclick={() => enterWorld(world.id)}><Copy class="h-4 w-4" />{uiText("lanRoom.vlanCopyWorldAccess")}</button>{:else}<button class={button({ variant: "primary" })} disabled={!selectedProfile || appState.isLaunching || joining || world.available === false} onclick={() => enterWorld(world.id)}><ArrowRight class="h-4 w-4" />{uiText("lanRoom.vlanPlayWithFriend")}</button>{/if}</div>{/each}
					{#if appState.isGameRunning && worlds.worlds.length}<p class="text-xs leading-relaxed text-fg-muted">{uiText("lanRoom.vlanRunningGameHelp")}</p>{/if}
					<button class={button({ variant: "ghost", size: "sm" })} aria-expanded={advanced} onclick={() => advanced = !advanced}>{uiText("lanRoom.vlanConnectionHelp")}</button>
					{#if advanced}<p class="text-xs text-fg-muted">{uiText("lanRoom.vlanRoomAddress")} <span class="select-text font-mono">{status.address}</span></p><button class={button({ variant: "ghost", size: "sm" })} onclick={() => showPort = !showPort}>{showPort ? uiText("lanRoom.vlanCloseFallback") : uiText("lanRoom.vlanWorldNotFound")}</button>
					{#if showPort}<div class="space-y-3"><p class="text-xs leading-relaxed text-fg-muted">{uiText("lanRoom.vlanManualPortHelp")}</p><label class="block text-sm text-fg">{uiText("lanRoom.vlanMyWorldPort")}<input class="ml-3 w-28 rounded-lg border border-border bg-bg-elevated p-2 font-mono" bind:value={manualPort} inputmode="numeric" maxlength="5" /></label><button class={button({ variant: "secondary", size: "sm" })} disabled={!/^\d{1,5}$/.test(manualPort) || Number(manualPort) < 1 || Number(manualPort) > 65535} onclick={() => run(() => virtualLanWorldPort(Number(manualPort)))}>{uiText("lanRoom.vlanVerifyAndShare")}</button></div>{/if}
					{/if}<p class="text-xs text-fg-muted">{uiText("lanRoom.vlanCompatibilityNotice")}</p>
				</div>
			{/if}
			<div class="border-t border-border pt-5"><h3 class="flex items-center gap-2 font-medium text-fg"><Users class="h-4 w-4 text-brand-500" />{uiText("lanRoom.vlanComputersOnNetwork")}<span class="rounded-full bg-bg-subtle px-2 py-0.5 text-xs text-fg-muted">{status.peers.length}</span></h3>{#if !status.peers.length}<p class="mt-3 text-sm text-fg-muted">{uiText("lanRoom.vlanNoPeersHint")}</p>{/if}<ul class="mt-3 grid gap-3 sm:grid-cols-2">{#each status.peers as peer (peer.address)}<li class="flex items-center justify-between gap-3 rounded-xl border border-border bg-bg/30 p-4"><span class="truncate text-sm text-fg">{peer.name}</span><span class="flex items-center gap-2 text-xs text-success"><span class="h-1.5 w-1.5 rounded-full bg-success"></span>{uiText("lanRoom.vlanInRoom")}</span></li>{/each}</ul></div>
			<div class="rounded-xl bg-bg-subtle p-4 text-sm leading-relaxed text-fg-muted"><p><strong class="text-fg">1.</strong> {uiText("lanRoom.vlanGuideStep1")}</p><p class="mt-2"><strong class="text-fg">2.</strong> {uiText("lanRoom.vlanGuideStep2")}</p><p class="mt-2"><strong class="text-fg">3.</strong> {uiText("lanRoom.vlanGuideStep3")}</p></div>
		</div>
	{:else}
		<div class="rounded-3xl border border-border bg-bg-elevated/95 shadow-soft p-6 sm:p-8"><div class="mt-6 grid gap-6 lg:grid-cols-2"><div class="flex flex-col items-start rounded-2xl border border-brand-500/20 bg-brand-500/5 p-5 sm:p-6"><Network class="mb-4 h-7 w-7 text-brand-500" /><h2 class="text-lg font-semibold text-fg">{uiText("lanRoom.vlanHostTitle")}</h2><p class="mb-6 mt-2 text-sm leading-relaxed text-fg-muted">{uiText("lanRoom.vlanHostDesc")}</p><button class={button({ variant: "primary" })} disabled={!name.trim()} onclick={() => run(() => virtualLanConnect(name))}><Network class="h-4 w-4" />{uiText("lanRoom.createRoomTitle")}<ArrowRight class="h-4 w-4" /></button></div><div class="space-y-4 rounded-2xl border border-border bg-bg/20 p-5 sm:p-6"><Link2 class="h-7 w-7 text-fg-muted" /><h2 class="text-lg font-semibold text-fg">{uiText("lanRoom.vlanJoinTitle")}</h2><label class="block space-y-2 text-sm text-fg">{uiText("lanRoom.vlanFriendInviteLabel")}<textarea class="min-h-24 w-full rounded-xl border border-border bg-bg-elevated p-3 font-mono text-xs" bind:value={invitation} maxlength="1024" placeholder={uiText("lanRoom.vlanFriendInvitePlaceholder")}></textarea></label><button class={button({ variant: "secondary" })} disabled={!name.trim() || !invitation.trim()} onclick={() => run(() => virtualLanConnect(name, inviteValue()))}><Link2 class="h-4 w-4" />{uiText("lanRoom.joinRoomButton")}</button></div></div></div>
	{/if}
</section>
