import type { DedicatedTunnelServer } from '$lib/api/luxTunnels';
import type { TunnelStatus } from '$lib/api/tunnel';

export interface PublicTunnelState {
	linked: boolean;
	claimUrl?: string | null;
	address?: string;
	agentRunning?: boolean;
}

export interface ModpackServerMeta {
	modpackName: string;
	source: string;
	projectId: string;
	loader: string;
}

class DedicatedTunnelStore {
	tunnelByServer = $state<Record<string, DedicatedTunnelServer>>({});
	activeTunnelStatus = $state<TunnelStatus | null>(null);
	publicTunnelByServer = $state<Record<string, PublicTunnelState>>({});
	autoNetworkAttempted = $state<Record<string, boolean>>({});
	modpackMetaByServer = $state<Record<string, ModpackServerMeta>>({});
}

export const dedicatedTunnels = new DedicatedTunnelStore();
