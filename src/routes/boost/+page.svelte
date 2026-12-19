<script lang="ts">
	import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
	import { button as launcherButton } from "$lib/components/ui/button";
	import { onMount } from "svelte";
	import {
		Zap,
		Flame,
		Cpu,
		Gauge,
		HardDrive,
		RefreshCw,
		Sliders,
		Download,
		Sparkles,
		Activity,
		Check,
		Copy,
		ShieldCheck,
		Monitor,
		Layers,
		Loader2
	} from "lucide-svelte";
	import {
		getSystemSpecs,
		optimizerTrimMemory,
		optimizerGetFlags,
		optimizerInstallPerfPack,
		optimizerDetectGpu,
		optimizerNativeCpuProfile,
		profilesUpdate,
		type SystemSpecs,
		type GpuInfo
	} from "$lib/api";
	import { detectPlatform } from "$lib/utils/platform";
	import { profiles } from "$lib/stores/profiles.svelte";
	import { toast } from "$lib/stores/toasts.svelte";
	import { playSound } from "$lib/utils/sound";
	import Button from "$lib/components/ui/Button.svelte";

	interface CpuProfile {
		cores: number;
		avx2: boolean;
		avx512: boolean;
		sse42: boolean;
		aes: boolean;
		engine: string;
	}

	let specs = $state<SystemSpecs | null>(null);
	let gpuInfo = $state<GpuInfo | null>(null);
	let cpuProfile = $state<CpuProfile | null>(null);
	let loadingSpecs = $state(true);
	let trimming = $state(false);
	let installingPack = $state(false);
	let applyingAutoProfile = $state(false);
	let autoProfileApplied = $state(false);
	let selectedRamPreset = $state<number>(4096);
	let generatedFlags = $state<string[]>([]);
	let copiedFlags = $state(false);
	let selectedInstanceId = $state<string>(profiles.active?.id ?? profiles.list[0]?.id ?? "");

	$effect(() => {
		if (!selectedInstanceId && (profiles.active?.id || profiles.list[0]?.id)) {
			selectedInstanceId = profiles.active?.id ?? profiles.list[0]?.id ?? "";
		}
	});

	const activeProfile = $derived(
		profiles.list.find((p) => p.id === selectedInstanceId) ?? profiles.active ?? profiles.list[0] ?? null
	);

	const detectedPlatform = $derived.by(() => {
		const raw = specs?.osDistro || (typeof navigator !== "undefined" ? navigator.userAgent : "");
		return detectPlatform(raw);
	});

	const isLinux = $derived(detectedPlatform === "linux");
	const isWindows = $derived(detectedPlatform === "windows");

	const detectedGpuVendor = $derived.by<"AMD" | "NVIDIA" | "Intel" | "Generic">(() => {
		const raw = `${gpuInfo?.vendor ?? ""} ${specs?.gpuVendor ?? ""} ${gpuInfo?.renderer ?? ""} ${specs?.gpuRenderer ?? ""}`.toLowerCase();
		if (raw.includes("amd") || raw.includes("radeon") || raw.includes("radv")) return "AMD";
		if (raw.includes("nvidia") || raw.includes("geforce") || raw.includes("rtx") || raw.includes("gtx")) return "NVIDIA";
		if (raw.includes("intel") || raw.includes("iris") || raw.includes("arc") || raw.includes("uhd")) return "Intel";
		return "Generic";
	});

	const detectedGpuVendorLabel = $derived(
		detectedGpuVendor === "Generic" ? uiText("boostUi.genericGpu") : detectedGpuVendor
	);

	const detectedGpuName = $derived(
		gpuInfo?.renderer || specs?.gpuRenderer || `${detectedGpuVendorLabel} GPU`
	);

	const supportsZinkVulkan = $derived(
		Boolean(gpuInfo?.supportsZink ?? specs?.gpuSupportsZink ?? (isLinux && (detectedGpuVendor === "AMD" || detectedGpuVendor === "Intel")))
	);

	const detectedCpuCores = $derived(
		cpuProfile?.cores || (typeof navigator !== "undefined" ? navigator.hardwareConcurrency : 0) || 4
	);

	const totalSystemRamGb = $derived(
		specs && specs.totalRamMb > 0 ? Math.max(1, Math.round(specs.totalRamMb / 1024)) : 0
	);

	const recommendedRamMb = $derived.by(() => {
		const totalMb = specs?.totalRamMb ?? 0;
		if (totalMb <= 0) return 4096;
		const halfMb = Math.floor((totalMb * 0.5) / 1024) * 1024;
		if (totalMb >= 8192) {
			return Math.max(4096, Math.min(8192, halfMb));
		}
		return Math.max(2048, Math.min(4096, Math.floor((totalMb * 0.5) / 512) * 512));
	});

	const recommendedRamGb = $derived(Math.round((recommendedRamMb / 1024) * 10) / 10);

	const osOptimizationSummary = $derived.by(() => {
		if (isLinux) {
			if (detectedGpuVendor === "AMD") return "Linux · GameMode + RADV/Vulkan";
			if (detectedGpuVendor === "Intel") return "Linux · GameMode + ANV/Vulkan";
			if (detectedGpuVendor === "NVIDIA") return "Linux · GameMode + NVIDIA";
			return "Linux · GameMode";
		}
		if (isWindows) {
			return uiText("boostUi.windowsClientFlags", { vendor: detectedGpuVendorLabel });
		}
		return `${specs?.osDistro || "Desktop"} · ${uiText("boostUi.optimized")}`;
	});

	const recommendedModStack = $derived.by(() => {
		const loader = (activeProfile?.loader ?? "fabric").toLowerCase();
		if (loader === "forge" || loader === "neoforge") {
			return {
				loaderLabel: loader === "neoforge" ? "NeoForge" : "Forge",
				isVanilla: false,
				mods: ["Embeddium", "FerriteCore", "ModernFix"]
			};
		}
		if (loader === "fabric" || loader === "quilt") {
			return {
				loaderLabel: loader === "quilt" ? "Quilt" : "Fabric",
				isVanilla: false,
				mods: ["Sodium", "Lithium", "ImmediatelyFast", "FerriteCore"]
			};
		}
		return {
			loaderLabel: "Vanilla",
			isVanilla: true,
			mods: ["Sodium", "Lithium", "ImmediatelyFast", "FerriteCore"]
		};
	});

	const ramPresets = $derived([
		{ mb: 2048, label: uiText("ui.b2dd6247c7a0cd98"), desc: uiText("ui.8b37ff10118189bf") },
		{ mb: 4096, label: uiText("ui.64a214401e793659"), desc: uiText("ui.8d2833400aa6d9ca") },
		{ mb: 6144, label: uiText("ui.ba344e24e41f5b5c"), desc: uiText("ui.950761d9e7b41dae") },
		{ mb: 8192, label: uiText("ui.64b29b62d14dd300"), desc: uiText("ui.d48b5926e7871f36") },
		{ mb: 12288, label: uiText("ui.f2d32ef1e01403f8"), desc: uiText("ui.f0848910981ca1ea") }
	]);

	async function loadSpecs() {
		loadingSpecs = true;
		try {
			const [sysRes, gpuRes, cpuRes] = await Promise.allSettled([
				getSystemSpecs(),
				optimizerDetectGpu(),
				optimizerNativeCpuProfile()
			]);
			if (sysRes.status === "fulfilled") specs = sysRes.value;
			if (gpuRes.status === "fulfilled") gpuInfo = gpuRes.value;
			if (cpuRes.status === "fulfilled") cpuProfile = cpuRes.value;
		} catch (e) {
			console.warn(uiText("ui.26b05fbe7c7a5150"), e);
		} finally {
			loadingSpecs = false;
		}
	}

	async function updateFlags(ramMb: number) {
		selectedRamPreset = ramMb;
		try {
			generatedFlags = await optimizerGetFlags(ramMb, true);
		} catch (e) {
			console.warn(uiText("ui.5b5479b36ac80588"), e);
		}
	}

	onMount(() => {
		void (async () => {
			await loadSpecs();
			const initialRam = activeProfile?.ramMb || recommendedRamMb || 4096;
			await updateFlags(initialRam);
		})();
	});

	async function handleApplyRecommendedProfile() {
		const target = activeProfile;
		if (!target) {
			toast(uiText("ui.94ed7f3735d7c0af"), "error");
			return;
		}
		applyingAutoProfile = true;
		playSound("click");
		try {
			const flags = await optimizerGetFlags(recommendedRamMb, true);
			selectedRamPreset = recommendedRamMb;
			generatedFlags = flags;
			const argsString = flags.join(" ");
			const enableGamemode = isLinux;
			const enableVulkan = isLinux && (detectedGpuVendor === "AMD" || supportsZinkVulkan);
			const enableDedicatedGpu = detectedGpuVendor === "NVIDIA" || detectedGpuVendor === "AMD";

			await profilesUpdate({
				id: target.id,
				name: target.name,
				ramMb: recommendedRamMb,
				jvmArgs: argsString,
				autoOptimize: true,
				useGamemode: enableGamemode,
				useVulkan: enableVulkan,
				forceDedicatedGpu: enableDedicatedGpu
			});

			profiles.update(target.id, {
				ramMb: recommendedRamMb,
				jvmArgs: argsString,
				autoOptimize: true,
				useGamemode: enableGamemode,
				useVulkan: enableVulkan,
				forceDedicatedGpu: enableDedicatedGpu
			});

			autoProfileApplied = true;
			setTimeout(() => (autoProfileApplied = false), 3000);
			playSound("chime");

			const extras: string[] = [];
			if (enableGamemode) extras.push("GameMode");
			if (enableVulkan) extras.push("RADV/Vulkan");
			toast(
				uiText("boostUi.profileAppliedToast", {
					name: target.name,
					ram: recommendedRamGb,
					extras: extras.length ? ` + ${extras.join(" + ")}` : ""
				}),
				"success"
			);
		} catch (e) {
			toast(uiText("ui.7a916bb8e0104909", { arg0: String(e) }), "error");
		} finally {
			applyingAutoProfile = false;
		}
	}

	async function handleTrimMemory() {
		trimming = true;
		playSound("click");
		try {
			const freed = await optimizerTrimMemory();
			if (freed) {
				playSound("chime");
				toast(uiText("boostUi.memoryFreedToast"), "success");
			} else {
				toast(uiText("ui.8306b22090417500"), "info");
			}
		} catch (e) {
			toast(uiText("ui.d3956d124f4a851d", { arg0: String(e) }), "error");
		} finally {
			trimming = false;
		}
	}

	async function handleInstallPerfPack() {
		if (!activeProfile) {
			toast(uiText("ui.94ed7f3735d7c0af"), "error");
			return;
		}
		installingPack = true;
		playSound("click");
		try {
			const installed = await optimizerInstallPerfPack(activeProfile.id);
			playSound("achievement");
			toast(uiText("boostUi.perfPackInstalledToast", { mods: installed.join(", ") }), "success");
		} catch (e) {
			toast(uiText("ui.13955fe0e626bc38", { arg0: String(e) }), "error");
		} finally {
			installingPack = false;
		}
	}

	async function applyFlagsToProfile() {
		if (!activeProfile) return;
		const argsString = generatedFlags.join(" ");
		try {
			await profilesUpdate({
				id: activeProfile.id,
				name: activeProfile.name,
				ramMb: selectedRamPreset,
				jvmArgs: argsString,
				autoOptimize: true
			});
			profiles.update(activeProfile.id, {
				ramMb: selectedRamPreset,
				jvmArgs: argsString,
				autoOptimize: true
			});
			playSound("chime");
			toast(uiText("boostUi.flagsAppliedToast", { ram: Math.round((selectedRamPreset / 1024) * 10) / 10, name: activeProfile.name }), "success");
		} catch (e) {
			toast(uiText("ui.7a916bb8e0104909", { arg0: String(e) }), "error");
		}
	}

	function copyFlags() {
		const text = generatedFlags.join(" ");
		navigator.clipboard
			.writeText(text)
			.then(() => {
				copiedFlags = true;
				setTimeout(() => (copiedFlags = false), 2500);
			})
			.catch((e) => toast(uiText("ui.25be28c16b3339a8") + String(e), "error"));
	}
