<script lang="ts">
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { button as launcherButton } from "$lib/components/ui/button";
	import { quickProfiles } from "$lib/utils/quickProfiles";
	import EnvironmentDiagnostics from "$lib/components/ui/EnvironmentDiagnostics.svelte";
	import { instancesOpenFolder } from "$lib/api/instances";
	import { toast } from "$lib/stores/toasts.svelte";
	import { Command, Dialog } from "bits-ui";
	import { onMount } from "svelte";
	import { goto } from "$app/navigation";
	import {
		Search,
		Layers,
		Package,
		Settings,
		FileText,
		Users,
		Sparkles,
		Volume2,
		VolumeX,
		X,
		Coffee,
		Palette,
		Newspaper,
		Server,
		Camera,
		Shirt,
		Play,
		HardDrive,
		FolderOpen,
		Activity
	} from "lucide-svelte";
	import { getIconSrc } from "$lib/utils/icons";
	import { profiles, type Profile } from "$lib/stores/profiles.svelte";
	import { settings } from "$lib/stores/settings.svelte";
	import { account } from "$lib/stores/account.svelte";
	import { appState } from "$lib/stores/app.svelte";
	import { activeSkinStore } from "$lib/stores/skin.svelte";
	import { gamingStats } from "$lib/stores/gamingStats.svelte";
	import { getFullCapeDataUrl } from "$lib/utils/capeTextures";
	import { handlePostLaunchActions } from "$lib/utils/launcherLifecycle";
	import { launchGame, authDevLogin, discordSetActivity, api } from "$lib/api";
	import { playSound } from "$lib/utils/sound";
	import JavaManagerModal from "$lib/components/ui/JavaManagerModal.svelte";

	let open = $state(false);
	let query = $state("");
	let javaModalOpen = $state(false);
	let diagnosticsOpen = $state(false);

	async function quickLaunch(targetProfile: Profile) {
		open = false;
		if (appState.isLaunching) return;
		appState.isLaunching = true;
		appState.launchingProfileId = targetProfile.id;
		appState.launchStatusText = "Iniciando...";
		try {
			let userUuid = account.value?.uuid;
			if (!userUuid) {
				const devAcc = await authDevLogin();
				userUuid = devAcc.uuid;
			}
			const verId = targetProfile.mcVersion || "1.20.4";
			const globalVulkan = typeof window !== "undefined" && localStorage.getItem("luxmc_enable_vulkan") === "true";
			const isVulkan = globalVulkan || targetProfile.useVulkan === true;
			const skinToPass = activeSkinStore.current.skinUrl || account.value?.skinUrl || null;
			const effectiveCape = activeSkinStore.current.hasCape
				? activeSkinStore.current.customCapeUrl ||
					(activeSkinStore.current.capeType && activeSkinStore.current.capeType !== "none"
						? getFullCapeDataUrl(activeSkinStore.current.capeType)
						: null)
				: account.value?.capeUrl || null;

			const result = await launchGame({
				versionId: verId,
				accountId: userUuid || "",
				profileId: targetProfile.id,
				enableVulkan: isVulkan,
				skinUrl: skinToPass,
				skinVariant: activeSkinStore.current.type === "alex" ? "slim" : "classic",
				capeUrl: effectiveCape,
				serverIp: null,
				serverPort: null
			});

			gamingStats.onGameStart(targetProfile.id);
			appState.isGameRunning = true;
			appState.activeGameDetails = {
				profileId: targetProfile.id,
				name: targetProfile.name,
				version: verId,
				loader: targetProfile.loader
			};
			const nextCount = (targetProfile.launchCount || 0) + 1;
			profiles.setLastPlayed(targetProfile.id);
			profiles.update(targetProfile.id, { launchCount: nextCount });
			void api
				.invoke("profiles_update", {
					input: {
						id: targetProfile.id,
						lastPlayed: new Date().toISOString(),
						launchCount: nextCount
					}
				})
				.catch(() => {});

			if (settings.value.discordRpc !== false) {
				const privateMode = Boolean(settings.value.hideDiscordDetails || settings.value.streamerMode);
				discordSetActivity({
					inGame: true,
					details: privateMode ? "Jogando Minecraft" : targetProfile.name,
					state: privateMode ? "Luxmc Launcher" : `Minecraft ${verId} · ${targetProfile.loader.toUpperCase()}`,
					largeText: privateMode ? "Minecraft via Luxmc" : targetProfile.name,
					largeImage: privateMode
						? "https://luxmc-official-3.sldz.shop/assets/logo.png?v=4.1.8"
						: targetProfile.icon || "https://luxmc-official-3.sldz.shop/assets/logo.png?v=4.1.8",
					smallImage: "grass",
					smallText: `Luxmc · ${targetProfile.loader.toUpperCase()}`,
					startTime: Math.floor(Date.now() / 1000),
					clientId: settings.value.discordClientId || undefined
				}).catch(() => {});
			}
			void handlePostLaunchActions(result.pid);
		} catch (e) {
			toast(String(e), "error");
		} finally {
			appState.isLaunching = false;
			appState.launchingProfileId = null;
			appState.launchStatusText = "";
		}
	}

	onMount(() => {
		function togglePalette() {
			if (!account.value) return;
			open = !open;
			if (open) {
				query = "";
				playSound("click");
			}
		}
		function handleKeydown(e: KeyboardEvent) {
			if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
				if (!account.value) return;
				e.preventDefault();
				togglePalette();
			}
			if (e.key === "Escape" && open) {
				open = false;
			}
		}

		const openDiagnostics = () => {
			open = false;
			diagnosticsOpen = true;
		};
		window.addEventListener("luxmc-open-diagnostics", openDiagnostics);
		window.addEventListener("luxmc-toggle-palette", togglePalette);
		window.addEventListener("keydown", handleKeydown);
		return () => {
			window.removeEventListener("keydown", handleKeydown);
			window.removeEventListener("luxmc-toggle-palette", togglePalette);
			window.removeEventListener("luxmc-open-diagnostics", openDiagnostics);
		};
	});

	function navigate(url: string) {
		open = false;
		playSound("click");
		goto(url);
	}

	function toggleSound() {
		const s = settings.value as { soundEnabled?: boolean };
		const next = !(s?.soundEnabled !== false);
		settings.patch({ soundEnabled: next });
		import("$lib/stores/persistence.svelte").then(({ schedulePersist }) => schedulePersist()).catch(() => {});
		if (!next) {
			import("$lib/utils/sound").then(({ stopSoundscape }) => stopSoundscape()).catch(() => {});
		} else {
			playSound("click");
			if (settings.value.soundscapesEnabled === true) {
				import("$lib/utils/sound").then(({ startSoundscape }) => startSoundscape("overworld")).catch(() => {});
			}
		}
		open = false;
	}

	function openJavaManager() {
		open = false;
		javaModalOpen = true;
		playSound("click");
	}

	const filteredProfiles = $derived(quickProfiles(profiles.list, query));
	async function openInstanceFolder(id: string) {
		open = false;
		try {
			await instancesOpenFolder(id);
		} catch (error) {
			toast(String(error), "error");
		}
	}
