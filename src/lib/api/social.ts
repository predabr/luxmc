import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
import { z } from "zod";
import { api, listen, type UnlistenFn } from "./client";
import { defaultProfileStyle, profileShowcaseLayouts, profileAccents, profileCardBackgrounds, profileEffects, profileAmbientEffects, profileFrameDetails, profileFrames, profileLayouts } from '$lib/utils/profileStyle';

const profileStyleSchema = z.object({ accent: z.enum(profileAccents), frame: z.enum(profileFrames), effect: z.enum(profileEffects), ambientEffect: z.enum(profileAmbientEffects).optional(), layout: z.enum(profileLayouts), frameDetail: z.enum(profileFrameDetails).optional(), cardBackground: z.enum(profileCardBackgrounds).optional(), showcaseLayout: z.enum(profileShowcaseLayouts).optional() });

const identitySchema = z.object({ profileStyle: profileStyleSchema.optional(), membership: z.object({plan:z.enum(['free','plus','pro']),expiresAt:z.number().nullable()}).optional(), id: z.string(), username: z.string(), avatarUrl: z.string().nullable().optional(), displayName: z.string().max(32).optional(), role: z.enum(['owner', 'member']).optional(), tags: z.array(z.string().max(24)).max(5).optional() });
export function friendDisplayName(friend: SocialIdentity): string { return friend.displayName?.trim() || friend.username; }
const friendSchema = identitySchema.extend({
    cardBackground: z.string().max(934000).optional(),
    profileStatus: z.string().max(80).optional(),
	status: z.enum(["online", "in_game", "offline", "pending"]),
	incoming: z.boolean(),
	lastSeen: z.string().nullable(),
	activity: z.string().nullable(),
	mcVersion: z.string().nullable(),
	loader: z.string().nullable(),
	serverIp: z.string().nullable(),
	serverPort: z.number().int().min(1).max(65535).nullable()
});
export type SocialIdentity = z.infer<typeof identitySchema>;
export type Friend = z.infer<typeof friendSchema>;
export interface Presence {
	status: "online" | "in_game" | "offline";
	instanceName?: string;
	mcVersion?: string;
	loader?: string;
	serverHost?: string;
	serverPort?: number;
    avatarUrl?: string;
}

export async function socialRegister(accountId: string, username: string): Promise<SocialIdentity> {
	const result = await api.invoke<unknown>("social_request", { accountId, request: { action: "register", username } });
	return z.object({ me: identitySchema }).parse(result).me;
}

const syncSchema = z.object({ me: identitySchema, friends: z.array(friendSchema).max(200) });

export async function socialSync(accountId: string, presence: Presence, presenceSession?: string): Promise<{ me: SocialIdentity; friends: Friend[] }> {
	const avatarUrl = presence.avatarUrl && presence.avatarUrl.length > 2048 ? undefined : presence.avatarUrl;
	const result = await api.invoke<unknown>("social_request", { accountId, presenceSession, request: { action: "sync", ...presence, avatarUrl } });
	return syncSchema.parse(result);
}

export async function socialPresenceStart(accountId: string, sessionId: string): Promise<boolean> {
    return z.boolean().parse(await api.invoke("social_presence_start", { accountId, sessionId }));
}

export async function socialPresenceStop(accountId: string, sessionId: string): Promise<void> {
    await api.invoke("social_presence_stop", { accountId, sessionId });
}

const presenceEventSchema = z.object({ sessionId: z.string().uuid(), snapshot: syncSchema.optional(), error: z.string().max(4096).optional() });
export async function listenSocialPresence(callback: (event: z.infer<typeof presenceEventSchema>) => void): Promise<UnlistenFn> {
    return listen("social-presence", ({ payload }) => {
        const result = presenceEventSchema.safeParse(payload);
        if (result.success) callback(result.data);
    });
}

export async function socialSearch(accountId: string, query: string): Promise<SocialIdentity[]> {
	const result = await api.invoke<unknown>("social_request", { accountId, request: { action: "search", query } });
	return z.object({ users: z.array(identitySchema) }).parse(result).users;
}

