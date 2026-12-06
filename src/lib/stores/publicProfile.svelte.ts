import type { Friend } from '$lib/api/social';
export type ProfileTarget = Partial<Friend> & { id: string; username: string };
let target = $state<Friend | null>(null);
let open = $state(false);
let own = $state(false);
function normalizeTarget(entry: ProfileTarget): Friend {
    return {
        mcVersion: null,
        loader: null,
        status: 'offline',
        incoming: false,
        lastSeen: null,
        activity: null,
        avatarUrl: null,
        serverIp: null,
        serverPort: null,
        ...entry
    };
}
export const publicProfile = {
    get target() { return target; }, get open() { return open; }, get own() { return own; },
    show(friend: ProfileTarget) { target = normalizeTarget(friend); own = false; open = true; },
    edit() { target = null; own = true; open = true; },
    close() { open = false; }
};
