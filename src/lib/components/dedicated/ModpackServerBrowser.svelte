<script lang="ts">
	import { Search, Download, X, Loader2, Package, CheckCircle2, ArrowLeft } from 'lucide-svelte';
	import { modsSearch, modsVersions } from '$lib/api/mods';
	import type { ModSearchResultItem, ModVersion } from '$lib/api/types';
	import {
		createLocalServer,
		serverManage,
		type LocalServerConfig,
		type ServerCatalogVersion
	} from '$lib/api/localServers';
	import { toast } from '$lib/stores/toasts.svelte';
	import { button } from '$lib/components/ui/button';
	import LoaderLogo from '$lib/components/mods/LoaderLogo.svelte';

	interface Props {
		open: boolean;
		onClose: () => void;
		onCreated: (server: LocalServerConfig, meta: { modpackName: string; source: string; projectId: string; loader: string }) => void;
	}

	let { open, onClose, onCreated }: Props = $props();

	let query = $state('');
	let source = $state<'all' | 'modrinth' | 'curseforge'>('all');
	let loader = $state('');
	let sortBy = $state('downloads');
	let loading = $state(false);
	let items = $state<ModSearchResultItem[]>([]);
	let error = $state('');

	let selectedPack = $state<ModSearchResultItem | null>(null);
	let versions = $state<Array<{ id: string; name: string; gameVersions: string[]; loaders: string[] }>>([]);
	let loadingVersions = $state(false);
	let selectedVersionId = $state('');
	let serverName = $state('');
	let ramMb = $state(4096);
	let maxPlayers = $state(10);
	let eulaAccepted = $state(true);
	let installing = $state(false);
	let installStatus = $state('');

	async function runSearch() {
		loading = true;
		error = '';
		try {
			const res = await modsSearch(
				query.trim(),
				'',
				24,
				0,
				'modpack',
				sortBy,
				loader || undefined,
				undefined,
				source === 'all' ? undefined : source
			);
			items = res || [];
		} catch (err) {
			error = err instanceof Error ? err.message : 'Não foi possível buscar modpacks.';
			items = [];
		} finally {
			loading = false;
		}
	}

	$effect(() => {
		if (open && items.length === 0 && !loading) {
			void runSearch();
		}
	});

	async function choosePack(pack: ModSearchResultItem) {
		selectedPack = pack;
		serverName = pack.title.slice(0, 40);
		versions = [];
		selectedVersionId = '';
		loadingVersions = true;
		try {
			const packSource = (pack.source || 'modrinth').toLowerCase();
			let list: Array<{ id: string; name: string; gameVersions: string[]; loaders: string[] }> = [];
			try {
				const catVersions = await serverManage<ServerCatalogVersion[]>({
					action: 'catalog_versions',
					project: pack.sourceId,
					source: packSource
				});
				list = catVersions || [];
			} catch {
				const fallback: ModVersion[] = await modsVersions(pack.sourceId, '', packSource);
				list = (fallback || []).map((v) => ({
					id: v.id,
					name: v.name || v.versionNumber || v.id,
					gameVersions: v.gameVersions || [],
					loaders: v.loaders || []
				}));
			}
			versions = list.slice(0, 30);
			if (versions.length > 0) selectedVersionId = versions[0].id;
		} catch (err) {
			toast(err instanceof Error ? err.message : 'Falha ao carregar versões do modpack.', 'error');
		} finally {
			loadingVersions = false;
		}
	}

	async function installModpackServer() {
		if (!selectedPack || !selectedVersionId || !eulaAccepted || installing) return;
		installing = true;
		installStatus = 'Criando estrutura isolada do servidor...';
		try {
			const ver = versions.find((v) => v.id === selectedVersionId);
			const mcVersion = ver?.gameVersions?.[0] || '1.21.1';
			const packLoader = (ver?.loaders?.[0] || loader || 'fabric').toLowerCase();
			const packSource = (selectedPack.source || 'modrinth').toLowerCase();

			const created = await createLocalServer({
				name: serverName.trim() || selectedPack.title.slice(0, 40),
				mcVersion,
				ramMb,
				maxPlayers,
				eulaAccepted
			});

			installStatus = `Instalando ${selectedPack.title} no servidor dedicado...`;
			await serverManage({
				action: 'install_catalog_pack',
				id: created.id,
				project: selectedPack.sourceId,
				version: selectedVersionId,
				source: packSource
			});

			toast(`Servidor "${created.name}" criado com o modpack ${selectedPack.title}!`, 'success');
			onCreated(created, {
				modpackName: selectedPack.title,
				source: packSource,
				projectId: selectedPack.sourceId,
				loader: packLoader
			});
			selectedPack = null;
			onClose();
		} catch (err) {
			toast(err instanceof Error ? err.message : 'Erro ao criar servidor com modpack.', 'error');
		} finally {
			installing = false;
			installStatus = '';
		}
	}

	function formatDownloads(n: number | undefined): string {
		if (!n) return '0';
		if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
		if (n >= 1_000) return `${(n / 1_000).toFixed(1)}K`;
		return String(n);
	}