</script>

<Dialog.Root bind:open>
	<Dialog.Portal>
		<Dialog.Overlay class="fixed inset-0 z-[1050] bg-bg-overlay/75 backdrop-blur-md" />
		<div class="pointer-events-none fixed inset-0 z-[1050] flex items-start justify-center p-4 pt-14 sm:pt-20">
			<Dialog.Content class="cmd-palette pointer-events-auto w-full max-w-2xl overflow-hidden rounded-2xl border border-fg/14 shadow-2xl transition-[transform,opacity] duration-150">
				<Dialog.Title class="sr-only">{uiText("ui.5b63975b7d828550")}</Dialog.Title>
				<Dialog.Description class="sr-only">{uiText("ui.264777c968f2dba3")}</Dialog.Description>
				<Command.Root label={uiText("ui.5b63975b7d828550")} loop vimBindings={false}>
					<div class="flex items-center gap-3 border-b border-fg/10 px-4 py-1">
						<span class="grid h-8 w-8 shrink-0 place-items-center rounded-lg border border-brand-400/25 bg-brand-500/12 text-brand-400">
							<Search class="h-4 w-4" />
						</span>
						<Command.Input
							autofocus
							bind:value={query}
							placeholder="Buscar instância para jogar, página ou ferramenta..."
							class="w-full border-none bg-transparent py-3.5 text-sm font-medium text-fg outline-none placeholder:text-fg-subtle"
						/>
						<div class="flex shrink-0 items-center gap-1.5">
							<kbd class="rounded-md border border-fg/12 bg-fg/[0.06] px-2 py-1 font-mono text-[10px] font-semibold text-fg-muted">ESC</kbd>
							<button
								type="button"
								aria-label={uiText("common.close")}
								class={launcherButton({ variant: "ghost", size: "icon" })}
								onclick={() => (open = false)}
							>
								<X class="h-4 w-4" />
							</button>
						</div>
					</div>

					<Command.List class="custom-scrollbar max-h-[430px] space-y-2 overflow-y-auto p-2.5">
						<Command.Empty class="py-10 text-center text-xs text-fg-muted">
							Nenhum resultado para "<span class="font-semibold text-fg">{query}</span>"
						</Command.Empty>

						{#if filteredProfiles.length > 0}
							<Command.Group>
								<Command.GroupHeading class="px-3 py-1.5 text-[10px] font-bold uppercase tracking-[0.14em] text-fg-subtle">
									Suas Instâncias · Jogo Rápido
								</Command.GroupHeading>
								{#each filteredProfiles as p}
									<Command.Item
										value={`instancia jogar ${p.name} ${p.name.normalize("NFD").replace(/\p{Diacritic}/gu, "")} ${p.mcVersion} ${p.loader}`}
										onSelect={() => {
											profiles.activeId = p.id;
											navigate(`/instances/${p.id}`);
										}}
										class="flex cursor-pointer items-center justify-between gap-3 rounded-xl border border-transparent px-3 py-2.5 text-xs text-fg transition-colors hover:border-fg/10 hover:bg-fg/[0.06] aria-selected:border-brand-400/35 aria-selected:bg-brand-500/12"
									>
										<div class="flex min-w-0 items-center gap-3">
											<img
												src={getIconSrc(p.icon || "grass_block")}
												alt=""
												class="h-9 w-9 shrink-0 rounded-lg border border-fg/10 bg-bg-subtle object-cover"
												onerror={(e) => { (e.currentTarget as HTMLImageElement).src = "/grass_block.png"; }}
											/>
											<div class="min-w-0">
												<p class="truncate text-[13px] font-bold text-fg">{p.name}</p>
												<p class="mt-0.5 font-mono text-[10.5px] text-fg-muted">Minecraft {p.mcVersion} · {p.loader}</p>
											</div>
										</div>
										<button
											type="button"
											disabled={appState.isLaunching}
											onclick={(e) => {
												e.stopPropagation();
												void quickLaunch(p);
											}}
											class="inline-flex h-8 shrink-0 cursor-pointer items-center gap-1.5 rounded-lg bg-brand-500 px-3.5 text-xs font-bold text-brand-foreground transition-colors hover:bg-brand-400 disabled:opacity-45"
										>
											<Play class="h-3.5 w-3.5 fill-current" />
											Jogar
										</button>
									</Command.Item>
								{/each}
							</Command.Group>
						{/if}

						<Command.Group>
							<Command.GroupHeading class="px-3 py-1.5 text-[10px] font-bold uppercase tracking-[0.14em] text-fg-subtle">
								Ações Rápidas & Ferramentas
							</Command.GroupHeading>
							<Command.Item value="armazenamento disco limpar cache espaco" onSelect={() => navigate("/settings")} class="flex cursor-pointer items-center gap-3 rounded-xl px-3 py-2.5 text-xs font-medium text-fg/85 transition-colors hover:bg-fg/[0.06] hover:text-fg aria-selected:bg-fg/[0.08]">
								<span class="grid h-7 w-7 place-items-center rounded-lg bg-brand-500/15 text-brand-400"><HardDrive class="h-3.5 w-3.5" /></span>
								<span>Armazenamento & Limpeza de Cache</span>
							</Command.Item>
							<Command.Item value="diagnostico sistema windows ambiente java gpu memoria verificar" onSelect={() => { open = false; diagnosticsOpen = true; }} class="flex cursor-pointer items-center gap-3 rounded-xl px-3 py-2.5 text-xs font-medium text-fg/85 transition-colors hover:bg-fg/[0.06] hover:text-fg aria-selected:bg-fg/[0.08]">
								<span class="grid h-7 w-7 place-items-center rounded-lg bg-info/15 text-info"><Activity class="h-3.5 w-3.5" /></span>
								<span>{uiText("ui.d5986b954d27350d")}</span>
							</Command.Item>
							{#if profiles.activeId}
								<Command.Item value="pasta explorador arquivos instancia ativa" onSelect={() => void openInstanceFolder(profiles.activeId!)} class="flex cursor-pointer items-center gap-3 rounded-xl px-3 py-2.5 text-xs font-medium text-fg/85 transition-colors hover:bg-fg/[0.06] hover:text-fg aria-selected:bg-fg/[0.08]">
									<span class="grid h-7 w-7 place-items-center rounded-lg bg-success/15 text-success"><FolderOpen class="h-3.5 w-3.5" /></span>
									<span>{uiText("ui.680b9210ff6e5c28")}</span>
								</Command.Item>
							{/if}
							<Command.Item value="java runtime jvm instalar gerenciar" onSelect={openJavaManager} class="flex cursor-pointer items-center gap-3 rounded-xl px-3 py-2.5 text-xs font-medium text-fg/85 transition-colors hover:bg-fg/[0.06] hover:text-fg aria-selected:bg-fg/[0.08]">
								<span class="grid h-7 w-7 place-items-center rounded-lg bg-warning/15 text-warning"><Coffee class="h-3.5 w-3.5" /></span>
								<span>{uiText("ui.ed7ad2f20f94a37f")}</span>
							</Command.Item>
							<Command.Item value="som audio silenciar efeitos" onSelect={toggleSound} class="flex cursor-pointer items-center gap-3 rounded-xl px-3 py-2.5 text-xs font-medium text-fg/85 transition-colors hover:bg-fg/[0.06] hover:text-fg aria-selected:bg-fg/[0.08]">
								{#if (settings.value as { soundEnabled?: boolean })?.soundEnabled === false}
									<span class="grid h-7 w-7 place-items-center rounded-lg bg-success/15 text-success"><Volume2 class="h-3.5 w-3.5" /></span>
									<span>{uiText("ui.0128db193f53bb30")}</span>
								{:else}
									<span class="grid h-7 w-7 place-items-center rounded-lg bg-danger/15 text-danger"><VolumeX class="h-3.5 w-3.5" /></span>
									<span>{uiText("ui.0266cae02b862726")}</span>
								{/if}
							</Command.Item>
						</Command.Group>

						<Command.Group>
							<Command.GroupHeading class="px-3 py-1.5 text-[10px] font-bold uppercase tracking-[0.14em] text-fg-subtle">
								Navegação
							</Command.GroupHeading>
							<div class="grid grid-cols-2 gap-1 sm:grid-cols-3">
								<Command.Item value="inicio home jogar play" onSelect={() => navigate("/")} class="flex cursor-pointer items-center gap-2.5 rounded-xl px-3 py-2 text-xs font-medium text-fg/85 transition-colors hover:bg-fg/[0.06] hover:text-fg aria-selected:bg-fg/[0.08]">
									<Play class="h-3.5 w-3.5 text-brand-400" />
									<span>{uiText("nav.home")}</span>
								</Command.Item>
								<Command.Item value="instancias instances gerenciar" onSelect={() => navigate("/instances")} class="flex cursor-pointer items-center gap-2.5 rounded-xl px-3 py-2 text-xs font-medium text-fg/85 transition-colors hover:bg-fg/[0.06] hover:text-fg aria-selected:bg-fg/[0.08]">
									<Layers class="h-3.5 w-3.5 text-success" />
									<span>{uiText("ui.a659d3e33d649113")}</span>
								</Command.Item>
								<Command.Item value="downloads velocidade progresso fila" onSelect={() => navigate("/downloads")} class="flex cursor-pointer items-center gap-2.5 rounded-xl px-3 py-2 text-xs font-medium text-fg/85 transition-colors hover:bg-fg/[0.06] hover:text-fg aria-selected:bg-fg/[0.08]">
								<Activity class="h-3.5 w-3.5 text-brand-400" />
								<span>{uiText("nav.downloads")}</span>
							</Command.Item>
							<Command.Item value="mods modpacks central conteudo" onSelect={() => navigate("/mods")} class="flex cursor-pointer items-center gap-2.5 rounded-xl px-3 py-2 text-xs font-medium text-fg/85 transition-colors hover:bg-fg/[0.06] hover:text-fg aria-selected:bg-fg/[0.08]">
									<Package class="h-3.5 w-3.5 text-brand-300" />
									<span>{uiText("ui.8c9059dd7c2e7a90")}</span>
								</Command.Item>
								<Command.Item value="skins capas skin capa personalizacao" onSelect={() => navigate("/skins")} class="flex cursor-pointer items-center gap-2.5 rounded-xl px-3 py-2 text-xs font-medium text-fg/85 transition-colors hover:bg-fg/[0.06] hover:text-fg aria-selected:bg-fg/[0.08]">
									<Shirt class="h-3.5 w-3.5 text-info" />
									<span>{uiText("ui.786fa4f02a1a0dfc")}</span>
								</Command.Item>
								<Command.Item value="amigos friends p2p rede voz" onSelect={() => navigate("/friends")} class="flex cursor-pointer items-center gap-2.5 rounded-xl px-3 py-2 text-xs font-medium text-fg/85 transition-colors hover:bg-fg/[0.06] hover:text-fg aria-selected:bg-fg/[0.08]">
									<Users class="h-3.5 w-3.5 text-info" />
									<span>{uiText("nav.friends")}</span>
								</Command.Item>
								<Command.Item value="servidor local hosting dedicado" onSelect={() => navigate("/hosting/server")} class="flex cursor-pointer items-center gap-2.5 rounded-xl px-3 py-2 text-xs font-medium text-fg/85 transition-colors hover:bg-fg/[0.06] hover:text-fg aria-selected:bg-fg/[0.08]">
									<Server class="h-3.5 w-3.5 text-brand-400" />
									<span>Servidores</span>
								</Command.Item>
								<Command.Item value="screenshots capturas fotos" onSelect={() => navigate("/screenshots")} class="flex cursor-pointer items-center gap-2.5 rounded-xl px-3 py-2 text-xs font-medium text-fg/85 transition-colors hover:bg-fg/[0.06] hover:text-fg aria-selected:bg-fg/[0.08]">
									<Camera class="h-3.5 w-3.5 text-warning" />
									<span>{uiText("ui.067348ce68943b63")}</span>
								</Command.Item>
								<Command.Item value="noticias news blog" onSelect={() => navigate("/news")} class="flex cursor-pointer items-center gap-2.5 rounded-xl px-3 py-2 text-xs font-medium text-fg/85 transition-colors hover:bg-fg/[0.06] hover:text-fg aria-selected:bg-fg/[0.08]">
									<Newspaper class="h-3.5 w-3.5 text-warning" />
									<span>{uiText("home.news")}</span>
								</Command.Item>
								<Command.Item value="logs registros historico erros" onSelect={() => navigate("/logs")} class="flex cursor-pointer items-center gap-2.5 rounded-xl px-3 py-2 text-xs font-medium text-fg/85 transition-colors hover:bg-fg/[0.06] hover:text-fg aria-selected:bg-fg/[0.08]">
									<FileText class="h-3.5 w-3.5 text-danger" />
									<span>{uiText("settings.catLogs")}</span>
								</Command.Item>
								<Command.Item value="configuracoes settings launcher tema" onSelect={() => navigate("/settings")} class="flex cursor-pointer items-center gap-2.5 rounded-xl px-3 py-2 text-xs font-medium text-fg/85 transition-colors hover:bg-fg/[0.06] hover:text-fg aria-selected:bg-fg/[0.08]">
									<Settings class="h-3.5 w-3.5 text-fg-muted" />
									<span>{uiText("ui.76b0fb6ad18939ac")}</span>
								</Command.Item>
								<Command.Item value="tema cor aparencia visual" onSelect={() => navigate("/settings")} class="flex cursor-pointer items-center gap-2.5 rounded-xl px-3 py-2 text-xs font-medium text-fg/85 transition-colors hover:bg-fg/[0.06] hover:text-fg aria-selected:bg-fg/[0.08]">
									<Palette class="h-3.5 w-3.5 text-brand-300" />
									<span>Aparência</span>
								</Command.Item>
							</div>
						</Command.Group>
					</Command.List>

					<div class="flex items-center justify-between border-t border-fg/[0.08] bg-fg/[0.02] px-4 py-2.5">
						<div class="flex items-center gap-4 text-[10.5px] text-fg-subtle">
							<span class="inline-flex items-center gap-1"><kbd class="rounded border border-fg/12 bg-fg/[0.06] px-1.5 py-0.5 font-mono text-[9.5px]">↑↓</kbd> Navegar</span>
							<span class="inline-flex items-center gap-1"><kbd class="rounded border border-fg/12 bg-fg/[0.06] px-1.5 py-0.5 font-mono text-[9.5px]">↵</kbd> Abrir</span>
							<span class="inline-flex items-center gap-1"><kbd class="rounded border border-fg/12 bg-fg/[0.06] px-1.5 py-0.5 font-mono text-[9.5px]">Ctrl+K</kbd> Fechar</span>
						</div>
						<span class="inline-flex items-center gap-1 font-mono text-[10px] text-fg-subtle">
							<Sparkles class="h-3 w-3 text-brand-400" />
							Luxmc Command
						</span>
					</div>
				</Command.Root>
			</Dialog.Content>
		</div>
	</Dialog.Portal>
</Dialog.Root>

<JavaManagerModal open={javaModalOpen} onClose={() => (javaModalOpen = false)} />

<EnvironmentDiagnostics open={diagnosticsOpen} onClose={() => (diagnosticsOpen = false)} />

<style>
	:global(.cmd-palette) {
		background: rgb(var(--bg-elevated) / 0.97) !important;
		backdrop-filter: blur(26px) saturate(1.2);
		box-shadow: 0 24px 64px -16px rgb(0 0 0 / 0.65), inset 0 1px 0 rgb(var(--fg) / 0.08);
	}
</style>