</script>

<div class="lux-page-enter space-y-5 pb-12 text-left">
	<div data-solid-surface class="product-header flex flex-col gap-4 rounded-2xl border border-border bg-surface-card p-5 shadow-soft md:flex-row md:items-center md:justify-between">
		<div class="flex items-center gap-3.5 min-w-0">
			<div class="grid h-12 w-12 shrink-0 place-items-center rounded-xl border border-brand-500/30 bg-brand-500/15 text-brand-400">
				<Zap class="h-6 w-6" />
			</div>
			<div class="min-w-0">
				<div class="flex flex-wrap items-center gap-2">
					<h1 class="text-xl font-bold tracking-tight text-fg">{uiText("ui.8ef1131ad4861779")}</h1>
					<span class="rounded-md bg-brand-500/15 px-2 py-0.5 text-[10px] font-bold uppercase tracking-wider text-brand-400 border border-brand-500/25">
						{uiText("ui.8e75ebbdb21505d2")}
					</span>
				</div>
				<p class="mt-0.5 text-xs text-fg-muted">{uiText("ui.38c251943d6c688f")}</p>
			</div>
		</div>

		<div class="flex flex-wrap items-center gap-2">
			{#if profiles.list.length > 0}
				<select
					bind:value={selectedInstanceId}
					onchange={() => {
						if (selectedInstanceId) profiles.activeId = selectedInstanceId;
					}}
					aria-label={uiText("boostUi.selectTargetInstance")}
					data-solid-surface class="h-[42px] max-w-[240px] cursor-pointer rounded-[11px] border border-border bg-surface-input px-3.5 text-left text-sm font-semibold text-fg outline-none transition-colors hover:border-border-strong focus:border-brand-400 focus-visible:ring-2 focus-visible:ring-brand-400/70"
				>
					{#each profiles.list as p (p.id)}
						<option value={p.id} class="bg-bg-elevated text-fg">{p.name} ({p.loader})</option>
					{/each}
				</select>
			{/if}
			<button
				type="button"
				class={launcherButton({ variant: "secondary", size: "md" })}
				onclick={loadSpecs}
				disabled={loadingSpecs}
			>
				<RefreshCw class="h-5 w-5 shrink-0 {loadingSpecs ? 'animate-spin' : ''}" />
				<span>{uiText("ui.b7ac1eb6ee6512e5")}</span>
			</button>
			<button
				type="button"
				class={launcherButton({ variant: "primary", size: "lg" })}
				onclick={handleTrimMemory}
				disabled={trimming}
			>
				<Flame class="h-5 w-5 shrink-0" />
				<span>{trimming ? uiText("boostUi.trimming") : uiText("boostUi.trimRam")}</span>
			</button>
		</div>
	</div>

	<section data-solid-surface class="space-y-4 rounded-2xl border border-brand-500/25 bg-surface-card p-5 shadow-soft">
		<div class="flex flex-col gap-4 lg:flex-row lg:items-start lg:justify-between">
			<div class="flex items-start gap-3.5 min-w-0">
				<div class="grid h-11 w-11 shrink-0 place-items-center rounded-xl border border-brand-500/30 bg-brand-500/15 text-brand-400">
					<Sparkles class="h-5 w-5" />
				</div>
				<div class="min-w-0 space-y-1">
					<div class="flex flex-wrap items-center gap-2">
						<h2 class="text-base font-bold tracking-tight text-fg">{uiText("boostUi.autoProfileTitle")}</h2>
						{#if activeProfile}
							<span class="rounded-md border border-fg/[0.08] bg-bg-subtle px-2 py-0.5 text-[11px] font-semibold text-fg-muted">
								{activeProfile.name}
							</span>
						{/if}
					</div>
					<p class="text-xs leading-relaxed text-fg-muted max-w-2xl">
						{uiText("boostUi.autoProfileDesc")}
					</p>
				</div>
			</div>

			<button
				type="button"
				onclick={handleApplyRecommendedProfile}
				disabled={applyingAutoProfile || loadingSpecs || !activeProfile}
				class={launcherButton({
					variant: "primary",
					size: "lg",
					class: "shrink-0"
				})}
			>
				{#if applyingAutoProfile}
					<Loader2 class="h-4 w-4 animate-spin" />
					<span>{uiText("boostUi.applying")}</span>
				{:else if autoProfileApplied}
					<Check class="h-4 w-4" />
					<span>{uiText("boostUi.profileApplied")}</span>
				{:else}
					<Zap class="h-4 w-4" />
					<span>{uiText("boostUi.applyRecommended")}</span>
				{/if}
			</button>
		</div>

		<div class="flex flex-wrap items-center gap-2">
			<span
				class="inline-flex items-center gap-1.5 rounded-lg border border-fg/[0.08] bg-surface-raised px-3 py-2 text-xs font-semibold text-fg"
				title={detectedGpuName}
			>
				<Monitor class="h-3.5 w-3.5 text-brand-400 shrink-0" />
				<span class="text-fg-muted">GPU:</span>
				<span class="max-w-[220px] truncate">{loadingSpecs ? uiText("boostUi.detecting") : `${detectedGpuVendorLabel} · ${detectedGpuName}`}</span>
			</span>

			<span class="inline-flex items-center gap-1.5 rounded-lg border border-success/25 bg-success/10 px-2.5 py-1.5 text-xs font-semibold text-success">
				<Gauge class="h-3.5 w-3.5 shrink-0" />
				<span>{uiText("boostUi.recommendedRam", { ram: recommendedRamGb })}</span>
				{#if totalSystemRamGb > 0}
					<span class="font-mono text-[10.5px] opacity-75">/ {totalSystemRamGb} GB</span>
				{/if}
			</span>

			<span class="inline-flex items-center gap-1.5 rounded-lg border border-fg/[0.08] bg-surface-raised px-3 py-2 text-xs font-semibold text-fg">
				<Cpu class="h-3.5 w-3.5 text-brand-400 shrink-0" />
				<span>{uiText("boostUi.cpuCores", { count: detectedCpuCores })}</span>
				{#if cpuProfile?.avx2}
					<span class="rounded bg-fg/[0.08] px-1 py-0.5 font-mono text-[10px] text-fg-muted">AVX2</span>
				{/if}
			</span>

			<span class="inline-flex items-center gap-1.5 rounded-lg border border-brand-500/25 bg-brand-500/10 px-2.5 py-1.5 text-xs font-semibold text-brand-400">
				<ShieldCheck class="h-3.5 w-3.5 shrink-0" />
				<span>{osOptimizationSummary}</span>
			</span>
		</div>

		<div data-solid-surface class="grid grid-cols-1 gap-3 rounded-xl border border-border bg-surface-raised p-4 md:grid-cols-2">
			<div class="space-y-2">
				<div class="flex items-center gap-2">
					<Layers class="h-3.5 w-3.5 text-brand-400" />
					<span class="text-xs font-bold text-fg">
						{uiText("boostUi.recommendedStack", { loader: recommendedModStack.loaderLabel })}
					</span>
				</div>
				<div class="flex flex-wrap items-center gap-1.5">
					{#each recommendedModStack.mods as modName (modName)}
						<span class="rounded-md border border-border bg-surface-card px-2 py-0.5 text-[11px] font-semibold text-fg">
							{modName}
						</span>
					{/each}
				</div>
				{#if recommendedModStack.isVanilla}
					<p class="text-[11px] text-fg-subtle">
						{uiText("boostUi.vanillaHint")}
					</p>
				{/if}
			</div>

			<div class="space-y-1.5 md:border-l md:border-fg/[0.07] md:pl-4">
				<span class="text-xs font-bold text-fg block">{uiText("boostUi.whatWillBeApplied")}</span>
				<ul class="space-y-1 text-[11.5px] text-fg-muted">
					<li class="flex items-center gap-1.5">
						<Check class="h-3 w-3 text-success shrink-0" />
						<span>{uiText("boostUi.allocationBullet", { gb: recommendedRamGb, mb: recommendedRamMb })}</span>
					</li>
					<li class="flex items-center gap-1.5">
						<Check class="h-3 w-3 text-success shrink-0" />
						{#if isLinux}
							<span>{uiText(detectedGpuVendor === "AMD" || supportsZinkVulkan ? "boostUi.linuxGamemodeVulkan" : "boostUi.linuxGamemode")}</span>
						{:else}
							<span>{uiText("boostUi.windowsClientBullet", { vendor: detectedGpuVendorLabel })}</span>
						{/if}
					</li>
				</ul>
			</div>
		</div>
	</section>

	<div class="lux-list-stagger grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
		<div data-solid-surface class="flex items-center gap-3 rounded-xl border border-border bg-surface-card p-4 shadow-soft">
			<div class="grid h-9 w-9 shrink-0 place-items-center rounded-lg border border-brand-500/20 bg-brand-500/10 text-brand-400">
				<Cpu class="h-4 w-4" />
			</div>
			<div class="min-w-0">
				<span class="block text-[10px] font-bold uppercase tracking-wider text-fg-subtle">{uiText("ui.73da38361010f47b")}</span>
				<span class="block truncate text-xs font-bold text-fg" title={specs?.arch || "x86_64"}>
					{specs?.arch ? `${specs.arch} · ${detectedCpuCores}c (${specs.osDistro})` : loadingSpecs ? uiText("boostUi.analyzing") : "x86_64"}
				</span>
			</div>
		</div>

		<div data-solid-surface class="flex items-center gap-3 rounded-xl border border-border bg-surface-card p-4 shadow-soft">
			<div class="grid h-9 w-9 shrink-0 place-items-center rounded-lg border border-success/20 bg-success/10 text-success">
				<Gauge class="h-4 w-4" />
			</div>
			<div class="min-w-0">
				<span class="block text-[10px] font-bold uppercase tracking-wider text-fg-subtle">{uiText("ui.99fdbbe208962a9d")}</span>
				<span class="block truncate text-xs font-bold text-fg">
					{specs ? uiText("ui.59b8dcf609e819df", { arg0: Math.round(specs.totalRamMb / 1024) }) : uiText("ui.06984d799243cd84")}
				</span>
			</div>
		</div>

		<div data-solid-surface class="flex items-center gap-3 rounded-xl border border-border bg-surface-card p-4 shadow-soft">
			<div class="grid h-9 w-9 shrink-0 place-items-center rounded-lg border border-brand-500/20 bg-brand-500/10 text-brand-400">
				<Activity class="h-4 w-4" />
			</div>
			<div class="min-w-0">
				<span class="block text-[10px] font-bold uppercase tracking-wider text-fg-subtle">{uiText("ui.a7d1cd383f8baa2b")}</span>
				<span class="block truncate text-xs font-bold text-fg" title={`${detectedGpuVendorLabel} - ${detectedGpuName}`}>
					{detectedGpuVendorLabel} · {detectedGpuName}
				</span>
			</div>
		</div>

		<div data-solid-surface class="flex items-center gap-3 rounded-xl border border-border bg-surface-card p-4 shadow-soft">
			<div class="grid h-9 w-9 shrink-0 place-items-center rounded-lg border border-warning/20 bg-warning/10 text-warning">
				<HardDrive class="h-4 w-4" />
			</div>
			<div class="min-w-0">
				<span class="block text-[10px] font-bold uppercase tracking-wider text-fg-subtle">{uiText("ui.34d2c5f186d6bcf1")}</span>
				<span class="block truncate text-xs font-bold text-fg" title={specs ? `${specs.kernelVersion}` : uiText("boostUi.nativeSystem")}>
					{specs ? `${specs.kernelVersion} · v${specs.launcherVersion}` : uiText("boostUi.nativeSystem")}
				</span>
			</div>
		</div>
	</div>

	<div data-solid-surface class="rounded-2xl border border-border bg-surface-card p-5 shadow-soft">
		<div class="flex flex-col gap-4 md:flex-row md:items-center md:justify-between">
			<div class="flex items-start gap-3.5">
				<div class="grid h-11 w-11 shrink-0 place-items-center rounded-xl border border-success/25 bg-success/15 text-success">
					<Download class="h-5 w-5" />
				</div>
				<div>
					<h3 class="text-sm font-bold text-fg">{uiText("ui.f034c8c78e3c85e4")}</h3>
					<p class="mt-1 max-w-xl text-xs text-fg-muted">
						{uiText("ui.368bf33325fe2891")} <strong class="text-fg">FerriteCore</strong> {uiText("ui.35d30ad990c06194")} <strong class="text-fg">ModernFix</strong> {uiText("ui.ffaa72d8a10f8564")} <strong class="text-fg">ImmediatelyFast</strong> {uiText("ui.3f79bb7b435b0532")} <strong class="text-fg">Lithium</strong>.
					</p>
					{#if activeProfile}
						<div class="mt-2 flex flex-wrap items-center gap-2 text-[11px] text-fg-muted">
							<span>{uiText("ui.49b1aa18edb7f21a")}</span>
							<span class="font-bold text-brand-400">{activeProfile.name}</span>
							<span class="rounded bg-bg-subtle px-1.5 py-0.5 font-mono text-fg-subtle">{activeProfile.loader} · {activeProfile.mcVersion}</span>
						</div>
					{/if}
				</div>
			</div>

			<Button
				variant="primary"
				size="lg"
				onclick={handleInstallPerfPack}
				loading={installingPack}
				disabled={!activeProfile}
				class="shrink-0"
			>
				<Download class="mr-1.5 h-4 w-4" />
				{uiText("ui.d75f243a714bed40")}
			</Button>
		</div>
	</div>

	<div data-solid-surface class="space-y-5 rounded-2xl border border-border bg-surface-card p-5 shadow-soft">
		<div class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
			<div>
				<h3 class="flex items-center gap-2 text-sm font-bold text-fg">
					<Sliders class="h-4 w-4 text-brand-400" />
					{uiText("ui.6bbbf8e999fc75be")}
				</h3>
				<p class="mt-0.5 text-xs text-fg-muted">{uiText("ui.246c4acad7cf557b")}</p>
			</div>

			<div class="flex items-center gap-2">
				<button
					type="button"
					class={launcherButton({ variant: "secondary", size: "md" })}
					onclick={copyFlags}
				>
					{#if copiedFlags}
						<Check class="h-5 w-5 shrink-0 text-success" />
						<span class="text-success">{uiText("ui.a8fe0fc805d5fd50")}</span>
					{:else}
						<Copy class="h-5 w-5 shrink-0" />
						<span>{uiText("ui.33d4b5ed611992a1")}</span>
					{/if}
				</button>
				<Button variant="primary" size="lg" onclick={applyFlagsToProfile} disabled={!activeProfile}>
					<Check class="mr-1.5 h-4 w-4" />
					{uiText("ui.86522217c086587f")}
				</Button>
			</div>
		</div>

		<div class="space-y-2">
			<span class="block text-xs font-bold text-fg-muted">{uiText("ui.4c5586a758b8178e")}</span>
			<div class="grid grid-cols-2 gap-2.5 sm:grid-cols-3 md:grid-cols-5">
				{#each ramPresets as preset (preset.mb)}
					{@const isRecommended = preset.mb === recommendedRamMb}
					<button
						type="button"
						aria-pressed={selectedRamPreset === preset.mb} data-solid-surface class="lux-card-interactive relative min-h-[42px] cursor-pointer rounded-xl border p-3.5 text-left focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 {selectedRamPreset === preset.mb ? 'border-brand-500 bg-brand-500/15' : 'border-border bg-surface-raised hover:border-border-strong'}"
						onclick={() => updateFlags(preset.mb)}
					>
						<div class="flex items-center justify-between gap-1">
							<span class="text-xs font-bold text-fg">{preset.label}</span>
							{#if isRecommended}
								<span class="rounded bg-success/15 px-1.5 py-0.5 text-[9px] font-bold uppercase text-success">{uiText("boostUi.ideal")}</span>
							{/if}
						</div>
						<div class="mt-1 truncate text-[10.5px] text-fg-subtle">{preset.desc}</div>
					</button>
				{/each}
			</div>
		</div>

		<div class="space-y-2">
			<span class="block text-xs font-bold text-fg-muted">{uiText("ui.039b25151841684b")}</span>
			<div data-solid-surface class="select-all break-all rounded-xl border border-border bg-surface-raised p-4 text-left font-mono text-xs leading-relaxed text-success">
				{#if generatedFlags.length > 0}
					{generatedFlags.join(" ")}
				{:else}
					<span class="font-sans text-fg-subtle">{uiText("ui.9148680d26a1705a")}</span>
				{/if}
			</div>
		</div>
	</div>
</div>
