<script lang="ts">
	import { X, Loader2, Server } from 'lucide-svelte';
	import { createLocalServer, serverManage, type LocalServerConfig } from '$lib/api/localServers';
	import { versionsList, fetchVersionsDirect, loadersVersions } from '$lib/api/launch';
	import { toast } from '$lib/stores/toasts.svelte';
	import { button } from '$lib/components/ui/button';
	import LoaderLogo from '$lib/components/mods/LoaderLogo.svelte';

	interface Props {
		open: boolean;
		onClose: () => void;
		onCreated: (server: LocalServerConfig, loader: string) => void;
	}

	let { open, onClose, onCreated }: Props = $props();

	const FALLBACK_VERSIONS = ['1.21.11', '1.21.5', '1.21.4', '1.21.1', '1.20.4', '1.20.1', '1.19.4', '1.19.2', '1.18.2', '1.16.5', '1.12.2'];
	const LOADERS = [
		{ id: 'vanilla', label: 'Vanilla', desc: 'Oficial Mojang, leve e direto' },
		{ id: 'fabric', label: 'Fabric', desc: 'Rápido e ideal para mods modernos' },
		{ id: 'neoforge', label: 'NeoForge', desc: 'Modpacks recentes 1.20.4+' },
		{ id: 'forge', label: 'Forge', desc: 'Modpacks clássicos e 1.20.1' },
		{ id: 'quilt', label: 'Quilt', desc: 'Compatível com ecossistema Fabric' }
	];

	let name = $state('Meu Servidor LuxMC');
	let mcVersion = $state('1.21.1');
	let loader = $state('fabric');
	let loaderVersion = $state('');
	let ramMb = $state(4096);
	let maxPlayers = $state(20);
	let eulaAccepted = $state(true);
	let creating = $state(false);

	let allVersions = $state<Array<{ id: string; versionType: string }>>([]);
	let showSnapshots = $state(false);
	let loadingVersions = $state(false);

	let availableLoaderVersions = $state<Array<{ id: string; stable: boolean }>>([]);
	let loadingLoaderVersions = $state(false);
	let loaderReqId = 0;

	const filteredVersions = $derived.by(() => {
		if (allVersions.length === 0) return FALLBACK_VERSIONS;
		const list = allVersions
			.filter((v) => (showSnapshots ? v.versionType === 'release' || v.versionType === 'snapshot' : v.versionType === 'release'))
			.map((v) => v.id);
		return list.length > 0 ? list : FALLBACK_VERSIONS;
	});

	async function loadMinecraftVersions() {
		if (allVersions.length > 0 || loadingVersions) return;
		loadingVersions = true;
		try {
			const res = await versionsList().catch(() => fetchVersionsDirect());
			allVersions = res.versions.map((v) => ({ id: v.id, versionType: v.versionType }));
			if (res.latestRelease) {
				mcVersion = res.latestRelease;
			}
		} catch {
			allVersions = FALLBACK_VERSIONS.map((id) => ({ id, versionType: 'release' }));
		} finally {
			loadingVersions = false;
		}
	}

	async function loadLoaderVersions(selectedLoader: string, selectedMc: string) {
		if (selectedLoader === 'vanilla' || !selectedMc) {
			availableLoaderVersions = [];
			loaderVersion = '';
			loadingLoaderVersions = false;
			return;
		}
		const req = ++loaderReqId;
		loadingLoaderVersions = true;
		try {
			const res = await loadersVersions(selectedLoader, selectedMc);
			if (req !== loaderReqId) return;
			const list = res.versions || [];
			availableLoaderVersions = list;
			const preferred = list.find((v) => v.stable) ?? list[0];
			loaderVersion = preferred?.id ?? '';
		} catch {
			if (req !== loaderReqId) return;
			availableLoaderVersions = [];
			loaderVersion = '';
		} finally {
			if (req === loaderReqId) loadingLoaderVersions = false;
		}
	}

	$effect(() => {
		if (open) {
			void loadMinecraftVersions();
		}
	});

	$effect(() => {
		if (!open) return;
		const currentLoader = loader;
		const currentMc = mcVersion;
		void loadLoaderVersions(currentLoader, currentMc);
	});

	async function handleCreate() {
		if (!name.trim() || !mcVersion.trim() || !eulaAccepted || creating) return;
		creating = true;
		try {
			const created = await createLocalServer({
				name: name.trim(),
				mcVersion: mcVersion.trim(),
				ramMb,
				maxPlayers: Math.max(1, Math.min(1000, Math.round(Number(maxPlayers) || 20))),
				eulaAccepted
			});
			if (loader !== 'vanilla') {
				try {
					let chosen = loaderVersion;
					if (!chosen) {
						const versions = await serverManage<string[]>({
							action: 'loader_versions',
							id: created.id,
							kind: loader
						});
						chosen = versions?.[0] || '';
					}
					if (chosen) {
						await serverManage({
							action: 'set_loader',
							id: created.id,
							loader: { kind: loader, version: chosen }
						});
					}
				} catch (loaderErr) {
					toast(
						loaderErr instanceof Error
							? `Servidor criado, mas o loader falhou: ${loaderErr.message}`
							: 'Servidor criado (configure o loader depois).',
						'error'
					);
				}
			}
			toast(`Servidor "${created.name}" criado!`, 'success');
			onCreated(created, loader);
			onClose();
		} catch (err) {
			toast(err instanceof Error ? err.message : 'Erro ao criar servidor.', 'error');
		} finally {
			creating = false;
		}
	}
