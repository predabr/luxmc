<script lang="ts">
	let {
		src = "",
		variant = "card",
		focal = "50% 50%",
		priority = false,
		class: className = ""
	}: {
		src?: string;
		variant?: "card" | "tile" | "header" | "panel";
		focal?: string;
		priority?: boolean;
		class?: string;
	} = $props();

	let failedSrc = $state("");
	const showImage = $derived(Boolean(src) && failedSrc !== src);
</script>

<div
	data-profile-banner
	data-profile-banner-variant={variant}
	data-profile-banner-state={showImage ? "image" : "fallback"}
	aria-hidden="true"
	class="profile-banner profile-banner--{variant} {className}"
	style:--profile-banner-position={focal}
>
	{#if showImage}
		<img
			{src}
			alt=""
			loading={priority || variant === "header" || variant === "panel" ? "eager" : "lazy"}
			decoding="async"
			draggable="false"
			class="profile-banner-image"
			onerror={() => (failedSrc = src)}
		/>
	{/if}
	<span class="profile-banner-veil"></span>
</div>

<style>
	.profile-banner {
		position: absolute;
		inset: 0;
		z-index: -1;
		overflow: hidden;
		border-radius: inherit;
		pointer-events: none;
		user-select: none;
		background:
			radial-gradient(
				ellipse 72% 130% at 84% 0%,
				rgb(var(--brand-500) / 0.42),
				transparent 62%
			),
			radial-gradient(
				ellipse 64% 120% at 10% 100%,
				rgb(var(--amethyst-500) / 0.3),
				transparent 66%
			),
			linear-gradient(
				120deg,
				rgb(var(--bg-subtle)),
				color-mix(in srgb, rgb(var(--brand-500)) 24%, rgb(var(--surface-card))) 58%,
				color-mix(in srgb, rgb(var(--brand-500)) 32%, rgb(var(--bg-elevated)))
			);
	}

	.profile-banner--header,
	.profile-banner--tile,
	.profile-banner--panel {
		z-index: 0;
	}

	.profile-banner-image {
		position: absolute;
		inset: 0;
		display: block;
		width: 100%;
		height: 100%;
		max-width: none;
		object-fit: cover;
		object-position: var(--profile-banner-position, 50% 50%);
		opacity: 1;
	}

	.profile-banner-veil {
		position: absolute;
		inset: 0;
		pointer-events: none;
	}

	.profile-banner--card .profile-banner-veil {
		background: linear-gradient(
			90deg,
			color-mix(in srgb, var(--profile-banner-scrim, rgb(var(--bg-elevated))) 56%, transparent) 0%,
			color-mix(in srgb, var(--profile-banner-scrim, rgb(var(--bg-elevated))) 40%, transparent) 30%,
			color-mix(in srgb, var(--profile-banner-scrim, rgb(var(--bg-elevated))) 18%, transparent) 52%,
			transparent 74%
		);
	}

	.profile-banner--tile .profile-banner-veil {
		background: linear-gradient(
			180deg,
			transparent 34%,
			color-mix(in srgb, var(--profile-banner-scrim, rgb(var(--bg-elevated))) 20%, transparent) 58%,
			color-mix(in srgb, var(--profile-banner-scrim, rgb(var(--bg-elevated))) 48%, transparent) 82%,
			color-mix(in srgb, var(--profile-banner-scrim, rgb(var(--bg-elevated))) 72%, transparent) 100%
		);
	}

	.profile-banner--header .profile-banner-veil {
		background: linear-gradient(
			180deg,
			transparent 68%,
			color-mix(in srgb, var(--profile-banner-scrim, rgb(var(--bg-elevated))) 18%, transparent) 88%,
			color-mix(in srgb, var(--profile-banner-scrim, rgb(var(--bg-elevated))) 42%, transparent) 100%
		);
	}

	.profile-banner--panel .profile-banner-veil {
		background: linear-gradient(
			180deg,
			transparent 22%,
			color-mix(in srgb, var(--profile-banner-scrim, rgb(var(--bg-elevated))) 10%, transparent) 48%,
			color-mix(in srgb, var(--profile-banner-scrim, rgb(var(--bg-elevated))) 30%, transparent) 76%,
			color-mix(in srgb, var(--profile-banner-scrim, rgb(var(--bg-elevated))) 52%, transparent) 100%
		);
	}
</style>
