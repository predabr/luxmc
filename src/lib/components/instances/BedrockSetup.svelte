<script lang="ts">
	import { onMount } from "svelte";
	import { open } from "@tauri-apps/plugin-dialog";
	import { openUrl } from "@tauri-apps/plugin-opener";
	import { bedrockConnect, bedrockAdd, bedrockOpen, bedrockVersions, type BedrockVersion } from "$lib/api/bedrock";
	import { bedrock } from "$lib/stores/bedrock.svelte";
	import { button } from "$lib/components/ui/button";
	import {
		FolderOpen,
		Plus,
		RefreshCw,
		ExternalLink,
		LoaderCircle,
		Search,
		Check,
		ChevronDown,
		ChevronUp,
		ShieldCheck,
		ShieldAlert
	} from "lucide-svelte";

	let { onCreated }: { onCreated?: () => void } = $props();
	let busy = $state(false);
	let failure = $state("");
	let selected = $state("");
	let name = $state("");
	let legacy = $state(false);
	let versions = $state<BedrockVersion[]>([]);
	let loadingVersions = $state(true);
	let versionError = $state("");
	let channel = $state("release");
	let remoteVersion = $state("");
	let search = $state("");
	const available = $derived(versions.filter((version) => version.channel === channel));
	const filtered = $derived(
		available.filter((version) => version.version.toLowerCase().includes(search.trim().toLowerCase()))
	);
	const remoteChosen = $derived(available.find((version) => version.id === remoteVersion));
	const items = $derived(
		bedrock.value?.installations.filter(
			(item) =>
				!bedrock.value?.instances.some(
					(instance) => instance.installationId === item.id && instance.profileId === item.profileId
				)
		) ?? []
	);
	const chosen = $derived(items.find((item) => JSON.stringify([item.profileId, item.id]) === selected));

	async function loadVersions() {
		loadingVersions = true;
		versionError = "";
		try {
			versions = (await bedrockVersions()) ?? [];
		} catch (error) {
			versionError = String(error);
		} finally {
			loadingVersions = false;
		}
	}

	$effect(() => {
		if (!available.some((version) => version.id === remoteVersion)) remoteVersion = available[0]?.id ?? "";
	});
	onMount(() => {
		void bedrock.refresh();
		void loadVersions();
	});

	async function run(action: () => Promise<unknown>) {
		busy = true;
		failure = "";
		try {
			await action();
		} catch (error) {
			failure = String(error);
		} finally {
			busy = false;
		}
	}

	async function connect() {
		const executable = await open({
			title: "Selecionar BedrockLauncher.exe",
			multiple: false,
			filters: [{ name: "BedrockLauncher", extensions: ["exe"] }]
		});
		if (typeof executable !== "string") return;
		const directory = await open({
			title: "Pasta do BedrockLauncher que contém user_profile.json",
			directory: true,
			multiple: false
		});
		if (typeof directory !== "string") return;
		await bedrockConnect(executable, directory);
		await bedrock.refresh();
	}

	async function create() {
		if (!chosen) return;
		await bedrockAdd(name.trim() || chosen.name, chosen.profileId, chosen.id);
		await bedrock.refresh();
		onCreated?.();
	}
</script>

