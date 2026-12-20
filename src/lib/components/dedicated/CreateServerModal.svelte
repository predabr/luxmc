<script lang="ts">
	import { X, Loader2, Server } from 'lucide-svelte';
	import { createLocalServer, serverManage, type LocalServerConfig } from '$lib/api/localServers';
	import { versionsList, fetchVersionsDirect, loadersVersions } from '$lib/api/launch';
	import { button } from '$lib/components/ui/button';
	import { translateUi as uiText } from '$lib/i18n/useTranslation.svelte';
	import LoaderLogo from '$lib/components/mods/LoaderLogo.svelte';

	interface Props {
		open: boolean;
		onClose: () => void;
		onCreated: (server: LocalServerConfig, loader: string) => void;
	}

	let { open, onClose, onCreated }: Props = $props();

	const FALLBACK_VERSIONS = ['1.21.11', '1.21.5', '1.21.4', '1.21.1', '1.20.4', '1.20.1', '1.19.4', '1.19.2', '1.18.2', '1.16.5', '1.12.2'];
	const LOADERS = $derived([
		{ id: 'vanilla', label: 'Vanilla', desc: uiText('dedicatedHosting.loaderVanillaDesc') },
		{ id: 'fabric', label: 'Fabric', desc: uiText('dedicatedHosting.loaderFabricDesc') },
		{ id: 'neoforge', label: 'NeoForge', desc: uiText('dedicatedHosting.loaderNeoforgeDesc') },
		{ id: 'forge', label: 'Forge', desc: uiText('dedicatedHosting.loaderForgeDesc') },
		{ id: 'quilt', label: 'Quilt', desc: uiText('dedicatedHosting.loaderQuiltDesc') },
		{ id: 'paper', label: 'Paper', desc: uiText('dedicatedHosting.loaderPaperDesc') }
	]);

	let name = $state(uiText('dedicatedHosting.defaultServerName'));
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
						const versions = await serverManage<Array<string | { id: string }>>({
							action: 'loader_versions',
							id: created.id,
							kind: loader
						});
						const first = versions?.[0]; chosen = typeof first === 'string' ? first : first?.id || '';
					}
					if (chosen) {
						await serverManage({
							action: 'set_loader',
							id: created.id,
							loader: { kind: loader, version: chosen }
						});
					}
				} catch (loaderErr) {
					console.error(loaderErr instanceof Error
							? uiText('dedicatedHosting.toastLoaderFailed', { message: loaderErr.message })
							: uiText('dedicatedHosting.toastLoaderLater'));
				}
			}
			onCreated(created, loader);
			onClose();
		} catch (err) {
			console.error(err instanceof Error ? err.message : uiText('dedicatedHosting.errCreate'));
		} finally {
			creating = false;
		}
	}
</script>