export async function socialFriendAction(accountId: string, action: "invite" | "accept" | "remove" | "block" | "unblock", targetId: string): Promise<void> {
	const result = await api.invoke<unknown>("social_request", { accountId, request: { action, targetId } });
	z.object({ ok: z.literal(true) }).parse(result);
}

export async function socialCreateRoom(accountId: string, host: string, port: number): Promise<{ code: string; expiresAt: number }> {
    return z.object({ code: z.string().regex(/^\d{6}$/), expiresAt: z.number() }).parse(await api.invoke("social_request", { accountId, request: { action: "room_create", host, port } }));
}
export async function socialJoinRoom(accountId: string, code: string): Promise<{ host: string; port: number }> {
    return z.object({ host: z.string(), port: z.number().int().min(1).max(65535) }).parse(await api.invoke("social_request", { accountId, request: { action: "room_join", code } }));
}
export async function socialCloseRoom(accountId: string): Promise<void> {
    await api.invoke("social_request", { accountId, request: { action: "room_close" } });
}

export const friendsSnapshotSchema = z.object({ friends: z.array(friendSchema).max(200) });
export async function socialStreamTicket(accountId: string): Promise<string | null> {
    const result = z.object({ url: z.string().url().nullable() }).parse(await api.invoke("social_request", { accountId, request: { action: "stream_ticket" } }));
    if (result.url && new URL(result.url).protocol !== "wss:") throw new Error(uiText("ui.dae8daa6158ee9fa"));
    return result.url;
}

const packEntrySchema = z.object({source:z.enum(['modrinth','curseforge']),projectId:z.string().regex(/^[a-zA-Z0-9-]{1,80}$/),versionId:z.string().regex(/^[a-zA-Z0-9-]{1,80}$/),name:z.string().min(1).max(200)});
const collectionSchema = z.object({id:z.string().regex(/^[a-zA-Z0-9-]{1,64}$/),title:z.string().min(1).max(80),description:z.string().max(240),entries:z.array(packEntrySchema).max(8)});
export type PackEntry = z.infer<typeof packEntrySchema>;
export type PackCollection = z.infer<typeof collectionSchema>;
const packArtworkSchema = z.object({name:z.string().max(80),title:z.string().max(80),icon:z.string().max(2048),kind:z.enum(['mod','modpack']).optional()});
export type PackArtwork = z.infer<typeof packArtworkSchema>;
const publicProfileSchema = identitySchema.extend({ profileStyle: profileStyleSchema.default(defaultProfileStyle), role: z.enum(["owner", "member"]).default("member"), packArtwork:z.array(packArtworkSchema).max(24).default([]), collections:z.array(collectionSchema).max(24).default([]), displayName: z.string().max(32).default(''), status: z.string().max(80).default(''), description: z.string().max(400), banner: z.string().max(934000), portrait: z.string().max(934000), packs: z.array(z.string().max(80)).max(24) });
export type PublicProfile = z.infer<typeof publicProfileSchema>;
export type PublicProfileDraft = Pick<PublicProfile, 'displayName' | 'status' | 'description' | 'banner' | 'portrait' | 'packs' | 'collections' | 'profileStyle' | 'packArtwork'>;
export async function socialPublicProfile(accountId: string, targetId?: string): Promise<PublicProfile> {
    return z.object({profile: publicProfileSchema}).parse(await api.invoke('social_request', {accountId, request: {action:'profile_get', targetId, collectionsLimit:24, favouritesLimit:24}})).profile;
}
export async function socialSaveProfile(accountId: string, profile: Pick<PublicProfile, 'description' | 'banner' | 'portrait' | 'packs' | 'displayName' | 'status'> & {collections?:PackCollection[];packArtwork?:PackArtwork[];profileStyle?:PublicProfile['profileStyle']}): Promise<void> {
    z.object({ok:z.literal(true)}).parse(await api.invoke('social_request', {accountId, request:{action:'profile_save',collectionsLimit:24,...profile}}));
}

export type VoiceSignalKind = "invite" | "accept" | "decline" | "offer" | "answer" | "ice" | "leave" | "screen_state" | "room_peers";

export interface VoiceSignalEvent {
	id: string;
	roomId: string;
	senderId: string;
	senderName: string;
	senderAvatar: string | null;
	kind: VoiceSignalKind;
	payload: Record<string, unknown>;
	createdAt: number;
}