<div class="space-y-4">
	<div class="flex items-start gap-4 rounded-2xl border border-info/30 bg-bg-subtle/75 p-4">
		<div class="grid h-12 w-12 shrink-0 place-items-center rounded-xl border border-info/30 bg-info/10 p-2">
			<img
				src="/bedrock_block.png"
				alt="Minecraft Bedrock Edition"
				class="h-8 w-8 object-contain [image-rendering:pixelated]"
			/>
		</div>
		<div class="min-w-0 flex-1">
			<div class="flex flex-wrap items-center gap-2">
				<h4 class="text-sm font-bold tracking-tight text-fg">Minecraft Bedrock para Windows</h4>
				<span class="inline-flex items-center gap-1 rounded-md border border-info/30 bg-info/12 px-2 py-0.5 text-[10px] font-bold uppercase tracking-wider text-info">
					<ShieldCheck class="h-3 w-3" />
					Pacote Oficial Microsoft
				</span>
			</div>
			<p class="mt-1 text-xs leading-relaxed text-fg-muted">
				Baixe e gerencie versões oficiais do Minecraft Bedrock diretamente no Luxmc com backup automático de mundos e suporte a cross-play.
			</p>
		</div>
	</div>

	<div role="note" class="flex items-start gap-3 rounded-2xl border border-warning/40 bg-warning/10 p-4">
		<div class="grid h-9 w-9 shrink-0 place-items-center rounded-xl border border-warning/35 bg-warning/15 text-warning">
			<ShieldAlert class="h-4 w-4" />
		</div>
		<div class="min-w-0 space-y-0.5">
			<h5 class="text-xs font-bold uppercase tracking-wider text-warning">Conta oficial Microsoft obrigatória</h5>
			<p class="text-xs leading-relaxed text-fg/85">
				O Bedrock Edition baixado aqui é o pacote oficial da Microsoft Store. Para jogar a versão completa, é <strong>obrigatório</strong> possuir o jogo comprado ou Xbox Game Pass ativo na sua conta oficial da Microsoft.
			</p>
		</div>
	</div>

	{#if bedrock.value && !bedrock.value.supported}
		<p role="status" class="rounded-2xl border border-fg/10 bg-bg-subtle/50 p-4 text-xs text-fg-muted">
			Minecraft Bedrock para PC está disponível apenas no Windows.
		</p>
	{:else}
		<section class="overflow-hidden rounded-2xl border border-fg/10 bg-bg-subtle/55">
			<div class="flex flex-wrap items-center justify-between gap-2 border-b border-fg/[0.08] bg-bg-elevated/60 px-4 py-3">
				<div class="flex items-center gap-2">
					<h5 class="text-xs font-bold uppercase tracking-[0.12em] text-fg-muted">Versões do Bedrock</h5>
					<span class="rounded-md bg-fg/10 px-2 py-0.5 font-mono text-[10px] text-fg-muted">{available.length}</span>
				</div>
				<div class="flex items-center gap-2">
					<div class="inline-flex gap-1 rounded-xl border border-fg/10 bg-bg/60 p-1" role="group" aria-label="Canal do Bedrock">
						{#each [["release", "Estáveis"], ["preview", "Preview"], ["beta", "Betas"]] as option}
							<button
								type="button"
								class="bedrock-channel cursor-pointer rounded-lg px-2.5 py-1 text-[11px] font-semibold transition-all {channel === option[0]
									? 'bg-brand-500 text-brand-foreground shadow-sm'
									: 'text-fg-muted hover:text-fg'}"
								aria-pressed={channel === option[0]}
								disabled={bedrock.installing}
								onclick={() => (channel = option[0])}
							>
								<span>{option[1]}</span>
							</button>
						{/each}
					</div>
					<button
						type="button"
						aria-label="Atualizar catálogo Bedrock"
						class="grid h-8 w-8 cursor-pointer place-items-center rounded-xl border border-fg/10 bg-bg/60 text-fg-muted transition-colors hover:border-fg/25 hover:text-fg disabled:opacity-40"
						disabled={loadingVersions || bedrock.installing}
						onclick={loadVersions}
					>
						<RefreshCw class="h-3.5 w-3.5 {loadingVersions ? 'animate-spin' : ''}" />
					</button>
				</div>
			</div>

			<div class="space-y-3.5 p-4">
				{#if loadingVersions}
					<p role="status" class="flex items-center justify-center gap-2 py-6 text-xs text-fg-muted">
						<LoaderCircle class="h-4 w-4 animate-spin text-brand-400" />
						Carregando versões…
					</p>
				{:else if versionError}
					<p role="alert" class="rounded-xl border border-danger/30 bg-danger/10 p-3 text-xs text-danger">{versionError}</p>
				{:else if available.length}
					<label class="relative block">
						<span class="sr-only">Buscar versão Bedrock</span>
						<Search class="pointer-events-none absolute left-3 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-fg-subtle" />
						<input
							aria-label="Buscar versão Bedrock"
							class="h-10 w-full rounded-xl border border-fg/10 bg-bg/75 pl-9 pr-3 text-xs font-medium text-fg outline-none placeholder:text-fg-subtle focus:border-brand-400"
							bind:value={search}
							placeholder="Buscar versão, por exemplo 1.21..."
							disabled={bedrock.installing}
						/>
					</label>

					<div
						role="listbox"
						aria-label="Versões disponíveis do Bedrock"
						class="custom-scrollbar grid max-h-48 grid-cols-2 gap-1.5 overflow-y-auto rounded-xl border border-fg/10 bg-bg/50 p-2 sm:grid-cols-3"
					>
						{#each filtered as version (version.id)}
							{@const isPicked = remoteVersion === version.id}
							<button
								type="button"
								role="option"
								aria-selected={isPicked}
								class="flex cursor-pointer items-center justify-between gap-2 rounded-xl border px-3 py-2 text-left text-xs transition-all {isPicked
									? 'border-brand-400/70 bg-brand-500/15 font-bold text-fg'
									: 'border-fg/[0.07] bg-bg-elevated/70 text-fg-muted hover:border-fg/20 hover:text-fg'}"
								disabled={bedrock.installing}
								onclick={() => (remoteVersion = version.id)}
							>
								<div class="min-w-0">
									<span class="block truncate font-mono">{version.version}</span>
									<span class="block text-[10px] opacity-65">{version.packageType}</span>
								</div>
								{#if isPicked}
									<Check class="h-3.5 w-3.5 shrink-0 text-brand-400 stroke-[3]" />
								{/if}
							</button>
						{:else}
							<p class="col-span-full py-4 text-center text-xs text-fg-muted">Nenhuma versão corresponde à busca.</p>
						{/each}
					</div>

					<label class="block space-y-1.5">
						<span class="block text-[11px] font-bold uppercase tracking-[0.12em] text-fg-muted">Nome da instância</span>
						<input
							aria-label="Nome da instância Bedrock"
							class="h-10 w-full rounded-xl border border-fg/12 bg-bg/75 px-3.5 text-xs font-semibold text-fg outline-none focus:border-brand-400"
							bind:value={name}
							maxlength="80"
							placeholder={`Bedrock ${remoteChosen?.version ?? ""}`}
							disabled={bedrock.installing}
						/>
					</label>

					<p class="text-[11px] leading-relaxed text-fg-subtle">
						Contas offline do Luxmc podem organizar a biblioteca. Para jogar, sua conta da Microsoft Store precisa possuir Minecraft.
					</p>

					<button
						type="button"
						class={button({ variant: "primary", size: "md", block: true, class: "rounded-xl" })}
						disabled={busy || bedrock.installing || !remoteChosen}
						aria-busy={busy || bedrock.installing}
						onclick={() =>
							run(async () => {
								if (!remoteChosen) return;
								await bedrock.install(remoteChosen.id, name.trim() || `Bedrock ${remoteChosen.version}`);
								onCreated?.();
							})}
					>
						{#if busy || bedrock.installing}
							<LoaderCircle class="h-4 w-4 animate-spin" />
							Instalando…
						{:else}
							<Plus class="h-4 w-4 stroke-[2.5]" />
							Instalar versão
						{/if}
					</button>
				{:else}
					<p class="py-4 text-center text-xs text-fg-muted">Não há versões disponíveis neste canal.</p>
				{/if}
			</div>
		</section>

		<div class="overflow-hidden rounded-2xl border border-fg/10 bg-bg-subtle/40">
			<button
				type="button"
				class="flex w-full cursor-pointer items-center justify-between px-4 py-3 text-left text-xs font-semibold text-fg-muted transition-colors hover:text-fg"
				aria-expanded={legacy}
				onclick={() => (legacy = !legacy)}
			>
				<span>Importação opcional de versões antigas</span>
				{#if legacy}
					<ChevronUp class="h-4 w-4" />
				{:else}
					<ChevronDown class="h-4 w-4" />
				{/if}
			</button>

			{#if legacy}
				<div class="flex flex-wrap gap-2 border-t border-fg/10 p-3.5">
					<button
						type="button"
						class={button({ variant: "secondary", size: "sm" })}
						disabled={busy}
						onclick={() => run(() => bedrock.refresh())}
					>
						<RefreshCw class="h-3.5 w-3.5 {busy ? 'animate-spin' : ''}" />
						Atualizar jogos instalados
					</button>
					<button
						type="button"
						class={button({ variant: "secondary", size: "sm" })}
						disabled={busy}
						onclick={() => run(connect)}
					>
						<FolderOpen class="h-3.5 w-3.5" />
						{bedrock.value?.provider ? "Reconectar provedor" : "Conectar BedrockLauncher"}
					</button>
					<button
						type="button"
						class={button({ variant: "secondary", size: "sm" })}
						disabled={busy}
						onclick={() => run(() => openUrl("https://bedrocklauncher.github.io/"))}
					>
						<ExternalLink class="h-3.5 w-3.5" />
						Obter BedrockLauncher
					</button>
					{#if bedrock.value?.provider}
						<button
							type="button"
							class={button({ variant: "secondary", size: "sm" })}
							disabled={busy}
							onclick={() => run(() => bedrockOpen())}
						>
							Abrir provedor
						</button>
					{/if}
				</div>
			{/if}
		</div>

		{#if items.length}
			<div class="space-y-3 rounded-2xl border border-fg/10 bg-bg-subtle/50 p-4">
				<p class="text-xs text-fg-muted">Selecione uma edição instalada para adicionar à sua biblioteca.</p>
				<label class="block space-y-1.5 text-xs text-fg">
					<span>Instalação</span>
					<select
						class="w-full rounded-xl border border-fg/12 bg-bg-elevated p-2.5 text-xs text-fg"
						bind:value={selected}
						disabled={busy}
					>
						<option value="">Escolha uma instalação</option>
						{#each items as item (JSON.stringify([item.profileId, item.id]))}
							<option value={JSON.stringify([item.profileId, item.id])}>{item.profileName} · {item.name}</option>
						{/each}
					</select>
				</label>
				<label class="block space-y-1.5 text-xs text-fg">
					<span>Nome na biblioteca</span>
					<input
						class="w-full rounded-xl border border-fg/12 bg-bg-elevated p-2.5 text-xs text-fg"
						bind:value={name}
						placeholder={chosen?.name ?? "Minha instalação Bedrock"}
						maxlength="80"
						disabled={busy}
					/>
				</label>
				{#if chosen?.directory}
					<p class="break-all text-[11px] text-fg-subtle">Pasta própria: {chosen.directory}</p>
				{/if}
				<button
					type="button"
					class={button({ variant: "primary", size: "sm" })}
					disabled={busy || !chosen}
					onclick={() => run(create)}
				>
					<Plus class="h-4 w-4" />
					Adicionar à biblioteca
				</button>
			</div>
		{/if}
	{/if}

	{#if failure || bedrock.error || bedrock.value?.warning}
		<p role="alert" class="rounded-xl border border-danger/30 bg-danger/10 p-3 text-xs text-danger">
			{failure || bedrock.error || bedrock.value?.warning}
		</p>
	{/if}
</div>