{#if open}
	<div class="fixed inset-0 z-[9000] flex animate-fade-in items-center justify-center bg-bg-overlay/85 p-4" role="presentation" onclick={(e) => { if (e.target === e.currentTarget) onClose(); }} onkeydown={(e) => { if (e.key === 'Escape') onClose(); }}>
		<div class="flex max-h-[92vh] w-full max-w-2xl animate-slide-up flex-col overflow-hidden rounded-2xl border border-border bg-bg-elevated shadow-elevated" role="dialog" aria-modal="true">
			<div class="flex shrink-0 items-center justify-between gap-3 border-b border-border px-6 py-5">
				<div class="flex items-center gap-2.5">
					<div class="flex h-10 w-10 shrink-0 items-center justify-center rounded-lg border border-brand-500/30 bg-brand-500/15 text-brand-400">
						<Server class="h-5 w-5" />
					</div>
					<div>
						<h2 class="text-base font-bold text-fg">{uiText('dedicatedHosting.createModalTitle')}</h2>
						<p class="mt-0.5 text-sm text-fg-muted">{uiText('dedicatedHosting.createModalBody')}</p>
					</div>
				</div>
				<button type="button" onclick={onClose} class={button({ variant: 'ghost', size: 'icon' })} aria-label={uiText('common.close')}>
					<X class="h-4 w-4" />
				</button>
			</div>

			<form
				class="flex min-h-0 flex-1 flex-col"
				onsubmit={(e) => {
					e.preventDefault();
					void handleCreate();
				}}
			>
				<div class="min-h-0 flex-1 space-y-5 overflow-y-auto p-6">
				<label class="block space-y-2">
					<span class="text-sm font-semibold text-fg">{uiText('dedicatedHosting.serverName')}</span>
					<input
						type="text"
						bind:value={name}
						required
						maxlength="48"
						placeholder={uiText('dedicatedHosting.namePlaceholder')}
						class="h-[42px] w-full rounded-lg border border-border-strong bg-surface-input px-4 text-sm text-fg placeholder:text-fg-subtle focus:border-brand-400 focus:outline-none"
					/>
				</label>

				<div class="space-y-2">
					<span class="text-sm font-semibold text-fg">{uiText('dedicatedHosting.loaderCore')}</span>
					<div class="grid grid-cols-2 gap-2 sm:grid-cols-3">
						{#each LOADERS as item (item.id)}
							<button
								type="button"
								onclick={() => (loader = item.id)}
								aria-pressed={loader === item.id}
								class="flex min-h-[88px] flex-col items-center justify-center gap-2 rounded-lg border px-3 py-4 text-center transition-colors duration-fast ease-out {loader === item.id
									? 'border-brand-400 bg-brand-500/15 text-fg'
									: 'border-border bg-bg text-fg-muted hover:border-border-strong hover:text-fg'}"
							>
								<div class="flex h-10 w-10 items-center justify-center rounded-lg border border-border bg-bg-subtle">
									<LoaderLogo loader={item.id} size={24} />
								</div>
								<div class="text-sm font-semibold text-fg">{item.label}</div>
							</button>
						{/each}
					</div>
				</div>

				<div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
					<div class="space-y-2">
						<div class="flex items-center justify-between">
							<span class="text-sm font-semibold text-fg">{uiText('dedicatedHosting.mcVersion')}</span>
							<label class="flex min-h-[32px] cursor-pointer items-center gap-2 text-sm text-fg-muted">
								<input type="checkbox" bind:checked={showSnapshots} class="h-5 w-5 accent-brand-500" />
								{uiText('dedicatedHosting.snapshots')}
							</label>
						</div>
						<select
							bind:value={mcVersion}
							disabled={loadingVersions}
							class="h-[42px] w-full rounded-lg border border-border-strong bg-surface-input px-4 text-sm text-fg focus:border-brand-400 focus:outline-none"
						>
							{#each filteredVersions as v (v)}
								<option value={v}>{v}</option>
							{/each}
						</select>
					</div>

					{#if loader !== 'vanilla'}
						<div class="space-y-2">
							<div class="flex items-center justify-between">
								<span class="text-sm font-semibold text-fg">{uiText('dedicatedHosting.loaderVersion', { loader: LOADERS.find((l) => l.id === loader)?.label ?? '' })}</span>
								{#if loadingLoaderVersions}
									<span class="inline-flex items-center gap-1 text-xs text-fg-muted">
										<Loader2 class="h-4 w-4 animate-spin" /> {uiText('dedicatedHosting.loadingShort')}
									</span>
								{/if}
							</div>
							{#if availableLoaderVersions.length > 0}
								<select
									bind:value={loaderVersion}
									class="h-[42px] w-full rounded-lg border border-border-strong bg-surface-input px-4 text-sm text-fg focus:border-brand-400 focus:outline-none"
								>
									{#each availableLoaderVersions as lv (lv.id)}
										<option value={lv.id}>{lv.id}{lv.stable ? uiText('dedicatedHosting.stable') : ''}</option>
									{/each}
								</select>
							{:else if !loadingLoaderVersions}
								<div class="flex h-[42px] items-center rounded-lg border border-border bg-bg px-4 text-sm text-fg-muted" role="status">
									{uiText('dedicatedHosting.noLoaderBuild', { version: mcVersion })}
								</div>
							{:else}
								<div class="flex h-[42px] items-center rounded-lg border border-border bg-bg px-4 text-sm text-fg-muted" role="status">
									{uiText('dedicatedHosting.searchingLoaderVersions')}
								</div>
							{/if}
						</div>
					{:else}
						<label class="block space-y-2">
							<span class="text-sm font-semibold text-fg">{uiText('dedicatedHosting.maxPlayers1000Label')}</span>
							<input
								type="number"
								min="1"
								max="1000"
								bind:value={maxPlayers}
								class="h-[42px] w-full rounded-lg border border-border-strong bg-surface-input px-4 text-sm text-fg placeholder:text-fg-subtle focus:border-brand-400 focus:outline-none"
							/>
						</label>
					{/if}
				</div>

				<div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
					{#if loader !== 'vanilla'}
						<label class="block space-y-2">
							<span class="text-sm font-semibold text-fg">{uiText('dedicatedHosting.maxPlayers1000Label')}</span>
							<input
								type="number"
								min="1"
								max="1000"
								bind:value={maxPlayers}
								class="h-[42px] w-full rounded-lg border border-border-strong bg-surface-input px-4 text-sm text-fg placeholder:text-fg-subtle focus:border-brand-400 focus:outline-none"
							/>
						</label>
					{/if}

					<label class="block space-y-2 {loader === 'vanilla' ? 'sm:col-span-2' : ''}">
						<div class="flex items-center justify-between text-xs">
							<span class="font-semibold text-fg">{uiText('dedicatedHosting.ramAllocatedFull')}</span>
							<span class="font-mono font-semibold text-brand-400">{(ramMb / 1024).toFixed(1)} GB</span>
						</div>
						<input type="range" min="1024" max="16384" step="512" bind:value={ramMb} class="w-full accent-brand-500" />
					</label>
				</div>

				<label class="flex min-h-[52px] cursor-pointer items-center gap-3 rounded-lg border border-border bg-bg p-4 text-sm text-fg-muted">
					<input type="checkbox" bind:checked={eulaAccepted} class="h-5 w-5 shrink-0 rounded accent-brand-500" />
					<span>{uiText('dedicatedHosting.eulaCreate')}</span>
				</label>

				</div>
				<div class="flex shrink-0 flex-wrap justify-end gap-3 border-t border-border px-6 py-4">
					<button type="button" onclick={onClose} class={button({ variant: 'secondary', size: 'md' })}>
						{uiText('common.cancel')}
					</button>
					<button
						type="submit"
						disabled={creating || !eulaAccepted || (loader !== 'vanilla' && !loadingLoaderVersions && availableLoaderVersions.length === 0)}
						class={button({ variant: 'primary', size: 'md' })}
					>
						{#if creating}
							<Loader2 class="h-4 w-4 animate-spin" />
							{uiText('dedicatedHosting.creating')}
						{:else}
							{uiText('dedicatedHosting.createServer')}
						{/if}
					</button>
				</div>
			</form>
		</div>
	</div>
{/if}
