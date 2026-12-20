<script lang="ts">
	let { source, class: className = "" }: { source: string; class?: string } = $props();

	const logos: Record<string, string> = {
		modrinth: "/icons/providers/modrinth.svg",
		curseforge: "/icons/providers/curseforge.svg",
		ftb: "/icons/providers/ftb.png",
		atlauncher: "/icons/providers/atlauncher.svg",
		technic: "/icons/providers/technic.png",
		hangar: "/icons/providers/hangar.svg",
	};
</script>

{#if logos[source]}
	<img class={className} src={logos[source]} alt="" aria-hidden="true" draggable="false" />
{/if}

<style>
	img { flex: none; object-fit: contain; }
</style>
