<script lang="ts">
import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
    import { observeVisibility } from '$lib/actions/observeVisibility';
    import { lastSeenLabel } from "$lib/utils/lastSeen";
    import ProfileSignature from './ProfileSignature.svelte';
    import type { ProfileStyle } from '$lib/utils/profileStyle';
    import { minecraftUuid } from "$lib/api/skins";
	let { username, avatarUrl, profileStyle, status = "offline", activity, lastSeen, onVisibility, class: className = "h-12 w-12" }: {
		username: string;
        avatarUrl?: string | null;
        profileStyle?: ProfileStyle;
        onVisibility?: (visible: boolean) => void;
		status?: "online" | "in_game" | "offline" | "pending";
		activity?: string | null;
		lastSeen?: string | null;
		class?: string;
	} = $props();
	let fallback = $state(0);
    let resolvedUuid = $state<string | null>(null);
	$effect(() => { username; avatarUrl; fallback = 0; resolvedUuid = null; });
    $effect(() => {
        if (fallback !== 2) return;
        let current = true;
        void minecraftUuid(username).then(uuid => { if (current) { resolvedUuid = uuid; if (!uuid) fallback = 3; } }).catch(() => { if (current) fallback = 3; });
        return () => { current = false; };
    });
	const source = $derived(fallback === 0 && avatarUrl ? avatarUrl : fallback <= 1 ? `https://mc-heads.net/avatar/${encodeURIComponent(username)}/64` : fallback === 2 && !resolvedUuid ? `https://minotar.net/helm/${encodeURIComponent(username)}/64` : fallback === 2 && resolvedUuid ? `https://crafatar.com/avatars/${resolvedUuid}?size=64&overlay` : "/grass_head.png");
	const ring = $derived(status === "in_game" ? "ring-purple-500/80 shadow-lg shadow-purple-500/30" : status === "online" ? "ring-success/80 shadow-lg shadow-success/30" : status === "pending" ? "ring-warning/50" : "ring-border-strong/50");
	const label = $derived(status === "in_game" ? uiText("rightSidebar.playingGame", { game: activity || "Minecraft" }) : status === "online" ? uiText("rightSidebar.onlineInLauncher") : status === "pending" ? uiText("rightSidebar.pendingRequest") : lastSeenLabel(lastSeen));
</script>

<ProfileSignature signature={profileStyle} class="contents"><div use:observeVisibility={onVisibility} data-profile-avatar={profileStyle ? '' : undefined} class="relative shrink-0 rounded-2xl bg-transparent ring-2 ring-offset-2 ring-offset-bg-elevated {ring} {className}" title={label}>
	<img decoding="async" src={source} alt={uiText("rightSidebar.avatarOf", { name: username || "Steve" })} class="h-full w-full rounded-2xl object-cover" class:opacity-60={status === "offline"} class:grayscale={status === "offline"} style:image-rendering={fallback === 0 && avatarUrl ? 'auto' : 'pixelated'} loading="eager" referrerpolicy="no-referrer" onerror={() => { if (fallback < 3) fallback = Math.max(fallback + 1, avatarUrl ? 1 : 2); }} />
	<span class="absolute -bottom-1 -right-1 h-3 w-3 rounded-full border-2 border-bg-elevated {status === 'online' ? 'bg-success shadow-[0_0_6px_rgba(34,197,94,0.6)]' : status === 'in_game' ? 'bg-purple-500 shadow-[0_0_6px_rgba(168,85,247,0.6)]' : status === 'pending' ? 'bg-warning' : 'bg-fg-subtle'}"></span>
</div></ProfileSignature>
