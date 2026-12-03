<script lang="ts">
	import { fade, fly, scale } from "svelte/transition";
	import { quintOut, backOut } from "svelte/easing";
	import { PhoneIncoming, PhoneOff, Mic, MicOff, MonitorUp, Headphones } from "lucide-svelte";
	import { voiceChat } from "$lib/stores/voiceChat.svelte";
	import { goto } from "$app/navigation";
	import { page } from "$app/state";
	import Character3DAvatar from "$lib/components/friends/Character3DAvatar.svelte";
	import { toast } from "$lib/stores/toasts.svelte";

	function handleGlobalVoiceKeydown(event: KeyboardEvent) {
		if (!voiceChat.active) return;
		if ((event.ctrlKey || event.metaKey) && event.shiftKey && event.key.toLowerCase() === "m") {
			event.preventDefault();
			voiceChat.toggleMute();
			toast(voiceChat.muted ? "Microfone mutado (Ctrl+Shift+M)" : "Microfone ativado (Ctrl+Shift+M)", "info");
		}
	}
</script>

<svelte:window onkeydown={handleGlobalVoiceKeydown} />

{#if voiceChat.incomingInvite}
	{@const invite = voiceChat.incomingInvite}
	<div
		transition:fade={{ duration: 160, easing: quintOut }}
		role="alertdialog"
		aria-modal="true"
		aria-label="Convite para entrar na turma"
		class="fixed inset-0 z-[260] flex items-center justify-center bg-bg-overlay/75 p-4 backdrop-blur-md"
	>
		<div
			transition:scale={{ start: 0.92, duration: 220, easing: backOut }}
			class="relative w-full max-w-sm overflow-hidden rounded-2xl border border-brand-400/45 bg-bg-elevated/95 p-6 text-center shadow-2xl"
		>
			<div class="pointer-events-none absolute -top-20 left-1/2 h-40 w-40 -translate-x-1/2 rounded-full bg-brand-500/20 blur-3xl"></div>

			<div class="relative z-10 flex flex-col items-center gap-3">
				<span class="inline-flex items-center gap-1.5 rounded-full border border-brand-400/35 bg-brand-500/15 px-3 py-1 text-[10px] font-bold uppercase tracking-wider text-brand-300">
					<PhoneIncoming class="h-3.5 w-3.5 animate-pulse" />
					Convite para Sua Turma
				</span>

				<div class="mt-1 rounded-2xl border border-success/40 bg-success/10 p-3 shadow-[0_0_24px_rgb(var(--success)/0.18)]">
					<Character3DAvatar
						username={invite.senderName}
						avatarUrl={invite.senderAvatar}
						liveMini={true}
						speaking={true}
						status="online"
						headSizeClass="h-14 w-14"
						miniSizeClass="h-20 w-14"
					/>
				</div>

				<div>
					<h3 class="text-lg font-black tracking-tight text-fg">{invite.senderName}</h3>
					<p class="mt-1 text-xs leading-relaxed text-fg-muted">
						Convidou você para entrar na turma e no chat de voz do Luxmc.
					</p>
				</div>

				<div class="mt-3 grid w-full grid-cols-2 gap-2.5">
					<button
						type="button"
						onclick={async () => {
							await voiceChat.acceptInvite();
							voiceChat.panelOpen = true;
							if (page.url.pathname !== "/friends") void goto("/friends");
						}}
						class="inline-flex h-11 cursor-pointer items-center justify-center gap-2 rounded-xl bg-success px-4 text-xs font-bold text-bg shadow-lg shadow-success/20 transition-opacity hover:opacity-90"
					>
						<Headphones class="h-4 w-4" />
						Aceitar
					</button>
					<button
						type="button"
						onclick={() => void voiceChat.declineInvite()}
						class="inline-flex h-11 cursor-pointer items-center justify-center gap-2 rounded-xl border border-danger/35 bg-danger/12 px-4 text-xs font-bold text-danger transition-colors hover:bg-danger/22"
					>
						<PhoneOff class="h-4 w-4" />
						Recusar
					</button>
				</div>
			</div>
		</div>
	</div>
{/if}

{#if voiceChat.active && page.url.pathname !== "/friends"}
	<div
		transition:fly={{ y: 12, duration: 180, easing: quintOut }}
		class="fixed bottom-5 right-5 z-[190] flex items-center gap-2 rounded-md border border-success/35 bg-bg-elevated/92 px-3.5 py-2 shadow-elevated backdrop-blur-xl"
	>
		<span class="h-2 w-2 rounded-full bg-success {voiceChat.localSpeaking ? 'animate-ping' : ''}"></span>
		<button
			type="button"
			onclick={() => {
				voiceChat.panelOpen = true;
				if (page.url.pathname !== "/friends") void goto("/friends");
			}}
			class="cursor-pointer pr-1 text-left"
		>
			<span class="block text-xs font-bold text-fg">Chat de Voz ativo</span>
			<span class="block text-[10px] text-fg-muted">
				{voiceChat.participants.length + 1} na sala{voiceChat.screenSharing ? " · Tela ao vivo" : ""}
			</span>
		</button>
		<button
			type="button"
			onclick={() => voiceChat.toggleMute()}
			class="grid h-8 w-8 cursor-pointer place-items-center rounded-xs border border-fg/10 {voiceChat.muted
				? 'bg-danger/15 text-danger'
				: 'bg-bg-subtle/70 text-fg'}"
			title={voiceChat.muted ? "Desmutar" : "Mutar"}
		>
			{#if voiceChat.muted}
				<MicOff class="h-3.5 w-3.5" />
			{:else}
				<Mic class="h-3.5 w-3.5" />
			{/if}
		</button>
		<button
			type="button"
			onclick={() => {
				if (voiceChat.screenSharing) {
					voiceChat.stopScreenShare();
				} else {
					voiceChat.panelOpen = true;
					voiceChat.screenPickerRequested = true;
					if (page.url.pathname !== "/friends") void goto("/friends");
				}
			}}
			class="grid h-8 w-8 cursor-pointer place-items-center rounded-xs border border-fg/10 {voiceChat.screenSharing
				? 'bg-brand-500/20 text-brand-300'
				: 'bg-bg-subtle/70 text-fg'}"
			title={voiceChat.screenSharing ? "Parar transmissão" : "Transmitir tela"}
		>
			<MonitorUp class="h-3.5 w-3.5" />
		</button>
		<button
			type="button"
			onclick={() => void voiceChat.leaveCall()}
			class="grid h-8 w-8 cursor-pointer place-items-center rounded-xs border border-danger/30 bg-danger/15 text-danger hover:bg-danger/25"
			title="Desconectar"
		>
			<PhoneOff class="h-3.5 w-3.5" />
		</button>
	</div>
{/if}
