import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
import { goto } from "$app/navigation";
import { toast } from "./toasts.svelte";
import { joinWorld } from "$lib/utils/directJoin";
import { socialPublicProfile, type PublicProfile, socialStreamTicket, friendsSnapshotSchema, socialCreateRoom, socialJoinRoom, socialCloseRoom, socialRegister, socialSync, socialSearch, socialFriendAction, socialPresenceStart, socialPresenceStop, listenSocialPresence, type Friend, type SocialIdentity } from "$lib/api/social";
import { settings } from "./settings.svelte";
import { activeSkinStore } from "./skin.svelte";
import { account } from "./account.svelte";
import { appState } from "./app.svelte";

import { activeProfileImage } from '$lib/utils/profileStyle';
import { isOwnerRole, resolveRole } from '$lib/utils/owner';

let list = $state<Friend[]>([]);
let me = $state<SocialIdentity | null>(null);
let ownProfile = $state<PublicProfile | null>(null);
let error = $state("");
let busy = $state(false);
let sharedWorld = $state<{ host: string; port: number } | null>(null);
let favourites = $state<string[]>([]);
let socket: WebSocket | null = null;
let reconnect: ReturnType<typeof setTimeout> | undefined;
let identity = "";
let generation = 0;
let timer: ReturnType<typeof setTimeout> | undefined;
let wake: (() => void) | undefined;
let refreshing: { run: number; promise: Promise<void> } | null = null;
let presenceSession: string | undefined;
let stopPresenceListener: (() => void) | undefined;
const profileCache = new Map<string, { at: number; profile: PublicProfile }>();
let profileLoading = false;
const visibleProfiles = new Map<string,number>();
const profileAttempts = new Map<string,number>();
let profileRefreshedAt = 0;
let refreshingProfile: { run: number; promise: Promise<void> } | null = null;
let consecutiveFailures = 0;
let lastSyncSuccessAt = 0;

function isFatalAuthError(message: string): boolean {
    const lower = message.toLowerCase();
    return lower.includes("sessão expirou") || lower.includes("entre novamente") || lower.includes("removido") || lower.includes("não registrado");
}

function recordSyncError(message: string) {
    if (isFatalAuthError(message)) {
        consecutiveFailures = 3;
        error = message;
        return;
    }
    consecutiveFailures += 1;
    if (consecutiveFailures >= 3 || !me) {
        error = message;
    }
}

function clearSyncError() {
    consecutiveFailures = 0;
    lastSyncSuccessAt = Date.now();
    error = "";
}

function withProfile(friend: Friend): Friend {
    const profile = profileCache.get(friend.id)?.profile;
    const role = resolveRole(friend.role ?? profile?.role, friend);
    return profile && friend.status !== 'pending' ? { ...friend, displayName: friend.displayName ?? profile.displayName, avatarUrl: activeProfileImage(profile.portrait, friend.membership?.plan || profile.membership?.plan || 'free') || friend.avatarUrl, role, tags: friend.tags ?? profile.tags, profileStatus: friend.profileStatus ?? profile.status, profileStyle: friend.profileStyle ?? profile.profileStyle, cardBackground: profile.banner || friend.cardBackground || undefined } : { ...friend, role };
}

async function loadFriendProfiles() {
    if (profileLoading || !identity || document.hidden) return;
    profileLoading = true;
    const run = generation;
    const accountId = identity;
    const now = Date.now();
    const queue = list
        .filter(friend => friend.status !== 'pending' && now - (profileCache.get(friend.id)?.at || 0) > 180000 && now - (profileAttempts.get(friend.id) || 0) > 30000)
        .sort((a, b) => {
            const visA = (visibleProfiles.get(a.id) || 0) > 0 ? 0 : 1;
            const visB = (visibleProfiles.get(b.id) || 0) > 0 ? 0 : 1;
            const onA = a.status === 'in_game' ? 0 : a.status === 'online' ? 1 : 2;
            const onB = b.status === 'in_game' ? 0 : b.status === 'online' ? 1 : 2;
            return visA - visB || onA - onB;
        })
        .slice(0, 40);
    if (!queue.length) { profileLoading = false; return; }
    try {
        await Promise.all(Array.from({ length: Math.min(4, queue.length) }, async () => {
            while (queue.length && run === generation) {
                const friend = queue.shift()!;
                profileAttempts.set(friend.id, Date.now());
                try {
                    const profile = await socialPublicProfile(accountId, friend.id);
                    if (run !== generation || accountId !== identity) return;
                    if (!list.some(item => item.id === friend.id)) continue;
                    profileCache.set(friend.id, { at: Date.now(), profile });
                    list = list.map(item => item.id === friend.id ? withProfile(item) : item);
                } catch { }
            }
        }));
    } finally { if (run === generation) { profileLoading = false; } }
}

