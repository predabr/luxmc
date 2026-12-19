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
	import { translateUi as uiText } from '$lib/i18n/useTranslation.svelte';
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
			error = err instanceof Error ? err.message : uiText('dedicatedHosting.errSearchModpacks');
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
			toast(err instanceof Error ? err.message : uiText('dedicatedHosting.errPackVersions'), 'error');
		} finally {
			loadingVersions = false;
		}
	}

	async function installModpackServer() {
		if (!selectedPack || !selectedVersionId || !eulaAccepted || installing) return;
		installing = true;
		installStatus = uiText('dedicatedHosting.installStatusCreate');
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

			installStatus = uiText('dedicatedHosting.installStatusInstall', { title: selectedPack.title });
			await serverManage({
				action: 'install_catalog_pack',
				id: created.id,
				project: selectedPack.sourceId,
				version: selectedVersionId,
				source: packSource
			});

			toast(uiText('dedicatedHosting.toastCreatedWithPack', { name: created.name, title: selectedPack.title }), 'success');
			onCreated(created, {
				modpackName: selectedPack.title,
				source: packSource,
				projectId: selectedPack.sourceId,
				loader: packLoader
			});
			selectedPack = null;
			onClose();
		} catch (err) {
			toast(err instanceof Error ? err.message : uiText('dedicatedHosting.errCreateWithPack'), 'error');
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
	<div class="fixed inset-0 z-[9000] flex animate-fade-in items-center justify-center bg-bg-overlay/85 p-4" role="presentation" onclick={(e) => { if (e.target === e.currentTarget) onClose(); }} onkeydown={(e) => { if (e.key === 'Escape') onClose(); }}>
		<div class="flex h-[86vh] max-h-[92vh] w-full max-w-5xl animate-slide-up flex-col overflow-hidden rounded-2xl border border-border bg-bg-elevated shadow-elevated" role="dialog" aria-modal="true">
			<div class="flex shrink-0 items-center justify-between gap-3 border-b border-border px-6 py-5">
				<div class="flex items-center gap-3">
					{#if selectedPack}
						<button type="button" onclick={() => (selectedPack = null)} class={button({ variant: 'secondary', size: 'icon' })} aria-label={uiText('common.back')}>
							<ArrowLeft class="h-4 w-4" />
						</button>
					{/if}
					<div>
						<h2 class="text-base font-bold text-fg">
							{selectedPack ? uiText('dedicatedHosting.installModpackTitle', { title: selectedPack.title }) : uiText('dedicatedHosting.catalogTitle')}
						</h2>
						<p class="mt-0.5 text-sm leading-relaxed text-fg-muted">
							{selectedPack
								? uiText('dedicatedHosting.installSubtitle')
								: uiText('dedicatedHosting.catalogSubtitle')}
						</p>
					</div>
				</div>
				<button type="button" onclick={onClose} class={button({ variant: 'ghost', size: 'icon' })} aria-label={uiText('common.close')}>
					<X class="h-4 w-4" />
				</button>
			</div>

			{#if !selectedPack}
				<div class="flex shrink-0 flex-wrap items-center gap-2 border-b border-border bg-bg px-6 py-4">
					<form
						class="flex min-w-[240px] flex-1 items-center gap-2 rounded-lg border border-border bg-bg-elevated p-1.5 pl-4"
						onsubmit={(e) => {
							e.preventDefault();
							void runSearch();
						}}
					>
						<Search class="h-4 w-4 text-fg-muted" />
						<input
							type="search"
							bind:value={query}
							placeholder={uiText('dedicatedHosting.searchModpackPlaceholder')}
							class="h-10 min-w-0 flex-1 bg-transparent text-sm text-fg placeholder:text-fg-subtle focus:outline-none"
						/>
						<button type="submit" class={button({ variant: 'primary', size: 'md' })}>
							{uiText('common.search')}
						</button>
					</form>

					<select
						bind:value={source}
						onchange={() => void runSearch()}
						class="h-[42px] rounded-lg border border-border bg-surface-input px-3 text-sm font-semibold text-fg"
					>
						<option value="all">Modrinth + CurseForge</option>
						<option value="modrinth">Modrinth</option>
						<option value="curseforge">CurseForge</option>
					</select>

					<select
						bind:value={loader}
						onchange={() => void runSearch()}
						class="h-[42px] rounded-lg border border-border bg-surface-input px-3 text-sm font-semibold text-fg"
					>
						<option value="">{uiText('dedicatedHosting.allLoaders')}</option>
						<option value="fabric">Fabric</option>
						<option value="forge">Forge</option>
						<option value="neoforge">NeoForge</option>
						<option value="quilt">Quilt</option>
					</select>

					<select
						bind:value={sortBy}
						onchange={() => void runSearch()}
						class="h-[42px] rounded-lg border border-border bg-surface-input px-3 text-sm font-semibold text-fg"
					>
						<option value="downloads">{uiText('dedicatedHosting.sortDownloads')}</option>
						<option value="relevance">{uiText('dedicatedHosting.sortRelevance')}</option>
						<option value="updated">{uiText('dedicatedHosting.sortUpdated')}</option>
					</select>
				</div>

				<div class="flex-1 overflow-y-auto p-6">
					{#if loading}
						<div class="flex h-56 items-center justify-center gap-2 text-sm text-fg-muted">
							<Loader2 class="h-5 w-5 animate-spin text-brand-400" />
							<span>{uiText('dedicatedHosting.loadingCatalog')}</span>
						</div>
					{:else if error}
						<div class="rounded-lg border border-danger/40 bg-danger/10 p-5 text-sm text-danger" role="alert">
							{error}
						</div>
					{:else if items.length === 0}
						<div class="flex h-56 flex-col items-center justify-center gap-2 text-center text-sm text-fg-muted">
							<Package class="h-8 w-8 text-fg-subtle" />
							<span>{uiText('dedicatedHosting.noModpacks')}</span>
						</div>
					{:else}
						<div class="grid grid-cols-1 gap-3 md:grid-cols-2 lg:grid-cols-3">
							{#each items as pack (`${pack.source}:${pack.sourceId}`)}
								<button
									type="button"
									onclick={() => void choosePack(pack)}
									class="group flex flex-col gap-3 rounded-lg border border-border bg-bg p-5 text-left transition-[border-color,background-color,transform] duration-fast ease-out hover:-translate-y-0.5 hover:border-brand-400/60 hover:bg-bg-subtle active:translate-y-0"
								>
									<div class="flex items-start gap-3">
										{#if pack.iconUrl}
											<img
												src={pack.iconUrl}
												alt={pack.title}
												class="h-14 w-14 shrink-0 rounded-lg border border-border object-cover"
												loading="lazy"
											/>
										{:else}
											<div class="flex h-14 w-14 shrink-0 items-center justify-center rounded-lg border border-border bg-bg-subtle text-fg-muted">
												<Package class="h-6 w-6" />
											</div>
										{/if}
										<div class="min-w-0 flex-1">
											<div class="truncate text-base font-semibold text-fg group-hover:text-brand-300" title={pack.title}>
												{pack.title}
											</div>
											<div class="truncate text-xs text-fg-muted">
												{uiText('dedicatedHosting.byAuthor', { author: pack.author || uiText('dedicatedHosting.community') })}
											</div>
										</div>
									</div>
									<p class="line-clamp-2 text-sm leading-relaxed text-fg-muted">
										{pack.description || uiText('dedicatedHosting.packFallbackDesc')}
									</p>
									<div class="mt-auto flex items-center justify-between pt-1 text-xs text-fg-subtle">
										<span class="rounded-md border border-border bg-bg-subtle px-2.5 py-1 font-semibold uppercase">
											{pack.source || 'modrinth'}
										</span>
										<span class="flex items-center gap-1 font-medium text-fg-muted">
											<Download class="h-4 w-4" />
											{formatDownloads(pack.downloads)}
										</span>
									</div>
								</button>
							{/each}
						</div>
					{/if}
				</div>
			{:else}
				<div class="flex min-h-0 flex-1 flex-col">
					<div class="flex-1 overflow-y-auto p-6">
					<div class="mx-auto max-w-xl space-y-5">
						<div class="flex items-center gap-4 rounded-lg border border-border bg-bg p-5">
							{#if selectedPack.iconUrl}
								<img
									src={selectedPack.iconUrl}
									alt={selectedPack.title}
									class="h-16 w-16 shrink-0 rounded-lg border border-border object-cover"
								/>
							{/if}
							<div class="min-w-0 flex-1">
								<h3 class="truncate text-lg font-bold text-fg" title={selectedPack.title}>{selectedPack.title}</h3>
								<p class="mt-1 line-clamp-2 text-sm leading-relaxed text-fg-muted">{selectedPack.description}</p>
							</div>
						</div>

						<div class="space-y-4">
							<label class="block space-y-2">
								<span class="text-sm font-semibold text-fg">{uiText('dedicatedHosting.serverName')}</span>
								<input
									type="text"
									bind:value={serverName}
									maxlength="48"
									class="h-[42px] w-full rounded-lg border border-border-strong bg-surface-input px-4 text-sm text-fg placeholder:text-fg-subtle focus:border-brand-400 focus:outline-none"
								/>
							</label>

							<label class="block space-y-2">
								<span class="text-sm font-semibold text-fg">{uiText('dedicatedHosting.modpackVersion')}</span>
								{#if loadingVersions}
									<div class="flex h-[42px] items-center gap-2 rounded-lg border border-border bg-bg px-4 text-sm text-fg-muted" role="status">
										<Loader2 class="h-4 w-4 animate-spin" /> {uiText('dedicatedHosting.loadingVersions')}
									</div>
								{:else if versions.length === 0}
									<div class="flex min-h-[42px] items-center rounded-lg border border-danger/40 bg-danger/10 px-4 py-2 text-sm text-danger" role="alert">
										{uiText('dedicatedHosting.noPackVersion')}
									</div>
								{:else}
									<select
										bind:value={selectedVersionId}
										class="h-[42px] w-full rounded-lg border border-border-strong bg-surface-input px-4 text-sm text-fg placeholder:text-fg-subtle focus:border-brand-400 focus:outline-none"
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
								<label class="block space-y-2">
									<span class="text-sm font-semibold text-fg">{uiText('dedicatedHosting.ramGb', { size: (ramMb / 1024).toFixed(1) })}</span>
									<input type="range" min="2048" max="16384" step="512" bind:value={ramMb} class="w-full accent-brand-500" />
								</label>
								<label class="block space-y-2">
									<span class="text-sm font-semibold text-fg">{uiText('dedicatedHosting.maxPlayersFull')}</span>
									<input
										type="number"
										min="2"
										max="50"
										bind:value={maxPlayers}
										class="h-[42px] w-full rounded-lg border border-border-strong bg-surface-input px-4 text-sm text-fg placeholder:text-fg-subtle focus:border-brand-400 focus:outline-none"
									/>
								</label>
							</div>

							<label class="flex min-h-[52px] cursor-pointer items-center gap-3 rounded-lg border border-border bg-bg p-4 text-sm text-fg-muted">
								<input type="checkbox" bind:checked={eulaAccepted} class="h-5 w-5 shrink-0 accent-brand-500" />
								<span>{uiText('dedicatedHosting.eulaModpack')}</span>
							</label>
						</div>

						{#if installStatus}
							<div class="flex items-center gap-2 rounded-lg border border-brand-500/40 bg-brand-500/15 px-4 py-3 text-sm text-brand-300" role="status">
								<Loader2 class="h-4 w-4 animate-spin" />
								<span>{installStatus}</span>
							</div>
						{/if}

						</div>
					</div>
					<div class="flex shrink-0 flex-wrap justify-end gap-3 border-t border-border px-6 py-4">
							<button type="button" onclick={() => (selectedPack = null)} disabled={installing} class={button({ variant: 'secondary', size: 'md' })}>
							{uiText('common.back')}
							</button>
							<button
								type="button"
								onclick={() => void installModpackServer()}
								disabled={installing || !selectedVersionId || !eulaAccepted}
								class={button({ variant: 'primary', size: 'md' })}
							>
								{#if installing}
									<Loader2 class="h-4 w-4 animate-spin" />
									{uiText('dedicatedHosting.installing')}
								{:else}
									<CheckCircle2 class="h-4 w-4" />
									{uiText('dedicatedHosting.createAndInstall')}
								{/if}
							</button>
						</div>
					</div>
			{/if}
		</div>
	</div>
{/if}
