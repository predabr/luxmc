<script lang="ts">
	import { X, Globe, Loader2, CheckCircle2, Copy } from 'lucide-svelte';
	import { resolveDedicatedTunnel, type DedicatedTunnelServer } from '$lib/api/luxTunnels';
	import { joinTunnel, type TunnelStatus } from '$lib/api/tunnel';
	import { account } from '$lib/stores/account.svelte';
	import { toast } from '$lib/stores/toasts.svelte';
	import { button } from '$lib/components/ui/button';
	import { translateUi as uiText } from '$lib/i18n/useTranslation.svelte';

	interface Props {
		open: boolean;
		onClose: () => void;
	}

	let { open, onClose }: Props = $props();

	let address = $state('');
	let connecting = $state(false);
	let connectedServer = $state<DedicatedTunnelServer | null>(null);
	let tunnel = $state<TunnelStatus | null>(null);
	let error = $state('');

	async function handleConnect() {
		if (!address.trim() || connecting) return;
		connecting = true;
		error = '';
		try {
			const resolved = await resolveDedicatedTunnel(address.trim(), account.value?.username || undefined);
			const status = await joinTunnel(resolved.inviteCode);
			connectedServer = resolved.server;
			tunnel = status;
			toast(uiText('dedicatedHosting.toastTunnelConnected', { name: resolved.server.name }), 'success');
		} catch (err) {
			error = err instanceof Error ? err.message : uiText('dedicatedHosting.errConnect');
		} finally {
			connecting = false;
		}
	}

	function copyLocal() {
		if (!tunnel?.localAddress) return;
		void navigator.clipboard.writeText(tunnel.localAddress);
		toast(uiText('dedicatedHosting.toastLocalCopied'), 'success');
	}
</script>

{#if open}
	<div class="fixed inset-0 z-[9000] flex animate-fade-in items-center justify-center bg-bg-overlay/85 p-4" role="presentation" onclick={(e) => { if (e.target === e.currentTarget) onClose(); }} onkeydown={(e) => { if (e.key === 'Escape') onClose(); }}>
		<div class="flex max-h-[92vh] w-full max-w-md animate-slide-up flex-col overflow-hidden rounded-2xl border border-border bg-bg-elevated shadow-elevated" role="dialog" aria-modal="true">
			<div class="flex shrink-0 items-center justify-between gap-3 border-b border-border px-6 py-5">
				<div class="flex items-center gap-2.5">
					<div class="flex h-10 w-10 shrink-0 items-center justify-center rounded-lg border border-brand-500/30 bg-brand-500/15 text-brand-400">
						<Globe class="h-5 w-5" />
					</div>
					<h2 class="text-base font-bold text-fg">{uiText('dedicatedHosting.connectModalTitle')}</h2>
				</div>
				<button type="button" onclick={onClose} class={button({ variant: 'ghost', size: 'icon' })} aria-label={uiText('common.close')}>
					<X class="h-4 w-4" />
				</button>
			</div>

			<div class="space-y-4 overflow-y-auto p-6">
				<p class="text-sm leading-relaxed text-fg-muted">
					{uiText('dedicatedHosting.connectModalBody', { example: 'cobble-pedro.luxmc.play' })}
				</p>

				<form
					class="space-y-3"
					onsubmit={(e) => {
						e.preventDefault();
						void handleConnect();
					}}
				>
					<input
						type="text"
						bind:value={address}
						placeholder="meu-mundo.luxmc.play"
						class="h-[42px] w-full rounded-lg border border-border-strong bg-surface-input px-4 text-sm text-fg placeholder:text-fg-subtle focus:border-brand-400 focus:outline-none"
					/>
					<button
						type="submit"
						disabled={connecting || !address.trim()}
						class={button({ variant: 'primary', size: 'lg', block: true })}
					>
						{#if connecting}
							<Loader2 class="h-4 w-4 animate-spin" />
							{uiText('dedicatedHosting.connectingTunnel')}
						{:else}
							{uiText('dedicatedHosting.connectToServer')}
						{/if}
					</button>
				</form>

				{#if error}
					<div class="rounded-lg border border-danger/40 bg-danger/10 p-4 text-sm text-danger" role="alert">
						{error}
					</div>
				{/if}

				{#if connectedServer && tunnel}
					<div class="space-y-3 rounded-lg border border-success/40 bg-success/10 p-5" role="status">
						<div class="flex items-center gap-2 text-sm font-semibold text-success">
							<CheckCircle2 class="h-4 w-4" />
							<span>{uiText('dedicatedHosting.tunnelConnected', { name: connectedServer.name })}</span>
						</div>
						<p class="text-sm leading-relaxed text-fg-muted">
							{uiText('dedicatedHosting.tunnelMeta', { version: connectedServer.mcVersion, loader: connectedServer.loader, host: connectedServer.ownerUsername })}
						</p>
						{#if tunnel.localAddress}
							<div class="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-border bg-bg px-4 py-2 text-sm">
								<code class="font-mono text-fg">{tunnel.localAddress}</code>
								<button type="button" onclick={copyLocal} class={button({ variant: 'ghostBrand', size: 'md' })}>
									<Copy class="h-5 w-5" /> {uiText('common.copy')}
								</button>
							</div>
						{/if}
						<p class="text-sm leading-relaxed text-fg-muted">
							{uiText('dedicatedHosting.lanHint')}
						</p>
					</div>
				{/if}
			</div>
		</div>
	</div>
{/if}
