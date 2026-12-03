<script lang="ts">
	import { onMount } from "svelte";
	import { encodeProfileImage } from "$lib/utils/profileImages";
	import { translateUi as t } from "$lib/i18n/useTranslation.svelte";
	import { button } from "$lib/components/ui/button";
	import { Crop, RotateCcw, Check } from "lucide-svelte";

	let {
		image,
		kind,
		onapply,
		oncancel
	}: {
		image: HTMLImageElement;
		kind: "portrait" | "banner";
		onapply: (value: string) => void;
		oncancel: () => void;
	} = $props();

	let sectionEl = $state<HTMLElement>();
	let canvas = $state<HTMLCanvasElement>();
	let horizontal = $state(50);
	let vertical = $state(50);
	let zoom = $state(1);
	let error = $state("");

	onMount(() => {
		try {
			sectionEl?.scrollIntoView({ behavior: "smooth", block: "nearest" });
		} catch {}
	});

	$effect(() => {
		if (!canvas) return;
		const srcW = image.naturalWidth || image.width;
		const srcH = image.naturalHeight || image.height;
		if (!srcW || !srcH) return;

		const width = kind === "portrait" ? 320 : 1280;
		const height = kind === "portrait" ? 320 : 384;
		if (canvas.width !== width) canvas.width = width;
		if (canvas.height !== height) canvas.height = height;

		const scale = Math.max(width / srcW, height / srcH) * zoom;
		const cropWidth = width / scale;
		const cropHeight = height / scale;
		const sx = Math.max(0, Math.min(srcW - cropWidth, ((srcW - cropWidth) * horizontal) / 100));
		const sy = Math.max(0, Math.min(srcH - cropHeight, ((srcH - cropHeight) * vertical) / 100));

		try {
			const context = canvas.getContext("2d");
			if (!context) return;
			context.imageSmoothingEnabled = true;
			context.imageSmoothingQuality = "high";
			context.clearRect(0, 0, width, height);
			context.drawImage(image, sx, sy, cropWidth, cropHeight, 0, 0, width, height);
			error = "";
		} catch {
			error = t("publicProfile.imageLimit");
		}
	});

	function apply() {
		if (!canvas) return;
		try {
			onapply(encodeProfileImage(canvas));
		} catch {
			error = t("publicProfile.imageLimit");
		}
	}
</script>

<section
	bind:this={sectionEl}
	class="space-y-3.5 rounded-md border border-brand-400/35 bg-brand-500/[0.06] p-4"
	aria-label={t("profileStudio.cropTitle")}
>
	<div class="flex items-center justify-between gap-2">
		<div class="flex items-center gap-2 text-xs font-bold text-fg">
			<Crop class="h-4 w-4 text-brand-400" />
			{t("profileStudio.cropTitle")}
		</div>
		<span class="rounded-xs border border-fg/12 bg-bg/60 px-2 py-0.5 font-mono text-[10px] text-fg-muted">
			{kind === "portrait" ? "320 × 320" : "1280 × 384"}
		</span>
	</div>

	<div class="overflow-hidden rounded-sm border border-fg/12 bg-bg-overlay {kind === 'portrait' ? 'mx-auto max-w-52' : ''}">
		<canvas bind:this={canvas} class="block h-auto w-full" aria-label={t("profileStudio.cropPreview")}></canvas>
	</div>

	<div class="grid gap-3 sm:grid-cols-3">
		<label class="space-y-1.5 text-xs text-fg-muted">
			<span class="flex justify-between font-medium text-fg">
				<span>{t("profileStudio.zoom")}</span>
				<span class="font-mono text-[10px] text-brand-300">{zoom.toFixed(2)}×</span>
			</span>
			<input class="w-full accent-brand-500" type="range" min="1" max="3" step="0.05" bind:value={zoom} />
		</label>
		<label class="space-y-1.5 text-xs text-fg-muted">
			<span class="flex justify-between font-medium text-fg">
				<span>{t("profileStudio.horizontal")}</span>
				<span class="font-mono text-[10px] text-fg-subtle">{horizontal}%</span>
			</span>
			<input class="w-full accent-brand-500" type="range" min="0" max="100" step="1" bind:value={horizontal} />
		</label>
		<label class="space-y-1.5 text-xs text-fg-muted">
			<span class="flex justify-between font-medium text-fg">
				<span>{t("profileStudio.vertical")}</span>
				<span class="font-mono text-[10px] text-fg-subtle">{vertical}%</span>
			</span>
			<input class="w-full accent-brand-500" type="range" min="0" max="100" step="1" bind:value={vertical} />
		</label>
	</div>

	{#if error}
		<p role="alert" class="text-xs text-danger">{error}</p>
	{/if}

	<div class="flex flex-wrap items-center gap-2 pt-1">
		<button
			type="button"
			class={button({ variant: "ghost", size: "sm" })}
			onclick={() => {
				horizontal = 50;
				vertical = 50;
				zoom = 1;
			}}
		>
			<RotateCcw class="h-3.5 w-3.5" />
			{t("profileStudio.center")}
		</button>
		<button type="button" class={button({ variant: "secondary", size: "sm", class: "ml-auto" })} onclick={oncancel}>
			{t("common.cancel")}
		</button>
		<button type="button" class={button({ variant: "primary", size: "sm" })} onclick={apply}>
			<Check class="h-3.5 w-3.5" />
			{t("profileStudio.applyCrop")}
		</button>
	</div>
</section>
