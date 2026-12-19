<script lang="ts">
	import { Mic, Volume2, X } from "lucide-svelte";
	import { voiceChat } from "$lib/stores/voiceChat.svelte";
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";

	let { onClose }: { onClose: () => void } = $props();
	let recordingPttKey = $state(false);

	function formatPttKey(code: string): string {
		if (!code) return "V";
		if (code.startsWith("Key")) return code.slice(3);
		if (code.startsWith("Digit")) return code.slice(5);
		if (code === "Space") return "Espaço";
		if (code === "ControlLeft" || code === "ControlRight") return "Ctrl";
		if (code === "ShiftLeft" || code === "ShiftRight") return "Shift";
		if (code === "AltLeft" || code === "AltRight") return "Alt";
		return code;
	}

	function handlePttKeyCapture(event: KeyboardEvent) {
		if (!recordingPttKey) return;
		event.preventDefault();
		event.stopPropagation();
		if (event.key === "Escape") {
			recordingPttKey = false;
			return;
		}
		recordingPttKey = false;
		void voiceChat.updateAudioSettings({ pttKey: event.code });
	}
</script>

<svelte:window onkeydown={handlePttKeyCapture} />

			<div
				class="space-y-3.5 rounded-xl border border-fg/14 bg-bg-elevated/95 p-4"
				role="region"
				aria-label={uiText("socialUi.voiceMicQuality")}
			>
				<div class="flex items-center justify-between gap-2">
					<div class="flex items-center gap-2">
						<h4 class="text-xs font-bold text-fg">{uiText("socialUi.voiceMicQuality")}</h4>
						{#if voiceChat.audioSettings.inputMode === "push_to_talk"}
							<span class="rounded-md border border-brand-400/35 bg-brand-500/15 px-1.5 py-0.5 font-mono text-[10px] font-semibold text-brand-300">
								PTT: {formatPttKey(voiceChat.audioSettings.pttKey)}
							</span>
						{/if}
					</div>
					<button
						type="button"
						onclick={onClose}
						class="grid h-7 w-7 cursor-pointer place-items-center rounded-lg text-fg-muted hover:bg-fg/10 hover:text-fg"
						aria-label={uiText("socialUi.closeAudioSettings")}
					>
						<X class="h-3.5 w-3.5" />
					</button>
				</div>

				<div class="grid gap-3 sm:grid-cols-2">
					<label class="space-y-1">
						<span class="block text-[10px] font-bold uppercase tracking-wider text-fg-muted">{uiText("socialUi.microphone")}</span>
						<select
							value={voiceChat.audioSettings.deviceId}
							onchange={(e) => void voiceChat.updateAudioSettings({ deviceId: e.currentTarget.value })}
							class="h-9 w-full rounded-lg border border-fg/15 bg-bg-subtle px-2.5 text-xs text-fg outline-none focus:border-brand-400"
						>
							<option value="">{uiText("socialUi.systemDefault")}</option>
							{#each voiceChat.audioDevices as dev (dev.deviceId)}
								<option value={dev.deviceId}>{dev.label}</option>
							{/each}
						</select>
					</label>

					<div class="space-y-1">
						<label class="block space-y-1">
							<span class="block text-[10px] font-bold uppercase tracking-wider text-fg-muted">Saída de áudio</span>
						<select
							value={voiceChat.audioSettings.outputDeviceId}
							onchange={(e) => void voiceChat.updateAudioSettings({ outputDeviceId: e.currentTarget.value })}
							class="h-9 w-full rounded-lg border border-fg/15 bg-bg-subtle px-2.5 text-xs text-fg outline-none focus:border-brand-400"
						>
							<option value="">{uiText("socialUi.systemDefault")}</option>
							{#each voiceChat.outputDevices as dev (dev.deviceId)}
								<option value={dev.deviceId}>{dev.label}</option>
							{/each}
						</select>
						</label>
						<button type="button" onclick={() => void voiceChat.testOutputDevice()} class="mt-1 inline-flex h-8 items-center gap-1.5 rounded-lg border border-fg/10 px-2.5 text-[11px] font-semibold text-fg-muted transition hover:bg-fg/5 hover:text-fg"><Volume2 class="h-3.5 w-3.5" />Testar saída</button>
						{#if voiceChat.outputDeviceError}<p role="alert" class="text-[10px] leading-4 text-danger">{voiceChat.outputDeviceError}</p>{:else if voiceChat.outputDeviceStatus}<p role="status" class="text-[10px] leading-4 text-success">{voiceChat.outputDeviceStatus}</p>{/if}
					</div>
					<div class="space-y-2 rounded-lg border border-fg/[0.08] bg-fg/[0.03] p-3 sm:col-span-2">
						<div class="flex flex-wrap items-center justify-between gap-2">
							<div>
								<span class="block text-[11px] font-semibold text-fg">Retorno de voz e sensibilidade</span>
								<span class="text-[10.5px] text-fg-muted">Teste de loopback: ouça seu microfone e ajuste o corte de ruído</span>
							</div>
							<button
								type="button"
								onclick={() => void voiceChat.toggleMicTest()}
								class="inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-lg border px-3 text-[11.5px] font-semibold transition-colors {voiceChat.micTestActive
									? 'border-danger/45 bg-danger/15 text-danger hover:bg-danger/20'
									: 'border-brand-400/45 bg-brand-500/15 text-brand-300 hover:bg-brand-500/25'}"
							>
								<Mic class="h-3.5 w-3.5" />
								{voiceChat.micTestActive ? "Parar teste" : "Testar microfone"}
							</button>
						</div>
						<div class="relative h-2.5 w-full overflow-hidden rounded-full bg-fg/10">
							<div
								class="h-full rounded-full transition-[width] duration-75 {voiceChat.localAudioLevel >= voiceChat.audioSettings.inputSensitivity ? 'bg-success' : 'bg-fg-subtle/60'}"
								style:width={`${Math.min(100, Math.max(0, voiceChat.localAudioLevel))}%`}
							></div>
							{#if voiceChat.audioSettings.inputMode === "voice_activity"}
								<div
									class="pointer-events-none absolute top-0 bottom-0 w-0.5 bg-warning shadow-[0_0_6px_rgb(var(--warning))]"
									style:left={`${voiceChat.audioSettings.inputSensitivity}%`}
								></div>
							{/if}
						</div>

						{#if voiceChat.audioSettings.inputMode === "voice_activity"}
							<div class="flex items-center gap-2.5 pt-0.5">
								<span class="text-[10.5px] font-medium text-fg-muted">Sensibilidade</span>
								<input
									type="range"
									min="0"
									max="80"
									value={voiceChat.audioSettings.inputSensitivity}
									oninput={(e) => void voiceChat.updateAudioSettings({ inputSensitivity: Number(e.currentTarget.value) })}
									class="h-1 flex-1 cursor-pointer accent-[rgb(var(--brand-500))]"
								/>
								<span class="w-8 text-right font-mono text-[10px] tabular-nums text-fg-muted">{voiceChat.audioSettings.inputSensitivity}%</span>
							</div>
						{/if}
					</div>
					<div class="space-y-1.5">
						<span class="block text-[10px] font-bold uppercase tracking-wider text-fg-muted">Modo de entrada</span>
						<div class="grid grid-cols-2 gap-1.5">
							<button
								type="button"
								onclick={() => void voiceChat.updateAudioSettings({ inputMode: "voice_activity" })}
								class="h-9 cursor-pointer rounded-lg border text-xs font-semibold transition-colors {voiceChat.audioSettings.inputMode === 'voice_activity'
									? 'border-brand-400 bg-brand-500/20 text-brand-300'
									: 'border-fg/10 bg-bg-subtle/60 text-fg-muted hover:text-fg'}"
							>
								Detecção de voz
							</button>
							<button
								type="button"
								onclick={() => void voiceChat.updateAudioSettings({ inputMode: "push_to_talk" })}
								class="h-9 cursor-pointer rounded-lg border text-xs font-semibold transition-colors {voiceChat.audioSettings.inputMode === 'push_to_talk'
									? 'border-brand-400 bg-brand-500/20 text-brand-300'
									: 'border-fg/10 bg-bg-subtle/60 text-fg-muted hover:text-fg'}"
							>
								Push-to-Talk
							</button>
						</div>
					</div>

					{#if voiceChat.audioSettings.inputMode === "push_to_talk"}
						<div class="space-y-1.5">
							<span class="block text-[10px] font-bold uppercase tracking-wider text-fg-muted">Tecla Push-to-Talk</span>
							<button
								type="button"
								onclick={() => (recordingPttKey = !recordingPttKey)}
								class="flex h-9 w-full cursor-pointer items-center justify-between rounded-lg border px-3 text-xs font-semibold transition-colors {recordingPttKey
									? 'border-warning/60 bg-warning/15 text-warning'
									: 'border-fg/15 bg-bg-subtle text-fg hover:border-brand-400/50'}"
							>
								<span>{recordingPttKey ? "Pressione qualquer tecla..." : `Segurar ${formatPttKey(voiceChat.audioSettings.pttKey)}`}</span>
								<kbd class="rounded border border-fg/15 bg-fg/[0.06] px-1.5 py-0.5 font-mono text-[10px]">{formatPttKey(voiceChat.audioSettings.pttKey)}</kbd>
							</button>
						</div>
					{:else}
						<div class="space-y-1.5">
							<span class="block text-[10px] font-bold uppercase tracking-wider text-fg-muted">{uiText("socialUi.opusAudioProfile")}</span>
							<div class="grid grid-cols-2 gap-1.5">
								<button
									type="button"
									onclick={() => void voiceChat.updateAudioSettings({ quality: "voice" })}
									class="h-9 cursor-pointer rounded-lg border text-xs font-semibold {voiceChat.audioSettings.quality === 'voice'
										? 'border-brand-400 bg-brand-500/20 text-brand-300'
										: 'border-fg/10 bg-bg-subtle/60 text-fg-muted hover:text-fg'}"
								>
									{uiText("socialUi.voiceHd64k")}
								</button>
								<button
									type="button"
									onclick={() => void voiceChat.updateAudioSettings({ quality: "studio" })}
									class="h-9 cursor-pointer rounded-lg border text-xs font-semibold {voiceChat.audioSettings.quality === 'studio'
										? 'border-brand-400 bg-brand-500/20 text-brand-300'
										: 'border-fg/10 bg-bg-subtle/60 text-fg-muted hover:text-fg'}"
								>
									{uiText("socialUi.studio128k")}
								</button>
							</div>
						</div>
					{/if}
					<div class="space-y-1.5 sm:col-span-2">
						<div class="flex items-center justify-between gap-2">
							<span class="block text-[10px] font-bold uppercase tracking-wider text-fg-muted">{uiText("socialUi.krispTitle")}</span>
							<span class="rounded-full border border-success/30 bg-success/10 px-2 py-0.5 text-[10px] font-semibold text-success">
								{voiceChat.audioSettings.krispMode === "off"
									? uiText("socialUi.off")
									: voiceChat.audioSettings.krispMode === "mild"
										? uiText("socialUi.mild")
										: voiceChat.audioSettings.krispMode === "max"
											? uiText("socialUi.max")
											: uiText("socialUi.krispActive")}
							</span>
						</div>
						<div class="grid grid-cols-4 gap-1.5">
							{#each [
								{ id: "off", label: uiText("socialUi.off") },
								{ id: "mild", label: uiText("socialUi.mild") },
								{ id: "krisp", label: "Krisp" },
								{ id: "max", label: uiText("socialUi.max") }
							] as opt (opt.id)}
								<button
									type="button"
									onclick={() => void voiceChat.updateAudioSettings({ krispMode: opt.id as "off" | "mild" | "krisp" | "max" })}
									class="h-9 cursor-pointer rounded-xs border text-xs font-semibold transition-colors {voiceChat.audioSettings.krispMode === opt.id
										? 'border-success/55 bg-success/15 text-success'
										: 'border-fg/10 bg-bg-subtle/60 text-fg-muted hover:text-fg'}"
								>
									{opt.label}
								</button>
							{/each}
						</div>
						<p class="text-[11px] text-fg-muted">{uiText("socialUi.krispDesc")}</p>
					</div>
				</div>

				<div class="flex flex-wrap items-center gap-4 pt-1 text-xs text-fg">
					<label class="inline-flex cursor-pointer items-center gap-2">
						<input
							type="checkbox"
							checked={voiceChat.audioSettings.noiseSuppression}
							onchange={(e) => void voiceChat.updateAudioSettings({ noiseSuppression: e.currentTarget.checked })}
							class="h-3.5 w-3.5 accent-[rgb(var(--brand-500))]"
						/>
						<span>{uiText("socialUi.noiseSuppression")}</span>
					</label>
					<label class="inline-flex cursor-pointer items-center gap-2">
						<input
							type="checkbox"
							checked={voiceChat.audioSettings.echoCancellation}
							onchange={(e) => void voiceChat.updateAudioSettings({ echoCancellation: e.currentTarget.checked })}
							class="h-3.5 w-3.5 accent-[rgb(var(--brand-500))]"
						/>
						<span>{uiText("socialUi.echoCancellation")}</span>
					</label>
					<label class="inline-flex cursor-pointer items-center gap-2">
						<input
							type="checkbox"
							checked={voiceChat.audioSettings.autoGainControl}
							onchange={(e) => void voiceChat.updateAudioSettings({ autoGainControl: e.currentTarget.checked })}
							class="h-3.5 w-3.5 accent-[rgb(var(--brand-500))]"
						/>
						<span>{uiText("socialUi.autoGainControl")}</span>
					</label>
				</div>
			</div>