function applyFriends(next: Friend[]) {
        const ids = new Set(next.map(friend => friend.id));
        for (const id of profileCache.keys()) if (!ids.has(id)) { profileCache.delete(id); profileAttempts.delete(id); }
        for (const id of profileAttempts.keys()) if (!ids.has(id)) profileAttempts.delete(id);

        for (const friend of next) {
            const previous = list.find(item => item.id === friend.id);
            if (friend.status === "pending" && friend.incoming && (!previous || !previous.incoming)) {
                toast(uiText("ui.d12511055139d26b", {arg0: (friend.username)}), "info", {
                    label: uiText("ui.768ddf45541f26d2"), run: () => { void goto("/friends?tab=pending"); }
                });
            }
            if (previous && friend.serverIp && friend.serverPort && (friend.serverIp !== previous.serverIp || friend.serverPort !== previous.serverPort)) {
                toast(`${friend.username} abriu ${friend.activity || uiText("ui.e7195a83674adfd2")}.`, "info", {
                    label: uiText("ui.42f2d3f3d3821670"), run: () => { void joinWorld(`${friend.serverIp}:${friend.serverPort}`, friend).catch(cause => toast(String(cause), "error")); }
                });
            }
        }
		list = next.map(withProfile);
        void loadFriendProfiles();
}

async function connectStream(run: number, attempt = 0) {
    if (run !== generation || !identity) return;
    try {
        const url = await socialStreamTicket(identity);
        if (!url || run !== generation) return;
        const connection = new WebSocket(url);
        socket = connection;
        connection.onmessage = event => {
            if (run !== generation || typeof event.data !== "string" || event.data.length > 262144) return;
            try { applyFriends(friendsSnapshotSchema.parse(JSON.parse(event.data)).friends); } catch { connection.close(1008, "Invalid snapshot"); }
        };
        connection.onopen = () => { attempt = 0; void refresh(run); };
        connection.onclose = () => {
            if (socket === connection) socket = null;
            if (run === generation) reconnect = setTimeout(() => void connectStream(run, attempt + 1), Math.min(30000, 2000 * 2 ** Math.min(attempt, 4)));
        };
    } catch { if (run === generation) reconnect = setTimeout(() => void connectStream(run, attempt + 1), Math.min(30000, 2500 * 2 ** Math.min(attempt, 4))); }
}

async function refreshNow(run: number) {
	if (!identity || run !== generation) return;
	try {
		const game = appState.activeGameDetails;
		const ownPlan = isOwnerRole(ownProfile?.role ?? me?.role) ? "pro" : (ownProfile?.membership?.plan || me?.membership?.plan || "free");
		const ownPortrait = activeProfileImage(ownProfile?.portrait || "", ownPlan);
		const result = await socialSync(identity, {
			status: appState.isGameRunning && settings.value.publishGameActivity !== false ? "in_game" : "online",
            avatarUrl: settings.value.shareCustomAvatar === false ? "" : ownPortrait || activeSkinStore.current.avatarUrl || account.value?.avatarUrl || undefined,
			instanceName: settings.value.publishGameActivity === false ? undefined : game?.name, mcVersion: settings.value.publishGameActivity === false ? undefined : game?.version, loader: settings.value.publishGameActivity === false ? undefined : game?.loader,
			serverHost: appState.isGameRunning && settings.value.publishGameActivity !== false ? sharedWorld?.host : undefined,
			serverPort: appState.isGameRunning && settings.value.publishGameActivity !== false ? sharedWorld?.port : undefined
		}, presenceSession);
		if (run !== generation) return;
        applyFriends(result.friends);
        const resolvedRole = resolveRole(result.me.role ?? ownProfile?.role ?? me?.role, result.me);
        const syncedPlan = isOwnerRole(resolvedRole) ? "pro" : (result.me.membership?.plan || ownProfile?.membership?.plan || "free");
        const syncedPortrait = activeProfileImage(ownProfile?.portrait || "", syncedPlan);
        const normalizedMe: SocialIdentity = { ...result.me, role: resolvedRole, avatarUrl: syncedPortrait || result.me.avatarUrl };
        me = normalizedMe;
        if (!ownProfile || Date.now() - profileRefreshedAt > 60000) void refreshProfile().catch(() => {});
        if (ownProfile) ownProfile = {...ownProfile,profileStyle:normalizedMe.profileStyle ?? ownProfile.profileStyle,membership:normalizedMe.membership ?? ownProfile.membership,role:resolvedRole === "owner" || ownProfile.role === "owner" ? "owner" : resolvedRole,tags:normalizedMe.tags ?? ownProfile.tags};
		clearSyncError();
	} catch (cause) {
		if (run !== generation) return;
		recordSyncError(String(cause));
	}
}

