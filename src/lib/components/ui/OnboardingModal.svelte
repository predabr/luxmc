<script lang="ts">
	import { onMount } from "svelte";
	import { Check, ChevronLeft, ChevronRight, Coffee, KeyRound, LoaderCircle, Mic, RefreshCw } from "lucide-svelte";
	import JavaManagerModal from "$lib/components/ui/JavaManagerModal.svelte";
	import { javaScan } from "$lib/api/java";
	import type { JavaInstallStatus } from "$lib/api/types";
	import { account } from "$lib/stores/account.svelte";

	let { onComplete }: { onComplete: () => void } = $props();
	let step = $state(0);
	let runtimes = $state<JavaInstallStatus[]>([]);
	let javaLoading = $state(true);
	let javaError = $state("");
	let showJavaManager = $state(false);
	const steps = ["Java", "Conta", "Permissões"];
	const installedRuntimeCount = $derived(runtimes.filter((runtime) => runtime.installed).length);

	onMount(() => void scanJava());

	async function scanJava() {
		javaLoading = true;
		javaError = "";
		try {
			runtimes = (await javaScan()).runtimes;
		} catch (error) {
			javaError = String(error);
		} finally {
			javaLoading = false;
		}
	}

	function openAccountLogin() {
		window.dispatchEvent(new Event("luxmc:open-account-login"));
	}
</script>

