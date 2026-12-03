<script lang="ts">
	import LoaderLogo from "$lib/components/mods/LoaderLogo.svelte";

	let { loader }: { loader: string } = $props();
	const color = $derived(
		(
			{
				fabric: "bg-sky-500/20 border-sky-400/40 text-sky-200",
				forge: "bg-amber-500/20 border-amber-400/40 text-amber-200",
				neoforge: "bg-orange-500/20 border-orange-400/40 text-orange-200",
				quilt: "bg-purple-500/20 border-purple-400/40 text-purple-200"
			} as Record<string, string>
		)[loader.toLowerCase()] || "bg-success/20 border-success/40 text-success"
	);
</script>

<span class="inline-flex items-center gap-1.5 rounded-xs border px-2 py-0.5 text-[10px] font-bold uppercase tracking-wider backdrop-blur-sm {color}">
	<LoaderLogo {loader} size={11} />
	{loader}
</span>
