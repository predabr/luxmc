<script lang="ts">
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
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
		Compass,
		Settings,
		FileText,
		Users,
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
		FolderOpen,
		Activity,
		Home,
		CornerDownLeft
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
		appState.closeSettings();
		playSound("click");
		goto(url);
	}

	function openSettingsTab(tab?: "general" | "appearance" | "interface" | "wallpapers" | "language" | "java" | "accounts" | "privacy" | "commands" | "catalog") {
		open = false;
		playSound("click");
		appState.openSettings(tab ?? "general");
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
	const soundEnabled = $derived((settings.value as { soundEnabled?: boolean })?.soundEnabled !== false);

	function loaderAccent(loader: string): string {
		const l = (loader || "").toLowerCase();
		if (l === "fabric") return "text-amber-300 bg-amber-400/12 border-amber-400/25";
		if (l === "forge" || l === "neoforge") return "text-orange-300 bg-orange-400/12 border-orange-400/25";
		if (l === "quilt") return "text-violet-300 bg-violet-400/12 border-violet-400/25";
		return "text-emerald-300 bg-emerald-400/12 border-emerald-400/25";
	}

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
		<Dialog.Overlay class="fixed inset-0 z-[1050] bg-black/60" />
		<div class="pointer-events-none fixed inset-0 z-[1050] flex items-start justify-center px-4 pt-[9vh]">
			<Dialog.Content class="cmd-palette-shell pointer-events-auto w-full max-w-[620px] overflow-hidden rounded-[14px] border border-fg/[0.11] text-fg shadow-[0_28px_72px_-18px_rgb(0_0_0/0.78)] outline-none">
				<Dialog.Title class="sr-only">{uiText("ui.5b63975b7d828550")}</Dialog.Title>
				<Dialog.Description class="sr-only">{uiText("ui.264777c968f2dba3")}</Dialog.Description>
				<Command.Root label={uiText("ui.5b63975b7d828550")} loop vimBindings={false} class="cmd-palette-root flex flex-col">
					<!-- Search Header -->
					<div class="relative flex items-center gap-3 border-b border-fg/[0.08] px-4 py-3">
						<Search class="h-4 w-4 shrink-0 text-fg-subtle" strokeWidth={2} />
						<Command.Input
							autofocus
							bind:value={query}
							placeholder="Buscar instância, página ou ferramenta..."
							class="w-full border-none bg-transparent text-[14px] font-medium text-fg outline-none placeholder:text-fg-subtle"
						/>
						<div class="flex shrink-0 items-center gap-1.5">
							{#if query.trim().length > 0}
								<button
									type="button"
									aria-label="Limpar busca"
									onclick={() => (query = "")}
									class="grid h-6 w-6 cursor-pointer place-items-center rounded-[6px] text-fg-muted transition-colors hover:bg-fg/[0.08] hover:text-fg"
								>
									<X class="h-3.5 w-3.5" />
								</button>
							{/if}
							<button
								type="button"
								aria-label={uiText("common.close")}
								onclick={() => (open = false)}
								class="cmd-kbd cursor-pointer transition-colors hover:border-fg/[0.22] hover:text-fg"
							>
								ESC
							</button>
						</div>
					</div>

					<!-- Results List -->
					<Command.List class="custom-scrollbar max-h-[430px] space-y-3 overflow-y-auto p-2.5">
						<Command.Empty class="flex flex-col items-center justify-center gap-1.5 py-12 text-center">
							<p class="text-[13px] font-medium text-fg-muted">
								Nenhum resultado para "<span class="font-semibold text-fg">{query}</span>"
							</p>
							<p class="text-[11.5px] text-fg-subtle">Tente buscar pelo nome da instância, loader ou página.</p>
						</Command.Empty>

						<!-- Instances -->
						{#if filteredProfiles.length > 0}
							<Command.Group>
								<Command.GroupHeading class="flex items-center justify-between px-2.5 pb-1.5 pt-1 text-[11px] font-semibold text-fg-subtle">
									<span>Instâncias</span>
									<span class="font-mono text-[10px] tabular-nums text-fg-subtle/80">{filteredProfiles.length}</span>
								</Command.GroupHeading>
								<div class="space-y-1">
									{#each filteredProfiles as p (p.id)}
										<Command.Item
											value={`instancia jogar ${p.name} ${p.name.normalize("NFD").replace(/\p{Diacritic}/gu, "")} ${p.mcVersion} ${p.loader}`}
											onSelect={() => {
												profiles.activeId = p.id;
												navigate(`/instances/${p.id}`);
											}}
											class="cmd-item group flex cursor-pointer items-center justify-between gap-3 rounded-[10px] px-2.5 py-2 transition-[background-color,color] duration-100"
										>
											<div class="flex min-w-0 items-center gap-3">
												<img
													src={getIconSrc(p.icon || "grass_block")}
													alt=""
													class="h-9 w-9 shrink-0 rounded-[8px] border border-fg/[0.08] bg-bg-subtle object-cover"
													onerror={(e) => { (e.currentTarget as HTMLImageElement).src = "/grass_block.png"; }}
												/>
												<div class="min-w-0">
													<p class="truncate text-[13px] font-semibold text-fg">{p.name}</p>
													<div class="mt-0.5 flex items-center gap-1.5">
														<span class="font-mono text-[11px] text-fg-muted tabular-nums">{p.mcVersion}</span>
														<span class="rounded-[5px] border px-1.5 py-[1px] text-[10px] font-semibold capitalize {loaderAccent(p.loader)}">
															{p.loader}
														</span>
													</div>
												</div>
											</div>
											<div class="flex shrink-0 items-center gap-1.5">
												<button
													type="button"
													title={uiText("ui.680b9210ff6e5c28")}
													aria-label={uiText("ui.680b9210ff6e5c28")}
													onclick={(e) => {
														e.stopPropagation();
														void openInstanceFolder(p.id);
													}}
													class="grid h-7 w-7 cursor-pointer place-items-center rounded-[7px] text-fg-subtle opacity-0 transition-[opacity,background-color,color] duration-100 hover:bg-fg/[0.08] hover:text-fg group-hover:opacity-100 group-aria-selected:opacity-100"
												>
													<FolderOpen class="h-3.5 w-3.5" />
												</button>
												<button
													type="button"
													disabled={appState.isLaunching}
													onclick={(e) => {
														e.stopPropagation();
														void quickLaunch(p);
													}}
													class="cmd-play-btn inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-[7px] border border-fg/[0.1] bg-fg/[0.05] px-2.5 text-[11.5px] font-semibold text-fg/90 transition-[background-color,border-color,color] duration-100 hover:border-brand-400/50 hover:bg-brand-500 hover:text-brand-foreground group-aria-selected:border-brand-400/50 group-aria-selected:bg-brand-500 group-aria-selected:text-brand-foreground disabled:opacity-45"
												>
													<Play class="h-3 w-3 fill-current" />
													<span>Jogar</span>
												</button>
											</div>
										</Command.Item>
									{/each}
								</div>
							</Command.Group>
						{/if}

						<!-- Quick Actions -->
						<Command.Group>
							<Command.GroupHeading class="px-2.5 pb-1.5 pt-1 text-[11px] font-semibold text-fg-subtle">
								Ações rápidas
							</Command.GroupHeading>
							<div class="grid grid-cols-1 gap-1 sm:grid-cols-2">
								<Command.Item
									value="diagnostico sistema windows linux ambiente java gpu memoria verificar"
									onSelect={() => { open = false; diagnosticsOpen = true; }}
									class="cmd-item group flex cursor-pointer items-center gap-2.5 rounded-[9px] px-2.5 py-2 text-[12.5px] font-medium text-fg/90 transition-colors duration-100"
								>
									<span class="grid h-7 w-7 shrink-0 place-items-center rounded-[7px] bg-sky-500/12 text-sky-400">
										<Activity class="h-3.5 w-3.5" />
									</span>
									<span class="truncate">{uiText("ui.d5986b954d27350d")}</span>
								</Command.Item>

								{#if profiles.activeId}
									<Command.Item
										value="pasta explorador arquivos instancia ativa"
										onSelect={() => void openInstanceFolder(profiles.activeId!)}
										class="cmd-item group flex cursor-pointer items-center gap-2.5 rounded-[9px] px-2.5 py-2 text-[12.5px] font-medium text-fg/90 transition-colors duration-100"
									>
										<span class="grid h-7 w-7 shrink-0 place-items-center rounded-[7px] bg-emerald-500/12 text-emerald-400">
											<FolderOpen class="h-3.5 w-3.5" />
										</span>
										<span class="truncate">{uiText("ui.680b9210ff6e5c28")}</span>
									</Command.Item>
								{/if}

								<Command.Item
									value="java runtime jvm instalar gerenciar"
									onSelect={openJavaManager}
									class="cmd-item group flex cursor-pointer items-center gap-2.5 rounded-[9px] px-2.5 py-2 text-[12.5px] font-medium text-fg/90 transition-colors duration-100"
								>
									<span class="grid h-7 w-7 shrink-0 place-items-center rounded-[7px] bg-amber-500/12 text-amber-400">
										<Coffee class="h-3.5 w-3.5" />
									</span>
									<span class="truncate">{uiText("ui.ed7ad2f20f94a37f")}</span>
								</Command.Item>

								<Command.Item
									value="som audio silenciar efeitos"
									onSelect={toggleSound}
									class="cmd-item group flex cursor-pointer items-center gap-2.5 rounded-[9px] px-2.5 py-2 text-[12.5px] font-medium text-fg/90 transition-colors duration-100"
								>
									{#if !soundEnabled}
										<span class="grid h-7 w-7 shrink-0 place-items-center rounded-[7px] bg-emerald-500/12 text-emerald-400">
											<Volume2 class="h-3.5 w-3.5" />
										</span>
										<span class="truncate">{uiText("ui.0128db193f53bb30")}</span>
									{:else}
										<span class="grid h-7 w-7 shrink-0 place-items-center rounded-[7px] bg-rose-500/12 text-rose-400">
											<VolumeX class="h-3.5 w-3.5" />
										</span>
										<span class="truncate">{uiText("ui.0266cae02b862726")}</span>
									{/if}
								</Command.Item>

								<Command.Item
									value="configuracoes settings launcher ajustes"
									onSelect={() => openSettingsTab("general")}
									class="cmd-item group flex cursor-pointer items-center gap-2.5 rounded-[9px] px-2.5 py-2 text-[12.5px] font-medium text-fg/90 transition-colors duration-100"
								>
									<span class="grid h-7 w-7 shrink-0 place-items-center rounded-[7px] bg-fg/[0.07] text-fg-muted">
										<Settings class="h-3.5 w-3.5" />
									</span>
									<span class="truncate">{uiText("ui.76b0fb6ad18939ac")}</span>
								</Command.Item>

								<Command.Item
									value="tema cor aparencia visual wallpaper"
									onSelect={() => openSettingsTab("appearance")}
									class="cmd-item group flex cursor-pointer items-center gap-2.5 rounded-[9px] px-2.5 py-2 text-[12.5px] font-medium text-fg/90 transition-colors duration-100"
								>
									<span class="grid h-7 w-7 shrink-0 place-items-center rounded-[7px] bg-brand-500/15 text-brand-400">
										<Palette class="h-3.5 w-3.5" />
									</span>
									<span class="truncate">Aparência & Tema</span>
								</Command.Item>
							</div>
						</Command.Group>

						<!-- Navigation -->
						<Command.Group>
							<Command.GroupHeading class="px-2.5 pb-1.5 pt-1 text-[11px] font-semibold text-fg-subtle">
								Navegação
							</Command.GroupHeading>
							<div class="grid grid-cols-2 gap-1 sm:grid-cols-3">
								<Command.Item value="inicio home jogar play" onSelect={() => navigate("/")} class="cmd-item flex cursor-pointer items-center gap-2 rounded-[8px] px-2.5 py-2 text-[12px] font-medium text-fg/85 transition-colors duration-100">
									<Home class="h-3.5 w-3.5 shrink-0 text-fg-muted" />
									<span class="truncate">{uiText("nav.home")}</span>
								</Command.Item>
								<Command.Item value="instancias instances gerenciar" onSelect={() => navigate("/instances")} class="cmd-item flex cursor-pointer items-center gap-2 rounded-[8px] px-2.5 py-2 text-[12px] font-medium text-fg/85 transition-colors duration-100">
									<Layers class="h-3.5 w-3.5 shrink-0 text-fg-muted" />
									<span class="truncate">{uiText("ui.a659d3e33d649113")}</span>
								</Command.Item>
								<Command.Item value="mods modpacks central conteudo" onSelect={() => navigate("/mods")} class="cmd-item flex cursor-pointer items-center gap-2 rounded-[8px] px-2.5 py-2 text-[12px] font-medium text-fg/85 transition-colors duration-100">
									<Compass class="h-3.5 w-3.5 shrink-0 text-fg-muted" />
									<span class="truncate">{uiText("ui.8c9059dd7c2e7a90")}</span>
								</Command.Item>
								<Command.Item value="skins capas skin capa personalizacao" onSelect={() => navigate("/skins")} class="cmd-item flex cursor-pointer items-center gap-2 rounded-[8px] px-2.5 py-2 text-[12px] font-medium text-fg/85 transition-colors duration-100">
									<Shirt class="h-3.5 w-3.5 shrink-0 text-fg-muted" />
									<span class="truncate">{uiText("ui.786fa4f02a1a0dfc")}</span>
								</Command.Item>
								<Command.Item value="amigos friends p2p rede voz" onSelect={() => navigate("/friends")} class="cmd-item flex cursor-pointer items-center gap-2 rounded-[8px] px-2.5 py-2 text-[12px] font-medium text-fg/85 transition-colors duration-100">
									<Users class="h-3.5 w-3.5 shrink-0 text-fg-muted" />
									<span class="truncate">{uiText("nav.friends")}</span>
								</Command.Item>
								<Command.Item value="servidor local hosting dedicado" onSelect={() => navigate("/hosting/server")} class="cmd-item flex cursor-pointer items-center gap-2 rounded-[8px] px-2.5 py-2 text-[12px] font-medium text-fg/85 transition-colors duration-100">
									<Server class="h-3.5 w-3.5 shrink-0 text-fg-muted" />
									<span class="truncate">Servidores</span>
								</Command.Item>
								<Command.Item value="screenshots capturas fotos" onSelect={() => navigate("/screenshots")} class="cmd-item flex cursor-pointer items-center gap-2 rounded-[8px] px-2.5 py-2 text-[12px] font-medium text-fg/85 transition-colors duration-100">
									<Camera class="h-3.5 w-3.5 shrink-0 text-fg-muted" />
									<span class="truncate">{uiText("ui.067348ce68943b63")}</span>
								</Command.Item>
								<Command.Item value="noticias news blog" onSelect={() => navigate("/news")} class="cmd-item flex cursor-pointer items-center gap-2 rounded-[8px] px-2.5 py-2 text-[12px] font-medium text-fg/85 transition-colors duration-100">
									<Newspaper class="h-3.5 w-3.5 shrink-0 text-fg-muted" />
									<span class="truncate">{uiText("home.news")}</span>
								</Command.Item>
								<Command.Item value="logs registros historico erros" onSelect={() => navigate("/logs")} class="cmd-item flex cursor-pointer items-center gap-2 rounded-[8px] px-2.5 py-2 text-[12px] font-medium text-fg/85 transition-colors duration-100">
									<FileText class="h-3.5 w-3.5 shrink-0 text-fg-muted" />
									<span class="truncate">{uiText("settings.catLogs")}</span>
								</Command.Item>
							</div>
						</Command.Group>
					</Command.List>

					<!-- Footer -->
					<div class="flex items-center justify-between border-t border-fg/[0.08] bg-fg/[0.02] px-4 py-2.5">
						<div class="flex items-center gap-3.5 text-[11px] text-fg-subtle">
							<span class="inline-flex items-center gap-1.5">
								<kbd class="cmd-kbd">↑↓</kbd>
								<span>Navegar</span>
							</span>
							<span class="inline-flex items-center gap-1.5">
								<kbd class="cmd-kbd"><CornerDownLeft class="h-2.5 w-2.5" /></kbd>
								<span>Abrir</span>
							</span>
							<span class="inline-flex items-center gap-1.5">
								<kbd class="cmd-kbd">Ctrl+K</kbd>
								<span>Fechar</span>
							</span>
						</div>
						<span class="font-mono text-[10.5px] font-medium text-fg-subtle/80">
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
	:global(.cmd-palette-shell) {
		background: rgb(var(--bg-elevated)) !important;
		box-shadow: 0 28px 72px -18px rgb(0 0 0 / 0.78), inset 0 1px 0 rgb(var(--fg) / 0.08);
	}

	:global(.cmd-palette-shell > .cmd-palette-root) {
		background: transparent !important;
	}

	:global(.cmd-item:hover),
	:global(.cmd-item[aria-selected="true"]) {
		background: rgb(var(--fg) / 0.07);
		color: rgb(var(--fg));
	}

	:global(.cmd-kbd) {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		min-height: 20px;
		padding: 0 6px;
		border-radius: 6px !important;
		border: 1px solid rgb(var(--fg) / 0.12);
		background: rgb(var(--fg) / 0.05);
		font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
		font-size: 10px;
		font-weight: 600;
		line-height: 1;
		color: rgb(var(--fg-muted));
		box-shadow: inset 0 -1px 0 rgb(0 0 0 / 0.25);
	}
</style>