</script>

{#if open}
	<div class="fixed inset-0 z-[9000] flex items-center justify-center bg-black/80 p-4 backdrop-blur-md">
		<div class="flex h-[86vh] w-full max-w-5xl flex-col overflow-hidden rounded-[12px] border border-border-strong bg-[rgb(var(--bg-elevated))] shadow-elevated">
			<div class="flex items-center justify-between border-b border-border px-6 py-4">
				<div class="flex items-center gap-3">
					{#if selectedPack}
						<button type="button" onclick={() => (selectedPack = null)} class={button({ variant: 'secondary', size: 'iconSm' })} aria-label="Voltar">
							<ArrowLeft class="h-4 w-4" />
						</button>
					{/if}
					<div>
						<h2 class="text-sm font-bold text-fg">
							{selectedPack ? `Instalar Modpack · ${selectedPack.title}` : 'Catálogo de Modpacks para Servidor'}
						</h2>
						<p class="text-[11px] text-fg-muted">
							{selectedPack
								? 'Selecione a versão e os recursos. O LuxMC prepara loader, mods e pastas automaticamente.'
								: 'Busque modpacks oficiais no Modrinth e CurseForge.'}
						</p>
					</div>
				</div>
				<button type="button" onclick={onClose} class={button({ variant: 'ghost', size: 'iconSm' })} aria-label="Fechar">
					<X class="h-4 w-4" />
				</button>
			</div>

			{#if !selectedPack}
				<div class="flex flex-wrap items-center gap-2 border-b border-border bg-[rgb(var(--bg))] px-6 py-3">
					<form
						class="flex min-w-[240px] flex-1 items-center gap-2 rounded-[8px] border border-border-strong bg-[rgb(var(--bg-elevated))] px-3 py-1.5"
						onsubmit={(e) => {
							e.preventDefault();
							void runSearch();
						}}
					>
						<Search class="h-4 w-4 text-fg-muted" />
						<input
							type="search"
							bind:value={query}
							placeholder="Buscar modpack (ex.: Cobblemon, Better MC, All the Mods)..."
							class="w-full bg-transparent text-xs text-fg placeholder:text-fg-subtle focus:outline-none"
						/>
						<button type="submit" class={button({ variant: 'primary', size: 'sm' })}>
							Buscar
						</button>
					</form>

					<select
						bind:value={source}
						onchange={() => void runSearch()}
						class="h-9 rounded-[8px] border border-border-strong bg-[rgb(var(--bg-elevated))] px-3 text-xs text-fg"
					>
						<option value="all">Modrinth + CurseForge</option>
						<option value="modrinth">Modrinth</option>
						<option value="curseforge">CurseForge</option>
					</select>

					<select
						bind:value={loader}
						onchange={() => void runSearch()}
						class="h-9 rounded-[8px] border border-border-strong bg-[rgb(var(--bg-elevated))] px-3 text-xs text-fg"
					>
						<option value="">Todos os loaders</option>
						<option value="fabric">Fabric</option>
						<option value="forge">Forge</option>
						<option value="neoforge">NeoForge</option>
						<option value="quilt">Quilt</option>
					</select>

					<select
						bind:value={sortBy}
						onchange={() => void runSearch()}
						class="h-9 rounded-[8px] border border-border-strong bg-[rgb(var(--bg-elevated))] px-3 text-xs text-fg"
					>
						<option value="downloads">Mais baixados</option>
						<option value="relevance">Relevância</option>
						<option value="updated">Atualizados</option>
					</select>
				</div>

				<div class="flex-1 overflow-y-auto p-6">
					{#if loading}
						<div class="flex h-56 items-center justify-center gap-2 text-sm text-fg-muted">
							<Loader2 class="h-5 w-5 animate-spin text-brand-400" />
							<span>Carregando catálogo de modpacks...</span>
						</div>
					{:else if error}
						<div class="rounded-[8px] border border-danger/40 bg-danger/10 p-4 text-sm text-danger">
							{error}
						</div>
					{:else if items.length === 0}
						<div class="flex h-56 flex-col items-center justify-center gap-2 text-center text-sm text-fg-muted">
							<Package class="h-8 w-8 text-fg-subtle" />
							<span>Nenhum modpack encontrado para essa busca.</span>
						</div>
					{:else}
						<div class="grid grid-cols-1 gap-3 md:grid-cols-2 lg:grid-cols-3">
							{#each items as pack (`${pack.source}:${pack.sourceId}`)}
								<button
									type="button"
									onclick={() => void choosePack(pack)}
									class="group flex flex-col gap-3 rounded-[10px] border border-border bg-[rgb(var(--bg))] p-4 text-left transition-colors hover:border-brand-400/60 hover:bg-bg-subtle/70"
								>
									<div class="flex items-start gap-3">
										{#if pack.iconUrl}
											<img
												src={pack.iconUrl}
												alt={pack.title}
												class="h-12 w-12 shrink-0 rounded-[8px] object-cover"
												loading="lazy"
											/>
										{:else}
											<div class="flex h-12 w-12 shrink-0 items-center justify-center rounded-[8px] bg-bg-subtle text-fg-muted">
												<Package class="h-6 w-6" />
											</div>
										{/if}
										<div class="min-w-0 flex-1">
											<div class="truncate text-sm font-semibold text-fg group-hover:text-brand-400">
												{pack.title}
											</div>
											<div class="truncate text-xs text-fg-muted">
												por {pack.author || 'Comunidade'}
											</div>
										</div>
									</div>
									<p class="line-clamp-2 text-xs text-fg-muted">
										{pack.description || 'Modpack compatível com servidor dedicado.'}
									</p>
									<div class="mt-auto flex items-center justify-between pt-1 text-[11px] text-fg-subtle">
										<span class="rounded-[6px] border border-border bg-bg-subtle px-2 py-0.5 uppercase">
											{pack.source || 'modrinth'}
										</span>
										<span class="flex items-center gap-1 font-medium text-fg-muted">
											<Download class="h-3 w-3" />
											{formatDownloads(pack.downloads)}
										</span>
									</div>
								</button>
							{/each}
						</div>
					{/if}
				</div>
			{:else}
				<div class="flex-1 overflow-y-auto p-6">
					<div class="mx-auto max-w-xl space-y-5">
						<div class="flex items-center gap-4 rounded-[10px] border border-border-strong bg-[rgb(var(--bg))] p-4">
							{#if selectedPack.iconUrl}
								<img
									src={selectedPack.iconUrl}
									alt={selectedPack.title}
									class="h-14 w-14 rounded-[8px] object-cover"
								/>
							{/if}
							<div class="min-w-0 flex-1">
								<h3 class="truncate text-base font-bold text-fg">{selectedPack.title}</h3>
								<p class="line-clamp-2 text-xs text-fg-muted">{selectedPack.description}</p>
							</div>
						</div>

						<div class="space-y-4">
							<label class="block space-y-1.5">
								<span class="text-xs font-semibold text-fg">Nome do Servidor</span>
								<input
									type="text"
									bind:value={serverName}
									maxlength="48"
									class="w-full rounded-[8px] border border-border-strong bg-[rgb(var(--bg))] px-3.5 py-2.5 text-sm text-fg focus:border-brand-400 focus:outline-none"
								/>
							</label>

							<label class="block space-y-1.5">
								<span class="text-xs font-semibold text-fg">Versão do Modpack</span>
								{#if loadingVersions}
									<div class="flex items-center gap-2 rounded-[8px] border border-border bg-[rgb(var(--bg))] px-3.5 py-2.5 text-xs text-fg-muted">
										<Loader2 class="h-4 w-4 animate-spin" /> Carregando versões...
									</div>
								{:else if versions.length === 0}
									<div class="rounded-[8px] border border-danger/40 bg-danger/10 px-3.5 py-2.5 text-xs text-danger">
										Nenhuma versão de servidor encontrada para este modpack.
									</div>
								{:else}
									<select
										bind:value={selectedVersionId}
										class="w-full rounded-[8px] border border-border-strong bg-[rgb(var(--bg))] px-3.5 py-2.5 text-sm text-fg focus:border-brand-400 focus:outline-none"
									>
										{#each versions as v (v.id)}
											<option value={v.id}>
												{v.name} {v.gameVersions?.length ? `· MC ${v.gameVersions[0]}` : ''} {v.loaders?.length ? `(${v.loaders.join('/')})` : ''}
											</option>
										{/each}
									</select>
								{/if}
							</label>

							<div class="grid grid-cols-2 gap-4">
								<label class="block space-y-1.5">
									<span class="text-xs font-semibold text-fg">Memória RAM ({(ramMb / 1024).toFixed(1)} GB)</span>
									<input type="range" min="2048" max="16384" step="512" bind:value={ramMb} class="w-full accent-brand-500" />
								</label>
								<label class="block space-y-1.5">
									<span class="text-xs font-semibold text-fg">Máximo de Jogadores</span>
									<input
										type="number"
										min="2"
										max="50"
										bind:value={maxPlayers}
										class="w-full rounded-[8px] border border-border-strong bg-[rgb(var(--bg))] px-3.5 py-2 text-sm text-fg focus:border-brand-400 focus:outline-none"
									/>
								</label>
							</div>

							<label class="flex cursor-pointer items-center gap-2.5 rounded-[8px] border border-border bg-[rgb(var(--bg))] p-3 text-xs text-fg-muted">
								<input type="checkbox" bind:checked={eulaAccepted} class="h-4 w-4 accent-brand-500" />
								<span>Aceito o Minecraft EULA (Mojang) para hospedar este servidor dedicado no meu PC.</span>
							</label>
						</div>

						{#if installStatus}
							<div class="flex items-center gap-2 rounded-[8px] border border-brand-500/40 bg-brand-500/15 px-4 py-3 text-xs text-brand-300">
								<Loader2 class="h-4 w-4 animate-spin" />
								<span>{installStatus}</span>
							</div>
						{/if}

						<div class="flex justify-end gap-2 border-t border-border pt-4">
							<button type="button" onclick={() => (selectedPack = null)} disabled={installing} class={button({ variant: 'secondary', size: 'sm' })}>
								Voltar
							</button>
							<button
								type="button"
								onclick={() => void installModpackServer()}
								disabled={installing || !selectedVersionId || !eulaAccepted}
								class={button({ variant: 'primary', size: 'sm' })}
							>
								{#if installing}
									<Loader2 class="h-3.5 w-3.5 animate-spin" />
									Instalando...
								{:else}
									<CheckCircle2 class="h-3.5 w-3.5" />
									Criar e Instalar Modpack
								{/if}
							</button>
						</div>
					</div>
				</div>
			{/if}
		</div>
	</div>
{/if}