<div class="fixed inset-0 z-40 flex items-center justify-center bg-bg-overlay/80 p-4 backdrop-blur-md">
	<div role="dialog" aria-modal="true" aria-labelledby="onboarding-title" tabindex="-1" class="flex max-h-[min(760px,92vh)] w-full max-w-2xl flex-col overflow-hidden rounded-3xl border border-fg/10 bg-bg-elevated shadow-2xl">
		<header class="border-b border-fg/10 px-6 py-5 sm:px-8">
			<p class="text-[10px] font-black uppercase tracking-[0.24em] text-brand-300">Primeiros passos</p>
			<h1 id="onboarding-title" class="mt-2 text-2xl font-black text-fg">Prepare o Luxmc</h1>
			<p class="mt-1 text-sm text-fg-muted">Configure o básico agora. Você pode mudar tudo depois.</p>
			<nav aria-label="Etapas da configuração" class="mt-5 grid grid-cols-3 gap-2">
				{#each steps as label, index}
					<button type="button" class="flex items-center gap-2 rounded-xl px-3 py-2 text-left text-xs font-bold transition-colors {step === index ? 'bg-brand-500/15 text-brand-300' : index < step ? 'text-success' : 'text-fg-muted'}" onclick={() => step = index}>
						<span class="grid h-6 w-6 shrink-0 place-items-center rounded-full border border-current/30">{#if index < step}<Check class="h-3.5 w-3.5" />{:else}{index + 1}{/if}</span>
						{label}
					</button>
				{/each}
			</nav>
		</header>

		<div class="min-h-0 flex-1 overflow-y-auto px-6 py-6 sm:px-8">
			{#if step === 0}
				<div class="flex items-start gap-4">
					<div class="grid h-12 w-12 shrink-0 place-items-center rounded-2xl border border-brand-400/25 bg-brand-500/10 text-brand-300"><Coffee class="h-5 w-5" /></div>
					<div>
						<h2 class="text-lg font-bold text-fg">Java para iniciar o jogo</h2>
						<p class="mt-1 text-sm leading-6 text-fg-muted">O Luxmc instala automaticamente a versão compatível quando você inicia uma instância. Você também pode conferir ou instalar runtimes manualmente.</p>
					</div>
				</div>
				<div class="mt-6 rounded-2xl border border-fg/10 bg-bg-subtle p-4">
					{#if javaLoading}
						<p class="flex items-center gap-2 text-sm text-fg-muted"><LoaderCircle class="h-4 w-4 animate-spin" />Verificando runtimes Java…</p>
					{:else if javaError}
						<p role="alert" class="text-sm text-danger">Não foi possível verificar o Java: {javaError}</p>
						<button type="button" class="mt-3 inline-flex items-center gap-2 text-xs font-bold text-brand-300 hover:text-brand-200" onclick={() => void scanJava()}><RefreshCw class="h-3.5 w-3.5" />Tentar novamente</button>
					{:else if installedRuntimeCount > 0}
						<p class="flex items-center gap-2 text-sm font-semibold text-success"><Check class="h-4 w-4" />{installedRuntimeCount} runtime{installedRuntimeCount === 1 ? "" : "s"} Java disponível{installedRuntimeCount === 1 ? "" : "is"}</p>
					{:else}
						<p class="text-sm text-fg-muted">Nenhum runtime Java detectado. O launcher pode instalar o necessário automaticamente ao iniciar o jogo.</p>
					{/if}
					<button type="button" class="mt-4 rounded-xl border border-fg/15 px-3 py-2 text-xs font-bold text-fg transition hover:bg-fg/5" onclick={() => showJavaManager = true}>Abrir gerenciador Java</button>
				</div>
			{:else if step === 1}
				<div class="flex items-start gap-4">
					<div class="grid h-12 w-12 shrink-0 place-items-center rounded-2xl border border-brand-400/25 bg-brand-500/10 text-brand-300"><KeyRound class="h-5 w-5" /></div>
					<div>
						<h2 class="text-lg font-bold text-fg">Sua conta Minecraft</h2>
						<p class="mt-1 text-sm leading-6 text-fg-muted">Entre com uma conta Microsoft que tenha Minecraft para PC para iniciar partidas online. Você também pode explorar o launcher sem entrar.</p>
					</div>
				</div>
				<div class="mt-6 rounded-2xl border border-fg/10 bg-bg-subtle p-4">
					{#if account.value?.username}
						<p class="flex items-center gap-2 text-sm font-semibold text-success"><Check class="h-4 w-4" />Conectado como {account.value.username}</p>
					{:else}
					<p class="text-sm text-fg-muted">Nenhuma conta conectada.</p>
				{/if}
					<button type="button" class="mt-4 rounded-xl border border-fg/15 px-3 py-2 text-xs font-bold text-fg transition hover:bg-fg/5" onclick={openAccountLogin}>{account.value ? "Adicionar outra conta" : "Conectar conta"}</button>
				</div>
			{:else}
				<div class="flex items-start gap-4">
					<div class="grid h-12 w-12 shrink-0 place-items-center rounded-2xl border border-brand-400/25 bg-brand-500/10 text-brand-300"><Mic class="h-5 w-5" /></div>
					<div>
						<h2 class="text-lg font-bold text-fg">Permissões no momento certo</h2>
						<p class="mt-1 text-sm leading-6 text-fg-muted">O Luxmc solicita acesso ao microfone ou à captura de tela quando você iniciar uma chamada ou compartilhar a tela. Arquivos são escolhidos por você nas janelas de seleção do sistema.</p>
						<p class="mt-3 text-sm font-semibold text-fg">Nenhuma permissão é solicitada durante este onboarding.</p>
					</div>
				</div>
			{/if}
		</div>

		<footer class="flex items-center justify-between gap-3 border-t border-fg/10 px-6 py-4 sm:px-8">
			<button type="button" class="text-xs font-semibold text-fg-muted transition hover:text-fg" onclick={onComplete}>Pular configuração</button>
			<div class="flex items-center gap-2">
				<button type="button" disabled={step === 0} class="grid h-9 w-9 place-items-center rounded-xl border border-fg/10 text-fg-muted transition hover:bg-fg/5 disabled:cursor-not-allowed disabled:opacity-40" aria-label="Etapa anterior" onclick={() => step = Math.max(0, step - 1)}><ChevronLeft class="h-4 w-4" /></button>
				{#if step < steps.length - 1}
					<button type="button" class="inline-flex h-9 items-center gap-2 rounded-xl bg-brand-500 px-4 text-xs font-black text-white transition hover:bg-brand-400" onclick={() => step += 1}>Continuar<ChevronRight class="h-4 w-4" /></button>
				{:else}
					<button type="button" class="inline-flex h-9 items-center gap-2 rounded-xl bg-brand-500 px-4 text-xs font-black text-white transition hover:bg-brand-400" onclick={onComplete}><Check class="h-4 w-4" />Concluir</button>
				{/if}
			</div>
		</footer>
	</div>
	{#if showJavaManager}
		<JavaManagerModal open={true} onClose={() => showJavaManager = false} />
	{/if}
</div>