function refresh(run = generation): Promise<void> {
    if (!identity || run !== generation) return Promise.resolve();
    if (refreshing?.run === run) return refreshing.promise;
    const promise = refreshNow(run);
    refreshing = { run, promise };
    void promise.finally(() => { if (refreshing?.promise === promise) refreshing = null; });
    return promise;
}

async function poll(run: number) {
	await refresh(run);
	if (run === generation) { clearTimeout(timer); timer = setTimeout(() => void poll(run), error ? 5000 : (document.hidden || appState.isGameRunning) ? 30000 : presenceSession ? 8000 : socket?.readyState === WebSocket.OPEN ? 12000 : 5000); }
}

function refreshProfile(): Promise<void> {
    const run = generation;
    const accountId = identity;
    if (!accountId) return Promise.resolve();
    if (refreshingProfile?.run === run) return refreshingProfile.promise;
    const promise = socialPublicProfile(accountId).then(profile => {
        if (run === generation && accountId === identity) {
            const resolvedRole = resolveRole(profile.role, profile);
            ownProfile = { ...profile, role: resolvedRole };
            profileRefreshedAt = Date.now();
            const plan = isOwnerRole(resolvedRole) ? "pro" : (profile.membership?.plan || me?.membership?.plan || "free");
            const portrait = activeProfileImage(profile.portrait || "", plan);
            if (me && portrait && me.avatarUrl !== portrait) {
                me = { ...me, avatarUrl: portrait };
            }
        }
    });
    refreshingProfile = { run, promise };
    void promise.then(() => { if (refreshingProfile?.promise === promise) refreshingProfile = null; }, () => { if (refreshingProfile?.promise === promise) refreshingProfile = null; });
    return promise;
}

