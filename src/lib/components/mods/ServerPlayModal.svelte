<script lang="ts">
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { Play, X, Copy, Info, Check, BookmarkPlus, PackagePlus, Server, Star } from "lucide-svelte";
	import { button } from "$lib/components/ui/button";
	import { focusTrap } from "$lib/utils/focusTrap";
	import { portal } from "$lib/actions/portal";
	import { profiles } from "$lib/stores/profiles.svelte";
	import { account } from "$lib/stores/account.svelte";
	import { modpackUpdates } from "$lib/stores/modpackUpdates.svelte";
	import { serverAdd } from "$lib/api/servers";
	import { parseJoinAddress } from "$lib/utils/joinAddress";
	import type { PublicServer } from "$lib/api/catalogServers";
	import { compatibleInstances, needsMicrosoftAccountNotice, rankInstances, type ServerPlayContext } from "./serverPlayChoice";

	let { server, favorite = false, lastInstanceId = null, onClose, onJoin, onInstallAndPlay, onToggleFavorite }: {
		server: PublicServer;
		favorite?: boolean;
		lastInstanceId?: string | null;
		onClose: () => void;
		onJoin: (profileId: string) => void;
		onInstallAndPlay: () => void;
		onToggleFavorite?: (server: PublicServer) => void;
	} = $props();

	let closing = $state(false);
	let copied = $state(false);
	let saved = $state(false);
	let saving = $state(false);
	function requestClose() {
		if (closing) return;
		closing = true;
		const reduced = typeof matchMedia !== "undefined" && matchMedia("(prefers-reduced-motion: reduce)").matches;
		setTimeout(onClose, reduced ? 0 : 150);
	}

	const isModpack = $derived(server.contentKind === "modpack");
	const playContext = $derived<ServerPlayContext>({
		activeId: profiles.activeId,
		lastInstanceId,
		modpackProjectByProfile: new Map(profiles.list.map((profile) => [profile.id, modpackUpdates.forProfile(profile.id)?.info?.projectId ?? null]))
	});
	const showOfflineNotice = $derived(needsMicrosoftAccountNotice(server, account.value));
	const orderedCompatible = $derived(rankInstances(server, compatibleInstances(server, profiles.list, playContext), playContext));
	function instanceBadge(profileId: string, mcVersion: string): string | null {
		if (profileId === lastInstanceId) return uiText("catalogServers.library.badgeLastUsed");
		if (profileId === profiles.activeId) return uiText("catalogServers.library.badgeActive");
		if (server.recommendedGameVersion && mcVersion === server.recommendedGameVersion) return uiText("catalogServers.library.badgeRecommended");
		return null;
	}

	async function copyAddress() {
		try {
			await navigator.clipboard.writeText(server.address);
			copied = true;
			setTimeout(() => copied = false, 2000);
		} catch (error) {
			console.error(String(error));
		}
	}
	async function saveServer() {
		if (saving || saved) return;
		saving = true;
		try {
			const target = parseJoinAddress(server.address);
			await serverAdd(target.host, target.port, server.name);
			saved = true;
		} catch (error) {
			console.error(String(error));
		} finally {
			saving = false;
		}
	}
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div use:portal class="modal-backdrop fixed inset-0 z-[999999] flex items-center justify-center bg-bg-overlay/80 p-4 sm:p-6 {closing ? 'modal-closing' : ''}" onclick={requestClose}>
	<div
		role="dialog" aria-modal="true" aria-label={uiText("catalogServers.playTitle", { name: server.name })} tabindex="-1" use:focusTrap
		class="modal-panel max-h-[calc(100dvh-2rem)] w-full max-w-lg overflow-y-auto rounded-3xl border border-fg/10 bg-bg-elevated p-6 shadow-2xl custom-scrollbar sm:p-7"
		onclick={(e) => e.stopPropagation()}
		onkeydown={(event) => { if (event.key === "Escape") { event.stopPropagation(); requestClose(); } }}
	>
		<div class="flex items-start justify-between gap-4">
			<div class="flex min-w-0 items-center gap-3.5">
				<div class="grid h-14 w-14 shrink-0 place-items-center overflow-hidden rounded-xl border border-border bg-bg-subtle">
					{#if server.iconUrl}
						<img src={server.iconUrl} alt="" class="h-full w-full object-cover" />
					{:else}
						<Server class="h-7 w-7 text-brand-400" />
					{/if}
				</div>
				<div class="min-w-0">
					<h3 class="truncate text-lg font-bold text-fg">{uiText("catalogServers.playTitle", { name: server.name })}</h3>
					<p class="mt-0.5 truncate text-[13px] font-medium text-fg-muted">{server.address}</p>
				</div>
			</div>
			<button type="button" class={button({ variant: "secondary", size: "icon", class: "h-11 w-11 shrink-0" })} aria-label={uiText("ui.4c8167f0e34958d5")} onclick={requestClose}>
				<X class="h-5 w-5" />
			</button>
		</div>

		<div class="mt-6 space-y-4">
			{#if showOfflineNotice}
				<div role="note" class="flex items-start gap-2.5 rounded-xl border border-brand-500/30 bg-brand-500/10 px-3.5 py-3 text-[13px] leading-relaxed text-fg-muted">
					<Info class="mt-0.5 h-4 w-4 shrink-0 text-brand-400" />
					<p>{uiText("catalogServers.offlineAccountNotice")}</p>
				</div>
			{/if}
			{#if orderedCompatible.length}
				<p class="text-sm leading-relaxed text-fg-muted">
					{isModpack ? uiText("catalogServers.alreadyInstalled") : uiText("catalogServers.chooseInstance")}
				</p>
				<div class="space-y-2">
					{#each orderedCompatible as profile, index (profile.id)}
						{@const badge = instanceBadge(profile.id, profile.mcVersion)}
						<button type="button" class={button({ variant: index === 0 ? "play" : "secondary", size: "xl", class: "w-full justify-start px-5 text-[15px]" })} onclick={() => onJoin(profile.id)}>
							<Play class="h-5 w-5 shrink-0 fill-current" />
							<span class="min-w-0 truncate">{uiText("catalogServers.joinWith", { instance: profile.name })}</span>
							{#if badge}<span class="instance-badge shrink-0">{badge}</span>{/if}
							<span class="ml-auto shrink-0 text-[13px] font-medium opacity-80">{profile.mcVersion} · {profile.loader}</span>
						</button>
					{/each}
				</div>
			{:else if isModpack}
				<p class="text-sm leading-relaxed text-fg-muted">{uiText("catalogServers.needsModpack", { name: server.modpackName ?? server.name })}</p>
				<button type="button" class={button({ variant: "play", size: "xl", class: "w-full px-5 text-[15px]" })} onclick={onInstallAndPlay}>
					<PackagePlus class="h-5 w-5" />{uiText("catalogServers.installAndPlay")}
				</button>
			{:else}
				<p class="text-sm leading-relaxed text-fg-muted">{uiText("catalogServers.noCompatible")}</p>
			{/if}

			<div class="flex flex-wrap gap-2 border-t border-fg/[0.08] pt-4">
				{#if onToggleFavorite}
					<button type="button" class={button({ variant: "secondary", size: "lg", class: `flex-1 px-5 text-sm ${favorite ? "text-brand-400" : ""}` })} aria-pressed={favorite} onclick={() => onToggleFavorite(server)}>
						<Star class="h-[18px] w-[18px] {favorite ? 'fill-current' : ''}" />{uiText(favorite ? "catalogServers.library.favoriteRemoveShort" : "catalogServers.library.favoriteAddShort")}
					</button>
				{/if}
				<button type="button" class={button({ variant: "secondary", size: "lg", class: "flex-1 px-5 text-sm" })} onclick={() => void copyAddress()}>
					{#if copied}<Check class="h-[18px] w-[18px] text-success" />{:else}<Copy class="h-[18px] w-[18px]" />{/if}{uiText("catalogServers.copyAddress")}
				</button>
				<button type="button" class={button({ variant: "secondary", size: "lg", class: "flex-1 px-5 text-sm" })} disabled={saving || saved} onclick={() => void saveServer()}>
					{#if saved}<Check class="h-[18px] w-[18px] text-success" />{:else}<BookmarkPlus class="h-[18px] w-[18px]" />{/if}{uiText("catalogServers.saveServer")}
				</button>
			</div>
		</div>
	</div>
</div>

<style>
	.instance-badge {
		padding: 2px 9px; border: 1px solid rgb(var(--brand-500) / .45); border-radius: 999px;
		background: rgb(var(--brand-500) / .16); color: rgb(var(--brand-400));
		font-size: 11px; font-weight: 700; line-height: 1.5; white-space: nowrap;
	}
</style>
