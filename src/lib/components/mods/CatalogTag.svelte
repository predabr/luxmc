<script lang="ts">
	import {
		Apple, Archive, Backpack, Blocks, BookOpen, Boxes, Castle, Coins, Compass,
		Cpu, Crown, Drama, Feather, Flag, Gamepad2, Gauge, Globe, Globe2, Hammer,
		KeyRound, Layers, Leaf, Library, Map, Monitor, Palette, PawPrint, ScrollText,
		Server, Shield, Sparkles, Swords, TrainFront, Users, Wrench, Zap
	} from "lucide-svelte";
	import LoaderLogo from "./LoaderLogo.svelte";

	let {
		label,
		category = "",
		loader = "",
		tone = "category",
		title = undefined
	}: {
		label: string;
		category?: string;
		loader?: string;
		tone?: "category" | "environment" | "loader" | "more" | "version";
		title?: string;
	} = $props();

	const key = $derived(`${category} ${label}`.toLowerCase().replace(/_/g, "-"));

	const Icon = $derived.by(() => {
		if (tone === "loader" || tone === "more" || tone === "version") return null;
		if (tone === "environment") {
			if (key.includes("both") || (key.includes("client") && key.includes("server")) || key.includes("cliente e servidor") || key.includes("cliente y servidor")) return Globe;
			if (key.includes("server") || key.includes("servidor")) return Server;
			return Monitor;
		}
		if (/quest|miss|mision/.test(key)) return ScrollText;
		if (/combat|combate|pvp|pve|battle|bedwars|faction|lifesteal|anarchy|competitive|arena/.test(key)) return Swords;
		if (/exploration|explora/.test(key)) return Map;
		if (/adventure|aventura|rpg|dungeon/.test(key)) return key.includes("dungeon") ? Castle : Compass;
		if (/lightweight|leve|ligero|light/.test(key)) return Feather;
		if (/multiplayer|multijogador|social|teams|smp|towns|network|mmo|crossplay/.test(key)) return Users;
		if (/optimization|otimiza|optimiza|performance|desempenho|rendimiento/.test(key)) return Gauge;
		if (/magic|magia/.test(key)) return Sparkles;
		if (/technology|tecnologia|tech/.test(key)) return Cpu;
		if (/utility|utilidade|utilidad|tools/.test(key)) return Wrench;
		if (/decoration|decora/.test(key)) return Palette;
		if (/building|constru/.test(key)) return Hammer;
		if (/equipment|equipamento|equipamiento|armor|weapon/.test(key)) return Shield;
		if (/food|comida/.test(key)) return Apple;
		if (/library|biblioteca|api/.test(key)) return Library;
		if (/boss/.test(key)) return Crown;
		if (/mobs|creature|pokemon|pokémon/.test(key)) return PawPrint;
		if (/storage|armazenamento|almacenamiento/.test(key)) return Archive;
		if (/worldgen|world|mundo/.test(key)) return Globe2;
		if (/transport/.test(key)) return TrainFront;
		if (/challenging|desafio|desafío|hardcore/.test(key)) return Zap;
		if (/kitchen-sink|completo|all-round/.test(key)) return Boxes;
		if (/economy|economia|economía/.test(key)) return Coins;
		if (/minigame|game/.test(key)) return Gamepad2;
		if (/skyblock|plots|land/.test(key)) return Blocks;
		if (/roleplay|classes/.test(key)) return Drama;
		if (/keep-inventory|inventory|inventário|inventario/.test(key)) return Backpack;
		if (/prison|prisão|prisión/.test(key)) return KeyRound;
		if (/parkour/.test(key)) return Flag;
		if (/survival|sobreviv/.test(key)) return Leaf;
		if (/custom-content|content/.test(key)) return Layers;
		if (/book|lore/.test(key)) return BookOpen;
		return null;
	});
</script>

<span class="catalog-tag catalog-tag--{tone}" {title}>
	{#if tone === "loader" && loader}
		<LoaderLogo {loader} size={13} />
	{:else if Icon}
		<Icon class="catalog-tag-icon" strokeWidth={1.9} aria-hidden="true" />
	{/if}
	<span class="catalog-tag-label">{label}</span>
</span>

<style>
	.catalog-tag {
		display: inline-flex;
		align-items: center;
		gap: 5px;
		height: 26px;
		padding: 3px 10px;
		border: 1px solid rgb(var(--fg) / .06);
		border-radius: 8px;
		background: rgb(var(--fg) / .035);
		color: rgb(var(--fg-muted));
		font-size: 12px;
		font-weight: 550;
		letter-spacing: .01em;
		line-height: 1.3;
		white-space: nowrap;
	}
	.catalog-tag-label { line-height: 1.3; }
	.catalog-tag :global(.catalog-tag-icon) {
		width: 13px;
		height: 13px;
		flex: none;
		color: rgb(var(--fg-subtle));
		opacity: .85;
	}
	.catalog-tag :global(.loader-logo),
	.catalog-tag :global(.loader-logo-svg) {
		opacity: .92;
		filter: saturate(.78);
	}
	.catalog-tag--loader {
		border-color: rgb(var(--brand-400) / .16);
		background: rgb(var(--brand-500) / .07);
	}
	.catalog-tag--more {
		padding-inline: 6px;
		border-color: transparent;
		background: transparent;
		color: rgb(var(--fg-subtle));
		font-variant-numeric: tabular-nums;
	}
	.catalog-tag--version { font-variant-numeric: tabular-nums; }
</style>