</script>

{#if open}
	<div class="fixed inset-0 z-[9000] flex items-center justify-center bg-black/80 p-4 backdrop-blur-md">
		<div class="w-full max-w-2xl overflow-hidden rounded-[12px] border border-border-strong bg-[rgb(var(--bg-elevated))] shadow-elevated">
			<div class="flex items-center justify-between border-b border-border px-6 py-4">
				<div class="flex items-center gap-2.5">
					<div class="flex h-8 w-8 items-center justify-center rounded-[8px] border border-brand-500/30 bg-brand-500/15 text-brand-400">
						<Server class="h-4 w-4" />
					</div>
					<div>
						<h2 class="text-sm font-bold text-fg">Novo Servidor Dedicado</h2>
						<p class="text-[11px] text-fg-muted">Todas as versões oficiais do Minecraft e seleção exata de loader.</p>
					</div>
				</div>
				<button type="button" onclick={onClose} class={button({ variant: 'ghost', size: 'iconSm' })} aria-label="Fechar">
					<X class="h-4 w-4" />
				</button>
			</div>

			<form
				class="space-y-4 p-6"
				onsubmit={(e) => {
					e.preventDefault();
					void handleCreate();
				}}
			>
				<label class="block space-y-1.5">
					<span class="text-xs font-semibold text-fg">Nome do Servidor</span>
					<input
						type="text"
						bind:value={name}
						required
						maxlength="48"
						placeholder="Ex.: Survival da Turma"
						class="w-full rounded-[8px] border border-border-strong bg-[rgb(var(--bg))] px-3.5 py-2.5 text-sm text-fg placeholder:text-fg-subtle focus:border-brand-400 focus:outline-none"
					/>
				</label>

				<div class="space-y-2">
					<span class="text-xs font-semibold text-fg">Loader / Núcleo</span>
					<div class="grid grid-cols-2 gap-2 sm:grid-cols-5">
						{#each LOADERS as item (item.id)}
							<button
								type="button"
								onclick={() => (loader = item.id)}
								class="flex flex-col items-center gap-1.5 rounded-[8px] border px-2.5 py-3 text-center transition-colors {loader === item.id
									? 'border-brand-400 bg-brand-500/15 text-fg'
									: 'border-border bg-[rgb(var(--bg))] text-fg-muted hover:border-border-strong hover:text-fg'}"
							>
								<div class="flex h-8 w-8 items-center justify-center rounded-[7px] border border-border bg-bg-subtle">
									<LoaderLogo loader={item.id} size={20} />
								</div>
								<div class="text-xs font-semibold text-fg">{item.label}</div>
							</button>
						{/each}
					</div>
				</div>

				<div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
					<div class="space-y-1.5">
						<div class="flex items-center justify-between">
							<span class="text-xs font-semibold text-fg">Versão do Minecraft</span>
							<label class="flex cursor-pointer items-center gap-1.5 text-[11px] text-fg-muted">
								<input type="checkbox" bind:checked={showSnapshots} class="h-3.5 w-3.5 accent-brand-500" />
								Snapshots
							</label>
						</div>
						<select
							bind:value={mcVersion}
							disabled={loadingVersions}
							class="w-full rounded-[8px] border border-border-strong bg-[rgb(var(--bg))] px-3 py-2.5 text-sm text-fg focus:border-brand-400 focus:outline-none"
						>
							{#each filteredVersions as v (v)}
								<option value={v}>{v}</option>
							{/each}
						</select>
					</div>

					{#if loader !== 'vanilla'}
						<div class="space-y-1.5">
							<div class="flex items-center justify-between">
								<span class="text-xs font-semibold text-fg">Versão do {LOADERS.find((l) => l.id === loader)?.label}</span>
								{#if loadingLoaderVersions}
									<span class="inline-flex items-center gap-1 text-[11px] text-fg-muted">
										<Loader2 class="h-3 w-3 animate-spin" /> Carregando...
									</span>
								{/if}
							</div>
							{#if availableLoaderVersions.length > 0}
								<select
									bind:value={loaderVersion}
									class="w-full rounded-[8px] border border-border-strong bg-[rgb(var(--bg))] px-3 py-2.5 text-sm text-fg focus:border-brand-400 focus:outline-none"
								>
									{#each availableLoaderVersions as lv (lv.id)}
										<option value={lv.id}>{lv.id}{lv.stable ? ' (Estável)' : ''}</option>
									{/each}
								</select>
							{:else if !loadingLoaderVersions}
								<div class="rounded-[8px] border border-border bg-[rgb(var(--bg))] px-3 py-2.5 text-xs text-fg-muted">
									Sem build listado para MC {mcVersion}
								</div>
							{:else}
								<div class="rounded-[8px] border border-border bg-[rgb(var(--bg))] px-3 py-2.5 text-xs text-fg-muted">
									Buscando versões do loader...
								</div>
							{/if}
						</div>
					{:else}
						<label class="block space-y-1.5">
							<span class="text-xs font-semibold text-fg">Máx. Jogadores (até 1000)</span>
							<input
								type="number"
								min="1"
								max="1000"
								bind:value={maxPlayers}
								class="w-full rounded-[8px] border border-border-strong bg-[rgb(var(--bg))] px-3.5 py-2.5 text-sm text-fg focus:border-brand-400 focus:outline-none"
							/>
						</label>
					{/if}
				</div>

				<div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
					{#if loader !== 'vanilla'}
						<label class="block space-y-1.5">
							<span class="text-xs font-semibold text-fg">Máx. Jogadores (até 1000)</span>
							<input
								type="number"
								min="1"
								max="1000"
								bind:value={maxPlayers}
								class="w-full rounded-[8px] border border-border-strong bg-[rgb(var(--bg))] px-3.5 py-2 text-sm text-fg focus:border-brand-400 focus:outline-none"
							/>
						</label>
					{/if}

					<label class="block space-y-1.5 {loader === 'vanilla' ? 'sm:col-span-2' : ''}">
						<div class="flex items-center justify-between text-xs">
							<span class="font-semibold text-fg">Memória RAM alocada</span>
							<span class="font-mono font-semibold text-brand-400">{(ramMb / 1024).toFixed(1)} GB</span>
						</div>
						<input type="range" min="1024" max="16384" step="512" bind:value={ramMb} class="w-full accent-brand-500" />
					</label>
				</div>

				<label class="flex cursor-pointer items-center gap-2.5 rounded-[8px] border border-border bg-[rgb(var(--bg))] p-3 text-xs text-fg-muted">
					<input type="checkbox" bind:checked={eulaAccepted} class="h-4 w-4 rounded accent-brand-500" />
					<span>Aceito o EULA oficial do Minecraft (Mojang).</span>
				</label>

				<div class="flex justify-end gap-2 border-t border-border pt-4">
					<button type="button" onclick={onClose} class={button({ variant: 'secondary', size: 'sm' })}>
						Cancelar
					</button>
					<button
						type="submit"
						disabled={creating || !eulaAccepted || (loader !== 'vanilla' && !loadingLoaderVersions && availableLoaderVersions.length === 0)}
						class={button({ variant: 'primary', size: 'sm' })}
					>
						{#if creating}
							<Loader2 class="h-3.5 w-3.5 animate-spin" />
							Criando...
						{:else}
							Criar Servidor
						{/if}
					</button>
				</div>
			</form>
		</div>
	</div>
{/if}
