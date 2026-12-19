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
	import { translateUi as uiText } from '$lib/i18n/useTranslation.svelte';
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
				return uiText('dedicatedHosting.online');
			case 'starting':
				return uiText('dedicatedHosting.phaseStarting');
			case 'preparing':
			case 'downloading':
			case 'java':
				return uiText('dedicatedHosting.phasePreparing');
			case 'stopping':
				return uiText('dedicatedHosting.phaseStopping');
			case 'failed':
				return uiText('dedicatedHosting.phaseFailed');
			default:
				return uiText('dedicatedHosting.offline');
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
				ownerUsername: account.value?.username || uiText('dedicatedHosting.hostFallback'),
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
			tunnelError = errMsg(err, uiText('dedicatedHosting.errTunnelAuto'));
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
				toast(uiText('dedicatedHosting.toastStopped', { name: selectedServer.name }), 'success');
			} else {
				const st = await startLocalServer(selectedServer.id);
				statesById = { ...statesById, [selectedServer.id]: st };
				toast(uiText('dedicatedHosting.toastStarting', { name: selectedServer.name }), 'success');
			}
			await refreshServers(true);
		} catch (err) {
			toast(errMsg(err, uiText('dedicatedHosting.errStartStop')), 'error');
		} finally {
			busyAction = false;
		}
	}

	async function handleToggleLuxTunnel() {
		if (!selectedServer || activatingTunnel) return;
		if (selectedState?.phase !== 'running') {
			toast(uiText('dedicatedHosting.toastStartFirst'), 'error');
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
				toast(uiText('dedicatedHosting.toastTunnelClosed'), 'success');
			} else {
				const status = await getOrCreateLuxSharing(selectedServer.id);
				dedicatedTunnels.activeTunnelStatus = status;
				const meta = dedicatedTunnels.modpackMetaByServer[selectedServer.id];
				const registered = await registerDedicatedTunnel({
					serverId: selectedServer.id,
					name: selectedServer.name,
					ownerSocialId: account.value?.id || 'local',
					ownerUsername: account.value?.username || uiText('dedicatedHosting.hostFallback'),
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
				toast(uiText('dedicatedHosting.toastTunnelActive', { address: registered.address }), 'success');
			}
		} catch (err) {
			const msg = errMsg(err, uiText('dedicatedHosting.errTunnel'));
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
			toast(errMsg(err, uiText('dedicatedHosting.errCommand')), 'error');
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
			toast(uiText('dedicatedHosting.toastSettingsSaved'), 'success');
		} catch (err) {
			toast(errMsg(err, uiText('dedicatedHosting.errSaveSettings')), 'error');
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
			toast(errMsg(err, uiText('dedicatedHosting.errSearchPacks')), 'error');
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
				throw new Error(uiText('dedicatedHosting.errNoZip'));
			}
			currentSettings = {
				...currentSettings,
				resourcePackUrl: file.url,
				resourcePackSha1: file.sha1 || '',
				requireResourcePack: true
			};
			appliedRpTitle = pack.title;
			await handleSaveSettings();
			toast(uiText('dedicatedHosting.toastPackApplied', { title: pack.title }), 'success');
		} catch (err) {
			toast(errMsg(err, uiText('dedicatedHosting.errApplyPack')), 'error');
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
			toast(errMsg(err, uiText('dedicatedHosting.errSearchContent')), 'error');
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
			toast(uiText('dedicatedHosting.toastShader'), 'info');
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
			toast(uiText('dedicatedHosting.toastInstalled', { kind: contentSubTab === 'datapack' ? 'Datapack' : 'Mod', title: item.title }), 'success');
		} catch (err) {
			toast(errMsg(err, uiText('dedicatedHosting.errInstall')), 'error');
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
			toast(uiText('dedicatedHosting.toastRemoved', { name: item.name }), 'success');
		} catch (err) {
			toast(errMsg(err, uiText('dedicatedHosting.errRemove')), 'error');
		}
	}

	async function handleCreateBackup() {
		if (!selectedServer || creatingBackup) return;
		creatingBackup = true;
		try {
			await serverManage({ action: 'backup', id: selectedServer.id });
			await loadServerDetails(selectedServer.id);
			toast(uiText('dedicatedHosting.toastBackupCreated'), 'success');
		} catch (err) {
			toast(errMsg(err, uiText('dedicatedHosting.errBackup')), 'error');
		} finally {
			creatingBackup = false;
		}
	}

	async function handleRestoreBackup(backupId: string) {
		if (!selectedServer) return;
		try {
			await serverManage({ action: 'restore_backup', id: selectedServer.id, backup: backupId });
			toast(uiText('dedicatedHosting.toastBackupRestored'), 'success');
		} catch (err) {
			toast(errMsg(err, uiText('dedicatedHosting.errRestore')), 'error');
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
			toast(uiText('dedicatedHosting.toastDeleted', { name: target.name }), 'success');
			confirmDeleteServer = null;
			if (selectedId === target.id) selectedId = null;
			await refreshServers(false);
		} catch (err) {
			toast(errMsg(err, uiText('dedicatedHosting.errDelete')), 'error');
		} finally {
			deletingServer = false;
		}
	}

	function copyText(value: string, label: string) {
		void navigator.clipboard.writeText(value);
		toast(uiText('dedicatedHosting.toastCopied', { label }), 'success');
	}

	function formatBytes(bytes: number): string {
		if (bytes >= 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
		if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
		return `${Math.max(1, Math.round(bytes / 1024))} KB`;
	}
</script>

<svelte:head><title>{uiText('dedicatedHosting.title')} · LuxMC</title></svelte:head>

{#if !DEDICATED_SERVERS_ENABLED}
	<div class="mx-auto flex h-full min-h-0 w-full max-w-[1040px] flex-1 items-center justify-center p-4 sm:p-6">
		<div class="w-full max-w-2xl animate-slide-up rounded-2xl border border-border bg-bg-elevated p-7 shadow-elevated sm:p-9">
			<div class="flex flex-col items-center text-center">
				<div class="grid h-16 w-16 place-items-center rounded-2xl border border-brand-400/30 bg-brand-500/15 text-brand-300">
					<Server class="h-7 w-7" />
				</div>

				<span class="mt-5 inline-flex items-center gap-2 rounded-md border border-warning/35 bg-warning/10 px-3 py-1.5 text-sm font-semibold text-warning">
					<span class="h-1.5 w-1.5 rounded-full bg-warning"></span>
					{uiText('dedicatedHosting.inDevelopment')}
				</span>

				<h1 class="mt-4 text-3xl font-bold tracking-tight text-fg">{uiText('dedicatedHosting.comingTitle')}</h1>
				<p class="mx-auto mt-3 max-w-lg text-base leading-relaxed text-fg-muted">
					{uiText('dedicatedHosting.comingBody')}
				</p>

				<div class="mt-7 grid w-full grid-cols-1 gap-3 text-left sm:grid-cols-3">
					<div class="rounded-lg border border-border bg-bg-subtle p-5">
						<div class="flex items-center gap-2 text-sm font-semibold text-fg">
							<Radio class="h-5 w-5 shrink-0 text-brand-300" />
							<span>{uiText('dedicatedHosting.featTunnel')}</span>
						</div>
						<p class="mt-2 text-sm leading-relaxed text-fg-muted">{uiText('dedicatedHosting.featTunnelBody')}</p>
					</div>
					<div class="rounded-lg border border-border bg-bg-subtle p-5">
						<div class="flex items-center gap-2 text-sm font-semibold text-fg">
							<Package class="h-5 w-5 shrink-0 text-brand-300" />
							<span>{uiText('dedicatedHosting.featLoaders')}</span>
						</div>
						<p class="mt-2 text-sm leading-relaxed text-fg-muted">{uiText('dedicatedHosting.featLoadersBody')}</p>
					</div>
					<div class="rounded-lg border border-border bg-bg-subtle p-5">
						<div class="flex items-center gap-2 text-sm font-semibold text-fg">
							<Layers class="h-5 w-5 shrink-0 text-brand-300" />
							<span>{uiText('dedicatedHosting.featConsole')}</span>
						</div>
						<p class="mt-2 text-sm leading-relaxed text-fg-muted">{uiText('dedicatedHosting.featConsoleBody')}</p>
					</div>
				</div>

				<div class="mt-7 flex w-full flex-wrap items-center justify-center gap-3 border-t border-border pt-6">
					<a href="/friends?tab=p2p" class={button({ variant: 'primary', size: 'lg' })}>
						<Globe class="h-5 w-5" />
						<span>{uiText('dedicatedHosting.useLanNow')}</span>
					</a>
					<a href="/instances" class={button({ variant: 'secondary', size: 'lg' })}>
						<Layers class="h-5 w-5 text-fg-muted" />
						<span>{uiText('dedicatedHosting.viewInstances')}</span>
					</a>
				</div>
			</div>
		</div>
	</div>
{:else}
<div class="mx-auto flex h-full min-h-0 w-full max-w-[1440px] flex-1 animate-fade-in gap-4 pb-2">
	<aside class="flex w-[300px] shrink-0 flex-col overflow-hidden rounded-2xl border border-border bg-bg-elevated shadow-elevated">
		<div class="border-b border-border p-4">
			<div class="flex items-center justify-between">
				<div class="flex items-center gap-2">
					<div class="flex h-10 w-10 items-center justify-center rounded-lg border border-brand-500/30 bg-brand-500/15 text-brand-400">
						<Server class="h-4 w-4" />
					</div>
					<h1 class="text-base font-bold tracking-tight text-fg">{uiText('dedicatedHosting.servers')}</h1>
				</div>
				<span class="rounded-md border border-border bg-bg px-2.5 py-1 font-mono text-xs font-semibold text-fg-muted">
					{servers.length}
				</span>
			</div>

			<div class="mt-4 grid grid-cols-2 gap-2">
				<button type="button" onclick={() => (showCreateModal = true)} class={button({ variant: 'primary', size: 'md' })}>
					<Plus class="h-5 w-5" /> {uiText('dedicatedHosting.newServer')}
				</button>
				<button type="button" onclick={() => (showModpackBrowser = true)} class={button({ variant: 'secondary', size: 'md' })}>
					<Package class="h-5 w-5 text-brand-400" /> {uiText('dedicatedHosting.modpack')}
				</button>
			</div>
			<button
				type="button"
				onclick={() => (showConnectModal = true)}
				class="{button({ variant: 'outline', size: 'md', block: true })} mt-2"
			>
				<Globe class="h-5 w-5 text-brand-400" /> {uiText('dedicatedHosting.connectByAddress')}
			</button>
		</div>

		<div class="flex-1 space-y-2 overflow-y-auto p-3">
			{#if loadingList && servers.length === 0}
				<div class="flex items-center justify-center gap-2 py-10 text-sm text-fg-muted" role="status">
					<Loader2 class="h-5 w-5 animate-spin" /> {uiText('dedicatedHosting.loadingServers')}
				</div>
			{:else if servers.length === 0}
				<div class="rounded-lg border border-dashed border-border-strong bg-bg p-5 text-center text-sm text-fg-muted">
					{uiText('dedicatedHosting.noServers')}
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
						aria-current={active ? 'true' : undefined}
						class="w-full rounded-lg border p-3.5 text-left transition-colors duration-fast ease-out {active
							? 'border-brand-400 bg-brand-500/15'
							: 'border-border bg-bg hover:border-border-strong hover:bg-bg-subtle'}"
					>
						<div class="flex items-center gap-2.5">
							<div class="flex h-10 w-10 shrink-0 items-center justify-center rounded-lg border border-border bg-bg-subtle">
								<LoaderLogo loader={srvLoader} size={22} />
							</div>
							<div class="min-w-0 flex-1">
								<div class="flex items-center justify-between gap-2">
									<span class="truncate text-sm font-bold text-fg" title={srv.name}>{srv.name}</span>
									<span
										class="h-2 w-2 shrink-0 rounded-full {online ? 'bg-success' : 'bg-fg-subtle/50'}"
										title={phaseLabel(st?.phase)}
									></span>
								</div>
								<div class="mt-1 flex items-center justify-between text-xs text-fg-muted">
									<span>MC {srv.mcVersion}</span>
									<span class="font-mono">{online ? `${st?.playersOnline ?? 0}/${srv.maxPlayers}` : `${(srv.ramMb / 1024).toFixed(0)} GB`}</span>
								</div>
							</div>
						</div>
						{#if tun?.status === 'online'}
							<div class="mt-2.5 truncate rounded-md border border-success/30 bg-success/10 px-2.5 py-1 font-mono text-xs font-medium text-success" title={tun.address}>
								{tun.address}
							</div>
						{/if}
					</button>
				{/each}
			{/if}
		</div>
	</aside>

	<section class="flex min-w-0 flex-1 flex-col overflow-hidden rounded-2xl border border-border bg-bg-elevated shadow-elevated">
		{#if !selectedServer}
			<div class="flex flex-1 flex-col items-center justify-center p-8">
				<div class="max-w-2xl text-center">
					<span class="inline-flex items-center gap-2 rounded-md border border-brand-500/35 bg-brand-500/15 px-3 py-1.5 text-xs font-bold uppercase tracking-wider text-brand-300">
						<Radio class="h-4 w-4" /> {uiText('dedicatedHosting.badge')}
					</span>
					<h2 class="mt-5 text-3xl font-bold tracking-tight text-fg">{uiText('dedicatedHosting.emptyTitle')}</h2>
					<p class="mt-3 text-base leading-relaxed text-fg-muted">
						{uiText('dedicatedHosting.emptyBody')}
					</p>

					<div class="mt-7 grid grid-cols-1 gap-3 text-left sm:grid-cols-3">
						<button
							type="button"
							onclick={() => (showCreateModal = true)}
							class="flex flex-col gap-3 rounded-lg border border-border-strong bg-bg p-6 text-left transition-[border-color,background-color,transform] duration-fast ease-out hover:-translate-y-0.5 hover:border-brand-400 hover:bg-bg-subtle active:translate-y-0"
						>
							<div class="flex h-11 w-11 items-center justify-center rounded-lg border border-brand-500/30 bg-brand-500/15 text-brand-400">
								<Plus class="h-4 w-4" />
							</div>
							<span class="text-base font-bold text-fg">{uiText('dedicatedHosting.createServer')}</span>
							<span class="text-sm leading-relaxed text-fg-muted">{uiText('dedicatedHosting.createServerBody')}</span>
						</button>

						<button
							type="button"
							onclick={() => (showModpackBrowser = true)}
							class="flex flex-col gap-3 rounded-lg border border-border-strong bg-bg p-6 text-left transition-[border-color,background-color,transform] duration-fast ease-out hover:-translate-y-0.5 hover:border-brand-400 hover:bg-bg-subtle active:translate-y-0"
						>
							<div class="flex h-11 w-11 items-center justify-center rounded-lg border border-brand-500/30 bg-brand-500/15 text-brand-400">
								<Package class="h-4 w-4" />
							</div>
							<span class="text-base font-bold text-fg">{uiText('dedicatedHosting.modpackServer')}</span>
							<span class="text-sm leading-relaxed text-fg-muted">{uiText('dedicatedHosting.modpackServerBody')}</span>
						</button>

						<button
							type="button"
							onclick={() => (showConnectModal = true)}
							class="flex flex-col gap-3 rounded-lg border border-border-strong bg-bg p-6 text-left transition-[border-color,background-color,transform] duration-fast ease-out hover:-translate-y-0.5 hover:border-brand-400 hover:bg-bg-subtle active:translate-y-0"
						>
							<div class="flex h-11 w-11 items-center justify-center rounded-lg border border-brand-500/30 bg-brand-500/15 text-brand-400">
								<Globe class="h-4 w-4" />
							</div>
							<span class="text-base font-bold text-fg">{uiText('dedicatedHosting.connectTitle')}</span>
							<span class="text-sm leading-relaxed text-fg-muted">{uiText('dedicatedHosting.connectBody')}</span>
						</button>
					</div>
				</div>
			</div>
		{:else}
			<header class="border-b border-border bg-bg-elevated px-6 py-5">
				<div class="flex flex-wrap items-center justify-between gap-4">
					<div class="flex min-w-0 items-center gap-3.5">
						<div class="flex h-14 w-14 shrink-0 items-center justify-center rounded-lg border border-border-strong bg-bg">
							<LoaderLogo loader={selectedLoader} size={32} />
						</div>
						<div class="min-w-0">
							<div class="flex items-center gap-2.5">
								<h2 class="truncate text-xl font-bold tracking-tight text-fg" title={selectedServer.name}>{selectedServer.name}</h2>
								<span
									class="inline-flex shrink-0 items-center gap-1.5 rounded-md border px-2.5 py-1 text-xs font-bold {selectedState?.phase === 'running'
										? 'border-success/40 bg-success/15 text-success'
										: selectedState?.phase === 'failed'
											? 'border-danger/40 bg-danger/15 text-danger'
											: 'border-border bg-bg-subtle text-fg-muted'}"
								>
									<span class="h-1.5 w-1.5 rounded-full {selectedState?.phase === 'running' ? 'bg-success' : 'bg-fg-subtle'}"></span>
									{phaseLabel(selectedState?.phase)}
								</span>
							</div>
							<div class="mt-1.5 flex flex-wrap items-center gap-2 text-sm text-fg-muted">
								<LoaderBadge loader={selectedLoader} />
								{#if selectedLoaderVersion}
									<span class="font-mono text-xs text-fg-subtle">{selectedLoaderVersion}</span>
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
							class={button({ variant: 'secondary', size: 'md' })}
							title={uiText('dedicatedHosting.openFolder')}
						>
							<FolderOpen class="h-5 w-5" /> {uiText('dedicatedHosting.folder')}
						</button>

						<button
							type="button"
							onclick={() => requestDeleteServer(selectedServer)}
							class={button({ variant: 'ghostDanger', size: 'md' })}
							title={uiText('dedicatedHosting.deleteServer')}
						>
							<Trash2 class="h-5 w-5" /> {uiText('common.delete')}
						</button>

						<button
							type="button"
							onclick={() => void handleStartStop()}
							disabled={busyAction}
							class={button({ variant: isRunning ? 'danger' : 'primary', size: 'lg' })}
						>
							{#if busyAction}
								<Loader2 class="h-4 w-4 animate-spin" />
							{:else if isRunning}
								<Square class="h-4 w-4" />
							{:else}
								<Play class="h-4 w-4" />
							{/if}
							{isRunning ? uiText('dedicatedHosting.stopServer') : uiText('dedicatedHosting.startServer')}
						</button>
						<img
							src={selectedBanner}
							alt=""
							aria-hidden="true"
							class="hidden h-12 w-24 shrink-0 rounded-lg border border-border object-cover xl:block"
						/>
					</div>
				</div>
			</header>

			<nav class="flex flex-wrap items-center gap-1.5 border-b border-border bg-bg-subtle px-6 py-3">
				{#each [
					{ id: 'console', label: uiText('dedicatedHosting.tabConsole'), icon: Terminal },
					{ id: 'content', label: isModdedLoader ? uiText('dedicatedHosting.tabStoreModded', { count: serverContents.length }) : uiText('dedicatedHosting.tabStoreVanilla', { count: serverContents.length }), icon: isModdedLoader ? Boxes : Layers },
					{ id: 'players', label: uiText('dedicatedHosting.tabPlayers', { count: selectedState?.playersOnline ?? 0 }), icon: Users },
					{ id: 'settings', label: uiText('dedicatedHosting.tabSettings'), icon: Settings },
					{ id: 'backups', label: uiText('dedicatedHosting.tabBackups'), icon: HardDrive }
				] as tab (tab.id)}
					<button
						type="button"
						onclick={() => (activeTab = tab.id as WorkspaceTab)}
						aria-pressed={activeTab === tab.id}
						class="inline-flex h-11 items-center gap-2 rounded-lg px-4 text-sm font-semibold transition-colors duration-fast ease-out {activeTab === tab.id
							? 'border border-brand-500/40 bg-brand-500/15 text-brand-300'
							: 'border border-transparent text-fg-muted hover:bg-bg-elevated hover:text-fg'}"
					>
						<tab.icon class="h-5 w-5" />
						{tab.label}
					</button>
				{/each}
			</nav>

			<div class="flex min-h-0 flex-1 flex-col overflow-y-auto p-6">
				{#if activeTab === 'console'}
					<div class="grid grid-cols-2 gap-3 sm:grid-cols-4">
						<div class="rounded-lg border border-border bg-bg p-4">
							<div class="flex items-center gap-2 text-xs font-semibold uppercase tracking-wide text-fg-muted"><Activity class="h-4 w-4 text-brand-400" /> {uiText('dedicatedHosting.statStatus')}</div>
							<div class="mt-2 text-base font-bold text-fg">{phaseLabel(selectedState?.phase)}</div>
						</div>
						<div class="rounded-lg border border-border bg-bg p-4">
							<div class="flex items-center gap-2 text-xs font-semibold uppercase tracking-wide text-fg-muted"><Users class="h-4 w-4 text-brand-400" /> {uiText('dedicatedHosting.statPlayers')}</div>
							<div class="mt-2 font-mono text-base font-bold text-fg">{selectedState?.playersOnline ?? 0} / {selectedServer.maxPlayers}</div>
						</div>
						<div class="rounded-lg border border-border bg-bg p-4">
							<div class="flex items-center gap-2 text-xs font-semibold uppercase tracking-wide text-fg-muted"><Cpu class="h-4 w-4 text-brand-400" /> {uiText('dedicatedHosting.statRamCpu')}</div>
							<div class="mt-2 font-mono text-base font-bold text-fg">
								{telemetry?.processMemoryMb ? `${(telemetry.processMemoryMb / 1024).toFixed(2)} GB` : '—'}
								{telemetry?.processCpuPercent != null ? ` · ${telemetry.processCpuPercent.toFixed(1)}%` : ''}
							</div>
						</div>
						<div class="rounded-lg border border-border bg-bg p-4">
							<div class="flex items-center gap-2 text-xs font-semibold uppercase tracking-wide text-fg-muted"><ShieldCheck class="h-4 w-4 text-brand-400" /> {uiText('dedicatedHosting.statLocalPort')}</div>
							<div class="mt-2 font-mono text-base font-bold text-fg">
								{selectedState?.port ? `127.0.0.1:${selectedState.port}` : uiText('dedicatedHosting.offline')}
							</div>
						</div>
					</div>

					{#if selectedState?.phase === 'running'}
						<div class="mt-4 grid grid-cols-1 gap-3 lg:grid-cols-2">
							<div class="flex flex-wrap items-center justify-between gap-3 rounded-lg border {selectedTunnel?.status === 'online' ? 'border-success/40 bg-success/10' : 'border-border bg-bg'} px-5 py-4">
								<div class="min-w-0">
									<div class="flex items-center gap-2 text-sm font-bold {selectedTunnel?.status === 'online' ? 'text-success' : 'text-fg'}">
										<Radio class="h-4 w-4" />
										{uiText('dedicatedHosting.luxAddressTitle')}
									</div>
									<div class="mt-1.5 truncate font-mono text-sm text-fg-muted">
										{#if selectedTunnel?.status === 'online'}
											<span class="font-semibold text-fg">{selectedTunnel.address}</span>
										{:else if activatingTunnel}
											{uiText('dedicatedHosting.tunnelConnecting')}
										{:else if tunnelError}
											<span class="text-danger">{tunnelError}</span>
										{:else}
											{uiText('dedicatedHosting.tunnelReady')}
										{/if}
									</div>
									<div class="mt-1 text-xs leading-relaxed text-fg-muted">
										{uiText('dedicatedHosting.luxAddressHint')}
									</div>
								</div>
								{#if selectedTunnel?.status === 'online'}
									<button type="button" onclick={() => copyText(selectedTunnel.address, uiText('dedicatedHosting.luxAddressLabel'))} class={button({ variant: 'secondary', size: 'md' })}>
										<Copy class="h-5 w-5" /> {uiText('common.copy')}
									</button>
								{:else}
									<button type="button" disabled={activatingTunnel} onclick={() => void handleToggleLuxTunnel()} class={button({ variant: 'primary', size: 'md' })}>
										<RefreshCw class="h-5 w-5 {activatingTunnel ? 'animate-spin' : ''}" /> {uiText('dedicatedHosting.connect')}
									</button>
								{/if}
							</div>

							<div class="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-brand-500/40 bg-brand-500/10 px-5 py-4">
								<div class="min-w-0">
									<div class="flex items-center gap-2 text-sm font-bold text-brand-300">
										<Server class="h-4 w-4" />
										{uiText('dedicatedHosting.directAccessTitle')}
									</div>
									<div class="mt-1.5 truncate font-mono text-sm font-semibold text-fg">
										127.0.0.1:{selectedState?.port ?? 25565}
									</div>
									<div class="mt-1 text-xs leading-relaxed text-fg-muted">
										{uiText('dedicatedHosting.directAccessHint')}
									</div>
								</div>
								<button
									type="button"
									onclick={() => copyText(`127.0.0.1:${selectedState?.port ?? 25565}`, uiText('dedicatedHosting.localIpLabel'))}
									class={button({ variant: 'secondary', size: 'md' })}
								>
									<Copy class="h-5 w-5" /> {uiText('common.copy')}
								</button>
							</div>
						</div>
					{/if}

					{#if selectedState?.error}
						<div class="mt-4 rounded-lg border border-danger/40 bg-danger/10 p-4 text-sm text-danger" role="alert">
							{selectedState.error}
						</div>
					{/if}

					<div class="mt-4 flex min-h-[280px] flex-1 flex-col overflow-hidden rounded-lg border border-border bg-bg">
						<div bind:this={consoleBox} class="flex-1 overflow-y-auto p-5 font-mono text-sm leading-6 text-fg" aria-live="polite">
							{#if !selectedState?.console?.length}
								<div class="text-fg-muted">{uiText('dedicatedHosting.consoleEmpty')}</div>
							{:else}
								{#each selectedState.console as line (line.sequence)}
									<div class={line.stream === 'stderr' ? 'text-danger' : 'text-fg/95'}>{line.text}</div>
								{/each}
							{/if}
						</div>
						<form
							class="flex items-center gap-3 border-t border-border bg-bg-elevated px-4 py-3"
							onsubmit={(e) => {
								e.preventDefault();
								void handleSendCommand();
							}}
						>
							<input
								type="text"
								bind:value={consoleInput}
								disabled={!isRunning}
								placeholder={isRunning ? uiText('dedicatedHosting.consolePlaceholder') : uiText('dedicatedHosting.consoleDisabled')}
								class="h-11 min-w-0 flex-1 rounded-lg border border-border bg-surface-input px-4 font-mono text-sm text-fg placeholder:text-fg-subtle focus:border-brand-400 focus:outline-none disabled:opacity-50"
							/>
							<button type="submit" disabled={!isRunning || !consoleInput.trim()} class={button({ variant: 'primary', size: 'md' })}>
								<Send class="h-5 w-5" /> {uiText('dedicatedHosting.send')}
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
										aria-pressed={contentSubTab === 'mod'}
									class="inline-flex h-11 items-center rounded-lg border px-4 text-sm font-semibold transition-colors duration-fast ease-out {contentSubTab === 'mod'
											? 'border-brand-500/40 bg-brand-500/15 text-brand-300'
											: 'border-border bg-bg text-fg-muted hover:text-fg'}"
									>
										{uiText('dedicatedHosting.modsFor', { loader: selectedLoader })}
									</button>
								{/if}
								<button
									type="button"
									onclick={() => selectContentSubTab('datapack')}
									aria-pressed={contentSubTab === 'datapack'}
									class="inline-flex h-11 items-center rounded-lg border px-4 text-sm font-semibold transition-colors duration-fast ease-out {contentSubTab === 'datapack'
										? 'border-brand-500/40 bg-brand-500/15 text-brand-300'
										: 'border-border bg-bg text-fg-muted hover:text-fg'}"
								>
									{uiText('dedicatedHosting.datapacks')}
								</button>
								<button
									type="button"
									onclick={() => selectContentSubTab('resourcepack')}
									aria-pressed={contentSubTab === 'resourcepack'}
									class="inline-flex h-11 items-center rounded-lg border px-4 text-sm font-semibold transition-colors duration-fast ease-out {contentSubTab === 'resourcepack'
										? 'border-brand-500/40 bg-brand-500/15 text-brand-300'
										: 'border-border bg-bg text-fg-muted hover:text-fg'}"
								>
									{uiText('dedicatedHosting.resourcePacks')}
								</button>
								{#if isModdedLoader}
									<button
										type="button"
										onclick={() => selectContentSubTab('shader')}
										aria-pressed={contentSubTab === 'shader'}
									class="inline-flex h-11 items-center rounded-lg border px-4 text-sm font-semibold transition-colors duration-fast ease-out {contentSubTab === 'shader'
											? 'border-brand-500/40 bg-brand-500/15 text-brand-300'
											: 'border-border bg-bg text-fg-muted hover:text-fg'}"
									>
										{uiText('dedicatedHosting.shaders')}
									</button>
								{/if}
							</div>

							{#if isModdedLoader}
								<button type="button" onclick={() => (showModpackBrowser = true)} class={button({ variant: 'brandOutline', size: 'md' })}>
									<Package class="h-5 w-5" /> {uiText('dedicatedHosting.modpackCatalog')}
								</button>
							{/if}
						</div>

						<form
							class="flex flex-wrap items-center gap-2 rounded-lg border border-border bg-bg p-2"
							onsubmit={(e) => {
								e.preventDefault();
								void handleSearchContent(true);
							}}
						>
							<Search class="ml-1.5 h-4 w-4 text-fg-muted" />
							<input
								type="search"
								bind:value={contentQuery}
								placeholder={uiText('dedicatedHosting.searchContent', { kind: uiText(contentSubTab === 'datapack' ? 'dedicatedHosting.kindDatapacks' : contentSubTab === 'resourcepack' ? 'dedicatedHosting.kindResourcePacks' : contentSubTab === 'shader' ? 'dedicatedHosting.kindShaders' : 'dedicatedHosting.kindMods'), version: selectedServer.mcVersion })}
								class="h-11 min-w-[200px] flex-1 rounded-lg bg-surface-input px-4 text-sm text-fg placeholder:text-fg-subtle focus:outline-none"
							/>
							<select
								bind:value={contentSort}
								onchange={() => void handleSearchContent(true)}
								class="h-11 rounded-lg border border-border bg-surface-input px-3 text-sm font-semibold text-fg"
							>
								<option value="downloads">{uiText('dedicatedHosting.sortDownloads')}</option>
								<option value="relevance">{uiText('dedicatedHosting.sortRelevance')}</option>
								<option value="updated">{uiText('dedicatedHosting.sortUpdated')}</option>
							</select>
							<button type="submit" disabled={searchingContent} class={button({ variant: 'primary', size: 'md' })}>
								{searchingContent ? uiText('dedicatedHosting.searching') : uiText('common.search')}
							</button>
						</form>

						{#if installedForSubTab.length > 0}
							<div class="rounded-lg border border-border bg-bg p-5">
								<div class="text-sm font-bold text-fg">{uiText('dedicatedHosting.installedHere', { count: installedForSubTab.length })}</div>
								<div class="mt-2.5 grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-3">
									{#each installedForSubTab as item (item.name)}
										<div class="flex items-center justify-between gap-3 rounded-lg border border-border bg-bg-elevated px-4 py-3">
											<div class="min-w-0">
												<div class="truncate text-sm font-semibold text-fg" title={item.name}>{item.name}</div>
												<div class="text-xs text-fg-muted">{formatBytes(item.bytes)}</div>
											</div>
											<button type="button" onclick={() => void handleRemoveContent(item)} class={button({ variant: 'ghostDanger', size: 'icon' })} title={uiText('dedicatedHosting.remove')} aria-label={uiText('dedicatedHosting.remove')}>
												<Trash2 class="h-4 w-4" />
											</button>
										</div>
									{/each}
								</div>
							</div>
						{/if}

						{#if contentResults.length > 0}
							<div class="grid grid-cols-1 gap-3 md:grid-cols-2 lg:grid-cols-3">
								{#each contentResults as item (`${item.source}:${item.sourceId}`)}
									<div class="flex items-center gap-3 rounded-lg border border-border bg-bg p-4 transition-colors duration-fast ease-out hover:border-border-strong">
										{#if item.iconUrl}
											<img src={item.iconUrl} alt="" class="h-12 w-12 shrink-0 rounded-lg border border-border object-cover" />
										{:else}
											<div class="flex h-12 w-12 shrink-0 items-center justify-center rounded-lg border border-border bg-bg-subtle text-fg-muted">
												<Boxes class="h-4 w-4" />
											</div>
										{/if}
										<div class="min-w-0 flex-1">
											<div class="truncate text-sm font-bold text-fg" title={item.title}>{item.title}</div>
											<div class="truncate text-xs text-fg-muted">{item.author}</div>
										</div>
										<button
											type="button"
											disabled={installingContentId === item.sourceId || applyingRpId === item.sourceId}
											onclick={() => void handleInstallContentItem(item)}
											class={button({ variant: 'primary', size: 'md' })}
										>
											{#if installingContentId === item.sourceId || applyingRpId === item.sourceId}
												<Loader2 class="h-4 w-4 animate-spin" />
											{:else}
												<Download class="h-4 w-4" />
											{/if}
											{contentSubTab === 'resourcepack' ? uiText('dedicatedHosting.use') : uiText('dedicatedHosting.install')}
										</button>
									</div>
								{/each}
							</div>

							{#if contentHasMore}
								<div class="flex justify-center pt-2">
									<button type="button" disabled={searchingContent} onclick={() => void handleSearchContent(false)} class={button({ variant: 'secondary', size: 'md' })}>
										{#if searchingContent}<Loader2 class="h-4 w-4 animate-spin" />{/if}
										{uiText('dedicatedHosting.loadMore')}
									</button>
								</div>
							{/if}
						{:else if !searchingContent}
							<div class="rounded-lg border border-dashed border-border-strong bg-bg p-10 text-center text-sm leading-relaxed text-fg-muted">
								{uiText('dedicatedHosting.noneForVersion', { version: selectedServer.mcVersion })}
							</div>
						{/if}
					</div>
				{:else if activeTab === 'players'}
					<div class="space-y-3">
						<h3 class="text-base font-bold text-fg">{uiText('dedicatedHosting.playersTitle', { count: selectedState?.players?.length ?? 0 })}</h3>
						{#if !selectedState?.players?.length}
							<div class="rounded-lg border border-dashed border-border-strong bg-bg p-10 text-center text-sm leading-relaxed text-fg-muted">
								{uiText('dedicatedHosting.noPlayers')}
							</div>
						{:else}
							{#each selectedState.players as player (player.uuid || player.name)}
								<div class="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-border bg-bg px-5 py-4">
									<div class="flex items-center gap-2.5">
										<span class="h-2 w-2 rounded-full {player.online ? 'bg-success' : 'bg-fg-subtle/50'}"></span>
										<div>
											<div class="text-sm font-semibold text-fg">{player.name}</div>
											<div class="text-xs text-fg-muted">{player.online ? uiText('dedicatedHosting.onlineNow') : uiText('dedicatedHosting.visits', { count: player.visits })}</div>
										</div>
									</div>
									<div class="flex items-center gap-1.5">
										<button
											type="button"
											onclick={() => void moderateServer(selectedServer.id, 'op', player.name, '', player.uuid).then(() => toast(uiText('dedicatedHosting.toastOp', { name: player.name }), 'success'))}
											class={button({ variant: 'secondary', size: 'md' })}
										>
											OP
										</button>
										<button
											type="button"
											onclick={() => void moderateServer(selectedServer.id, 'kick', player.name, uiText('dedicatedHosting.kickReason'), player.uuid).then(() => toast(uiText('dedicatedHosting.toastKicked', { name: player.name }), 'success'))}
											class={button({ variant: 'secondary', size: 'md' })}
										>
											Kick
										</button>
										<button
											type="button"
											onclick={() => void moderateServer(selectedServer.id, 'ban', player.name, uiText('dedicatedHosting.banReason'), player.uuid).then(() => toast(uiText('dedicatedHosting.toastBanned', { name: player.name }), 'success'))}
											class={button({ variant: 'danger', size: 'md' })}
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
						<div class="flex items-center gap-2 text-sm text-fg-muted" role="status">
							<Loader2 class="h-5 w-5 animate-spin" /> {uiText('dedicatedHosting.loadingSettings')}
						</div>
					{:else}
						<div class="flex flex-wrap items-center justify-between gap-3 border-b border-border pb-4">
							<div class="flex flex-wrap items-center gap-1.5">
								{#each [
									{ id: 'general', label: uiText('dedicatedHosting.secGeneral'), icon: Sliders },
									{ id: 'resourcepack', label: uiText('dedicatedHosting.secResourcePack'), icon: Image },
									{ id: 'rules', label: uiText('dedicatedHosting.secRules'), icon: Sparkles },
									{ id: 'performance', label: uiText('dedicatedHosting.secPerformance'), icon: Shield }
								] as sec (sec.id)}
									<button
										type="button"
										onclick={() => (settingsSection = sec.id as SettingsSection)}
										aria-pressed={settingsSection === sec.id}
									class="inline-flex h-11 items-center gap-2 rounded-lg border px-4 text-sm font-semibold transition-colors duration-fast ease-out {settingsSection === sec.id
											? 'border-brand-500/40 bg-brand-500/15 text-brand-300'
											: 'border-border bg-bg text-fg-muted hover:border-border-strong hover:text-fg'}"
									>
										<sec.icon class="h-5 w-5" />
										{sec.label}
									</button>
								{/each}
							</div>

							<button
								type="button"
								disabled={savingSettings}
								onclick={() => void handleSaveSettings()}
								class={button({ variant: 'primary', size: 'md' })}
							>
								{#if savingSettings}
									<Loader2 class="h-5 w-5 animate-spin" /> {uiText('dedicatedHosting.saving')}
								{:else}
									<Check class="h-5 w-5" /> {uiText('dedicatedHosting.saveSettings')}
								{/if}
							</button>
						</div>

						<div class="mt-5 max-w-4xl space-y-5">
							{#if settingsSection === 'general'}
								<div class="grid grid-cols-1 gap-4 rounded-lg border border-border bg-bg p-5 sm:grid-cols-2">
									<label class="block space-y-1.5">
										<span class="text-sm font-semibold text-fg">{uiText('dedicatedHosting.serverName')}</span>
										<input type="text" bind:value={editName} class="h-[42px] w-full rounded-lg border border-border-strong bg-surface-input px-4 text-sm text-fg placeholder:text-fg-subtle focus:border-brand-400 focus:outline-none" />
									</label>
									<label class="block space-y-1.5">
										<span class="text-sm font-semibold text-fg">{uiText('dedicatedHosting.motd')}</span>
										<input type="text" bind:value={currentSettings.motd} class="h-[42px] w-full rounded-lg border border-border-strong bg-surface-input px-4 text-sm text-fg placeholder:text-fg-subtle focus:border-brand-400 focus:outline-none" />
									</label>
									<label class="block space-y-1.5">
										<span class="text-sm font-semibold text-fg">{uiText('dedicatedHosting.gamemode')}</span>
										<select bind:value={currentSettings.gamemode} class="h-[42px] w-full rounded-lg border border-border-strong bg-surface-input px-4 text-sm text-fg placeholder:text-fg-subtle focus:border-brand-400 focus:outline-none">
											<option value="survival">{uiText('dedicatedHosting.gmSurvival')}</option>
											<option value="creative">{uiText('dedicatedHosting.gmCreative')}</option>
											<option value="adventure">{uiText('dedicatedHosting.gmAdventure')}</option>
											<option value="spectator">{uiText('dedicatedHosting.gmSpectator')}</option>
										</select>
									</label>
									<label class="block space-y-1.5">
										<span class="text-sm font-semibold text-fg">{uiText('dedicatedHosting.difficulty')}</span>
										<select bind:value={currentSettings.difficulty} class="h-[42px] w-full rounded-lg border border-border-strong bg-surface-input px-4 text-sm text-fg placeholder:text-fg-subtle focus:border-brand-400 focus:outline-none">
											<option value="peaceful">{uiText('dedicatedHosting.diffPeaceful')}</option>
											<option value="easy">{uiText('dedicatedHosting.diffEasy')}</option>
											<option value="normal">{uiText('dedicatedHosting.diffNormal')}</option>
											<option value="hard">{uiText('dedicatedHosting.diffHard')}</option>
										</select>
									</label>
									<label class="block space-y-1.5">
										<span class="text-sm font-semibold text-fg">{uiText('dedicatedHosting.worldSeed')}</span>
										<input type="text" bind:value={currentSettings.seed} placeholder={uiText('dedicatedHosting.seedPlaceholder')} class="h-[42px] w-full rounded-lg border border-border-strong bg-surface-input px-4 text-sm text-fg placeholder:text-fg-subtle focus:border-brand-400 focus:outline-none" />
									</label>
									<div class="space-y-1.5">
										<div class="flex items-center justify-between">
											<span class="text-sm font-semibold text-fg">{uiText('dedicatedHosting.maxPlayers')}</span>
											<button
												type="button"
												onclick={() => (editMaxPlayers = 1000)}
												class="text-xs font-semibold text-brand-400 hover:underline"
											>
												{uiText('dedicatedHosting.maxPlayers1000')}
											</button>
										</div>
										<input type="number" min="1" max="1000" bind:value={editMaxPlayers} class="h-[42px] w-full rounded-lg border border-border-strong bg-surface-input px-4 text-sm text-fg placeholder:text-fg-subtle focus:border-brand-400 focus:outline-none" />
									</div>
								</div>

								<div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
									{#each [
										{ key: 'forceGamemode', label: uiText('dedicatedHosting.forceGamemode'), desc: uiText('dedicatedHosting.forceGamemodeDesc') },
										{ key: 'hardcore', label: uiText('dedicatedHosting.hardcore'), desc: uiText('dedicatedHosting.hardcoreDesc') },
										{ key: 'generateStructures', label: uiText('dedicatedHosting.structures'), desc: uiText('dedicatedHosting.structuresDesc') }
									] as item (item.key)}
										{@const checked = Boolean((currentSettings as unknown as Record<string, unknown>)[item.key])}
										<button
											type="button"
											onclick={() => ((currentSettings as unknown as Record<string, unknown>)[item.key] = !checked)}
											role="switch"
										aria-checked={checked}
										class="flex min-h-[64px] items-center justify-between gap-3 rounded-lg border p-4 text-left transition-colors duration-fast ease-out {checked
												? 'border-brand-500/40 bg-brand-500/10'
												: 'border-border bg-bg hover:border-border-strong'}"
										>
											<div>
												<div class="text-sm font-semibold text-fg">{item.label}</div>
												<div class="mt-1 text-xs leading-relaxed text-fg-muted">{item.desc}</div>
											</div>
											<span aria-hidden="true" class="relative inline-flex h-6 w-11 shrink-0 items-center rounded-full transition-colors duration-fast ease-out {checked ? 'bg-brand-500' : 'bg-border-strong'}">
											<span class="inline-block h-5 w-5 transform rounded-full bg-fg transition-transform duration-fast ease-out {checked ? 'translate-x-[22px]' : 'translate-x-[2px]'}"></span>
											</span>
										</button>
									{/each}
								</div>
							{:else if settingsSection === 'resourcepack'}
								<div class="rounded-lg border border-border bg-bg p-5">
									<div class="flex flex-wrap items-center justify-between gap-2">
										<div>
											<h3 class="text-base font-bold text-fg">{uiText('dedicatedHosting.activePack')}</h3>
											<p class="mt-1 text-sm leading-relaxed text-fg-muted">{uiText('dedicatedHosting.activePackBody')}</p>
										</div>
										{#if currentSettings.resourcePackUrl}
											<button
												type="button"
												onclick={() => {
													if (!currentSettings) return;
													currentSettings = { ...currentSettings, resourcePackUrl: '', resourcePackSha1: '', requireResourcePack: false };
													appliedRpTitle = '';
												}}
												class={button({ variant: 'ghostDanger', size: 'md' })}
											>
												<Trash2 class="h-5 w-5" /> {uiText('dedicatedHosting.removePack')}
											</button>
										{/if}
									</div>

									{#if appliedRpTitle}
										<div class="mt-4 rounded-lg border border-success/35 bg-success/10 px-4 py-3 text-sm font-medium text-success" role="status">
											{uiText('dedicatedHosting.selectedPack', { title: appliedRpTitle })}
										</div>
									{/if}

									<div class="mt-4 grid grid-cols-1 gap-3 sm:grid-cols-2">
										<label class="block space-y-1 sm:col-span-2">
											<span class="text-sm font-semibold text-fg">{uiText('dedicatedHosting.packUrl')}</span>
											<input
												type="url"
												bind:value={currentSettings.resourcePackUrl}
												placeholder="https://cdn.modrinth.com/data/.../pack.zip"
												class="h-[42px] w-full rounded-lg border border-border-strong bg-surface-input px-4 text-sm text-fg placeholder:text-fg-subtle focus:border-brand-400 focus:outline-none"
											/>
										</label>
										<label class="block space-y-1">
											<span class="text-sm font-semibold text-fg">{uiText('dedicatedHosting.packSha1')}</span>
											<input
												type="text"
												bind:value={currentSettings.resourcePackSha1}
												placeholder={uiText('dedicatedHosting.optional')}
												class="h-[42px] w-full rounded-lg border border-border-strong bg-surface-input px-4 font-mono text-sm text-fg placeholder:text-fg-subtle focus:border-brand-400 focus:outline-none"
											/>
										</label>
										<button
											type="button"
											onclick={() => {
												if (!currentSettings) return;
												currentSettings.requireResourcePack = !currentSettings.requireResourcePack;
											}}
											role="switch"
										aria-checked={currentSettings.requireResourcePack}
										class="flex h-[42px] items-center justify-between gap-3 self-end rounded-lg border px-4 text-left transition-colors duration-fast ease-out {currentSettings.requireResourcePack
												? 'border-brand-500/45 bg-brand-500/15'
												: 'border-border-strong bg-bg-elevated'}"
										>
											<span class="text-sm font-semibold text-fg">{uiText('dedicatedHosting.requirePack')}</span>
											<span aria-hidden="true" class="relative inline-flex h-6 w-11 shrink-0 items-center rounded-full transition-colors duration-fast ease-out {currentSettings.requireResourcePack ? 'bg-brand-500' : 'bg-border-strong'}">
											<span class="inline-block h-5 w-5 transform rounded-full bg-fg transition-transform duration-fast ease-out {currentSettings.requireResourcePack ? 'translate-x-[22px]' : 'translate-x-[2px]'}"></span>
											</span>
										</button>
									</div>
								</div>

								<div class="rounded-lg border border-border bg-bg p-5">
									<div class="flex flex-wrap items-center justify-between gap-2">
										<div>
											<h3 class="text-base font-bold text-fg">{uiText('dedicatedHosting.packStore')}</h3>
											<p class="mt-1 text-sm leading-relaxed text-fg-muted">{uiText('dedicatedHosting.packStoreBody', { version: selectedServer.mcVersion })}</p>
										</div>
									</div>

									<form
										class="flex flex-wrap items-center gap-2 rounded-lg border border-border bg-bg p-2"
										onsubmit={(e) => {
											e.preventDefault();
											void handleSearchResourcePacks(true);
										}}
									>
										<Search class="ml-1.5 h-4 w-4 text-fg-muted" />
										<input
											type="search"
											bind:value={rpQuery}
											placeholder={uiText('dedicatedHosting.searchPackPlaceholder')}
											class="h-11 min-w-[200px] flex-1 rounded-lg bg-surface-input px-4 text-sm text-fg placeholder:text-fg-subtle focus:outline-none"
										/>
										<select
											bind:value={rpSort}
											onchange={() => void handleSearchResourcePacks(true)}
											class="h-11 rounded-lg border border-border bg-surface-input px-3 text-sm font-semibold text-fg"
										>
											<option value="downloads">{uiText('dedicatedHosting.sortDownloads')}</option>
											<option value="relevance">{uiText('dedicatedHosting.sortRelevance')}</option>
											<option value="updated">{uiText('dedicatedHosting.sortUpdated')}</option>
										</select>
										<button type="submit" disabled={searchingRp} class={button({ variant: 'primary', size: 'md' })}>
											{searchingRp ? uiText('dedicatedHosting.searching') : uiText('common.search')}
										</button>
									</form>

									{#if searchingRp && rpResults.length === 0}
										<div class="flex items-center justify-center gap-2 py-10 text-sm text-fg-muted" role="status">
											<Loader2 class="h-5 w-5 animate-spin" /> {uiText('dedicatedHosting.loadingPacks')}
										</div>
									{:else if rpResults.length === 0}
										<div class="mt-4 rounded-lg border border-dashed border-border-strong bg-bg p-10 text-center text-sm text-fg-muted">
											{uiText('dedicatedHosting.noPacks', { version: selectedServer.mcVersion })}
										</div>
									{:else}
										<div class="mt-4 max-h-[420px] overflow-y-auto pr-1">
											<div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
												{#each rpResults as pack (pack.sourceId)}
													<div class="flex items-center gap-3 rounded-lg border border-border bg-bg-elevated p-4 transition-colors duration-fast ease-out hover:border-border-strong">
														{#if pack.iconUrl}
															<img src={pack.iconUrl} alt="" class="h-12 w-12 shrink-0 rounded-lg border border-border object-cover" />
														{:else}
															<div class="flex h-12 w-12 shrink-0 items-center justify-center rounded-lg border border-border bg-bg-subtle text-fg-muted">
																<Image class="h-5 w-5" />
															</div>
														{/if}
														<div class="min-w-0 flex-1">
															<div class="truncate text-sm font-bold text-fg" title={pack.title}>{pack.title}</div>
															<div class="truncate text-xs text-fg-muted">{pack.author}</div>
														</div>
														<button
															type="button"
															disabled={applyingRpId === pack.sourceId}
															onclick={() => void handleApplyResourcePack(pack)}
															class={button({ variant: 'primary', size: 'md' })}
														>
															{#if applyingRpId === pack.sourceId}
																<Loader2 class="h-4 w-4 animate-spin" />
															{:else}
																<Check class="h-4 w-4" />
															{/if}
															{uiText('dedicatedHosting.use')}
														</button>
													</div>
												{/each}
											</div>
											{#if rpHasMore}
												<div class="mt-4 flex justify-center">
													<button type="button" disabled={searchingRp} onclick={() => void handleSearchResourcePacks(false)} class={button({ variant: 'secondary', size: 'md' })}>
														{#if searchingRp}<Loader2 class="h-4 w-4 animate-spin" />{/if}
														{uiText('dedicatedHosting.loadMorePacks')}
													</button>
												</div>
											{/if}
										</div>
									{/if}
								</div>
							{:else if settingsSection === 'rules'}
								<div class="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
									{#each [
										{ key: 'pvp', label: uiText('dedicatedHosting.rulePvp'), desc: uiText('dedicatedHosting.rulePvpDesc') },
										{ key: 'keepInventory', label: uiText('dedicatedHosting.ruleKeepInventory'), desc: uiText('dedicatedHosting.ruleKeepInventoryDesc') },
										{ key: 'daylightCycle', label: uiText('dedicatedHosting.ruleDaylight'), desc: uiText('dedicatedHosting.ruleDaylightDesc') },
										{ key: 'naturalRegeneration', label: uiText('dedicatedHosting.ruleRegen'), desc: uiText('dedicatedHosting.ruleRegenDesc') },
										{ key: 'mobSpawning', label: uiText('dedicatedHosting.ruleMobs'), desc: uiText('dedicatedHosting.ruleMobsDesc') },
										{ key: 'monsterSpawning', label: uiText('dedicatedHosting.ruleMonsters'), desc: uiText('dedicatedHosting.ruleMonstersDesc') },
										{ key: 'allowFlight', label: uiText('dedicatedHosting.ruleFlight'), desc: uiText('dedicatedHosting.ruleFlightDesc') },
										{ key: 'commandBlocks', label: uiText('dedicatedHosting.ruleCommandBlocks'), desc: uiText('dedicatedHosting.ruleCommandBlocksDesc') }
									] as item (item.key)}
										{@const checked = Boolean((currentSettings as unknown as Record<string, unknown>)[item.key])}
										<button
											type="button"
											onclick={() => ((currentSettings as unknown as Record<string, unknown>)[item.key] = !checked)}
											role="switch"
										aria-checked={checked}
										class="flex min-h-[64px] items-center justify-between gap-3 rounded-lg border p-4 text-left transition-colors duration-fast ease-out {checked
												? 'border-brand-500/40 bg-brand-500/10'
												: 'border-border bg-bg hover:border-border-strong'}"
										>
											<div class="min-w-0">
												<div class="text-sm font-semibold text-fg">{item.label}</div>
												<div class="mt-1 text-xs leading-relaxed text-fg-muted">{item.desc}</div>
											</div>
											<span aria-hidden="true" class="relative inline-flex h-6 w-11 shrink-0 items-center rounded-full transition-colors duration-fast ease-out {checked ? 'bg-brand-500' : 'bg-border-strong'}">
											<span class="inline-block h-5 w-5 transform rounded-full bg-fg transition-transform duration-fast ease-out {checked ? 'translate-x-[22px]' : 'translate-x-[2px]'}"></span>
											</span>
										</button>
									{/each}
								</div>

								<div class="grid grid-cols-1 gap-4 rounded-lg border border-border bg-bg p-5 sm:grid-cols-3">
									<label class="block space-y-1.5">
										<span class="text-sm font-semibold text-fg">{uiText('dedicatedHosting.spawnProtection')}</span>
										<input type="number" min="0" max="64" bind:value={currentSettings.spawnProtection} class="h-[42px] w-full rounded-lg border border-border-strong bg-surface-input px-4 text-sm text-fg placeholder:text-fg-subtle focus:border-brand-400 focus:outline-none" />
									</label>
									<label class="block space-y-1.5">
										<span class="text-sm font-semibold text-fg">{uiText('dedicatedHosting.opLevel')}</span>
										<input type="number" min="1" max="4" bind:value={currentSettings.opPermissionLevel} class="h-[42px] w-full rounded-lg border border-border-strong bg-surface-input px-4 text-sm text-fg placeholder:text-fg-subtle focus:border-brand-400 focus:outline-none" />
									</label>
									<label class="block space-y-1.5">
										<span class="text-sm font-semibold text-fg">{uiText('dedicatedHosting.afkKick')}</span>
										<input type="number" min="0" max="1440" bind:value={currentSettings.idleTimeout} class="h-[42px] w-full rounded-lg border border-border-strong bg-surface-input px-4 text-sm text-fg placeholder:text-fg-subtle focus:border-brand-400 focus:outline-none" />
									</label>
								</div>
							{:else if settingsSection === 'performance'}
								<div class="grid grid-cols-1 gap-4 rounded-lg border border-border bg-bg p-5 sm:grid-cols-3">
									<label class="block space-y-1.5">
										<div class="flex items-center justify-between text-xs">
											<span class="font-semibold text-fg">{uiText('dedicatedHosting.ramAllocated')}</span>
											<span class="font-mono font-semibold text-brand-400">{(editRamMb / 1024).toFixed(1)} GB</span>
										</div>
										<input type="range" min="1024" max="16384" step="512" bind:value={editRamMb} class="w-full accent-brand-500" />
									</label>
									<label class="block space-y-1.5">
										<span class="text-sm font-semibold text-fg">{uiText('dedicatedHosting.viewDistance')}</span>
										<input type="number" min="2" max="32" bind:value={currentSettings.viewDistance} class="h-[42px] w-full rounded-lg border border-border-strong bg-surface-input px-4 text-sm text-fg placeholder:text-fg-subtle focus:border-brand-400 focus:outline-none" />
									</label>
									<label class="block space-y-1.5">
										<span class="text-sm font-semibold text-fg">{uiText('dedicatedHosting.simulationDistance')}</span>
										<input type="number" min="2" max="32" bind:value={currentSettings.simulationDistance} class="h-[42px] w-full rounded-lg border border-border-strong bg-surface-input px-4 text-sm text-fg placeholder:text-fg-subtle focus:border-brand-400 focus:outline-none" />
									</label>
									<label class="block space-y-1.5">
										<span class="text-sm font-semibold text-fg">{uiText('dedicatedHosting.serverPort')}</span>
										<input type="number" min="1024" max="65535" bind:value={currentSettings.port} class="h-[42px] w-full rounded-lg border border-border-strong bg-surface-input px-4 font-mono text-sm text-fg placeholder:text-fg-subtle focus:border-brand-400 focus:outline-none" />
									</label>
									<label class="block space-y-1.5">
										<span class="text-sm font-semibold text-fg">{uiText('dedicatedHosting.autosave')}</span>
										<input type="number" min="0" max="120" bind:value={currentSettings.autosaveMinutes} class="h-[42px] w-full rounded-lg border border-border-strong bg-surface-input px-4 text-sm text-fg placeholder:text-fg-subtle focus:border-brand-400 focus:outline-none" />
									</label>
									<label class="block space-y-1.5">
										<span class="text-sm font-semibold text-fg">{uiText('dedicatedHosting.entityRange')}</span>
										<input type="number" min="10" max="1000" bind:value={currentSettings.entityBroadcastRangePercentage} class="h-[42px] w-full rounded-lg border border-border-strong bg-surface-input px-4 text-sm text-fg placeholder:text-fg-subtle focus:border-brand-400 focus:outline-none" />
									</label>
								</div>

								<div class="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
									{#each [
										{ key: 'onlineMode', label: uiText('dedicatedHosting.onlineMode'), desc: uiText('dedicatedHosting.onlineModeDesc') },
										{ key: 'whitelist', label: uiText('dedicatedHosting.whitelist'), desc: uiText('dedicatedHosting.whitelistDesc') },
										{ key: 'hideOnlinePlayers', label: uiText('dedicatedHosting.hideOnline'), desc: uiText('dedicatedHosting.hideOnlineDesc') },
										{ key: 'economyMode', label: uiText('dedicatedHosting.economyMode'), desc: uiText('dedicatedHosting.economyModeDesc') }
									] as item (item.key)}
										{@const checked = Boolean((currentSettings as unknown as Record<string, unknown>)[item.key])}
										<button
											type="button"
											onclick={() => ((currentSettings as unknown as Record<string, unknown>)[item.key] = !checked)}
											role="switch"
										aria-checked={checked}
										class="flex min-h-[64px] items-center justify-between gap-3 rounded-lg border p-4 text-left transition-colors duration-fast ease-out {checked
												? 'border-brand-500/40 bg-brand-500/10'
												: 'border-border bg-bg hover:border-border-strong'}"
										>
											<div class="min-w-0">
												<div class="text-sm font-semibold text-fg">{item.label}</div>
												<div class="mt-1 text-xs leading-relaxed text-fg-muted">{item.desc}</div>
											</div>
											<span aria-hidden="true" class="relative inline-flex h-6 w-11 shrink-0 items-center rounded-full transition-colors duration-fast ease-out {checked ? 'bg-brand-500' : 'bg-border-strong'}">
											<span class="inline-block h-5 w-5 transform rounded-full bg-fg transition-transform duration-fast ease-out {checked ? 'translate-x-[22px]' : 'translate-x-[2px]'}"></span>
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
								<h3 class="text-base font-bold text-fg">{uiText('dedicatedHosting.backupsTitle')}</h3>
								<p class="mt-1 text-sm leading-relaxed text-fg-muted">{uiText('dedicatedHosting.backupsBody')}</p>
							</div>
							<button type="button" disabled={creatingBackup} onclick={() => void handleCreateBackup()} class={button({ variant: 'primary', size: 'md' })}>
								{#if creatingBackup}
									<Loader2 class="h-4 w-4 animate-spin" />
								{:else}
									<RefreshCw class="h-4 w-4" />
								{/if}
								{uiText('dedicatedHosting.createBackup')}
							</button>
						</div>

						<div class="space-y-2">
							{#if backups.length === 0}
								<div class="rounded-lg border border-dashed border-border-strong bg-bg p-10 text-center text-sm leading-relaxed text-fg-muted">
									{uiText('dedicatedHosting.noBackups')}
								</div>
							{:else}
								{#each backups as b (b.id)}
									<div class="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-border bg-bg px-5 py-4">
										<div>
											<div class="text-sm font-semibold text-fg">{b.id}</div>
											<div class="text-xs text-fg-muted">{uiText('dedicatedHosting.backupMeta', { size: formatBytes(b.bytes), files: b.files })}</div>
										</div>
										<button type="button" onclick={() => void handleRestoreBackup(b.id)} class={button({ variant: 'secondary', size: 'md' })}>
											{uiText('dedicatedHosting.restore')}
										</button>
									</div>
								{/each}
							{/if}
						</div>

						<div class="rounded-lg border border-danger/35 bg-danger/10 p-5">
							<h4 class="text-base font-bold text-danger">{uiText('dedicatedHosting.dangerZone')}</h4>
							<p class="mt-1 text-sm leading-relaxed text-fg-muted">{uiText('dedicatedHosting.dangerBody')}</p>
							<button type="button" onclick={() => requestDeleteServer(selectedServer)} class="{button({ variant: 'danger', size: 'md' })} mt-3">
								<Trash2 class="h-5 w-5" /> {uiText('dedicatedHosting.deleteThisServer')}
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
	<div class="fixed inset-0 z-[9100] flex animate-fade-in items-center justify-center bg-bg-overlay/85 p-4" role="presentation" onclick={(e) => { if (e.target === e.currentTarget && !deletingServer) confirmDeleteServer = null; }} onkeydown={(e) => { if (e.key === 'Escape' && !deletingServer) confirmDeleteServer = null; }}>
		<div class="max-h-[92vh] w-full max-w-md animate-slide-up overflow-y-auto rounded-2xl border border-danger/40 bg-bg-elevated p-6 shadow-elevated" role="dialog" aria-modal="true">
			<div class="flex items-center gap-3">
				<div class="flex h-11 w-11 shrink-0 items-center justify-center rounded-lg border border-danger/40 bg-danger/15 text-danger">
					<Trash2 class="h-5 w-5" />
				</div>
				<div>
					<h3 class="text-base font-bold text-fg">{uiText('dedicatedHosting.deleteTitle', { name: confirmDeleteServer.name })}</h3>
					<p class="mt-1 text-sm leading-relaxed text-fg-muted">{uiText('dedicatedHosting.deleteBody')}</p>
				</div>
			</div>

			<label class="mt-5 flex min-h-[52px] cursor-pointer items-center gap-3 rounded-lg border border-border bg-bg p-4 text-sm text-fg">
				<input type="checkbox" bind:checked={deleteWithBackups} class="h-5 w-5 shrink-0 accent-danger" />
				<span>{uiText('dedicatedHosting.deleteBackupsToo')}</span>
			</label>

			<div class="mt-6 flex flex-wrap justify-end gap-3">
				<button type="button" disabled={deletingServer} onclick={() => (confirmDeleteServer = null)} class={button({ variant: 'secondary', size: 'md' })}>
					{uiText('common.cancel')}
				</button>
				<button type="button" disabled={deletingServer} onclick={() => void executeDeleteServer()} class={button({ variant: 'danger', size: 'md' })}>
					{#if deletingServer}
						<Loader2 class="h-5 w-5 animate-spin" /> {uiText('dedicatedHosting.deleting')}
					{:else}
						<Trash2 class="h-5 w-5" /> {uiText('dedicatedHosting.confirmDelete')}
					{/if}
				</button>
			</div>
		</div>
	</div>
{/if}
{/if}