const voiceEventSchema = z.object({
	id: z.string(),
	roomId: z.string(),
	senderId: z.string(),
	senderName: z.string(),
	senderAvatar: z.string().nullable().optional().transform((v) => v ?? null),
	kind: z.enum(["invite", "accept", "decline", "offer", "answer", "ice", "leave", "screen_state", "room_peers"]),
	payload: z.record(z.string(), z.unknown()).default({}),
	createdAt: z.number()
});

export async function socialVoiceInvite(accountId: string, targetId: string, roomId: string): Promise<void> {
	z.object({ ok: z.literal(true) }).parse(
		await api.invoke("social_request", { accountId, request: { action: "voice_invite", targetId, roomId } })
	);
}

export async function socialVoiceSignal(
	accountId: string,
	targetId: string,
	roomId: string,
	kind: VoiceSignalKind,
	payload: Record<string, unknown> = {}
): Promise<void> {
	z.object({ ok: z.literal(true) }).parse(
		await api.invoke("social_request", {
			accountId,
			request: { action: "voice_signal", targetId, roomId, kind, payload }
		})
	);
}

export async function socialVoicePoll(accountId: string, roomId?: string): Promise<VoiceSignalEvent[]> {
	const result = await api.invoke<unknown>("social_request", {
		accountId,
		request: { action: "voice_poll", roomId }
	});
	return z.object({ events: z.array(voiceEventSchema) }).parse(result).events;
}

export async function socialVoiceLeave(accountId: string, roomId: string): Promise<void> {
	await api.invoke("social_request", { accountId, request: { action: "voice_leave", roomId } });
}

export async function socialVoiceIce(accountId: string): Promise<RTCIceServer[]> {
	const result = await api.invoke<unknown>("social_request", { accountId, request: { action: "voice_ice" } });
	return z.object({
		iceServers: z.array(
			z.object({
				urls: z.union([z.string(), z.array(z.string())]),
				username: z.string().optional(),
				credential: z.string().optional()
			})
		)
	}).parse(result).iceServers;
}

export interface HttpVoiceRelayEvent {
	from: string;
	kind: "audio" | "screen" | "screen_stop";
	data?: string;
}

export interface HttpVoiceRelayResponse {
	peers: string[];
	nextSeq: number;
	events: HttpVoiceRelayEvent[];
}

export async function socialVoiceRelay(
	accountId: string,
	payload: { roomId: string; seq: number; audio?: string; screen?: string; screenStop?: boolean }
): Promise<HttpVoiceRelayResponse> {
	const result = await api.invoke<unknown>("social_request", {
		accountId,
		request: { action: "voice_relay", ...payload }
	});
	return z.object({
		peers: z.array(z.string()).default([]),
		nextSeq: z.number().default(0),
		events: z.array(
			z.object({
				from: z.string(),
				kind: z.enum(["audio", "screen", "screen_stop"]),
				data: z.string().optional()
			})
		).default([])
	}).parse(result);
}

const communityMemberSchema = z.object({
	id: z.string().uuid(),
	username: z.string(),
	displayName: z.string().default(""),
	avatarUrl: z.string().nullable().optional().transform((v) => v ?? null),
	cardBackground: z.string().default(""),
	status: z.enum(["online", "in_game", "offline"]).default("offline"),
	lastSeen: z.string().nullable().optional().transform((v) => v ?? null),
	role: z.enum(["owner", "member"]).default("member"),
	plan: z.enum(["free", "plus", "pro"]).default("free"),
	tags: z.array(z.string()).default([]),
	relationship: z.enum(["self", "friend", "pending_out", "pending_in", "none"]).default("none")
});
export type CommunityMember = z.infer<typeof communityMemberSchema>;

export async function socialCommunity(accountId: string, query?: string, offset = 0): Promise<CommunityMember[]> {
	const result = await api.invoke<unknown>("social_request", {
		accountId,
		request: { action: "community", query: query?.trim() || undefined, offset }
	});
	return z.object({ members: z.array(communityMemberSchema) }).parse(result).members;
}
