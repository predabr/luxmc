<script lang="ts">
	import {
		Server,
		Plus,
		Package,
		Globe,
		Play,
		Square,
		FolderOpen,
		Terminal,
		Boxes,
		Users,
		Settings,
		HardDrive,
		Copy,
		Radio,
		Trash2,
		RefreshCw,
		Send,
		Search,
		Download,
		ShieldCheck,
		Cpu,
		Activity,
		Loader2,
		Image,
		Sliders,
		Shield,
		Check,
		Sparkles,
		Layers
	} from 'lucide-svelte';
	import {
		localServerList,
		startLocalServer,
		stopLocalServer,
		sendServerCommand,
		openLocalServerFolder,
		updateLocalServer,
		shareLocalServer,
		serverManage,
		serverSettings,
		saveServerSettings,
		serverTelemetry,
		moderateServer,
		type LocalServerConfig,
		type LocalServerState,
		type ServerSettings,
		type ServerTelemetry,
		type ServerContent,
		type ServerBackup,
		type ServerLoader
	} from '$lib/api/localServers';
	import {
		registerDedicatedTunnel,
		heartbeatDedicatedTunnel,
		closeDedicatedTunnel
	} from '$lib/api/luxTunnels';
	import { stopSession, type TunnelStatus } from '$lib/api/tunnel';
	import { modsSearch, modsVersions } from '$lib/api/mods';
	import type { ModSearchResultItem } from '$lib/api/types';
	import { account } from '$lib/stores/account.svelte';
	import { dedicatedTunnels } from '$lib/stores/dedicatedTunnels.svelte';
	import { toast } from '$lib/stores/toasts.svelte';
	import { button } from '$lib/components/ui/button';
	import LoaderLogo from '$lib/components/mods/LoaderLogo.svelte';
	import LoaderBadge from '$lib/components/instances/LoaderBadge.svelte';
	import CreateServerModal from '$lib/components/dedicated/CreateServerModal.svelte';
	import ModpackServerBrowser from '$lib/components/dedicated/ModpackServerBrowser.svelte';
	import ConnectTunnelModal from '$lib/components/dedicated/ConnectTunnelModal.svelte';

	type WorkspaceTab = 'console' | 'content' | 'players' | 'settings' | 'backups';
	type ContentSubTab = 'mod' | 'datapack' | 'resourcepack' | 'shader';
	type SettingsSection = 'general' | 'resourcepack' | 'rules' | 'performance';

	const DEDICATED_SERVERS_ENABLED = false;

	let servers = $state<LocalServerConfig[]>([]);
	let statesById = $state<Record<string, LocalServerState>>({});
	let loaderById = $state<Record<string, ServerLoader>>({});
	let selectedId = $state<string | null>(null);
	let activeTab = $state<WorkspaceTab>('console');
	let contentSubTab = $state<ContentSubTab>('datapack');
	let settingsSection = $state<SettingsSection>('general');
	let loadingList = $state(true);

	let showCreateModal = $state(false);
	let showModpackBrowser = $state(false);
	let showConnectModal = $state(false);
	let confirmDeleteServer = $state<LocalServerConfig | null>(null);
	let deleteWithBackups = $state(false);
	let deletingServer = $state(false);

	let busyAction = $state(false);
	let consoleInput = $state('');
	let consoleBox = $state<HTMLDivElement | null>(null);

	let telemetry = $state<ServerTelemetry | null>(null);
	let currentSettings = $state<ServerSettings | null>(null);
	let savingSettings = $state(false);
	let editName = $state('');
	let editRamMb = $state(4096);
	let editMaxPlayers = $state(20);

	let serverContents = $state<ServerContent[]>([]);
	let contentQuery = $state('');
	let contentSort = $state<'downloads' | 'relevance' | 'updated'>('downloads');
	let contentResults = $state<ModSearchResultItem[]>([]);
	let contentOffset = $state(0);
	let contentHasMore = $state(false);
	let searchingContent = $state(false);
	let installingContentId = $state<string | null>(null);

	let rpQuery = $state('');
	let rpSort = $state<'downloads' | 'relevance' | 'updated'>('downloads');
	let rpResults = $state<ModSearchResultItem[]>([]);
	let rpOffset = $state(0);
	let rpHasMore = $state(false);
	let searchingRp = $state(false);
	let applyingRpId = $state<string | null>(null);
	let appliedRpTitle = $state('');

	let backups = $state<ServerBackup[]>([]);
	let creatingBackup = $state(false);

	let activatingTunnel = $state(false);
	let tunnelError = $state('');

	function errMsg(err: unknown, fallback: string): string {
		if (err instanceof Error && err.message) return err.message;
		if (typeof err === 'string' && err.trim()) return err;
		return fallback;
	}

	function serverBannerFor(loader: string): string {
		const key = loader.toLowerCase();
		if (key === 'vanilla') return '/vanilla_banner.png';
		if (key === 'forge') return '/cinema/city.webp';
		if (key === 'neoforge' || key === 'quilt') return '/cinema/cherry.webp';
		return '/cinema/forest.webp';
	}

	const selectedServer = $derived(servers.find((s) => s.id === selectedId) ?? null);
	const selectedState = $derived(selectedId ? statesById[selectedId] ?? null : null);
	const selectedLoader = $derived(selectedId ? loaderById[selectedId]?.kind || 'vanilla' : 'vanilla');
	const isModdedLoader = $derived(selectedLoader !== 'vanilla');
	const selectedLoaderVersion = $derived(selectedId ? loaderById[selectedId]?.version || '' : '');
	const selectedBanner = $derived(serverBannerFor(selectedLoader));
	const selectedTunnel = $derived(selectedId ? dedicatedTunnels.tunnelByServer[selectedId] ?? null : null);
	const isRunning = $derived(
		selectedState?.phase === 'running' ||
			selectedState?.phase === 'starting' ||
			selectedState?.phase === 'preparing' ||
			selectedState?.phase === 'downloading' ||
			selectedState?.phase === 'java'
	);

	const installedForSubTab = $derived(
		serverContents.filter((c) => {
			if (contentSubTab === 'mod') return c.kind === 'mod' || c.kind === 'mods';
			if (contentSubTab === 'datapack') return c.kind === 'datapack' || c.kind === 'datapacks';
			if (contentSubTab === 'resourcepack') return c.kind === 'resourcepack' || c.kind === 'resourcepacks';
			return false;
		})
	);

	function phaseLabel(phase: string | undefined): string {
		switch (phase) {
			case 'running':
				return 'Online';
			case 'starting':
				return 'Iniciando';
			case 'preparing':
			case 'downloading':
			case 'java':
				return 'Preparando';
			case 'stopping':
				return 'Parando';
			case 'failed':
				return 'Erro';
			default:
				return 'Offline';
		}
	}

	async function refreshServers(silent = false) {
		if (!silent) loadingList = true;
		try {
			const cursor = selectedState?.cursor ?? 0;
			const overview = await localServerList(cursor);
			servers = overview.servers || [];
			const nextStates: Record<string, LocalServerState> = { ...statesById };
			if (overview.states) {
				for (const st of overview.states) {
					const prev = nextStates[st.id];
					if (prev && st.cursor >= prev.cursor && st.console.length > 0 && prev.console.length > 0 && st.generation === prev.generation) {
						nextStates[st.id] = { ...st, console: [...prev.console, ...st.console].slice(-400) };
					} else if (prev && st.console.length === 0 && st.generation === prev.generation) {
						nextStates[st.id] = { ...st, console: prev.console };
					} else {
						nextStates[st.id] = st;
					}
				}
			}
			if (overview.active) {
				const st = overview.active;
				const prev = nextStates[st.id];
				if (prev && st.console.length > 0 && prev.console.length > 0 && st.generation === prev.generation && st.cursor > prev.cursor) {
					nextStates[st.id] = { ...st, console: [...prev.console, ...st.console].slice(-400) };
				} else if (prev && st.console.length === 0 && st.generation === prev.generation) {
					nextStates[st.id] = { ...st, console: prev.console };
				} else {
					nextStates[st.id] = st;
				}
			}
			statesById = nextStates;

			for (const srv of servers) {
				if (!loaderById[srv.id]) {
					void serverManage<ServerLoader>({ action: 'loader', id: srv.id })
						.then((l) => {
							if (l) loaderById = { ...loaderById, [srv.id]: l };
						})
						.catch(() => {});
				}
			}

			if (!selectedId && servers.length > 0) {
				selectServer(servers[0].id);
			} else if (selectedId && !servers.some((s) => s.id === selectedId)) {
				selectedId = servers[0]?.id ?? null;
			}
		} catch {
		} finally {
			if (!silent) loadingList = false;
		}
	}

	function selectServer(id: string) {
		selectedId = id;
		tunnelError = '';
		appliedRpTitle = '';
		contentResults = [];
		rpResults = [];
		const srv = servers.find((s) => s.id === id);
		if (srv) {
			editName = srv.name;
			editRamMb = srv.ramMb;
			editMaxPlayers = srv.maxPlayers;
		}
		void loadServerDetails(id);
	}

	async function loadServerDetails(id: string) {
		try {
			const [loaderRes, settingsRes, contentsRes, backupsRes] = await Promise.all([
				serverManage<ServerLoader>({ action: 'loader', id }).catch(() => null),
				serverSettings(id).catch(() => null),
				serverManage<ServerContent[]>({ action: 'contents', id }).catch(() => []),
				serverManage<ServerBackup[]>({ action: 'backups', id }).catch(() => [])
			]);
			if (selectedId !== id) return;
			if (loaderRes) {
				loaderById = { ...loaderById, [id]: loaderRes };
				if (loaderRes.kind === 'vanilla' && (contentSubTab === 'mod' || contentSubTab === 'shader')) {
					contentSubTab = 'datapack';
				}
			}
			currentSettings = settingsRes;
			serverContents = contentsRes || [];
			backups = backupsRes || [];
		} catch {
		}
	}

	async function pollTelemetry() {
		if (!selectedId || !isRunning) {
			telemetry = null;
			return;
		}
		try {
			telemetry = await serverTelemetry(selectedId);
		} catch {
		}
	}

	$effect(() => {
		if (!DEDICATED_SERVERS_ENABLED) return;
		void refreshServers(false);
		const timer = setInterval(() => {
			void refreshServers(true);
			void pollTelemetry();
		}, 2500);
		return () => clearInterval(timer);
	});

	async function getOrCreateLuxSharing(serverId: string): Promise<TunnelStatus> {
		const existing = await serverManage<TunnelStatus | null>({ action: 'sharing_status' }).catch(() => null);
		if (existing?.invitation) {
			return existing;
		}
		return shareLocalServer(serverId);
	}

	async function ensureAutoNetwork(srv: LocalServerConfig) {
		if (activatingTunnel) return;
		activatingTunnel = true;
		tunnelError = '';
		try {
			const status = await getOrCreateLuxSharing(srv.id);
			dedicatedTunnels.activeTunnelStatus = status;
			const meta = dedicatedTunnels.modpackMetaByServer[srv.id];
			const registered = await registerDedicatedTunnel({
				serverId: srv.id,
				name: srv.name,
				ownerSocialId: account.value?.id || 'local',
				ownerUsername: account.value?.username || 'Anfitrião',
				mcVersion: srv.mcVersion,
				loader: loaderById[srv.id]?.kind || meta?.loader || 'vanilla',
				modpackName: meta?.modpackName ?? null,
				modpackSource: meta?.source ?? null,
				modpackProjectId: meta?.projectId ?? null,
				inviteCode: status.invitation,
				maxPlayers: srv.maxPlayers,
				ramMb: srv.ramMb,
				playersOnline: statesById[srv.id]?.playersOnline ?? 0
			});
			dedicatedTunnels.tunnelByServer = { ...dedicatedTunnels.tunnelByServer, [srv.id]: registered };
		} catch (err) {
			tunnelError = errMsg(err, 'Não foi possível iniciar o túnel automático.');
		} finally {
			activatingTunnel = false;
		}
	}

	$effect(() => {
		const srv = selectedServer;
		const phase = selectedState?.phase;
		if (!srv) return;
		if (phase === 'running' && !dedicatedTunnels.autoNetworkAttempted[srv.id]) {
			dedicatedTunnels.autoNetworkAttempted = { ...dedicatedTunnels.autoNetworkAttempted, [srv.id]: true };
			void ensureAutoNetwork(srv);
		} else if (phase && phase !== 'running' && phase !== 'starting' && dedicatedTunnels.autoNetworkAttempted[srv.id]) {
			const next = { ...dedicatedTunnels.autoNetworkAttempted };
			delete next[srv.id];
			dedicatedTunnels.autoNetworkAttempted = next;
		}
	});

	$effect(() => {
		const id = selectedId;
		const tunnel = selectedTunnel;
		const running = selectedState?.phase === 'running';
		if (!id || !tunnel || !running) return;
		const hb = setInterval(() => {
			void heartbeatDedicatedTunnel({
				serverId: id,
				status: 'online',
				playersOnline: selectedState?.playersOnline ?? 0,
				inviteCode: dedicatedTunnels.activeTunnelStatus?.invitation ?? null
			}).catch(() => {});
		}, 30000);
		return () => clearInterval(hb);
	});

	$effect(() => {
		const lines = selectedState?.console?.length ?? 0;
		if (lines > 0 && consoleBox) {
			consoleBox.scrollTop = consoleBox.scrollHeight;
		}
	});

	$effect(() => {
		if (activeTab === 'settings' && settingsSection === 'resourcepack' && selectedServer && rpResults.length === 0 && !searchingRp) {
			void handleSearchResourcePacks(true);
		}
	});

	$effect(() => {
		if (activeTab === 'content' && selectedServer && contentResults.length === 0 && !searchingContent) {
			void handleSearchContent(true);
		}
	});

	async function handleStartStop() {
		if (!selectedServer || busyAction) return;
		busyAction = true;
		try {
			if (isRunning) {
				await stopLocalServer(selectedServer.id);
				await stopSession().catch(() => {});
				if (dedicatedTunnels.tunnelByServer[selectedServer.id]) {
					await closeDedicatedTunnel(selectedServer.id).catch(() => {});
					dedicatedTunnels.tunnelByServer = {
						...dedicatedTunnels.tunnelByServer,
						[selectedServer.id]: { ...dedicatedTunnels.tunnelByServer[selectedServer.id], status: 'offline', playersOnline: 0 }
					};
				}
				dedicatedTunnels.activeTunnelStatus = null;
				const nextAttempted = { ...dedicatedTunnels.autoNetworkAttempted };
				delete nextAttempted[selectedServer.id];
				dedicatedTunnels.autoNetworkAttempted = nextAttempted;
				toast(`Servidor "${selectedServer.name}" parado e salvo.`, 'success');
			} else {
				const st = await startLocalServer(selectedServer.id);
				statesById = { ...statesById, [selectedServer.id]: st };
				toast(`Iniciando "${selectedServer.name}"...`, 'success');
			}
			await refreshServers(true);
		} catch (err) {
			toast(errMsg(err, 'Falha ao alterar estado do servidor.'), 'error');
		} finally {
			busyAction = false;
		}
	}

	async function handleToggleLuxTunnel() {
		if (!selectedServer || activatingTunnel) return;
		if (selectedState?.phase !== 'running') {
			toast('Inicie o servidor primeiro para ativar o Túnel LuxMC.', 'error');
			return;
		}
		activatingTunnel = true;
		tunnelError = '';
		try {
			if (selectedTunnel?.status === 'online' && dedicatedTunnels.activeTunnelStatus?.invitation) {
				await stopSession().catch(() => {});
				await closeDedicatedTunnel(selectedServer.id).catch(() => {});
				dedicatedTunnels.activeTunnelStatus = null;
				dedicatedTunnels.tunnelByServer = {
					...dedicatedTunnels.tunnelByServer,
					[selectedServer.id]: { ...selectedTunnel, status: 'offline', playersOnline: 0 }
				};
				toast('Túnel LuxMC encerrado.', 'success');
			} else {
				const status = await getOrCreateLuxSharing(selectedServer.id);
				dedicatedTunnels.activeTunnelStatus = status;
				const meta = dedicatedTunnels.modpackMetaByServer[selectedServer.id];
				const registered = await registerDedicatedTunnel({
					serverId: selectedServer.id,
					name: selectedServer.name,
					ownerSocialId: account.value?.id || 'local',
					ownerUsername: account.value?.username || 'Anfitrião',
					mcVersion: selectedServer.mcVersion,
					loader: selectedLoader || meta?.loader || 'vanilla',
					modpackName: meta?.modpackName ?? null,
					modpackSource: meta?.source ?? null,
					modpackProjectId: meta?.projectId ?? null,
					inviteCode: status.invitation,
					maxPlayers: selectedServer.maxPlayers,
					ramMb: selectedServer.ramMb,
					playersOnline: selectedState?.playersOnline ?? 0
				});
				dedicatedTunnels.tunnelByServer = { ...dedicatedTunnels.tunnelByServer, [selectedServer.id]: registered };
				toast(`Túnel ativo! Endereço exclusivo: ${registered.address}`, 'success');
			}
		} catch (err) {
			const msg = errMsg(err, 'Não foi possível ativar o Túnel LuxMC.');
			tunnelError = msg;
			toast(msg, 'error');
		} finally {
			activatingTunnel = false;
		}
	}

	async function handleSendCommand() {
		if (!selectedServer || !consoleInput.trim()) return;
		const cmd = consoleInput.trim();
		consoleInput = '';
		try {
			await sendServerCommand(selectedServer.id, cmd);
		} catch (err) {
			toast(errMsg(err, 'Falha ao enviar comando.'), 'error');
		}
	}

	async function handleSaveSettings() {
		if (!selectedServer || !currentSettings || savingSettings) return;
		savingSettings = true;
		try {
			const safePlayers = Math.max(1, Math.min(1000, Math.round(Number(editMaxPlayers) || 20)));
			const safeRam = Math.max(512, Math.min(32768, Math.round(Number(editRamMb) || 4096)));
			const normalized: ServerSettings = {
				...currentSettings,
				motd: (currentSettings.motd || selectedServer.name).trim(),
				seed: currentSettings.seed?.trim() ? currentSettings.seed.trim() : null,
				resourcePackUrl: (currentSettings.resourcePackUrl || '').trim(),
				resourcePackSha1: (currentSettings.resourcePackSha1 || '').trim(),
				viewDistance: Math.max(2, Math.min(32, Math.round(Number(currentSettings.viewDistance) || 8))),
				simulationDistance: Math.max(2, Math.min(32, Math.round(Number(currentSettings.simulationDistance) || 6))),
				spawnProtection: Math.max(0, Math.min(64, Math.round(Number(currentSettings.spawnProtection ?? 16)))),
				idleTimeout: Math.max(0, Math.min(1440, Math.round(Number(currentSettings.idleTimeout ?? 0)))),
				autosaveMinutes: Math.max(0, Math.min(120, Math.round(Number(currentSettings.autosaveMinutes ?? 5)))),
				opPermissionLevel: Math.max(1, Math.min(4, Math.round(Number(currentSettings.opPermissionLevel ?? 4)))),
				entityBroadcastRangePercentage: Math.max(10, Math.min(1000, Math.round(Number(currentSettings.entityBroadcastRangePercentage ?? 100))))
			};
			if (!normalized.resourcePackUrl) {
				normalized.requireResourcePack = false;
				normalized.resourcePackSha1 = '';
			}
			await updateLocalServer(
				selectedServer.id,
				editName.trim() || selectedServer.name,
				safeRam,
				safePlayers,
				selectedServer.mcVersion
			);
			currentSettings = await saveServerSettings(selectedServer.id, normalized);
			editMaxPlayers = safePlayers;
			editRamMb = safeRam;
			await refreshServers(true);
			toast('Configurações salvas com sucesso!', 'success');
		} catch (err) {
			toast(errMsg(err, 'Erro ao salvar configurações.'), 'error');
		} finally {
			savingSettings = false;
		}
	}

	async function handleSearchResourcePacks(reset = true) {
		if (!selectedServer) return;
		searchingRp = true;
		const nextOffset = reset ? 0 : rpOffset;
		const pageSize = 24;
		try {
			const res = await modsSearch(
				rpQuery.trim(),
				selectedServer.mcVersion,
				pageSize,
				nextOffset,
				'resourcepack',
				rpSort,
				undefined,
				undefined,
				'modrinth'
			);
			const items = res || [];
			rpResults = reset ? items : [...rpResults, ...items.filter((i) => !rpResults.some((p) => p.sourceId === i.sourceId))];
			rpOffset = nextOffset + items.length;
			rpHasMore = items.length >= pageSize;
		} catch (err) {
			toast(errMsg(err, 'Erro ao buscar resource packs.'), 'error');
		} finally {
			searchingRp = false;
		}
	}

	async function handleApplyResourcePack(pack: ModSearchResultItem) {
		if (!selectedServer || !currentSettings || applyingRpId) return;
		applyingRpId = pack.sourceId;
		try {
			const versions = await modsVersions(pack.sourceId, selectedServer.mcVersion, 'modrinth');
			const chosen = versions?.[0];
			const file = chosen?.files?.find((f) => f.filename.toLowerCase().endsWith('.zip')) ?? chosen?.files?.[0];
			if (!file?.url) {
				throw new Error('Nenhuma versão compatível (.zip) encontrada para este Minecraft.');
			}
			currentSettings = {
				...currentSettings,
				resourcePackUrl: file.url,
				resourcePackSha1: file.sha1 || '',
				requireResourcePack: true
			};
			appliedRpTitle = pack.title;
			await handleSaveSettings();
			toast(`Resource Pack "${pack.title}" aplicado e salvo no servidor!`, 'success');
		} catch (err) {
			toast(errMsg(err, 'Não foi possível aplicar o Resource Pack.'), 'error');
		} finally {
			applyingRpId = null;
		}
	}

	function selectContentSubTab(tab: ContentSubTab) {
		contentSubTab = tab;
		contentResults = [];
		contentOffset = 0;
		void handleSearchContent(true);
	}

	async function handleSearchContent(reset = true) {
		if (!selectedServer) return;
		searchingContent = true;
		const nextOffset = reset ? 0 : contentOffset;
		const pageSize = 24;
		try {
			const res = await modsSearch(
				contentQuery.trim(),
				selectedServer.mcVersion,
				pageSize,
				nextOffset,
				contentSubTab,
				contentSort,
				contentSubTab === 'mod' && isModdedLoader ? selectedLoader : undefined,
				undefined,
				'modrinth'
			);
			const items = res || [];
			contentResults = reset
				? items
				: [...contentResults, ...items.filter((i) => !contentResults.some((p) => p.sourceId === i.sourceId))];
			contentOffset = nextOffset + items.length;
			contentHasMore = items.length >= pageSize;
		} catch (err) {
			toast(errMsg(err, 'Erro ao pesquisar conteúdos.'), 'error');
		} finally {
			searchingContent = false;
		}
	}

	async function handleInstallContentItem(item: ModSearchResultItem) {
		if (!selectedServer || installingContentId) return;
		if (contentSubTab === 'resourcepack') {
			await handleApplyResourcePack(item);
			return;
		}
		if (contentSubTab === 'shader') {
			toast('Shaders são visuais do cliente — instale-os na aba Mods da sua instância para jogar no servidor!', 'info');
			return;
		}
		installingContentId = item.sourceId;
		try {
			await serverManage({
				action: 'download_content',
				id: selectedServer.id,
				project: item.sourceId,
				source: (item.source || 'modrinth').toLowerCase(),
				kind: contentSubTab
			});
			await serverManage({ action: 'apply_content', id: selectedServer.id }).catch(() => {});
			await loadServerDetails(selectedServer.id);
			toast(`${contentSubTab === 'datapack' ? 'Datapack' : 'Mod'} "${item.title}" instalado no servidor!`, 'success');
		} catch (err) {
			toast(errMsg(err, 'Erro ao instalar conteúdo no servidor.'), 'error');
		} finally {
			installingContentId = null;
		}
	}

	async function handleRemoveContent(item: ServerContent) {
		if (!selectedServer) return;
		try {
			await serverManage({ action: 'remove_content', id: selectedServer.id, kind: item.kind, name: item.name });
			await serverManage({ action: 'apply_content', id: selectedServer.id }).catch(() => {});
			await loadServerDetails(selectedServer.id);
			toast(`Removido: ${item.name}`, 'success');
		} catch (err) {
			toast(errMsg(err, 'Erro ao remover conteúdo.'), 'error');
		}
	}

	async function handleCreateBackup() {
		if (!selectedServer || creatingBackup) return;
		creatingBackup = true;
		try {
			await serverManage({ action: 'backup', id: selectedServer.id });
			await loadServerDetails(selectedServer.id);
			toast('Backup criado com sucesso!', 'success');
		} catch (err) {
			toast(errMsg(err, 'Falha ao criar backup.'), 'error');
		} finally {
			creatingBackup = false;
		}
	}

	async function handleRestoreBackup(backupId: string) {
		if (!selectedServer) return;
		try {
			await serverManage({ action: 'restore_backup', id: selectedServer.id, backup: backupId });
			toast('Backup restaurado!', 'success');
		} catch (err) {
			toast(errMsg(err, 'Falha ao restaurar backup.'), 'error');
		}
	}

	function requestDeleteServer(srv: LocalServerConfig) {
		deleteWithBackups = false;
		confirmDeleteServer = srv;
	}

	async function executeDeleteServer() {
		const target = confirmDeleteServer;
		if (!target || deletingServer) return;
		deletingServer = true;
		try {
			const st = statesById[target.id];
			if (st && st.phase !== 'stopped' && st.phase !== 'failed') {
				await stopLocalServer(target.id).catch(() => {});
			}
			await stopSession().catch(() => {});
			await closeDedicatedTunnel(target.id).catch(() => {});
			await serverManage({
				action: 'delete_server',
				id: target.id,
				name: target.name,
				deleteBackups: deleteWithBackups
			});
			const nextTunnels = { ...dedicatedTunnels.tunnelByServer };
			delete nextTunnels[target.id];
			dedicatedTunnels.tunnelByServer = nextTunnels;
			toast(`Servidor "${target.name}" excluído com sucesso!`, 'success');
			confirmDeleteServer = null;
			if (selectedId === target.id) selectedId = null;
			await refreshServers(false);
		} catch (err) {
			toast(errMsg(err, 'Falha ao excluir servidor.'), 'error');
		} finally {
			deletingServer = false;
		}
	}

	function copyText(value: string, label: string) {
		void navigator.clipboard.writeText(value);
		toast(`${label} copiado!`, 'success');
	}

	function formatBytes(bytes: number): string {
		if (bytes >= 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
		if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
		return `${Math.max(1, Math.round(bytes / 1024))} KB`;
	}
</script>

<svelte:head><title>Servidores Dedicados · LuxMC</title></svelte:head>

{#if !DEDICATED_SERVERS_ENABLED}
	<div class="mx-auto flex h-full min-h-0 w-full max-w-[1040px] flex-1 items-center justify-center p-4 sm:p-6">
		<div class="relative w-full max-w-2xl overflow-hidden rounded-[18px] border border-fg/[0.11] bg-[rgb(var(--bg-elevated)/0.95)] p-7 shadow-[0_24px_60px_-16px_rgb(0_0_0/0.6)] sm:p-9">
			<div aria-hidden="true" class="pointer-events-none absolute inset-x-0 top-0 h-36 bg-gradient-to-b from-brand-500/[0.1] to-transparent"></div>

			<div class="relative flex flex-col items-center text-center">
				<div class="grid h-14 w-14 place-items-center rounded-[15px] border border-brand-400/30 bg-brand-500/14 text-brand-300">
					<Server class="h-6 w-6" />
				</div>

				<span class="mt-4 inline-flex items-center gap-1.5 rounded-[7px] border border-warning/35 bg-warning/12 px-2.5 py-1 text-[11px] font-semibold text-warning">
					<span class="h-1.5 w-1.5 rounded-full bg-warning"></span>
					Em desenvolvimento
				</span>

				<h1 class="mt-3 text-[24px] font-bold tracking-[-0.02em] text-fg">Servidores Dedicados Luxmc</h1>
				<p class="mx-auto mt-2 max-w-lg text-[13px] leading-relaxed text-fg-muted">
					Estamos finalizando a infraestrutura própria de túneis TCP zero portas para hospedar mundos dedicados direto do seu PC — mesmo atrás de CGNAT.
				</p>

				<div class="mt-6 grid w-full grid-cols-1 gap-2.5 text-left sm:grid-cols-3">
					<div class="rounded-[12px] border border-fg/[0.08] bg-bg-subtle/55 p-4">
						<div class="flex items-center gap-2 text-[12.5px] font-semibold text-fg">
							<Radio class="h-4 w-4 shrink-0 text-brand-300" />
							<span>Túnel Próprio TCP</span>
						</div>
						<p class="mt-1.5 text-[11.5px] leading-relaxed text-fg-muted">Endereço exclusivo funcionando sem precisar abrir portas no roteador.</p>
					</div>
					<div class="rounded-[12px] border border-fg/[0.08] bg-bg-subtle/55 p-4">
						<div class="flex items-center gap-2 text-[12.5px] font-semibold text-fg">
							<Package class="h-4 w-4 shrink-0 text-brand-300" />
							<span>Modpacks &amp; Loaders</span>
						</div>
						<p class="mt-1.5 text-[11.5px] leading-relaxed text-fg-muted">Vanilla, Fabric, Forge, NeoForge, Quilt e modpacks com 1 clique.</p>
					</div>
					<div class="rounded-[12px] border border-fg/[0.08] bg-bg-subtle/55 p-4">
						<div class="flex items-center gap-2 text-[12.5px] font-semibold text-fg">
							<Layers class="h-4 w-4 shrink-0 text-brand-300" />
							<span>Console &amp; Backups</span>
						</div>
						<p class="mt-1.5 text-[11.5px] leading-relaxed text-fg-muted">Datapacks, resource packs obrigatórios, snapshots e console ao vivo.</p>
					</div>
				</div>

				<div class="mt-6 flex flex-wrap items-center justify-center gap-2.5 border-t border-fg/[0.07] pt-5 w-full">
					<a
						href="/friends?tab=p2p"
						data-solid-cta
						class="inline-flex h-10 items-center gap-2 rounded-[10px] bg-brand-500 px-5 text-xs font-bold text-brand-foreground transition-[background-color,transform] duration-140 hover:bg-brand-400 active:scale-[0.98]"
					>
						<Globe class="h-4 w-4" />
						<span>Usar Rede LAN P2P agora</span>
					</a>
					<a
						href="/instances"
						class="inline-flex h-10 items-center gap-2 rounded-[10px] border border-fg/[0.11] bg-fg/[0.045] px-4 text-xs font-semibold text-fg transition-colors hover:border-fg/[0.22] hover:bg-fg/[0.09]"
					>
						<Layers class="h-4 w-4 text-fg-muted" />
						<span>Ver minhas instâncias</span>
					</a>
				</div>
			</div>
		</div>
	</div>
{:else}
<div class="mx-auto flex h-full min-h-0 w-full max-w-[1440px] flex-1 gap-4 pb-2">
	<aside class="flex w-[276px] shrink-0 flex-col overflow-hidden rounded-[16px] border border-fg/[0.1] bg-[rgb(var(--bg-elevated)/0.95)] shadow-[0_18px_42px_-18px_rgb(0_0_0/0.5)]">
		<div class="border-b border-border p-4">
			<div class="flex items-center justify-between">
				<div class="flex items-center gap-2">
					<div class="flex h-7 w-7 items-center justify-center rounded-[7px] border border-brand-500/30 bg-brand-500/15 text-brand-400">
						<Server class="h-3.5 w-3.5" />
					</div>
					<h1 class="text-sm font-bold tracking-tight text-fg">Servidores</h1>
				</div>
				<span class="rounded-[6px] border border-border bg-[rgb(var(--bg))] px-2 py-0.5 font-mono text-[11px] font-semibold text-fg-muted">
					{servers.length}
				</span>
			</div>

			<div class="mt-3 grid grid-cols-2 gap-2">
				<button type="button" onclick={() => (showCreateModal = true)} class={button({ variant: 'primary', size: 'sm' })}>
					<Plus class="h-3.5 w-3.5" /> Novo
				</button>
				<button type="button" onclick={() => (showModpackBrowser = true)} class={button({ variant: 'secondary', size: 'sm' })}>
					<Package class="h-3.5 w-3.5 text-brand-400" /> Modpack
				</button>
			</div>
			<button
				type="button"
				onclick={() => (showConnectModal = true)}
				class="{button({ variant: 'outline', size: 'sm', block: true })} mt-2"
			>
				<Globe class="h-3.5 w-3.5 text-brand-400" /> Conectar por endereço
			</button>
		</div>

		<div class="flex-1 space-y-2 overflow-y-auto p-3">
			{#if loadingList && servers.length === 0}
				<div class="flex items-center justify-center py-8 text-xs text-fg-muted">
					<Loader2 class="mr-2 h-4 w-4 animate-spin" /> Carregando...
				</div>
			{:else if servers.length === 0}
				<div class="rounded-[8px] border border-dashed border-border-strong bg-[rgb(var(--bg)/0.6)] p-4 text-center text-xs text-fg-muted">
					Nenhum servidor criado ainda.
				</div>
			{:else}
				{#each servers as srv (srv.id)}
					{@const st = statesById[srv.id]}
					{@const online = st?.phase === 'running'}
					{@const active = selectedId === srv.id}
					{@const tun = dedicatedTunnels.tunnelByServer[srv.id]}
					{@const srvLoader = loaderById[srv.id]?.kind || 'vanilla'}
					<button
						type="button"
						onclick={() => selectServer(srv.id)}
						class="w-full rounded-[8px] border p-3 text-left transition-colors {active
							? 'border-brand-400 bg-brand-500/15'
							: 'border-border bg-[rgb(var(--bg)/0.85)] hover:border-border-strong hover:bg-[rgb(var(--bg))]'}"
					>
						<div class="flex items-center gap-2.5">
							<div class="flex h-8 w-8 shrink-0 items-center justify-center rounded-[7px] border border-border bg-bg-subtle">
								<LoaderLogo loader={srvLoader} size={18} />
							</div>
							<div class="min-w-0 flex-1">
								<div class="flex items-center justify-between gap-2">
									<span class="truncate text-xs font-bold text-fg">{srv.name}</span>
									<span
										class="h-2 w-2 shrink-0 rounded-full {online ? 'bg-success shadow-[0_0_8px_rgb(var(--success))]' : 'bg-fg-subtle/50'}"
										title={phaseLabel(st?.phase)}
									></span>
								</div>
								<div class="mt-0.5 flex items-center justify-between text-[11px] text-fg-muted">
									<span>MC {srv.mcVersion}</span>
									<span class="font-mono">{online ? `${st?.playersOnline ?? 0}/${srv.maxPlayers}` : `${(srv.ramMb / 1024).toFixed(0)} GB`}</span>
								</div>
							</div>
						</div>
						{#if tun?.status === 'online'}
							<div class="mt-2 truncate rounded-[6px] border border-success/30 bg-success/10 px-2 py-0.5 font-mono text-[10px] font-medium text-success">
								{tun.address}
							</div>
						{/if}
					</button>
				{/each}
			{/if}
		</div>
	</aside>

	<section class="flex min-w-0 flex-1 flex-col overflow-hidden rounded-[16px] border border-fg/[0.1] bg-[rgb(var(--bg-elevated)/0.95)] shadow-[0_18px_42px_-18px_rgb(0_0_0/0.5)]">
		{#if !selectedServer}
			<div class="flex flex-1 flex-col items-center justify-center p-8">
				<div class="max-w-2xl text-center">
					<span class="inline-flex items-center gap-1.5 rounded-[6px] border border-brand-500/35 bg-brand-500/15 px-3 py-1 text-[11px] font-bold uppercase tracking-wider text-brand-300">
						<Radio class="h-3.5 w-3.5" /> Hospedagem Dedicada + Túnel Zero Portas
					</span>
					<h2 class="mt-4 text-2xl font-bold tracking-tight text-fg">Seus servidores dedicados no seu PC</h2>
					<p class="mt-2 text-sm text-fg-muted">
						Crie servidores isolados em qualquer versão oficial do Minecraft com túnel automático zero portas (funciona mesmo atrás de CGNAT).
					</p>

					<div class="mt-6 grid grid-cols-1 gap-3 text-left sm:grid-cols-3">
						<button
							type="button"
							onclick={() => (showCreateModal = true)}
							class="flex flex-col gap-2.5 rounded-[10px] border border-border-strong bg-[rgb(var(--bg)/0.92)] p-5 transition-colors hover:border-brand-400"
						>
							<div class="flex h-9 w-9 items-center justify-center rounded-[8px] border border-brand-500/30 bg-brand-500/15 text-brand-400">
								<Plus class="h-4 w-4" />
							</div>
							<span class="text-sm font-bold text-fg">Criar Servidor</span>
							<span class="text-xs text-fg-muted">Vanilla, Fabric, Forge, NeoForge ou Quilt com todas as versões.</span>
						</button>

						<button
							type="button"
							onclick={() => (showModpackBrowser = true)}
							class="flex flex-col gap-2.5 rounded-[10px] border border-border-strong bg-[rgb(var(--bg)/0.92)] p-5 transition-colors hover:border-brand-400"
						>
							<div class="flex h-9 w-9 items-center justify-center rounded-[8px] border border-brand-500/30 bg-brand-500/15 text-brand-400">
								<Package class="h-4 w-4" />
							</div>
							<span class="text-sm font-bold text-fg">Servidor com Modpack</span>
							<span class="text-xs text-fg-muted">Catálogo Modrinth &amp; CurseForge com instalação automática.</span>
						</button>

						<button
							type="button"
							onclick={() => (showConnectModal = true)}
							class="flex flex-col gap-2.5 rounded-[10px] border border-border-strong bg-[rgb(var(--bg)/0.92)] p-5 transition-colors hover:border-brand-400"
						>
							<div class="flex h-9 w-9 items-center justify-center rounded-[8px] border border-brand-500/30 bg-brand-500/15 text-brand-400">
								<Globe class="h-4 w-4" />
							</div>
							<span class="text-sm font-bold text-fg">Conectar por Endereço</span>
							<span class="text-xs text-fg-muted">Entre no servidor de um amigo pelo endereço exclusivo LuxMC.</span>
						</button>
					</div>
				</div>
			</div>
		{:else}
			<header class="relative overflow-hidden border-b border-border px-6 py-5">
				<img
					src={selectedBanner}
					alt=""
					aria-hidden="true"
					class="pointer-events-none absolute inset-0 h-full w-full object-cover opacity-25"
				/>
				<div class="pointer-events-none absolute inset-0 bg-gradient-to-r from-[rgb(var(--bg-elevated)/0.97)] via-[rgb(var(--bg-elevated)/0.9)] to-[rgb(var(--bg-elevated)/0.8)]"></div>

				<div class="relative flex flex-wrap items-center justify-between gap-3">
					<div class="flex min-w-0 items-center gap-3.5">
						<div class="flex h-12 w-12 shrink-0 items-center justify-center rounded-[10px] border border-border-strong bg-[rgb(var(--bg)/0.92)] shadow-soft">
							<LoaderLogo loader={selectedLoader} size={28} />
						</div>
						<div class="min-w-0">
							<div class="flex items-center gap-2.5">
								<h2 class="truncate text-lg font-bold tracking-tight text-fg">{selectedServer.name}</h2>
								<span
									class="inline-flex items-center gap-1.5 rounded-[6px] border px-2 py-0.5 text-[11px] font-bold {selectedState?.phase === 'running'
										? 'border-success/40 bg-success/15 text-success'
										: selectedState?.phase === 'failed'
											? 'border-danger/40 bg-danger/15 text-danger'
											: 'border-border bg-bg-subtle text-fg-muted'}"
								>
									<span class="h-1.5 w-1.5 rounded-full {selectedState?.phase === 'running' ? 'bg-success' : 'bg-fg-subtle'}"></span>
									{phaseLabel(selectedState?.phase)}
								</span>
							</div>
							<div class="mt-1 flex flex-wrap items-center gap-2 text-xs text-fg-muted">
								<LoaderBadge loader={selectedLoader} />
								{#if selectedLoaderVersion}
									<span class="font-mono text-[11px] text-fg-subtle">{selectedLoaderVersion}</span>
								{/if}
								<span class="font-mono text-fg">MC {selectedServer.mcVersion}</span>
								<span>·</span>
								<span class="font-mono">{(selectedServer.ramMb / 1024).toFixed(1)} GB RAM</span>
							</div>
						</div>
					</div>

					<div class="flex flex-wrap items-center gap-2">
						<button
							type="button"
							onclick={() => void openLocalServerFolder(selectedServer.id)}
							class={button({ variant: 'secondary', size: 'sm' })}
							title="Abrir pasta do servidor"
						>
							<FolderOpen class="h-3.5 w-3.5" /> Pasta
						</button>

						<button
							type="button"
							onclick={() => requestDeleteServer(selectedServer)}
							class={button({ variant: 'ghostDanger', size: 'sm' })}
							title="Excluir servidor"
						>
							<Trash2 class="h-3.5 w-3.5" /> Excluir
						</button>

						<button
							type="button"
							onclick={() => void handleStartStop()}
							disabled={busyAction}
							class={button({ variant: isRunning ? 'danger' : 'primary', size: 'sm' })}
						>
							{#if busyAction}
								<Loader2 class="h-3.5 w-3.5 animate-spin" />
							{:else if isRunning}
								<Square class="h-3.5 w-3.5" />
							{:else}
								<Play class="h-3.5 w-3.5" />
							{/if}
							{isRunning ? 'Parar Servidor' : 'Iniciar Servidor'}
						</button>
					</div>
				</div>
			</header>

			<nav class="flex items-center gap-1 border-b border-border bg-[rgb(var(--bg)/0.45)] px-6 py-2">
				{#each [
					{ id: 'console', label: 'Console & Conexão', icon: Terminal },
					{ id: 'content', label: isModdedLoader ? `Loja & Conteúdos (${serverContents.length})` : `Datapacks & Texturas (${serverContents.length})`, icon: isModdedLoader ? Boxes : Layers },
					{ id: 'players', label: `Jogadores (${selectedState?.playersOnline ?? 0})`, icon: Users },
					{ id: 'settings', label: 'Configurações', icon: Settings },
					{ id: 'backups', label: 'Backups', icon: HardDrive }
				] as tab (tab.id)}
					<button
						type="button"
						onclick={() => (activeTab = tab.id as WorkspaceTab)}
						class="flex items-center gap-1.5 rounded-[7px] px-3 py-1.5 text-xs font-semibold transition-colors {activeTab === tab.id
							? 'border border-brand-500/35 bg-brand-500/15 text-brand-300'
							: 'border border-transparent text-fg-muted hover:bg-fg/[0.06] hover:text-fg'}"
					>
						<tab.icon class="h-3.5 w-3.5" />
						{tab.label}
					</button>
				{/each}
			</nav>

			<div class="flex min-h-0 flex-1 flex-col overflow-y-auto p-6">
				{#if activeTab === 'console'}
					<div class="grid grid-cols-2 gap-3 sm:grid-cols-4">
						<div class="rounded-[10px] border border-border-strong bg-[rgb(var(--bg)/0.88)] p-3.5">
							<div class="flex items-center gap-1.5 text-[11px] font-medium text-fg-muted"><Activity class="h-3.5 w-3.5 text-brand-400" /> Status</div>
							<div class="mt-1 text-sm font-bold text-fg">{phaseLabel(selectedState?.phase)}</div>
						</div>
						<div class="rounded-[10px] border border-border-strong bg-[rgb(var(--bg)/0.88)] p-3.5">
							<div class="flex items-center gap-1.5 text-[11px] font-medium text-fg-muted"><Users class="h-3.5 w-3.5 text-brand-400" /> Jogadores</div>
							<div class="mt-1 font-mono text-sm font-bold text-fg">{selectedState?.playersOnline ?? 0} / {selectedServer.maxPlayers}</div>
						</div>
						<div class="rounded-[10px] border border-border-strong bg-[rgb(var(--bg)/0.88)] p-3.5">
							<div class="flex items-center gap-1.5 text-[11px] font-medium text-fg-muted"><Cpu class="h-3.5 w-3.5 text-brand-400" /> RAM / CPU</div>
							<div class="mt-1 font-mono text-sm font-bold text-fg">
								{telemetry?.processMemoryMb ? `${(telemetry.processMemoryMb / 1024).toFixed(2)} GB` : '—'}
								{telemetry?.processCpuPercent != null ? ` · ${telemetry.processCpuPercent.toFixed(1)}%` : ''}
							</div>
						</div>
						<div class="rounded-[10px] border border-border-strong bg-[rgb(var(--bg)/0.88)] p-3.5">
							<div class="flex items-center gap-1.5 text-[11px] font-medium text-fg-muted"><ShieldCheck class="h-3.5 w-3.5 text-brand-400" /> Porta Local</div>
							<div class="mt-1 font-mono text-sm font-bold text-fg">
								{selectedState?.port ? `127.0.0.1:${selectedState.port}` : 'Offline'}
							</div>
						</div>
					</div>

					{#if selectedState?.phase === 'running'}
						<div class="mt-3 grid grid-cols-1 gap-3 lg:grid-cols-2">
							<div class="flex items-center justify-between gap-3 rounded-[10px] border {selectedTunnel?.status === 'online' ? 'border-success/40 bg-success/10' : 'border-border-strong bg-[rgb(var(--bg)/0.88)]'} px-4 py-3.5">
								<div class="min-w-0">
									<div class="flex items-center gap-1.5 text-xs font-bold {selectedTunnel?.status === 'online' ? 'text-success' : 'text-fg'}">
										<Radio class="h-3.5 w-3.5" />
										Endereço LuxMC (Para Amigos no LuxMC · Zero Portas)
									</div>
									<div class="mt-1 truncate font-mono text-xs text-fg-muted">
										{#if selectedTunnel?.status === 'online'}
											<span class="font-semibold text-fg">{selectedTunnel.address}</span>
										{:else if activatingTunnel}
											Conectando túnel criptografado LuxMC...
										{:else if tunnelError}
											<span class="text-danger">{tunnelError}</span>
										{:else}
											Pronto para gerar endereço exclusivo
										{/if}
									</div>
									<div class="mt-0.5 text-[11px] text-fg-subtle">
										Seus amigos entram em "Conectar por endereço" aqui no LuxMC (funciona em CGNAT).
									</div>
								</div>
								{#if selectedTunnel?.status === 'online'}
									<button type="button" onclick={() => copyText(selectedTunnel.address, 'Endereço LuxMC')} class={button({ variant: 'secondary', size: 'sm' })}>
										<Copy class="h-3.5 w-3.5" /> Copiar
									</button>
								{:else}
									<button type="button" disabled={activatingTunnel} onclick={() => void handleToggleLuxTunnel()} class={button({ variant: 'primary', size: 'sm' })}>
										<RefreshCw class="h-3.5 w-3.5 {activatingTunnel ? 'animate-spin' : ''}" /> Conectar
									</button>
								{/if}
							</div>

							<div class="flex items-center justify-between gap-3 rounded-[10px] border border-brand-500/40 bg-brand-500/10 px-4 py-3.5">
								<div class="min-w-0">
									<div class="flex items-center gap-1.5 text-xs font-bold text-brand-300">
										<Server class="h-3.5 w-3.5" />
										Seu Acesso Direto (Multiplayer do seu PC)
									</div>
									<div class="mt-1 truncate font-mono text-xs font-semibold text-fg">
										127.0.0.1:{selectedState?.port ?? 25565}
									</div>
									<div class="mt-0.5 text-[11px] text-fg-muted">
										Cole este IP no Multijogador do Minecraft para entrar no seu próprio servidor.
									</div>
								</div>
								<button
									type="button"
									onclick={() => copyText(`127.0.0.1:${selectedState?.port ?? 25565}`, 'IP Local')}
									class={button({ variant: 'secondary', size: 'sm' })}
								>
									<Copy class="h-3.5 w-3.5" /> Copiar
								</button>
							</div>
						</div>
					{/if}

					{#if selectedState?.error}
						<div class="mt-3 rounded-[8px] border border-danger/40 bg-danger/10 p-3 text-xs text-danger">
							{selectedState.error}
						</div>
					{/if}

					<div class="mt-4 flex min-h-[280px] flex-1 flex-col overflow-hidden rounded-[10px] border border-border-strong bg-[rgb(var(--bg)/0.94)]">
						<div bind:this={consoleBox} class="flex-1 overflow-y-auto p-4 font-mono text-xs leading-relaxed text-fg">
							{#if !selectedState?.console?.length}
								<div class="text-fg-muted">Console pronto. Clique em Iniciar para acompanhar os logs do servidor em tempo real.</div>
							{:else}
								{#each selectedState.console as line (line.sequence)}
									<div class={line.stream === 'stderr' ? 'text-danger' : 'text-fg/95'}>{line.text}</div>
								{/each}
							{/if}
						</div>
						<form
							class="flex items-center gap-2 border-t border-border bg-[rgb(var(--bg-elevated))] px-3 py-2"
							onsubmit={(e) => {
								e.preventDefault();
								void handleSendCommand();
							}}
						>
							<input
								type="text"
								bind:value={consoleInput}
								disabled={!isRunning}
								placeholder={isRunning ? 'Digite um comando (ex.: op Nick, say Olá, list)...' : 'Inicie o servidor para enviar comandos'}
								class="w-full bg-transparent font-mono text-xs text-fg placeholder:text-fg-subtle focus:outline-none disabled:opacity-50"
							/>
							<button type="submit" disabled={!isRunning || !consoleInput.trim()} class={button({ variant: 'primary', size: 'sm' })}>
								<Send class="h-3.5 w-3.5" /> Enviar
							</button>
						</form>
					</div>
				{:else if activeTab === 'content'}
					<div class="space-y-4">
						<div class="flex flex-wrap items-center justify-between gap-3">
							<div class="flex flex-wrap items-center gap-1.5">
								{#if isModdedLoader}
									<button
										type="button"
										onclick={() => selectContentSubTab('mod')}
										class="rounded-[7px] border px-3 py-1.5 text-xs font-semibold transition-colors {contentSubTab === 'mod'
											? 'border-brand-500/40 bg-brand-500/15 text-brand-300'
											: 'border-border bg-[rgb(var(--bg))] text-fg-muted hover:text-fg'}"
									>
										Mods ({selectedLoader})
									</button>
								{/if}
								<button
									type="button"
									onclick={() => selectContentSubTab('datapack')}
									class="rounded-[7px] border px-3 py-1.5 text-xs font-semibold transition-colors {contentSubTab === 'datapack'
										? 'border-brand-500/40 bg-brand-500/15 text-brand-300'
										: 'border-border bg-[rgb(var(--bg))] text-fg-muted hover:text-fg'}"
								>
									Datapacks
								</button>
								<button
									type="button"
									onclick={() => selectContentSubTab('resourcepack')}
									class="rounded-[7px] border px-3 py-1.5 text-xs font-semibold transition-colors {contentSubTab === 'resourcepack'
										? 'border-brand-500/40 bg-brand-500/15 text-brand-300'
										: 'border-border bg-[rgb(var(--bg))] text-fg-muted hover:text-fg'}"
								>
									Resource Packs
								</button>
								{#if isModdedLoader}
									<button
										type="button"
										onclick={() => selectContentSubTab('shader')}
										class="rounded-[7px] border px-3 py-1.5 text-xs font-semibold transition-colors {contentSubTab === 'shader'
											? 'border-brand-500/40 bg-brand-500/15 text-brand-300'
											: 'border-border bg-[rgb(var(--bg))] text-fg-muted hover:text-fg'}"
									>
										Shaders
									</button>
								{/if}
							</div>

							{#if isModdedLoader}
								<button type="button" onclick={() => (showModpackBrowser = true)} class={button({ variant: 'brandOutline', size: 'sm' })}>
									<Package class="h-3.5 w-3.5" /> Catálogo de Modpacks
								</button>
							{/if}
						</div>

						<form
							class="flex flex-wrap items-center gap-2 rounded-[8px] border border-border-strong bg-[rgb(var(--bg))] p-2"
							onsubmit={(e) => {
								e.preventDefault();
								void handleSearchContent(true);
							}}
						>
							<Search class="ml-1.5 h-4 w-4 text-fg-muted" />
							<input
								type="search"
								bind:value={contentQuery}
								placeholder="Pesquisar {contentSubTab === 'datapack' ? 'datapacks' : contentSubTab === 'resourcepack' ? 'resource packs' : contentSubTab === 'shader' ? 'shaders' : 'mods'} para MC {selectedServer.mcVersion}..."
								class="min-w-[200px] flex-1 bg-transparent text-xs text-fg placeholder:text-fg-subtle focus:outline-none"
							/>
							<select
								bind:value={contentSort}
								onchange={() => void handleSearchContent(true)}
								class="rounded-[6px] border border-border bg-[rgb(var(--bg-elevated))] px-2.5 py-1.5 text-xs text-fg"
							>
								<option value="downloads">Mais baixados</option>
								<option value="relevance">Relevância</option>
								<option value="updated">Atualizados</option>
							</select>
							<button type="submit" disabled={searchingContent} class={button({ variant: 'primary', size: 'sm' })}>
								{searchingContent ? 'Buscando...' : 'Buscar'}
							</button>
						</form>

						{#if installedForSubTab.length > 0}
							<div class="rounded-[10px] border border-border-strong bg-[rgb(var(--bg)/0.7)] p-4">
								<div class="text-xs font-bold text-fg">Instalados neste servidor ({installedForSubTab.length})</div>
								<div class="mt-2.5 grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-3">
									{#each installedForSubTab as item (item.name)}
										<div class="flex items-center justify-between gap-2 rounded-[8px] border border-border bg-[rgb(var(--bg-elevated))] px-3 py-2">
											<div class="min-w-0">
												<div class="truncate text-xs font-semibold text-fg">{item.name}</div>
												<div class="text-[10px] text-fg-muted">{formatBytes(item.bytes)}</div>
											</div>
											<button type="button" onclick={() => void handleRemoveContent(item)} class={button({ variant: 'ghostDanger', size: 'iconSm' })} title="Remover">
												<Trash2 class="h-3.5 w-3.5" />
											</button>
										</div>
									{/each}
								</div>
							</div>
						{/if}

						{#if contentResults.length > 0}
							<div class="grid grid-cols-1 gap-3 md:grid-cols-2 lg:grid-cols-3">
								{#each contentResults as item (`${item.source}:${item.sourceId}`)}
									<div class="flex items-center gap-3 rounded-[9px] border border-border-strong bg-[rgb(var(--bg))] p-3">
										{#if item.iconUrl}
											<img src={item.iconUrl} alt="" class="h-10 w-10 shrink-0 rounded-[7px] border border-border object-cover" />
										{:else}
											<div class="flex h-10 w-10 shrink-0 items-center justify-center rounded-[7px] border border-border bg-bg-subtle text-fg-muted">
												<Boxes class="h-4 w-4" />
											</div>
										{/if}
										<div class="min-w-0 flex-1">
											<div class="truncate text-xs font-bold text-fg">{item.title}</div>
											<div class="truncate text-[11px] text-fg-muted">{item.author}</div>
										</div>
										<button
											type="button"
											disabled={installingContentId === item.sourceId || applyingRpId === item.sourceId}
											onclick={() => void handleInstallContentItem(item)}
											class={button({ variant: 'primary', size: 'sm' })}
										>
											{#if installingContentId === item.sourceId || applyingRpId === item.sourceId}
												<Loader2 class="h-3.5 w-3.5 animate-spin" />
											{:else}
												<Download class="h-3.5 w-3.5" />
											{/if}
											{contentSubTab === 'resourcepack' ? 'Usar' : 'Instalar'}
										</button>
									</div>
								{/each}
							</div>

							{#if contentHasMore}
								<div class="flex justify-center pt-2">
									<button type="button" disabled={searchingContent} onclick={() => void handleSearchContent(false)} class={button({ variant: 'secondary', size: 'sm' })}>
										{#if searchingContent}<Loader2 class="h-3.5 w-3.5 animate-spin" />{/if}
										Carregar mais resultados
									</button>
								</div>
							{/if}
						{:else if !searchingContent}
							<div class="rounded-[8px] border border-dashed border-border-strong bg-[rgb(var(--bg)/0.5)] p-8 text-center text-xs text-fg-muted">
								Nenhum item encontrado para MC {selectedServer.mcVersion}.
							</div>
						{/if}
					</div>
				{:else if activeTab === 'players'}
					<div class="space-y-3">
						<h3 class="text-sm font-bold text-fg">Jogadores ({selectedState?.players?.length ?? 0})</h3>
						{#if !selectedState?.players?.length}
							<div class="rounded-[8px] border border-dashed border-border-strong bg-[rgb(var(--bg)/0.5)] p-8 text-center text-xs text-fg-muted">
								Nenhum jogador registrado ainda. Quando alguém entrar no servidor, aparecerá aqui com controles de OP, Kick e Ban.
							</div>
						{:else}
							{#each selectedState.players as player (player.uuid || player.name)}
								<div class="flex flex-wrap items-center justify-between gap-3 rounded-[8px] border border-border-strong bg-[rgb(var(--bg))] px-4 py-3">
									<div class="flex items-center gap-2.5">
										<span class="h-2 w-2 rounded-full {player.online ? 'bg-success' : 'bg-fg-subtle/50'}"></span>
										<div>
											<div class="text-xs font-semibold text-fg">{player.name}</div>
											<div class="text-[11px] text-fg-muted">{player.online ? 'Online agora' : `Visitas: ${player.visits}`}</div>
										</div>
									</div>
									<div class="flex items-center gap-1.5">
										<button
											type="button"
											onclick={() => void moderateServer(selectedServer.id, 'op', player.name, '', player.uuid).then(() => toast(`OP dado a ${player.name}`, 'success'))}
											class={button({ variant: 'secondary', size: 'sm' })}
										>
											OP
										</button>
										<button
											type="button"
											onclick={() => void moderateServer(selectedServer.id, 'kick', player.name, 'Removido pelo anfitrião', player.uuid).then(() => toast(`${player.name} expulso`, 'success'))}
											class={button({ variant: 'secondary', size: 'sm' })}
										>
											Kick
										</button>
										<button
											type="button"
											onclick={() => void moderateServer(selectedServer.id, 'ban', player.name, 'Banido pelo anfitrião', player.uuid).then(() => toast(`${player.name} banido`, 'success'))}
											class={button({ variant: 'danger', size: 'sm' })}
										>
											Ban
										</button>
									</div>
								</div>
							{/each}
						{/if}
					</div>
				{:else if activeTab === 'settings'}
					{#if !currentSettings}
						<div class="flex items-center gap-2 text-xs text-fg-muted">
							<Loader2 class="h-4 w-4 animate-spin" /> Carregando configurações...
						</div>
					{:else}
						<div class="flex flex-wrap items-center justify-between gap-3 border-b border-border pb-4">
							<div class="flex flex-wrap items-center gap-1.5">
								{#each [
									{ id: 'general', label: 'Geral & Mundo', icon: Sliders },
									{ id: 'resourcepack', label: 'Loja de Resource Packs', icon: Image },
									{ id: 'rules', label: 'Regras do Jogo', icon: Sparkles },
									{ id: 'performance', label: 'Desempenho & Segurança', icon: Shield }
								] as sec (sec.id)}
									<button
										type="button"
										onclick={() => (settingsSection = sec.id as SettingsSection)}
										class="flex items-center gap-1.5 rounded-[7px] border px-3 py-1.5 text-xs font-semibold transition-colors {settingsSection === sec.id
											? 'border-brand-500/40 bg-brand-500/15 text-brand-300'
											: 'border-border bg-[rgb(var(--bg))] text-fg-muted hover:border-border-strong hover:text-fg'}"
									>
										<sec.icon class="h-3.5 w-3.5" />
										{sec.label}
									</button>
								{/each}
							</div>

							<button
								type="button"
								disabled={savingSettings}
								onclick={() => void handleSaveSettings()}
								class={button({ variant: 'primary', size: 'sm' })}
							>
								{#if savingSettings}
									<Loader2 class="h-3.5 w-3.5 animate-spin" /> Salvando...
								{:else}
									<Check class="h-3.5 w-3.5" /> Salvar Configurações
								{/if}
							</button>
						</div>

						<div class="mt-5 max-w-4xl space-y-5">
							{#if settingsSection === 'general'}
								<div class="grid grid-cols-1 gap-4 rounded-[10px] border border-border-strong bg-[rgb(var(--bg)/0.85)] p-5 sm:grid-cols-2">
									<label class="block space-y-1.5">
										<span class="text-xs font-semibold text-fg">Nome do Servidor</span>
										<input type="text" bind:value={editName} class="w-full rounded-[8px] border border-border-strong bg-[rgb(var(--bg-elevated))] px-3.5 py-2.5 text-xs text-fg focus:border-brand-400 focus:outline-none" />
									</label>
									<label class="block space-y-1.5">
										<span class="text-xs font-semibold text-fg">MOTD (Descrição na lista)</span>
										<input type="text" bind:value={currentSettings.motd} class="w-full rounded-[8px] border border-border-strong bg-[rgb(var(--bg-elevated))] px-3.5 py-2.5 text-xs text-fg focus:border-brand-400 focus:outline-none" />
									</label>
									<label class="block space-y-1.5">
										<span class="text-xs font-semibold text-fg">Modo de Jogo</span>
										<select bind:value={currentSettings.gamemode} class="w-full rounded-[8px] border border-border-strong bg-[rgb(var(--bg-elevated))] px-3.5 py-2.5 text-xs text-fg focus:border-brand-400 focus:outline-none">
											<option value="survival">Sobrevivência</option>
											<option value="creative">Criativo</option>
											<option value="adventure">Aventura</option>
											<option value="spectator">Espectador</option>
										</select>
									</label>
									<label class="block space-y-1.5">
										<span class="text-xs font-semibold text-fg">Dificuldade</span>
										<select bind:value={currentSettings.difficulty} class="w-full rounded-[8px] border border-border-strong bg-[rgb(var(--bg-elevated))] px-3.5 py-2.5 text-xs text-fg focus:border-brand-400 focus:outline-none">
											<option value="peaceful">Pacífico</option>
											<option value="easy">Fácil</option>
											<option value="normal">Normal</option>
											<option value="hard">Difícil</option>
										</select>
									</label>
									<label class="block space-y-1.5">
										<span class="text-xs font-semibold text-fg">Seed do Mundo</span>
										<input type="text" bind:value={currentSettings.seed} placeholder="Aleatória se vazio" class="w-full rounded-[8px] border border-border-strong bg-[rgb(var(--bg-elevated))] px-3.5 py-2.5 text-xs text-fg placeholder:text-fg-subtle focus:border-brand-400 focus:outline-none" />
									</label>
									<div class="space-y-1.5">
										<div class="flex items-center justify-between">
											<span class="text-xs font-semibold text-fg">Máx. Jogadores</span>
											<button
												type="button"
												onclick={() => (editMaxPlayers = 1000)}
												class="text-[11px] font-semibold text-brand-400 hover:underline"
											>
												Máximo (1000)
											</button>
										</div>
										<input type="number" min="1" max="1000" bind:value={editMaxPlayers} class="w-full rounded-[8px] border border-border-strong bg-[rgb(var(--bg-elevated))] px-3.5 py-2.5 text-xs text-fg focus:border-brand-400 focus:outline-none" />
									</div>
								</div>

								<div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
									{#each [
										{ key: 'forceGamemode', label: 'Forçar modo ao entrar', desc: 'Aplica o modo padrão a cada login' },
										{ key: 'hardcore', label: 'Modo Hardcore', desc: 'Morte definitiva no mundo' },
										{ key: 'generateStructures', label: 'Gerar estruturas', desc: 'Vilas, templos e fortalezas' }
									] as item (item.key)}
										{@const checked = Boolean((currentSettings as unknown as Record<string, unknown>)[item.key])}
										<button
											type="button"
											onclick={() => ((currentSettings as unknown as Record<string, unknown>)[item.key] = !checked)}
											class="flex items-center justify-between gap-3 rounded-[10px] border p-3.5 text-left transition-colors {checked
												? 'border-brand-500/40 bg-brand-500/10'
												: 'border-border bg-[rgb(var(--bg)/0.85)] hover:border-border-strong'}"
										>
											<div>
												<div class="text-xs font-semibold text-fg">{item.label}</div>
												<div class="mt-0.5 text-[11px] text-fg-muted">{item.desc}</div>
											</div>
											<span class="relative inline-flex h-5 w-9 shrink-0 items-center rounded-full transition-colors {checked ? 'bg-brand-500' : 'bg-border-strong'}">
												<span class="inline-block h-3.5 w-3.5 transform rounded-full bg-white transition-transform {checked ? 'translate-x-4' : 'translate-x-1'}"></span>
											</span>
										</button>
									{/each}
								</div>
							{:else if settingsSection === 'resourcepack'}
								<div class="rounded-[10px] border border-border-strong bg-[rgb(var(--bg)/0.85)] p-5">
									<div class="flex flex-wrap items-center justify-between gap-2">
										<div>
											<h3 class="text-sm font-bold text-fg">Resource Pack Ativo no Servidor</h3>
											<p class="text-xs text-fg-muted">Escolha na loja abaixo para preencher automaticamente ou cole um link .zip.</p>
										</div>
										{#if currentSettings.resourcePackUrl}
											<button
												type="button"
												onclick={() => {
													if (!currentSettings) return;
													currentSettings = { ...currentSettings, resourcePackUrl: '', resourcePackSha1: '', requireResourcePack: false };
													appliedRpTitle = '';
												}}
												class={button({ variant: 'ghostDanger', size: 'sm' })}
											>
												<Trash2 class="h-3.5 w-3.5" /> Remover Pack
											</button>
										{/if}
									</div>

									{#if appliedRpTitle}
										<div class="mt-3 rounded-[8px] border border-success/35 bg-success/10 px-3.5 py-2 text-xs font-medium text-success">
											Pacote selecionado: {appliedRpTitle}
										</div>
									{/if}

									<div class="mt-4 grid grid-cols-1 gap-3 sm:grid-cols-2">
										<label class="block space-y-1 sm:col-span-2">
											<span class="text-xs font-semibold text-fg">URL direta (.zip)</span>
											<input
												type="url"
												bind:value={currentSettings.resourcePackUrl}
												placeholder="https://cdn.modrinth.com/data/.../pack.zip"
												class="w-full rounded-[8px] border border-border-strong bg-[rgb(var(--bg-elevated))] px-3.5 py-2 text-xs text-fg placeholder:text-fg-subtle"
											/>
										</label>
										<label class="block space-y-1">
											<span class="text-xs font-semibold text-fg">SHA-1 (preenchido automaticamente pela loja)</span>
											<input
												type="text"
												bind:value={currentSettings.resourcePackSha1}
												placeholder="Opcional"
												class="w-full rounded-[8px] border border-border-strong bg-[rgb(var(--bg-elevated))] px-3.5 py-2 font-mono text-xs text-fg placeholder:text-fg-subtle"
											/>
										</label>
										<button
											type="button"
											onclick={() => {
												if (!currentSettings) return;
												currentSettings.requireResourcePack = !currentSettings.requireResourcePack;
											}}
											class="flex items-center justify-between gap-3 self-end rounded-[8px] border px-3.5 py-2 text-left transition-colors {currentSettings.requireResourcePack
												? 'border-brand-500/45 bg-brand-500/15'
												: 'border-border-strong bg-[rgb(var(--bg-elevated))]'}"
										>
											<span class="text-xs font-semibold text-fg">Obrigar uso ao entrar</span>
											<span class="relative inline-flex h-5 w-9 shrink-0 items-center rounded-full transition-colors {currentSettings.requireResourcePack ? 'bg-brand-500' : 'bg-border-strong'}">
												<span class="inline-block h-3.5 w-3.5 transform rounded-full bg-white transition-transform {currentSettings.requireResourcePack ? 'translate-x-4' : 'translate-x-1'}"></span>
											</span>
										</button>
									</div>
								</div>

								<div class="rounded-[10px] border border-border-strong bg-[rgb(var(--bg)/0.85)] p-5">
									<div class="flex flex-wrap items-center justify-between gap-2">
										<div>
											<h3 class="text-sm font-bold text-fg">Loja de Resource Packs (Modrinth)</h3>
											<p class="text-xs text-fg-muted">Compatível com Minecraft {selectedServer.mcVersion}. Role ou clique em Carregar mais para explorar centenas de pacotes.</p>
										</div>
									</div>

									<form
										class="mt-3 flex flex-wrap items-center gap-2 rounded-[8px] border border-border-strong bg-[rgb(var(--bg-elevated))] p-2"
										onsubmit={(e) => {
											e.preventDefault();
											void handleSearchResourcePacks(true);
										}}
									>
										<Search class="ml-1.5 h-4 w-4 text-fg-muted" />
										<input
											type="search"
											bind:value={rpQuery}
											placeholder="Buscar resource pack (ex.: Faithful, Fresh Animations, Bare Bones)..."
											class="min-w-[180px] flex-1 bg-transparent text-xs text-fg placeholder:text-fg-subtle focus:outline-none"
										/>
										<select
											bind:value={rpSort}
											onchange={() => void handleSearchResourcePacks(true)}
											class="rounded-[6px] border border-border bg-[rgb(var(--bg))] px-2.5 py-1.5 text-xs text-fg"
										>
											<option value="downloads">Mais baixados</option>
											<option value="relevance">Relevância</option>
											<option value="updated">Atualizados</option>
										</select>
										<button type="submit" disabled={searchingRp} class={button({ variant: 'primary', size: 'sm' })}>
											{searchingRp ? 'Buscando...' : 'Buscar'}
										</button>
									</form>

									{#if searchingRp && rpResults.length === 0}
										<div class="flex items-center justify-center py-8 text-xs text-fg-muted">
											<Loader2 class="mr-2 h-4 w-4 animate-spin" /> Carregando resource packs...
										</div>
									{:else if rpResults.length === 0}
										<div class="mt-4 rounded-[8px] border border-dashed border-border-strong p-6 text-center text-xs text-fg-muted">
											Nenhum resource pack encontrado para MC {selectedServer.mcVersion}.
										</div>
									{:else}
										<div class="mt-4 max-h-[420px] overflow-y-auto pr-1">
											<div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
												{#each rpResults as pack (pack.sourceId)}
													<div class="flex items-center gap-3 rounded-[9px] border border-border-strong bg-[rgb(var(--bg-elevated))] p-3">
														{#if pack.iconUrl}
															<img src={pack.iconUrl} alt="" class="h-11 w-11 shrink-0 rounded-[7px] border border-border object-cover" />
														{:else}
															<div class="flex h-11 w-11 shrink-0 items-center justify-center rounded-[7px] border border-border bg-bg-subtle text-fg-muted">
																<Image class="h-5 w-5" />
															</div>
														{/if}
														<div class="min-w-0 flex-1">
															<div class="truncate text-xs font-bold text-fg">{pack.title}</div>
															<div class="truncate text-[11px] text-fg-muted">{pack.author}</div>
														</div>
														<button
															type="button"
															disabled={applyingRpId === pack.sourceId}
															onclick={() => void handleApplyResourcePack(pack)}
															class={button({ variant: 'primary', size: 'sm' })}
														>
															{#if applyingRpId === pack.sourceId}
																<Loader2 class="h-3.5 w-3.5 animate-spin" />
															{:else}
																<Check class="h-3.5 w-3.5" />
															{/if}
															Usar
														</button>
													</div>
												{/each}
											</div>
											{#if rpHasMore}
												<div class="mt-4 flex justify-center">
													<button type="button" disabled={searchingRp} onclick={() => void handleSearchResourcePacks(false)} class={button({ variant: 'secondary', size: 'sm' })}>
														{#if searchingRp}<Loader2 class="h-3.5 w-3.5 animate-spin" />{/if}
														Carregar mais resource packs
													</button>
												</div>
											{/if}
										</div>
									{/if}
								</div>
							{:else if settingsSection === 'rules'}
								<div class="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
									{#each [
										{ key: 'pvp', label: 'PvP ativo', desc: 'Combate entre jogadores' },
										{ key: 'keepInventory', label: 'Manter inventário', desc: 'Não perde itens ao morrer' },
										{ key: 'daylightCycle', label: 'Ciclo dia/noite', desc: 'Tempo avança normalmente' },
										{ key: 'naturalRegeneration', label: 'Regeneração natural', desc: 'Vida recupera com fome cheia' },
										{ key: 'mobSpawning', label: 'Spawn de mobs', desc: 'Animais e criaturas neutras' },
										{ key: 'monsterSpawning', label: 'Spawn de monstros', desc: 'Zumbis, esqueletos, creepers' },
										{ key: 'allowFlight', label: 'Permitir voar', desc: 'Evita kick com mods de voo' },
										{ key: 'commandBlocks', label: 'Command Blocks', desc: 'Ativa blocos de comando' }
									] as item (item.key)}
										{@const checked = Boolean((currentSettings as unknown as Record<string, unknown>)[item.key])}
										<button
											type="button"
											onclick={() => ((currentSettings as unknown as Record<string, unknown>)[item.key] = !checked)}
											class="flex items-center justify-between gap-2.5 rounded-[10px] border p-3.5 text-left transition-colors {checked
												? 'border-brand-500/40 bg-brand-500/10'
												: 'border-border bg-[rgb(var(--bg)/0.85)] hover:border-border-strong'}"
										>
											<div class="min-w-0">
												<div class="truncate text-xs font-semibold text-fg">{item.label}</div>
												<div class="mt-0.5 truncate text-[10px] text-fg-muted">{item.desc}</div>
											</div>
											<span class="relative inline-flex h-5 w-9 shrink-0 items-center rounded-full transition-colors {checked ? 'bg-brand-500' : 'bg-border-strong'}">
												<span class="inline-block h-3.5 w-3.5 transform rounded-full bg-white transition-transform {checked ? 'translate-x-4' : 'translate-x-1'}"></span>
											</span>
										</button>
									{/each}
								</div>

								<div class="grid grid-cols-1 gap-4 rounded-[10px] border border-border-strong bg-[rgb(var(--bg)/0.85)] p-5 sm:grid-cols-3">
									<label class="block space-y-1.5">
										<span class="text-xs font-semibold text-fg">Proteção de Spawn (blocos)</span>
										<input type="number" min="0" max="64" bind:value={currentSettings.spawnProtection} class="w-full rounded-[8px] border border-border-strong bg-[rgb(var(--bg-elevated))] px-3.5 py-2 text-xs text-fg" />
									</label>
									<label class="block space-y-1.5">
										<span class="text-xs font-semibold text-fg">Nível OP (1–4)</span>
										<input type="number" min="1" max="4" bind:value={currentSettings.opPermissionLevel} class="w-full rounded-[8px] border border-border-strong bg-[rgb(var(--bg-elevated))] px-3.5 py-2 text-xs text-fg" />
									</label>
									<label class="block space-y-1.5">
										<span class="text-xs font-semibold text-fg">Kick por AFK (min, 0 = off)</span>
										<input type="number" min="0" max="1440" bind:value={currentSettings.idleTimeout} class="w-full rounded-[8px] border border-border-strong bg-[rgb(var(--bg-elevated))] px-3.5 py-2 text-xs text-fg" />
									</label>
								</div>
							{:else if settingsSection === 'performance'}
								<div class="grid grid-cols-1 gap-4 rounded-[10px] border border-border-strong bg-[rgb(var(--bg)/0.85)] p-5 sm:grid-cols-3">
									<label class="block space-y-1.5">
										<div class="flex items-center justify-between text-xs">
											<span class="font-semibold text-fg">RAM alocada</span>
											<span class="font-mono font-semibold text-brand-400">{(editRamMb / 1024).toFixed(1)} GB</span>
										</div>
										<input type="range" min="1024" max="16384" step="512" bind:value={editRamMb} class="w-full accent-brand-500" />
									</label>
									<label class="block space-y-1.5">
										<span class="text-xs font-semibold text-fg">Distância de Visão (chunks)</span>
										<input type="number" min="2" max="32" bind:value={currentSettings.viewDistance} class="w-full rounded-[8px] border border-border-strong bg-[rgb(var(--bg-elevated))] px-3.5 py-2 text-xs text-fg" />
									</label>
									<label class="block space-y-1.5">
										<span class="text-xs font-semibold text-fg">Distância de Simulação</span>
										<input type="number" min="2" max="32" bind:value={currentSettings.simulationDistance} class="w-full rounded-[8px] border border-border-strong bg-[rgb(var(--bg-elevated))] px-3.5 py-2 text-xs text-fg" />
									</label>
									<label class="block space-y-1.5">
										<span class="text-xs font-semibold text-fg">Porta do Servidor</span>
										<input type="number" min="1024" max="65535" bind:value={currentSettings.port} class="w-full rounded-[8px] border border-border-strong bg-[rgb(var(--bg-elevated))] px-3.5 py-2 font-mono text-xs text-fg" />
									</label>
									<label class="block space-y-1.5">
										<span class="text-xs font-semibold text-fg">Autosave (minutos)</span>
										<input type="number" min="0" max="120" bind:value={currentSettings.autosaveMinutes} class="w-full rounded-[8px] border border-border-strong bg-[rgb(var(--bg-elevated))] px-3.5 py-2 text-xs text-fg" />
									</label>
									<label class="block space-y-1.5">
										<span class="text-xs font-semibold text-fg">Alcance de Entidades (%)</span>
										<input type="number" min="10" max="1000" bind:value={currentSettings.entityBroadcastRangePercentage} class="w-full rounded-[8px] border border-border-strong bg-[rgb(var(--bg-elevated))] px-3.5 py-2 text-xs text-fg" />
									</label>
								</div>

								<div class="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
									{#each [
										{ key: 'onlineMode', label: 'Online Mode (Original)', desc: 'Desative para permitir pirata/offline' },
										{ key: 'whitelist', label: 'Whitelist', desc: 'Apenas jogadores autorizados' },
										{ key: 'hideOnlinePlayers', label: 'Ocultar lista online', desc: 'Esconde nomes no ping do servidor' },
										{ key: 'economyMode', label: 'Modo Economia', desc: 'Libera RAM ociosa periodicamente' }
									] as item (item.key)}
										{@const checked = Boolean((currentSettings as unknown as Record<string, unknown>)[item.key])}
										<button
											type="button"
											onclick={() => ((currentSettings as unknown as Record<string, unknown>)[item.key] = !checked)}
											class="flex items-center justify-between gap-2.5 rounded-[10px] border p-3.5 text-left transition-colors {checked
												? 'border-brand-500/40 bg-brand-500/10'
												: 'border-border bg-[rgb(var(--bg)/0.85)] hover:border-border-strong'}"
										>
											<div class="min-w-0">
												<div class="truncate text-xs font-semibold text-fg">{item.label}</div>
												<div class="mt-0.5 truncate text-[10px] text-fg-muted">{item.desc}</div>
											</div>
											<span class="relative inline-flex h-5 w-9 shrink-0 items-center rounded-full transition-colors {checked ? 'bg-brand-500' : 'bg-border-strong'}">
												<span class="inline-block h-3.5 w-3.5 transform rounded-full bg-white transition-transform {checked ? 'translate-x-4' : 'translate-x-1'}"></span>
											</span>
										</button>
									{/each}
								</div>
							{/if}
						</div>
					{/if}
				{:else if activeTab === 'backups'}
					<div class="max-w-2xl space-y-5">
						<div class="flex items-center justify-between">
							<div>
								<h3 class="text-sm font-bold text-fg">Backups do Servidor</h3>
								<p class="text-xs text-fg-muted">Salve pontos de restauração do seu mundo antes de atualizar mods.</p>
							</div>
							<button type="button" disabled={creatingBackup} onclick={() => void handleCreateBackup()} class={button({ variant: 'primary', size: 'sm' })}>
								{#if creatingBackup}
									<Loader2 class="h-3.5 w-3.5 animate-spin" />
								{:else}
									<RefreshCw class="h-3.5 w-3.5" />
								{/if}
								Criar Backup Agora
							</button>
						</div>

						<div class="space-y-2">
							{#if backups.length === 0}
								<div class="rounded-[8px] border border-dashed border-border-strong bg-[rgb(var(--bg)/0.5)] p-6 text-center text-xs text-fg-muted">
									Nenhum backup criado ainda.
								</div>
							{:else}
								{#each backups as b (b.id)}
									<div class="flex items-center justify-between rounded-[8px] border border-border-strong bg-[rgb(var(--bg))] px-4 py-3">
										<div>
											<div class="text-xs font-semibold text-fg">{b.id}</div>
											<div class="text-[11px] text-fg-muted">{formatBytes(b.bytes)} · {b.files} arquivos</div>
										</div>
										<button type="button" onclick={() => void handleRestoreBackup(b.id)} class={button({ variant: 'secondary', size: 'sm' })}>
											Restaurar
										</button>
									</div>
								{/each}
							{/if}
						</div>

						<div class="rounded-[10px] border border-danger/35 bg-danger/10 p-4">
							<h4 class="text-xs font-bold text-danger">Zona de Perigo</h4>
							<p class="mt-1 text-xs text-fg-muted">Remove este servidor dedicado e encerra seu túnel LuxMC.</p>
							<button type="button" onclick={() => requestDeleteServer(selectedServer)} class="{button({ variant: 'danger', size: 'sm' })} mt-3">
								<Trash2 class="h-3.5 w-3.5" /> Excluir Servidor
							</button>
						</div>
					</div>
				{/if}
			</div>
		{/if}
	</section>
</div>

<CreateServerModal
	open={showCreateModal}
	onClose={() => (showCreateModal = false)}
	onCreated={(srv) => {
		void refreshServers(false).then(() => selectServer(srv.id));
	}}
/>

<ModpackServerBrowser
	open={showModpackBrowser}
	onClose={() => (showModpackBrowser = false)}
	onCreated={(srv, meta) => {
		dedicatedTunnels.modpackMetaByServer = { ...dedicatedTunnels.modpackMetaByServer, [srv.id]: meta };
		void refreshServers(false).then(() => selectServer(srv.id));
	}}
/>

<ConnectTunnelModal open={showConnectModal} onClose={() => (showConnectModal = false)} />

{#if confirmDeleteServer}
	<div class="fixed inset-0 z-[9100] flex items-center justify-center bg-black/80 p-4 backdrop-blur-md">
		<div class="w-full max-w-md overflow-hidden rounded-[12px] border border-danger/40 bg-[rgb(var(--bg-elevated))] p-6 shadow-elevated">
			<div class="flex items-center gap-3">
				<div class="flex h-10 w-10 shrink-0 items-center justify-center rounded-[9px] border border-danger/40 bg-danger/15 text-danger">
					<Trash2 class="h-5 w-5" />
				</div>
				<div>
					<h3 class="text-sm font-bold text-fg">Excluir servidor "{confirmDeleteServer.name}"?</h3>
					<p class="mt-0.5 text-xs text-fg-muted">Se estiver online, ele será parado automaticamente antes da exclusão.</p>
				</div>
			</div>

			<label class="mt-4 flex cursor-pointer items-center gap-2.5 rounded-[8px] border border-border bg-[rgb(var(--bg))] p-3 text-xs text-fg">
				<input type="checkbox" bind:checked={deleteWithBackups} class="h-4 w-4 accent-danger" />
				<span>Excluir também todos os backups deste servidor</span>
			</label>

			<div class="mt-5 flex justify-end gap-2">
				<button type="button" disabled={deletingServer} onclick={() => (confirmDeleteServer = null)} class={button({ variant: 'secondary', size: 'sm' })}>
					Cancelar
				</button>
				<button type="button" disabled={deletingServer} onclick={() => void executeDeleteServer()} class={button({ variant: 'danger', size: 'sm' })}>
					{#if deletingServer}
						<Loader2 class="h-3.5 w-3.5 animate-spin" /> Excluindo...
					{:else}
						<Trash2 class="h-3.5 w-3.5" /> Confirmar Exclusão
					{/if}
				</button>
			</div>
		</div>
	</div>
{/if}
{/if}
