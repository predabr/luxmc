<script lang="ts">
	import { X, Globe, Loader2, CheckCircle2, Copy } from 'lucide-svelte';
	import { resolveDedicatedTunnel, type DedicatedTunnelServer } from '$lib/api/luxTunnels';
	import { joinTunnel, type TunnelStatus } from '$lib/api/tunnel';
	import { account } from '$lib/stores/account.svelte';
	import { toast } from '$lib/stores/toasts.svelte';
	import { button } from '$lib/components/ui/button';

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
			toast(`Conectado ao túnel de ${resolved.server.name}! Abra o Minecraft em Multijogador.`, 'success');
		} catch (err) {
			error = err instanceof Error ? err.message : 'Não foi possível conectar ao servidor.';
		} finally {
			connecting = false;
		}
	}

	function copyLocal() {
		if (!tunnel?.localAddress) return;
		void navigator.clipboard.writeText(tunnel.localAddress);
		toast('Endereço local copiado!', 'success');
	}
</script>

{#if open}
	<div class="fixed inset-0 z-[9000] flex items-center justify-center bg-black/80 p-4 backdrop-blur-md">
		<div class="w-full max-w-md overflow-hidden rounded-[12px] border border-border-strong bg-[rgb(var(--bg-elevated))] shadow-elevated">
			<div class="flex items-center justify-between border-b border-border px-6 py-4">
				<div class="flex items-center gap-2.5">
					<div class="flex h-8 w-8 items-center justify-center rounded-[8px] border border-brand-500/30 bg-brand-500/15 text-brand-400">
						<Globe class="h-4 w-4" />
					</div>
					<h2 class="text-sm font-bold text-fg">Conectar por Endereço LuxMC</h2>
				</div>
				<button type="button" onclick={onClose} class={button({ variant: 'ghost', size: 'iconSm' })} aria-label="Fechar">
					<X class="h-4 w-4" />
				</button>
			</div>

			<div class="space-y-4 p-6">
				<p class="text-xs leading-relaxed text-fg-muted">
					Digite o endereço exclusivo do servidor (ex.: <code class="rounded bg-bg-subtle px-1.5 py-0.5 text-fg">cobble-pedro.luxmc.play</code>). O túnel LuxMC conecta direto sem precisar abrir portas no roteador.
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
						class="w-full rounded-[8px] border border-border-strong bg-[rgb(var(--bg))] px-3.5 py-2.5 text-sm text-fg placeholder:text-fg-subtle focus:border-brand-400 focus:outline-none"
					/>
					<button
						type="submit"
						disabled={connecting || !address.trim()}
						class={button({ variant: 'primary', size: 'md', block: true })}
					>
						{#if connecting}
							<Loader2 class="h-4 w-4 animate-spin" />
							Estabelecendo túnel...
						{:else}
							Conectar ao Servidor
						{/if}
					</button>
				</form>

				{#if error}
					<div class="rounded-[8px] border border-danger/40 bg-danger/10 p-3 text-xs text-danger">
						{error}
					</div>
				{/if}

				{#if connectedServer && tunnel}
					<div class="space-y-2.5 rounded-[8px] border border-success/40 bg-success/10 p-4">
						<div class="flex items-center gap-2 text-xs font-semibold text-success">
							<CheckCircle2 class="h-4 w-4" />
							<span>Túnel conectado: {connectedServer.name}</span>
						</div>
						<p class="text-xs text-fg-muted">
							MC {connectedServer.mcVersion} ({connectedServer.loader}) · Host: {connectedServer.ownerUsername}
						</p>
						{#if tunnel.localAddress}
							<div class="flex items-center justify-between rounded-[6px] border border-border bg-[rgb(var(--bg))] px-3 py-2 text-xs">
								<code class="font-mono text-fg">{tunnel.localAddress}</code>
								<button type="button" onclick={copyLocal} class={button({ variant: 'ghostBrand', size: 'sm' })}>
									<Copy class="h-3.5 w-3.5" /> Copiar
								</button>
							</div>
						{/if}
						<p class="text-[11px] text-fg-muted">
							O servidor já aparece automaticamente na lista <strong>Multijogador / LAN</strong> do seu Minecraft.
						</p>
					</div>
				{/if}
			</div>
		</div>
	</div>
{/if}
