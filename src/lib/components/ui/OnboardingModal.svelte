<script lang="ts">
	import { onMount } from "svelte";
	import { fly } from "svelte/transition";
	import { quintOut } from "svelte/easing";
	import { Check, ChevronLeft, ChevronRight, Download, FolderInput, KeyRound, LoaderCircle, Package, Play, RefreshCw, Sparkles, AlertTriangle, User } from "lucide-svelte";
	import Button from "$lib/components/ui/Button.svelte";
	import MicrosoftLogo from "$lib/components/ui/MicrosoftLogo.svelte";
	import UniversalImporterModal from "$lib/components/instances/UniversalImporterModal.svelte";
	import { account } from "$lib/stores/account.svelte";
	import { profiles } from "$lib/stores/profiles.svelte";
	import { appState } from "$lib/stores/app.svelte";
	import { modpackInstallation } from "$lib/stores/modpackInstallation.svelte";
	import { gamingStats } from "$lib/stores/gamingStats.svelte";
	import { modsSearch } from "$lib/api/mods";
	import { profilesCreate } from "$lib/api/instances";
	import { launchGame, versionsListWithRetry } from "$lib/api/launch";
	import { authDevLogin } from "$lib/api/auth";
	import { handlePostLaunchActions } from "$lib/utils/launcherLifecycle";
	import type { ModSearchResultItem } from "$lib/api/types";
	import { useTranslation } from "$lib/i18n/useTranslation.svelte";

	let { onComplete, force = false }: { onComplete: () => void; force?: boolean } = $props();
	const i18n = useTranslation();
	const t = i18n.t;

	let ready = $state(false);
	let step = $state(0);
	let maxStep = $state(0);
	let dialogEl = $state<HTMLElement | null>(null);

	let packs = $state<ModSearchResultItem[]>([]);
	let packsLoading = $state(false);
	let packsError = $state("");
	let packsToken = 0;

	let installingPack = $state<ModSearchResultItem | null>(null);
	let installStartedAt = $state(0);
	let handledInstallProfileId = $state("");
	let creatingVanilla = $state(false);
	let actionError = $state("");
	let createdProfileId = $state<string | null>(null);

	let showImporter = $state(false);
	let importBaseline = $state<Set<string>>(new Set());

	let launching = $state(false);
	let launchError = $state("");
	let launched = $state(false);

	const stepLabels = $derived([t("onboarding.stepAccount"), t("onboarding.stepInstance"), t("onboarding.stepPlay")]);
	const installState = $derived(modpackInstallation.state);
	const installQueued = $derived(
		Boolean(installingPack) &&
			modpackInstallation.jobs.some(
				(job) => job.item.source === installingPack?.source && job.item.sourceId === installingPack?.sourceId && job.status === "queued",
			),
	);
	const installRunning = $derived(
		Boolean(installingPack) &&
			installState.busy &&
			installState.item?.source === installingPack?.source &&
			installState.item?.sourceId === installingPack?.sourceId,
	);
	const installBusy = $derived(installQueued || installRunning);
	const chosenProfile = $derived(
		profiles.list.find((profile) => profile.id === createdProfileId) ?? profiles.active ?? profiles.list[0] ?? null,
	);
	const downloadsFormatter = $derived(
		new Intl.NumberFormat(i18n.currentLanguage, { notation: "compact", maximumFractionDigits: 1 }),
	);

	onMount(() => {
		void (async () => {
			await profiles.refresh();
			if (!force && (profiles.list.length > 0 || account.value?.username)) {
				onComplete();
				return;
			}
			ready = true;
			void loadPacks();
		})();
	});

	$effect(() => {
		if (ready && dialogEl) dialogEl.focus();
	});

	$effect(() => {
		if (!installingPack || installState.busy || installState.startedAt < installStartedAt) return;
		if (installState.phase === "complete" && installState.profileId && installState.profileId !== handledInstallProfileId) {
			handledInstallProfileId = installState.profileId;
			createdProfileId = installState.profileId;
			installingPack = null;
			goToStep(2);
		} else if (installState.error) {
			actionError = installState.error;
			installingPack = null;
		}
	});

	function goToStep(next: number) {
		step = Math.min(2, Math.max(0, next));
		maxStep = Math.max(maxStep, step);
	}

	async function loadPacks() {
		const token = ++packsToken;
		packsLoading = true;
		packsError = "";
		try {
			const found = await modsSearch("", "", 6, 0, "modpack", "downloads", undefined, undefined, "all");
			if (token !== packsToken) return;
			packs = found;
		} catch (error) {
			if (token !== packsToken) return;
			packsError = String(error);
		} finally {
			if (token === packsToken) packsLoading = false;
		}
	}

	function openAccountLogin() {
		window.dispatchEvent(new Event("luxmc:open-account-login"));
	}

	async function installPack(pack: ModSearchResultItem) {
		if (installBusy || creatingVanilla) return;
		actionError = "";
		installingPack = pack;
		installStartedAt = Date.now();
		await modpackInstallation.start(pack, pack.title, 0, "Qualquer Versão");
		const active =
			modpackInstallation.jobs.some(
				(job) => job.item.source === pack.source && job.item.sourceId === pack.sourceId && (job.status === "queued" || job.status === "running"),
			) ||
			(modpackInstallation.state.busy &&
				modpackInstallation.state.item?.source === pack.source &&
				modpackInstallation.state.item?.sourceId === pack.sourceId);
		if (!active && installingPack === pack) installingPack = null;
	}

	async function createVanilla() {
		if (creatingVanilla || installBusy) return;
		creatingVanilla = true;
		actionError = "";
		try {
			const versions = await versionsListWithRetry();
			const mcVersion = versions.latestRelease;
			const created = await profilesCreate({
				name: t("onboarding.vanillaName", { version: mcVersion }),
				mcVersion,
				loader: "vanilla",
				icon: "grass",
			});
			profiles.add({
				id: created.id,
				name: created.name,
				icon: created.icon || "grass",
				mcVersion: created.mcVersion,
				loader: "vanilla",
				gameDir: created.gameDir,
				createdAt: new Date(created.createdAt).getTime(),
				updatedAt: new Date(created.updatedAt).getTime(),
			});
			profiles.activeId = created.id;
			createdProfileId = created.id;
			goToStep(2);
		} catch (error) {
			actionError = String(error);
		} finally {
			creatingVanilla = false;
		}
	}

	function openImporter() {
		importBaseline = new Set(profiles.list.map((profile) => profile.id));
		showImporter = true;
	}

	async function closeImporter() {
		showImporter = false;
		await profiles.refresh();
		const imported = profiles.list.find((profile) => !importBaseline.has(profile.id));
		if (imported) {
			profiles.activeId = imported.id;
			createdProfileId = imported.id;
			goToStep(2);
		}
	}

	function useExistingInstance() {
		if (!chosenProfile) return;
		profiles.activeId = chosenProfile.id;
		createdProfileId = chosenProfile.id;
		goToStep(2);
	}

	async function play() {
		const profile = chosenProfile;
		if (!profile || launching || appState.isLaunching || appState.isGameRunning) return;
		launching = true;
		launchError = "";
		appState.isLaunching = true;
		appState.launchingProfileId = profile.id;
		profiles.activeId = profile.id;
		try {
			let accountId = account.value?.uuid;
			if (!accountId) {
				const dev = await authDevLogin();
				accountId = dev.uuid;
			}
			const result = await launchGame({
				versionId: profile.mcVersion,
				accountId: accountId || "",
				profileId: profile.id,
				enableVulkan: profile.useVulkan === true,
				skinUrl: account.value?.skinUrl || null,
				skinVariant: account.value?.skinVariant === "alex" ? "slim" : "classic",
				capeUrl: account.value?.capeUrl || null,
			});
			gamingStats.onGameStart(profile.id);
			appState.activeGameDetails = { profileId: profile.id, name: profile.name, version: profile.mcVersion, loader: profile.loader };
			appState.isGameRunning = true;
			profiles.setLastPlayed(profile.id);
			void handlePostLaunchActions(result.pid);
			launched = true;
		} catch (error) {
			launchError = String(error);
		} finally {
			launching = false;
			appState.isLaunching = false;
			appState.launchingProfileId = null;
		}
	}
