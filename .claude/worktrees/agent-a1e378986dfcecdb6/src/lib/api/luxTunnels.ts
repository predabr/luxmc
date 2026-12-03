const TUNNEL_BASES = [
	'https://luxmc-r92.pages.dev/api/tunnels',
	'https://luxmc-official-2.sldz.shop/api/tunnels'
];

export interface DedicatedTunnelServer {
	id: string;
	ownerSocialId: string;
	ownerUsername: string;
	name: string;
	slug: string;
	address: string;
	mcVersion: string;
	loader: string;
	modpackName: string | null;
	modpackSource: string | null;
	modpackProjectId: string | null;
	status: 'online' | 'offline';
	playersOnline: number;
	maxPlayers: number;
	ramMb: number;
	hasInvite: boolean;
	lastHeartbeatAt: number;
	createdAt: number;
	updatedAt: number;
}

async function tunnelFetch<T>(path: string, init?: RequestInit): Promise<T> {
	let lastError: Error | null = null;
	for (const base of TUNNEL_BASES) {
		try {
			const res = await fetch(`${base}/${path}`, {
				...init,
				headers: {
					'Content-Type': 'application/json',
					...(init?.headers || {})
				},
				signal: AbortSignal.timeout(12000)
			});
			const data = await res.json().catch(() => ({}));
			if (!res.ok) {
				const msg = typeof data?.error === 'string' ? data.error : `Erro HTTP ${res.status}`;
				if (res.status >= 400 && res.status < 500) {
					throw Object.assign(new Error(msg), { clientError: true });
				}
				throw new Error(msg);
			}
			return data as T;
		} catch (err: any) {
			if (err?.clientError) throw err;
			lastError = err instanceof Error ? err : new Error(String(err));
		}
	}
	throw lastError || new Error('Não foi possível conectar ao serviço de túneis do LuxMC.');
}

export async function registerDedicatedTunnel(payload: {
	serverId: string;
	name: string;
	ownerSocialId: string;
	ownerUsername: string;
	mcVersion: string;
	loader: string;
	modpackName?: string | null;
	modpackSource?: string | null;
	modpackProjectId?: string | null;
	inviteCode?: string | null;
	maxPlayers: number;
	ramMb: number;
	playersOnline?: number;
}): Promise<DedicatedTunnelServer> {
	const data = await tunnelFetch<{ server: DedicatedTunnelServer }>('register', {
		method: 'POST',
		body: JSON.stringify(payload)
	});
	return data.server;
}

export async function heartbeatDedicatedTunnel(payload: {
	serverId: string;
	status: 'online' | 'offline';
	playersOnline: number;
	inviteCode?: string | null;
}): Promise<void> {
	await tunnelFetch('heartbeat', {
		method: 'POST',
		body: JSON.stringify(payload)
	});
}

export async function closeDedicatedTunnel(serverId: string): Promise<void> {
	await tunnelFetch('close', {
		method: 'POST',
		body: JSON.stringify({ serverId })
	});
}

export async function resolveDedicatedTunnel(
	address: string,
	guestUsername?: string
): Promise<{ server: DedicatedTunnelServer; inviteCode: string }> {
	const qs = new URLSearchParams({ address });
	if (guestUsername) qs.set('guest', guestUsername);
	return tunnelFetch<{ server: DedicatedTunnelServer; inviteCode: string }>(`resolve?${qs.toString()}`, {
		method: 'GET'
	});
}

export async function listDedicatedTunnels(ownerId?: string): Promise<DedicatedTunnelServer[]> {
	const qs = ownerId ? `?ownerId=${encodeURIComponent(ownerId)}` : '';
	const data = await tunnelFetch<{ servers: DedicatedTunnelServer[] }>(`list${qs}`, {
		method: 'GET'
	});
	return data.servers || [];
}
