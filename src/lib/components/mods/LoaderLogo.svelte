<script lang="ts">
	const LOGOS: Record<string, string> = {
		vanilla: "/grass_block.png",
		fabric: "/branding/loaders/fabric.png",
		quilt: "/branding/loaders/quilt.png",
		forge: "/branding/loaders/forge.png",
		neoforge: "/branding/loaders/neoforge.png"
	};

	let { loader, size = 14 }: { loader: string; size?: number } = $props();

	const key = $derived(loader.trim().toLowerCase().replace(/[\s-]/g, ""));
	const src = $derived(LOGOS[key] ?? "");
</script>

{#if src}
	<img
		src={src}
		alt=""
		width={size}
		height={size}
		loading="lazy"
		decoding="async"
		class="loader-logo"
		style="width: {size}px; height: {size}px;"
	/>
{:else if key === "paper" || key === "purpur" || key === "spigot" || key === "bukkit"}
	<svg
		viewBox="0 0 24 24"
		width={size}
		height={size}
		class="loader-logo-svg"
		style="width: {size}px; height: {size}px;"
		aria-hidden="true"
	>
		<path fill="currentColor" d="M21.8 3.2a1 1 0 0 0-1.05-.15L2.9 10.6a1 1 0 0 0 .06 1.86l6.7 2.23 2.23 6.7a1 1 0 0 0 .92.68h.03a1 1 0 0 0 .91-.62l7.55-17.85a1 1 0 0 0-.5-1.4ZM12.7 18.6l-1.35-4.05 6.1-6.1-7.85 4.35-4.05-1.35 13.8-5.85-6.65 13Z" />
	</svg>
{/if}

<style>
	.loader-logo {
		flex: none;
		border-radius: 4px;
		object-fit: cover;
		box-shadow: 0 0 0 1px rgb(255 255 255 / 0.08);
	}
	.loader-logo-svg {
		flex: none;
		color: rgb(var(--info));
	}
</style>