export const friendsState = {
    profileVisibility(id: string, visible: boolean) {
        const count = Math.max(0,(visibleProfiles.get(id) || 0) + (visible ? 1 : -1));
        if (count) visibleProfiles.set(id,count); else visibleProfiles.delete(id);
        if (visible) void loadFriendProfiles();
    },
    refreshProfile,
    get ownProfile() { return ownProfile; },
    createRoom(host: string, port: number) { return socialCreateRoom(identity, host, port); },
    joinRoom(code: string) { return socialJoinRoom(identity, code); },
    closeRoom() { return socialCloseRoom(identity); },
	refresh,
	get list() { return list; },
	get me() { return me; },
    get accountId() { return identity; },
	get error() { return error; },
	get busy() { return busy; },
	get connected() { return Boolean(me && !error); },
	get connectionStatus() { return me && !error ? 'online' : busy ? 'connecting' : error ? 'reconnecting' : 'disconnected'; },
	get favourites() { return favourites; },
	async connect() {
		const current = account.value;
		if (!current || busy) return;
		this.disconnect();
		const run = generation;
		busy = true;
		identity = current.id.startsWith("luxmc:") ? current.id : current.uuid || current.id;
		try {
			const result = await socialRegister(identity, current.username);
			if (run !== generation) return;
			me = { ...result, role: resolveRole(result.role, result) };
            const accountId = identity;
            const sessionId = crypto.randomUUID();
            let stop: (() => void) | undefined;
            try {
                stop = await listenSocialPresence(event => {
                    if (run !== generation || event.sessionId !== presenceSession) return;
                    if (event.snapshot) {
                        applyFriends(event.snapshot.friends);
                        const nextRole = resolveRole(event.snapshot.me.role ?? ownProfile?.role ?? me?.role, event.snapshot.me);
                        const nextPlan = isOwnerRole(nextRole) ? "pro" : (event.snapshot.me.membership?.plan || ownProfile?.membership?.plan || "free");
                        const nextPortrait = activeProfileImage(ownProfile?.portrait || "", nextPlan);
                        me = { ...event.snapshot.me, role: nextRole, avatarUrl: nextPortrait || event.snapshot.me.avatarUrl };
                        if (ownProfile) ownProfile = { ...ownProfile, profileStyle:me.profileStyle ?? ownProfile.profileStyle,membership:me.membership ?? ownProfile.membership,role: nextRole === "owner" || ownProfile.role === "owner" ? "owner" : nextRole, tags: me.tags ?? ownProfile.tags };
                        clearSyncError();
                    } else if (event.error) recordSyncError(event.error);
                });
                const started = await socialPresenceStart(accountId, sessionId);
                if (run !== generation) {
                    stop();
                    if (started) void socialPresenceStop(accountId, sessionId).catch(() => {});
                    return;
                }
                if (started) { presenceSession = sessionId; stopPresenceListener = stop; }
                else stop();
            } catch { stop?.(); }
            if (run !== generation) return;
            void refreshProfile().catch(() => {});
			try { const saved: unknown = JSON.parse(localStorage.getItem(`luxmc_social_favourites_${identity}`) || "[]"); favourites = Array.isArray(saved) ? saved.filter((id): id is string => typeof id === "string") : []; } catch { favourites = []; }
			void connectStream(run);
            wake = () => {
                if (!document.hidden && run === generation) {
                    if (!socket || socket.readyState === WebSocket.CLOSED) {
                        clearTimeout(reconnect);
                        void connectStream(run, 0);
                    }
                    if (Date.now() - lastSyncSuccessAt > 10000) { clearTimeout(timer); void poll(run); }
                }
            };
            window.addEventListener("focus", wake);
            window.addEventListener("online", wake);
            document.addEventListener("visibilitychange", wake);
			await poll(run);
		} catch (cause) { if (run === generation) { recordSyncError(String(cause)); timer = setTimeout(() => void friendsState.connect(), 15000); } }
		finally { if (run === generation) busy = false; }
	},
	disconnect() {
		generation += 1;
        consecutiveFailures = 0;
        lastSyncSuccessAt = 0;
        if (presenceSession && identity) void socialPresenceStop(identity, presenceSession).catch(() => {});
        presenceSession = undefined;
        stopPresenceListener?.(); stopPresenceListener = undefined;
        if (wake) { window.removeEventListener("focus", wake); window.removeEventListener("online", wake); document.removeEventListener("visibilitychange", wake); wake = undefined; }
        refreshing = null;
        clearTimeout(reconnect);
        if (socket) { socket.onclose = null; socket.onmessage = null; socket.close(); socket = null; }
		clearTimeout(timer);
		identity = "";
		list = [];
        profileCache.clear();
        profileAttempts.clear();
        visibleProfiles.clear();
        profileLoading = false;
		me = null;
        ownProfile = null;
        profileRefreshedAt = 0;
        refreshingProfile = null;
		sharedWorld = null;
		busy = false;
		error = "";
	},
	async search(query: string) {
		if (!me) throw new Error(uiText("ui.4567cd01684fa7fb"));
		return socialSearch(identity, query);
	},
	async action(action: "invite" | "accept" | "remove" | "block" | "unblock", targetId: string) {
		if (!me) throw new Error(uiText("ui.4567cd01684fa7fb"));
		const run = generation;
		await socialFriendAction(identity, action, targetId);
		await refresh(run);
	},
	async shareWorld(world: { host: string; port: number } | null) { sharedWorld = world; await refresh(); },
	toggleFavourite(id: string) {
		favourites = favourites.includes(id) ? favourites.filter(value => value !== id) : [...favourites, id];
		localStorage.setItem(`luxmc_social_favourites_${identity}`, JSON.stringify(favourites));
	}
};