</script>

{#if ready}
	<div class="fixed inset-0 z-40 flex items-center justify-center bg-bg-overlay/80 p-4 backdrop-blur-md">
		<div
			bind:this={dialogEl}
			role="dialog"
			aria-modal="true"
			aria-labelledby="onboarding-title"
			tabindex="-1"
			class="animate-slide-up flex max-h-[min(820px,94vh)] w-full max-w-3xl flex-col overflow-hidden rounded-3xl border border-fg/10 bg-bg-elevated shadow-2xl outline-none"
		>
			<header class="border-b border-fg/10 px-6 py-5 sm:px-8">
				<p class="text-[11px] font-black uppercase tracking-[0.24em] text-brand-300">{t("onboarding.eyebrow")}</p>
				<h1 id="onboarding-title" class="mt-2 text-[28px] font-black leading-tight text-fg">{t("onboarding.title")}</h1>
				<p class="mt-1 text-[15px] text-fg-muted">{t("onboarding.subtitle")}</p>
				<nav aria-label={t("onboarding.progressLabel")} class="mt-5">
					<div class="grid grid-cols-3 gap-2">
						{#each stepLabels as label, index}
							<button
								type="button"
								disabled={index > maxStep}
								aria-current={step === index ? "step" : undefined}
								class="flex min-h-11 items-center gap-2.5 rounded-xl px-3 py-2 text-left text-sm font-bold transition-colors {step === index
									? 'bg-brand-500/15 text-brand-300'
									: index < step
										? 'text-success hover:bg-fg/5'
										: 'text-fg-muted enabled:hover:bg-fg/5 disabled:cursor-not-allowed disabled:opacity-60'}"
								onclick={() => goToStep(index)}
							>
								<span class="grid h-7 w-7 shrink-0 place-items-center rounded-full border border-current/30 text-[13px]">
									{#if index < step}<Check class="h-4 w-4" />{:else}{index + 1}{/if}
								</span>
								{label}
							</button>
						{/each}
					</div>
					<div class="mt-3 h-1.5 overflow-hidden rounded-full bg-fg/10" role="progressbar" aria-valuemin="1" aria-valuemax="3" aria-valuenow={step + 1} aria-label={t("onboarding.progressLabel")}>
						<div class="h-full rounded-full bg-brand-500 transition-[width] duration-300 ease-out" style="width: {((step + 1) / 3) * 100}%"></div>
					</div>
				</nav>
			</header>

			<div class="min-h-0 flex-1 overflow-y-auto px-6 py-6 sm:px-8">
				{#key step}
					<div in:fly={{ x: 24, duration: 220, easing: quintOut }}>
						{#if step === 0}
							<div class="flex items-start gap-4">
								<div class="grid h-14 w-14 shrink-0 place-items-center rounded-2xl border border-brand-400/25 bg-brand-500/10 text-brand-300"><KeyRound class="h-6 w-6" /></div>
								<div>
									<h2 class="text-xl font-bold text-fg">{t("onboarding.accountTitle")}</h2>
									<p class="mt-1 text-[15px] leading-6 text-fg-muted">{t("onboarding.accountBody")}</p>
								</div>
							</div>
							<div class="mt-6 rounded-2xl border border-fg/10 bg-bg-subtle p-5">
								{#if account.value?.username}
									<div class="flex flex-wrap items-center gap-4">
										{#if account.value.avatarUrl}
											<img src={account.value.avatarUrl} alt="" class="h-14 w-14 rounded-2xl border border-fg/10 object-cover" />
										{:else}
											<div class="grid h-14 w-14 place-items-center rounded-2xl border border-brand-400/25 bg-brand-500/10 text-brand-300"><User class="h-6 w-6" /></div>
										{/if}
										<div class="min-w-0 flex-1">
											<p class="flex items-center gap-2 text-base font-bold text-success"><Check class="h-5 w-5 shrink-0" />{t("onboarding.accountConnected", { name: account.value.username })}</p>
											<p class="mt-0.5 truncate text-sm text-fg-muted">{account.value.username}</p>
										</div>
										<Button variant="secondary" size="lg" onclick={openAccountLogin}>{t("onboarding.accountAddAnother")}</Button>
									</div>
								{:else}
									<p class="text-[15px] font-semibold text-fg">{t("onboarding.accountNone")}</p>
									<Button variant="microsoft" size="xl" block class="mt-4" onclick={openAccountLogin}>
										<MicrosoftLogo size={20} />{t("onboarding.accountConnect")}
									</Button>
									<p class="mt-3 text-sm leading-6 text-fg-muted">{t("onboarding.accountOfflineNote")}</p>
								{/if}
							</div>
						{:else if step === 1}
							<div class="flex items-start gap-4">
								<div class="grid h-14 w-14 shrink-0 place-items-center rounded-2xl border border-brand-400/25 bg-brand-500/10 text-brand-300"><Package class="h-6 w-6" /></div>
								<div>
									<h2 class="text-xl font-bold text-fg">{t("onboarding.instanceTitle")}</h2>
									<p class="mt-1 text-[15px] leading-6 text-fg-muted">{t("onboarding.instanceBody")}</p>
								</div>
							</div>

							{#if chosenProfile && !createdProfileId}
								<div class="mt-6 flex flex-wrap items-center gap-3 rounded-2xl border border-brand-400/30 bg-brand-500/10 p-4">
									<p class="min-w-0 flex-1 text-[15px] font-semibold text-fg">{t("onboarding.alreadyHave", { name: chosenProfile.name })}</p>
									<Button variant="primary" size="lg" onclick={useExistingInstance}>{t("onboarding.useExisting")}<ChevronRight class="h-5 w-5" /></Button>
								</div>
							{/if}

							{#if actionError}
								<p role="alert" class="mt-6 flex items-start gap-2.5 rounded-2xl border border-danger/30 bg-danger/10 px-4 py-3 text-sm leading-6 text-danger">
									<AlertTriangle class="mt-0.5 h-4 w-4 shrink-0" />{actionError}
								</p>
							{/if}

							<h3 class="mt-7 text-base font-bold text-fg">{t("onboarding.packHeading")}</h3>
							{#if packsLoading}
								<div class="mt-3 grid gap-3 sm:grid-cols-2" aria-busy="true">
									{#each [0, 1, 2, 3] as placeholder}
										<div class="animate-pulse rounded-2xl border border-fg/10 bg-bg-subtle p-4">
											<div class="flex items-center gap-3">
												<div class="h-14 w-14 rounded-xl bg-fg/10"></div>
												<div class="flex-1 space-y-2"><div class="h-4 w-2/3 rounded bg-fg/10"></div><div class="h-3 w-1/3 rounded bg-fg/10"></div></div>
											</div>
											<div class="mt-4 h-12 rounded-xl bg-fg/10"></div>
										</div>
									{/each}
								</div>
								<p class="mt-3 flex items-center gap-2 text-sm text-fg-muted"><LoaderCircle class="h-4 w-4 animate-spin" />{t("onboarding.packLoading")}</p>
							{:else if packsError}
								<div class="mt-3 rounded-2xl border border-fg/10 bg-bg-subtle p-5">
									<p role="alert" class="text-sm leading-6 text-danger">{t("onboarding.packError", { error: packsError })}</p>
									<Button variant="secondary" size="lg" class="mt-4" onclick={() => void loadPacks()}><RefreshCw class="h-5 w-5" />{t("onboarding.packRetry")}</Button>
								</div>
							{:else if packs.length === 0}
								<p class="mt-3 rounded-2xl border border-fg/10 bg-bg-subtle p-5 text-[15px] text-fg-muted">{t("onboarding.packEmpty")}</p>
							{:else}
								<div class="mt-3 grid gap-3 sm:grid-cols-2">
									{#each packs as pack (pack.source + pack.sourceId)}
										{@const isInstalling = installingPack?.source === pack.source && installingPack?.sourceId === pack.sourceId}
										<article class="flex flex-col rounded-2xl border bg-bg-subtle p-4 {isInstalling ? 'border-brand-400/50' : 'border-fg/10'}">
											<div class="flex items-start gap-3">
												{#if pack.iconUrl}
													<img src={pack.iconUrl} alt="" class="h-14 w-14 shrink-0 rounded-xl border border-fg/10 object-cover" loading="lazy" />
												{:else}
													<div class="grid h-14 w-14 shrink-0 place-items-center rounded-xl border border-fg/10 bg-fg/5 text-brand-300"><Package class="h-6 w-6" /></div>
												{/if}
												<div class="min-w-0 flex-1">
													<h4 class="truncate text-[15px] font-bold text-fg" title={pack.title}>{pack.title}</h4>
													<p class="mt-0.5 flex items-center gap-1.5 text-[13px] text-fg-muted">
														<Download class="h-3.5 w-3.5" />{t("onboarding.packDownloads", { count: downloadsFormatter.format(pack.downloads) })}
														{#if pack.author}<span aria-hidden="true">·</span><span class="truncate">{pack.author}</span>{/if}
													</p>
												</div>
											</div>
											<p class="mt-3 line-clamp-2 min-h-10 text-sm leading-5 text-fg-muted">{pack.description}</p>
											{#if isInstalling && installBusy}
												<div class="mt-4">
													<div class="h-2 overflow-hidden rounded-full bg-fg/10" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow={installRunning && installState.percent >= 0 ? Math.round(installState.percent) : undefined} aria-label={t("onboarding.packInstalling", { name: pack.title })}>
														<div class="h-full rounded-full bg-brand-500 transition-[width] duration-300 ease-out {installQueued || installState.percent < 0 ? 'w-1/3 animate-pulse' : ''}" style={installRunning && installState.percent >= 0 ? `width: ${Math.min(100, installState.percent)}%` : undefined}></div>
													</div>
													<p class="mt-2 flex items-center gap-2 text-sm font-semibold text-brand-300">
														<LoaderCircle class="h-4 w-4 shrink-0 animate-spin" />
														{installQueued ? t("onboarding.packQueued") : installState.text || t("onboarding.packInstalling", { name: pack.title })}
														{#if installRunning && installState.percent >= 0}<span class="tabular-nums">{Math.round(installState.percent)}%</span>{/if}
													</p>
												</div>
											{:else}
												<Button variant="primary" size="lg" block class="mt-4" disabled={installBusy || creatingVanilla} onclick={() => void installPack(pack)}>
													<Download class="h-5 w-5" />{t("onboarding.packInstall")}
												</Button>
											{/if}
										</article>
									{/each}
								</div>
								{#if installBusy}
									<p class="mt-3 text-sm leading-6 text-fg-muted">{t("onboarding.packInstallNote")}</p>
								{/if}
							{/if}

							<div class="my-6 flex items-center gap-3" aria-hidden="true">
								<span class="h-px flex-1 bg-fg/10"></span>
								<span class="text-xs font-black uppercase tracking-[0.18em] text-fg-muted">{t("onboarding.orDivider")}</span>
								<span class="h-px flex-1 bg-fg/10"></span>
							</div>

							<div class="grid gap-3 sm:grid-cols-2">
								<section class="flex flex-col rounded-2xl border border-fg/10 bg-bg-subtle p-5">
									<div class="grid h-12 w-12 place-items-center rounded-2xl border border-brand-400/25 bg-brand-500/10 text-brand-300"><Sparkles class="h-5 w-5" /></div>
									<h3 class="mt-3 text-base font-bold text-fg">{t("onboarding.vanillaTitle")}</h3>
									<p class="mt-1 flex-1 text-sm leading-6 text-fg-muted">{t("onboarding.vanillaBody")}</p>
									<Button variant="secondary" size="lg" block class="mt-4" disabled={creatingVanilla || installBusy} onclick={() => void createVanilla()}>
										{#if creatingVanilla}<LoaderCircle class="h-5 w-5 animate-spin" />{t("onboarding.vanillaCreating")}{:else}{t("onboarding.vanillaCreate")}{/if}
									</Button>
								</section>
								<section class="flex flex-col rounded-2xl border border-fg/10 bg-bg-subtle p-5">
									<div class="grid h-12 w-12 place-items-center rounded-2xl border border-brand-400/25 bg-brand-500/10 text-brand-300"><FolderInput class="h-5 w-5" /></div>
									<h3 class="mt-3 text-base font-bold text-fg">{t("onboarding.importTitle")}</h3>
									<p class="mt-1 flex-1 text-sm leading-6 text-fg-muted">{t("onboarding.importBody")}</p>
									<Button variant="secondary" size="lg" block class="mt-4" disabled={installBusy || creatingVanilla} onclick={openImporter}>
										{t("onboarding.importOpen")}
									</Button>
								</section>
							</div>
						{:else}
							<div class="flex items-start gap-4">
								<div class="grid h-14 w-14 shrink-0 place-items-center rounded-2xl border border-brand-400/25 bg-brand-500/10 text-brand-300"><Play class="h-6 w-6" /></div>
								<div>
									<h2 class="text-xl font-bold text-fg">{t("onboarding.playTitle")}</h2>
									<p class="mt-1 text-[15px] leading-6 text-fg-muted">
										{chosenProfile ? t("onboarding.playBody", { name: chosenProfile.name }) : t("onboarding.playNoInstance")}
									</p>
								</div>
							</div>

							{#if chosenProfile}
								<div class="mt-6 rounded-2xl border border-fg/10 bg-bg-subtle p-5">
									<div class="flex flex-wrap items-center gap-4">
										{#if chosenProfile.icon && (chosenProfile.icon.startsWith("https://") || chosenProfile.icon.startsWith("/"))}
											<img src={chosenProfile.icon} alt="" class="h-16 w-16 rounded-2xl border border-fg/10 object-cover" />
										{:else}
											<div class="grid h-16 w-16 place-items-center rounded-2xl border border-brand-400/25 bg-brand-500/10 text-brand-300"><Package class="h-7 w-7" /></div>
										{/if}
										<div class="min-w-0 flex-1">
											<p class="truncate text-lg font-bold text-fg" title={chosenProfile.name}>{chosenProfile.name}</p>
											<p class="mt-0.5 text-sm capitalize text-fg-muted">Minecraft {chosenProfile.mcVersion} · {chosenProfile.loader}</p>
										</div>
									</div>
									{#if launched}
										<p role="status" class="mt-5 flex items-center gap-2.5 rounded-xl border border-success/30 bg-success/10 px-4 py-3.5 text-[15px] font-semibold text-success">
											<Check class="h-5 w-5 shrink-0" />{t("onboarding.playLaunched", { name: chosenProfile.name })}
										</p>
									{:else}
										<Button variant="play" size="xl" block class="mt-5" disabled={launching || appState.isLaunching || appState.isGameRunning} onclick={() => void play()}>
											{#if launching}<LoaderCircle class="h-6 w-6 animate-spin" />{t("onboarding.playLaunching")}{:else}<Play class="h-6 w-6" />{t("onboarding.playButton")}{/if}
										</Button>
									{/if}
									{#if launchError}
										<p role="alert" class="mt-4 flex items-start gap-2.5 rounded-xl border border-danger/30 bg-danger/10 px-4 py-3 text-sm leading-6 text-danger">
											<AlertTriangle class="mt-0.5 h-4 w-4 shrink-0" />{launchError}
										</p>
									{/if}
								</div>
								<p class="mt-4 text-sm leading-6 text-fg-muted">{t("onboarding.playJavaNote")}</p>
								{#if !account.value?.username}
									<div class="mt-4 flex flex-wrap items-center gap-3 rounded-2xl border border-fg/10 bg-bg-subtle p-4">
										<p class="min-w-0 flex-1 text-sm leading-6 text-fg-muted">{t("onboarding.playAccountNote")}</p>
										<Button variant="secondary" size="lg" onclick={openAccountLogin}><MicrosoftLogo size={18} />{t("onboarding.accountConnect")}</Button>
									</div>
								{/if}
							{:else}
								<Button variant="primary" size="lg" class="mt-6" onclick={() => goToStep(1)}>
									<ChevronLeft class="h-5 w-5" />{t("onboarding.playBackToInstance")}
								</Button>
							{/if}
						{/if}
					</div>
				{/key}
			</div>

			<footer class="flex flex-wrap items-center justify-between gap-3 border-t border-fg/10 px-6 py-4 sm:px-8">
				<Button variant="ghost" size="lg" onclick={onComplete}>{t("onboarding.skip")}</Button>
				<div class="flex items-center gap-2">
					<Button variant="secondary" size="lg" disabled={step === 0} onclick={() => goToStep(step - 1)}>
						<ChevronLeft class="h-5 w-5" />{t("onboarding.back")}
					</Button>
					{#if step < 2}
						<Button
							variant="primary"
							size="lg"
							disabled={step === 1 && !chosenProfile}
							onclick={() => goToStep(step + 1)}
						>
							{t("onboarding.continue")}<ChevronRight class="h-5 w-5" />
						</Button>
					{:else}
						<Button variant="primary" size="lg" onclick={onComplete}>
							<Check class="h-5 w-5" />{launched ? t("onboarding.doneExplore") : t("onboarding.finish")}
						</Button>
					{/if}
				</div>
			</footer>
		</div>
	</div>
	{#if showImporter}
		<UniversalImporterModal open={true} onClose={() => void closeImporter()} />
	{/if}
{/if}
